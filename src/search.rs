//! CCRL-grade Principal Variation Search (PVS) with:
//! - Zero-allocation stack MoveList
//! - Static Exchange Evaluation (SEE) move ordering & pruning
//! - Logarithmic LMR table with PV / Improving / History adjustments
//! - Razoring, Reverse Futility Pruning, Futility Pruning, Late Move Pruning, IIR
//! - Null Move Pruning, Quiescence Search with SEE & Delta Pruning
//! - Killer moves, Countermove heuristic, and History Gravity with Malus
//! - Lazy SMP Multi-Core search, Lock-Free TT, UCI_ShowWDL, and Broadcast updates

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Instant;

use crate::attacks::{bishop_attacks, rook_attacks};
use crate::bitboard::{
    bit, pop_lsb, KING_ATTACKS, KNIGHT_ATTACKS, NOT_FILE_A, NOT_FILE_H, PAWN_ATTACKS,
};
use crate::board::Board;
use crate::human::{compute_objective_wdl_with_material, decide_human_move, HumanConfig};
use crate::movegen::{
    generate_legal_moves, generate_pseudo_legal, generate_quiets, generate_tactical,
    generate_tactical_all, is_pseudo_legal, MoveList, MAX_MOVES,
};
use crate::nnue::{active_network, NnueNetwork, NnueState};
use crate::see::see_ge;
use crate::syzygy::SyzygyTablebase;
use crate::tt::{
    score_from_tt, TranspositionTable, MATE_SCORE, MATE_THRESHOLD, TT_EXACT, TT_LOWER, TT_UPPER,
};
use crate::types::{Move, Piece};

pub const MAX_PLY: usize = 96;
pub const MAX_DEPTH: u8 = 90;
const PV_WIDTH: usize = 64;
const INF: i32 = 31_000;
const MAX_HISTORY: i32 = 16_384;
const CORR_SIZE: usize = 16_384;
const CORR_MASK: usize = CORR_SIZE - 1;
const CORR_GRAIN: i32 = 256;
const CORR_MAX: i32 = CORR_GRAIN * 64;

#[inline(always)]
fn splitmix_corr_idx(h: u64) -> usize {
    ((h ^ (h >> 32)) as usize) & CORR_MASK
}

#[inline(always)]
fn pawn_hash_index(board: &Board) -> usize {
    let wp = board.pieces[0][Piece::Pawn.index()];
    let bp = board.pieces[1][Piece::Pawn.index()];
    let h = wp
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(bp.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    splitmix_corr_idx(h)
}

#[inline(always)]
fn non_pawn_color_hash(board: &Board, color: usize) -> usize {
    let p = &board.pieces[color];
    let h = p[Piece::Knight.index()]
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(p[Piece::Bishop.index()].wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(p[Piece::Rook.index()].wrapping_mul(0x94D0_49BB_1331_11EB))
        .wrapping_add(p[Piece::Queen.index()].wrapping_mul(0x517C_C1B7_2722_0A95));
    splitmix_corr_idx(h)
}

#[derive(Clone, Copy)]
struct CorrKeys {
    pawn: usize,
    w_np: usize,
    b_np: usize,
}

#[inline(always)]
fn update_corr_entry(entry: &mut i16, diff: i32, weight: i32) {
    let val = ((*entry as i32) * (1024 - weight) + diff * weight) / 1024;
    *entry = val.clamp(-CORR_MAX, CORR_MAX) as i16;
}

/// Mild high-threshold 50-move-rule damping (0% for `halfmove <= 24`, max 25% at `halfmove == 100`).
#[inline(always)]
fn damp_rule50(eval: i32, halfmove: u16) -> i32 {
    if halfmove < 24 || eval.abs() >= 20_000 {
        return eval;
    }
    let excess = (halfmove - 24).min(76) as i32;
    (eval * (304 - excess)) / 304
}

/// Multi-table NNUE eval-to-search residual correction history (`16K` entries per table).
pub struct CorrHist {
    pub pawn: [[i16; 2]; CORR_SIZE],
    pub non_pawn: [[[i16; 2]; CORR_SIZE]; 2],
}

impl CorrHist {
    pub fn new() -> Self {
        Self {
            pawn: [[0i16; 2]; CORR_SIZE],
            non_pawn: [[[0i16; 2]; CORR_SIZE]; 2],
        }
    }

    pub fn clear(&mut self) {
        self.pawn = [[0i16; 2]; CORR_SIZE];
        self.non_pawn = [[[0i16; 2]; CORR_SIZE]; 2];
    }

    #[inline(always)]
    fn keys(board: &Board) -> CorrKeys {
        CorrKeys {
            pawn: pawn_hash_index(board),
            w_np: non_pawn_color_hash(board, 0),
            b_np: non_pawn_color_hash(board, 1),
        }
    }

    #[inline(always)]
    fn adjustment(&self, keys: CorrKeys, side: usize) -> i32 {
        let p = self.pawn[keys.pawn][side] as i32;
        let np = (self.non_pawn[0][keys.w_np][side] as i32
            + self.non_pawn[1][keys.b_np][side] as i32)
            >> 1;
        (p + np) / CORR_GRAIN
    }

    #[inline(always)]
    fn update(&mut self, keys: CorrKeys, side: usize, diff: i32, weight: i32) {
        let np_weight = (weight * 3) / 4;
        update_corr_entry(&mut self.pawn[keys.pawn][side], diff, weight);
        update_corr_entry(&mut self.non_pawn[0][keys.w_np][side], diff, np_weight);
        update_corr_entry(&mut self.non_pawn[1][keys.b_np][side], diff, np_weight);
    }
}

impl Default for CorrHist {
    fn default() -> Self {
        Self::new()
    }
}

const PIECE_VALUES: [i32; 6] = [100, 320, 330, 500, 900, 10_000];

const RFP_MULT_DEFAULT: i32 = 55;
const RFP_IMP_DEFAULT: i32 = 21;
const RAZOR_MULT_DEFAULT: i32 = 178;
const FUTILITY_MULT_DEFAULT: i32 = 90;
const PROBCUT_MARGIN_DEFAULT: i32 = 171;
const LMR_BASE100_DEFAULT: i32 = 58;
const LMR_DIV100_DEFAULT: i32 = 254;
const HIST_LMR_DIV100_DEFAULT: i32 = 839;
const NMP_EVAL_DIV_DEFAULT: i32 = 220;
const LMP_BASE_DEFAULT: i32 = 3;
const HIST_PRUNE_MULT_DEFAULT: i32 = 5500;
const CAP_SEE_MULT_DEFAULT: i32 = 90;
const SE_MARGIN_MULT_DEFAULT: i32 = 200;
const DOUBLE_EXT_MARGIN_DEFAULT: i32 = 180;
const TT_PV_LMR_BONUS_DEFAULT: i32 = 512;
const ASP_DELTA_DEFAULT: i32 = 25;
const HIST_BONUS_MULT_DEFAULT: i32 = 16;
const HIST_BONUS_MAX_DEFAULT: i32 = 2048;
const CORR_WEIGHT_MAX_DEFAULT: i32 = 64;
const TM_INSTAB_PCT_DEFAULT: i32 = 150;

#[cfg(any(not(feature = "spsa"), test))]
static LMR_TABLE: OnceLock<[[i32; 64]; 64]> = OnceLock::new();
const LMR_SCALE: i32 = 1024;

#[cfg(feature = "spsa")]
mod spsa_params {
    use super::*;
    use std::sync::atomic::AtomicI32;

    pub static RFP_MULT: AtomicI32 = AtomicI32::new(RFP_MULT_DEFAULT);
    pub static RFP_IMP: AtomicI32 = AtomicI32::new(RFP_IMP_DEFAULT);
    pub static RAZOR_MULT: AtomicI32 = AtomicI32::new(RAZOR_MULT_DEFAULT);
    pub static FUTILITY_MULT: AtomicI32 = AtomicI32::new(FUTILITY_MULT_DEFAULT);
    pub static PROBCUT_MARGIN: AtomicI32 = AtomicI32::new(PROBCUT_MARGIN_DEFAULT);
    pub static LMR_BASE100: AtomicI32 = AtomicI32::new(LMR_BASE100_DEFAULT);
    pub static LMR_DIV100: AtomicI32 = AtomicI32::new(LMR_DIV100_DEFAULT);
    pub static HIST_LMR_DIV100: AtomicI32 = AtomicI32::new(HIST_LMR_DIV100_DEFAULT);
    pub static NMP_EVAL_DIV: AtomicI32 = AtomicI32::new(NMP_EVAL_DIV_DEFAULT);
    pub static LMP_BASE: AtomicI32 = AtomicI32::new(LMP_BASE_DEFAULT);
    pub static HIST_PRUNE_MULT: AtomicI32 = AtomicI32::new(HIST_PRUNE_MULT_DEFAULT);
    pub static CAP_SEE_MULT: AtomicI32 = AtomicI32::new(CAP_SEE_MULT_DEFAULT);
    pub static SE_MARGIN_MULT: AtomicI32 = AtomicI32::new(SE_MARGIN_MULT_DEFAULT);
    pub static DOUBLE_EXT_MARGIN: AtomicI32 = AtomicI32::new(DOUBLE_EXT_MARGIN_DEFAULT);
    pub static TT_PV_LMR_BONUS: AtomicI32 = AtomicI32::new(TT_PV_LMR_BONUS_DEFAULT);
    pub static ASP_DELTA: AtomicI32 = AtomicI32::new(ASP_DELTA_DEFAULT);
    pub static HIST_BONUS_MULT: AtomicI32 = AtomicI32::new(HIST_BONUS_MULT_DEFAULT);
    pub static HIST_BONUS_MAX: AtomicI32 = AtomicI32::new(HIST_BONUS_MAX_DEFAULT);
    pub static CORR_WEIGHT_MAX: AtomicI32 = AtomicI32::new(CORR_WEIGHT_MAX_DEFAULT);
    pub static TM_INSTAB_PCT: AtomicI32 = AtomicI32::new(TM_INSTAB_PCT_DEFAULT);

    static LMR_ATOMIC: OnceLock<Box<[[AtomicI32; 64]; 64]>> = OnceLock::new();

    pub fn lmr_atomic() -> &'static [[AtomicI32; 64]; 64] {
        LMR_ATOMIC.get_or_init(|| {
            let tbl = Box::new(std::array::from_fn(|_| {
                std::array::from_fn(|_| AtomicI32::new(0))
            }));
            refresh_lmr_into(&tbl);
            tbl
        })
    }

    pub fn refresh_lmr_into(tbl: &[[AtomicI32; 64]; 64]) {
        let base = LMR_BASE100.load(Ordering::Relaxed) as f64 / 100.0;
        let div = (LMR_DIV100.load(Ordering::Relaxed) as f64 / 100.0).max(0.5);
        for (d, row) in tbl.iter().enumerate().skip(1) {
            for (m, cell) in row.iter().enumerate().skip(1) {
                let r = base + ((d as f64).ln() * (m as f64).ln()) / div;
                cell.store((r * (LMR_SCALE as f64)).round() as i32, Ordering::Relaxed);
            }
        }
    }

    pub fn set_param(name: &str, value: i32) -> bool {
        match name {
            "SpsaRfpMult" => RFP_MULT.store(value.clamp(40, 110), Ordering::Relaxed),
            "SpsaRfpImp" => RFP_IMP.store(value.clamp(5, 40), Ordering::Relaxed),
            "SpsaRazorMult" => RAZOR_MULT.store(value.clamp(120, 330), Ordering::Relaxed),
            "SpsaFutilityMult" => FUTILITY_MULT.store(value.clamp(60, 160), Ordering::Relaxed),
            "SpsaProbcutMargin" => PROBCUT_MARGIN.store(value.clamp(120, 270), Ordering::Relaxed),
            "SpsaLmrBase" => {
                LMR_BASE100.store(value.clamp(35, 80), Ordering::Relaxed);
                refresh_lmr_into(lmr_atomic());
            }
            "SpsaLmrDiv" => {
                LMR_DIV100.store(value.clamp(190, 310), Ordering::Relaxed);
                refresh_lmr_into(lmr_atomic());
            }
            "SpsaHistLmrDiv" => HIST_LMR_DIV100.store(value.clamp(500, 1200), Ordering::Relaxed),
            "SpsaNmpEvalDiv" => NMP_EVAL_DIV.store(value.clamp(140, 320), Ordering::Relaxed),
            "SpsaLmpBase" => LMP_BASE.store(value.clamp(2, 6), Ordering::Relaxed),
            "SpsaHistPruneMult" => {
                HIST_PRUNE_MULT.store(value.clamp(3000, 8500), Ordering::Relaxed)
            }
            "SpsaCapSeeMult" => CAP_SEE_MULT.store(value.clamp(50, 140), Ordering::Relaxed),
            "SpsaSeMarginMult" => SE_MARGIN_MULT.store(value.clamp(120, 300), Ordering::Relaxed),
            "SpsaDoubleExtMargin" => {
                DOUBLE_EXT_MARGIN.store(value.clamp(100, 280), Ordering::Relaxed)
            }
            "SpsaTtPvLmrBonus" => TT_PV_LMR_BONUS.store(value.clamp(128, 896), Ordering::Relaxed),
            "SpsaAspDelta" => ASP_DELTA.store(value.clamp(12, 45), Ordering::Relaxed),
            "SpsaHistBonusMult" => HIST_BONUS_MULT.store(value.clamp(10, 26), Ordering::Relaxed),
            "SpsaHistBonusMax" => HIST_BONUS_MAX.store(value.clamp(1200, 3000), Ordering::Relaxed),
            "SpsaCorrWeightMax" => CORR_WEIGHT_MAX.store(value.clamp(32, 112), Ordering::Relaxed),
            "SpsaTmInstabPct" => TM_INSTAB_PCT.store(value.clamp(125, 185), Ordering::Relaxed),
            _ => return false,
        }
        true
    }
}

#[cfg(feature = "spsa")]
pub fn set_spsa_param(name: &str, value: i32) -> bool {
    spsa_params::set_param(name, value)
}

#[inline(always)]
fn rfp_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::RFP_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        RFP_MULT_DEFAULT
    }
}

#[inline(always)]
fn rfp_imp() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::RFP_IMP.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        RFP_IMP_DEFAULT
    }
}

#[inline(always)]
fn razor_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::RAZOR_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        RAZOR_MULT_DEFAULT
    }
}

#[inline(always)]
fn futility_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::FUTILITY_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        FUTILITY_MULT_DEFAULT
    }
}

#[inline(always)]
fn probcut_margin() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::PROBCUT_MARGIN.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        PROBCUT_MARGIN_DEFAULT
    }
}

#[inline(always)]
fn hist_lmr_div100() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::HIST_LMR_DIV100.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        HIST_LMR_DIV100_DEFAULT
    }
}

#[inline(always)]
fn nmp_eval_div() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::NMP_EVAL_DIV.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        NMP_EVAL_DIV_DEFAULT
    }
}

#[inline(always)]
fn lmp_base() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::LMP_BASE.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        LMP_BASE_DEFAULT
    }
}

#[inline(always)]
fn hist_prune_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::HIST_PRUNE_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        HIST_PRUNE_MULT_DEFAULT
    }
}

#[inline(always)]
fn cap_see_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::CAP_SEE_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        CAP_SEE_MULT_DEFAULT
    }
}

#[inline(always)]
fn se_margin_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::SE_MARGIN_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        SE_MARGIN_MULT_DEFAULT
    }
}

#[inline(always)]
fn double_ext_margin() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::DOUBLE_EXT_MARGIN.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        DOUBLE_EXT_MARGIN_DEFAULT
    }
}

#[inline(always)]
fn tt_pv_lmr_bonus() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::TT_PV_LMR_BONUS.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        TT_PV_LMR_BONUS_DEFAULT
    }
}

#[inline(always)]
fn asp_delta() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::ASP_DELTA.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        ASP_DELTA_DEFAULT
    }
}

#[inline(always)]
fn hist_bonus_mult() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::HIST_BONUS_MULT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        HIST_BONUS_MULT_DEFAULT
    }
}

#[inline(always)]
fn hist_bonus_max() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::HIST_BONUS_MAX.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        HIST_BONUS_MAX_DEFAULT
    }
}

#[inline(always)]
fn corr_weight_max() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::CORR_WEIGHT_MAX.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        CORR_WEIGHT_MAX_DEFAULT
    }
}

#[inline(always)]
fn tm_instab_pct() -> i32 {
    #[cfg(feature = "spsa")]
    {
        spsa_params::TM_INSTAB_PCT.load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        TM_INSTAB_PCT_DEFAULT
    }
}

#[cfg(any(not(feature = "spsa"), test))]
#[inline(always)]
fn lmr_table() -> &'static [[i32; 64]; 64] {
    LMR_TABLE.get_or_init(|| {
        let mut table = [[0i32; 64]; 64];
        let base = (LMR_BASE100_DEFAULT as f64) / 100.0;
        let div = (LMR_DIV100_DEFAULT as f64) / 100.0;
        for (d, row) in table.iter_mut().enumerate().skip(1) {
            for (m, cell) in row.iter_mut().enumerate().skip(1) {
                let r = base + ((d as f64).ln() * (m as f64).ln()) / div;
                *cell = (r * (LMR_SCALE as f64)).round() as i32;
            }
        }
        table
    })
}

/// Precomputed 1-cycle LMR lookup table.
#[inline(always)]
fn lmr_base(depth: u8, move_num: usize) -> i32 {
    let d = (depth as usize).min(63);
    let m = move_num.min(63);
    #[cfg(feature = "spsa")]
    {
        spsa_params::lmr_atomic()[d][m].load(Ordering::Relaxed)
    }
    #[cfg(not(feature = "spsa"))]
    {
        lmr_table()[d][m]
    }
}

/// Direct checking destination masks per piece type `[Pawn..Queen]` against the opponent king.
#[inline(always)]
fn direct_check_masks(board: &Board) -> [u64; 6] {
    let opp_side = board.side.opposite();
    let opp_king = board.king_square(opp_side) as usize;
    let all_occ = board.occupied[0] | board.occupied[1];
    let b_chk = bishop_attacks(opp_king as u8, all_occ);
    let r_chk = rook_attacks(opp_king as u8, all_occ);
    let mut masks = [0u64; 6];
    masks[Piece::Pawn.index()] = PAWN_ATTACKS[opp_side.index()][opp_king];
    masks[Piece::Knight.index()] = KNIGHT_ATTACKS[opp_king];
    masks[Piece::Bishop.index()] = b_chk;
    masks[Piece::Rook.index()] = r_chk;
    masks[Piece::Queen.index()] = b_chk | r_chk;
    masks
}

/// Fast bitboard detector for exposed/attacked kings to protect critical attack & prophylaxis lines from LMR.
#[inline(always)]
fn is_king_in_high_danger(board: &Board, king_color_idx: usize) -> bool {
    let opp = king_color_idx ^ 1;
    let opp_q = board.pieces[opp][Piece::Queen.index()];
    let opp_r = board.pieces[opp][Piece::Rook.index()];
    let opp_b = board.pieces[opp][Piece::Bishop.index()];
    let opp_minor = opp_b | board.pieces[opp][Piece::Knight.index()];
    if opp_q == 0 && (opp_r | opp_minor).count_ones() < 3 {
        return false;
    }
    if opp_q != 0 && (opp_r | opp_minor) == 0 {
        return false;
    }
    let king_bb = board.pieces[king_color_idx][Piece::King.index()];
    if king_bb == 0 {
        return false;
    }
    let ksq = king_bb.trailing_zeros() as u8;
    let ring = KING_ATTACKS[ksq as usize];
    let forward_ring = if king_color_idx == 0 {
        ring | (ring << 8)
    } else {
        ring | (ring >> 8)
    };
    let all_occ = board.occupied[0] | board.occupied[1];
    let own_pawns = board.pieces[king_color_idx][Piece::Pawn.index()];
    let shield_pawns = (own_pawns & forward_ring).count_ones();
    let invaders = (board.occupied[opp] & forward_ring).count_ones();
    let occ_no_shield = all_occ & !(own_pawns & ring);
    let xray_sliders = (rook_attacks(ksq, occ_no_shield) & (opp_r | opp_q))
        | (bishop_attacks(ksq, occ_no_shield) & (opp_b | opp_q));
    let slider_hits = xray_sliders.count_ones();

    (invaders >= 2)
        || (invaders >= 1 && (slider_hits >= 1 || shield_pawns <= 1))
        || (slider_hits >= 2 && shield_pawns <= 2)
}

/// Checks whether a quiet pawn push reaches the 7th rank unblockaded (any phase)
/// or reaches the 6th rank as an unblockaded passed pawn (`phase <= 12`).
#[inline(always)]
fn is_unblockaded_eg_passer_push(board: &Board, side_idx: usize, mv: Move) -> bool {
    if mv.is_promotion() || mv.is_capture() {
        return false;
    }
    let to = mv.to_sq();
    let to_r = to / 8;
    let all_occ = board.occupied[0] | board.occupied[1];
    if side_idx == 0 {
        if to_r == 6 {
            (all_occ & bit(to + 8)) == 0
        } else if to_r == 5 && board.phase <= 12 {
            if (all_occ & bit(to + 8)) != 0 {
                return false;
            }
            if board.phase <= 8 {
                return true;
            }
            let tb = bit(to);
            let front = (tb << 8) | ((tb & NOT_FILE_A) << 7) | ((tb & NOT_FILE_H) << 9);
            (front & board.pieces[1][Piece::Pawn.index()]) == 0
        } else {
            false
        }
    } else if to_r == 1 {
        (all_occ & bit(to - 8)) == 0
    } else if to_r == 2 && board.phase <= 12 {
        if (all_occ & bit(to - 8)) != 0 {
            return false;
        }
        if board.phase <= 8 {
            return true;
        }
        let tb = bit(to);
        let front = (tb >> 8) | ((tb & NOT_FILE_A) >> 9) | ((tb & NOT_FILE_H) >> 7);
        (front & board.pieces[0][Piece::Pawn.index()]) == 0
    } else {
        false
    }
}

/// Computes dynamic soft time target using root node effort (`best_move_nodes / total_nodes`),
/// `PV1 - PV2` score gap, main-line switches, and score drops.
#[allow(clippy::too_many_arguments)]
#[inline]
fn compute_effective_soft_ms(
    soft_ms: u64,
    hard_ms: u64,
    depth: u8,
    stability: u32,
    pv_switched: bool,
    score_drop: i32,
    is_good_capture: bool,
    best_node_permille: u64,
    pv_gap_cp: Option<i32>,
) -> u64 {
    let scale_pct: u64 = if depth < 6 {
        if score_drop >= 30 {
            150
        } else {
            100
        }
    } else if is_good_capture
        && stability >= 3
        && score_drop <= 5
        && best_node_permille >= 820
        && pv_gap_cp.is_none_or(|g| g >= 110)
    {
        // Obvious recapture / clear tactical capture: save clock immediately (0.45x)
        45
    } else if stability >= 5
        && score_drop <= 5
        && best_node_permille >= 900
        && pv_gap_cp.is_none_or(|g| g >= 160)
    {
        50
    } else {
        let close_pvs = pv_gap_cp.is_some_and(|g| g <= 25);
        let contested_nodes = best_node_permille < 450;
        let big_drop = score_drop >= 25;

        if close_pvs || pv_switched || contested_nodes || big_drop {
            // Critical crossroads: extend soft budget to 1.50x - 2.00x
            let mut pct = tm_instab_pct() as u64;
            if pv_switched {
                pct += 20;
            }
            if close_pvs {
                pct += if pv_gap_cp.unwrap_or(25) <= 10 {
                    20
                } else {
                    10
                };
            }
            if big_drop {
                pct += if score_drop >= 50 { 25 } else { 15 };
            }
            if best_node_permille < 350 {
                pct += 15;
            }
            pct.clamp(tm_instab_pct() as u64, 200)
        } else {
            let mut node_pct = 135u64.saturating_sub((best_node_permille * 65) / 1000);
            if stability >= 4 && depth >= 7 && pv_gap_cp.is_none_or(|g| g >= 60) {
                node_pct = (node_pct * 80) / 100;
            }
            if pv_gap_cp.is_some_and(|g| g <= 45) {
                node_pct = node_pct.max(115);
            }
            node_pct.clamp(55, 130)
        }
    };

    ((soft_ms.saturating_mul(scale_pct)) / 100).clamp(1, hard_ms.max(1))
}

/// Persistent per-thread search heuristics kept warm across moves with zero per-move allocation.
pub struct SearchMemory {
    pub countermoves: [[Move; 64]; 64],
    pub history: [[[i16; 64]; 64]; 2],
    pub cap_hist: [[[i16; 6]; 64]; 12],
    /// 1-ply & 2-ply Continuation History: [prev_color*6 + prev_piece][prev_to][curr_piece][curr_to]
    pub cont_hist: Box<[[[[i16; 64]; 6]; 64]; 12]>,
    pub corr_hist: Box<CorrHist>,
    pub pv_table: Box<[[Move; PV_WIDTH]; MAX_PLY]>,
    pub nnue_stack: NnueState,
}

impl SearchMemory {
    pub fn new() -> Self {
        Self {
            countermoves: [[Move::NONE; 64]; 64],
            history: [[[0i16; 64]; 64]; 2],
            cap_hist: [[[0i16; 6]; 64]; 12],
            cont_hist: Box::new([[[[0i16; 64]; 6]; 64]; 12]),
            corr_hist: Box::new(CorrHist::new()),
            pv_table: Box::new([[Move::NONE; PV_WIDTH]; MAX_PLY]),
            nnue_stack: NnueState::new(),
        }
    }

    /// Gently decays butterfly history between moves while preserving warm continuation & correction history.
    pub fn age_for_new_search(&mut self) {
        for side in &mut self.history {
            for from in side.iter_mut() {
                for v in from.iter_mut() {
                    *v /= 2;
                }
            }
        }
    }

    /// Full reset on `ucinewgame`.
    pub fn clear(&mut self) {
        self.countermoves = [[Move::NONE; 64]; 64];
        self.history = [[[0i16; 64]; 64]; 2];
        self.cap_hist = [[[0i16; 6]; 64]; 12];
        for a in self.cont_hist.iter_mut() {
            for b in a.iter_mut() {
                for c in b.iter_mut() {
                    *c = [0i16; 64];
                }
            }
        }
        self.corr_hist.clear();
        for row in self.pv_table.iter_mut() {
            *row = [Move::NONE; PV_WIDTH];
        }
    }
}

impl Default for SearchMemory {
    fn default() -> Self {
        Self::new()
    }
}

enum MemSlot<'a> {
    Owned(Box<SearchMemory>),
    Borrowed(&'a mut SearchMemory),
}

impl<'a> MemSlot<'a> {
    #[inline(always)]
    fn as_ref(&self) -> &SearchMemory {
        match self {
            MemSlot::Owned(b) => b,
            MemSlot::Borrowed(r) => r,
        }
    }

    #[inline(always)]
    fn as_mut(&mut self) -> &mut SearchMemory {
        match self {
            MemSlot::Owned(b) => b,
            MemSlot::Borrowed(r) => r,
        }
    }
}

struct WorkerJob {
    generation: u64,
    shutdown: bool,
    clear_mem: bool,
    board: Option<Board>,
    tt: Option<Arc<TranspositionTable>>,
    tb: Option<Arc<SyzygyTablebase>>,
    limits: SearchLimits,
    stop: Option<Arc<AtomicBool>>,
    helper_stop: Option<Arc<AtomicBool>>,
    shared_nodes: Option<Arc<AtomicU64>>,
    done: bool,
}

impl WorkerJob {
    fn idle() -> Self {
        Self {
            generation: 0,
            shutdown: false,
            clear_mem: false,
            board: None,
            tt: None,
            tb: None,
            limits: SearchLimits::default(),
            stop: None,
            helper_stop: None,
            shared_nodes: None,
            done: true,
        }
    }
}

struct PersistentWorker {
    state: Arc<(Mutex<WorkerJob>, Condvar)>,
    handle: Option<thread::JoinHandle<()>>,
}

impl PersistentWorker {
    fn spawn(tid: usize) -> Self {
        let state = Arc::new((Mutex::new(WorkerJob::idle()), Condvar::new()));
        let state_clone = state.clone();
        let handle = thread::Builder::new()
            .name(format!("shamata-w{tid}"))
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let mut mem = Box::new(SearchMemory::new());
                let mut last_gen = 0u64;
                let (lock, cvar) = &*state_clone;
                loop {
                    let (mut board, tt, tb, limits, stop, helper_stop, shared_nodes) = {
                        let mut job = lock.lock().unwrap();
                        while !job.shutdown && job.generation == last_gen {
                            job = cvar.wait(job).unwrap();
                        }
                        if job.shutdown {
                            return;
                        }
                        last_gen = job.generation;
                        if job.clear_mem {
                            mem.clear();
                            job.clear_mem = false;
                        } else {
                            mem.age_for_new_search();
                        }
                        (
                            job.board.take().expect("worker board"),
                            job.tt.take().expect("worker tt"),
                            job.tb.take(),
                            job.limits.clone(),
                            job.stop.take().expect("worker stop"),
                            job.helper_stop.take(),
                            job.shared_nodes.take().expect("worker nodes"),
                        )
                    };

                    let mut searcher = Searcher::new_with_mem(
                        &tt,
                        limits,
                        stop,
                        helper_stop,
                        shared_nodes,
                        tid,
                        tb.as_deref(),
                        &mut mem,
                    );
                    let _ = searcher.search(&mut board, None);

                    let mut job = lock.lock().unwrap();
                    job.done = true;
                    cvar.notify_all();
                }
            })
            .expect("spawn shamata worker thread");
        Self {
            state,
            handle: Some(handle),
        }
    }
}

impl Drop for PersistentWorker {
    fn drop(&mut self) {
        {
            let (lock, cvar) = &*self.state;
            let mut job = lock.lock().unwrap();
            job.shutdown = true;
            cvar.notify_all();
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Persistent Lazy SMP thread pool that keeps worker threads, Continuation History,
/// and Dual Correction History warm across moves with zero per-move spawn/allocation overhead.
pub struct SearchPool {
    main_mem: Box<SearchMemory>,
    workers: Vec<PersistentWorker>,
    job_gen: u64,
}

impl SearchPool {
    pub fn new(threads: usize) -> Self {
        let mut pool = Self {
            main_mem: Box::new(SearchMemory::new()),
            workers: Vec::new(),
            job_gen: 0,
        };
        pool.set_threads(threads);
        pool
    }

    pub fn set_threads(&mut self, threads: usize) {
        let target_helpers = threads.clamp(1, 64) - 1;
        if self.workers.len() == target_helpers {
            return;
        }
        self.workers.clear();
        for tid in 1..=target_helpers {
            self.workers.push(PersistentWorker::spawn(tid));
        }
    }

    pub fn clear(&mut self) {
        self.main_mem.clear();
        for w in &self.workers {
            let (lock, _) = &*w.state;
            let mut job = lock.lock().unwrap();
            job.clear_mem = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn search(
        &mut self,
        board: &Board,
        tt: Arc<TranspositionTable>,
        threads: usize,
        limits: SearchLimits,
        stop: Arc<AtomicBool>,
        live_human: Option<&HumanConfig>,
        tb: Option<Arc<SyzygyTablebase>>,
    ) -> SearchResult {
        self.set_threads(threads);
        tt.new_search();
        self.main_mem.age_for_new_search();
        let shared_nodes = Arc::new(AtomicU64::new(0));

        if self.workers.is_empty() {
            let mut main_board = board.clone();
            let mut searcher = Searcher::new_with_mem(
                &tt,
                limits,
                stop,
                None,
                shared_nodes.clone(),
                0,
                tb.as_deref(),
                &mut self.main_mem,
            );
            let mut res = searcher.search(&mut main_board, live_human);
            res.nodes = shared_nodes.load(Ordering::Relaxed);
            return res;
        }

        let helper_stop = Arc::new(AtomicBool::new(false));
        self.job_gen = self.job_gen.wrapping_add(1);
        let gen = self.job_gen;

        for w in &self.workers {
            let mut helper_limits = limits.clone();
            helper_limits.emit_info = false;
            helper_limits.live_broadcast = false;
            helper_limits.multi_pv = 1;
            helper_limits.soft_time_ms = None;
            helper_limits.hard_time_ms = None;

            let (lock, cvar) = &*w.state;
            let mut job = lock.lock().unwrap();
            job.board = Some(board.clone());
            job.tt = Some(tt.clone());
            job.tb = tb.clone();
            job.limits = helper_limits;
            job.stop = Some(stop.clone());
            job.helper_stop = Some(helper_stop.clone());
            job.shared_nodes = Some(shared_nodes.clone());
            job.done = false;
            job.generation = gen;
            cvar.notify_one();
        }

        let mut main_board = board.clone();
        let mut main_searcher = Searcher::new_with_mem(
            &tt,
            limits,
            stop,
            None,
            shared_nodes.clone(),
            0,
            tb.as_deref(),
            &mut self.main_mem,
        );
        let mut res = main_searcher.search(&mut main_board, live_human);

        helper_stop.store(true, Ordering::Relaxed);
        for w in &self.workers {
            let (lock, cvar) = &*w.state;
            let mut job = lock.lock().unwrap();
            while !job.done {
                job = cvar.wait(job).unwrap();
            }
        }

        res.nodes = shared_nodes.load(Ordering::Relaxed);
        res
    }
}

#[derive(Clone, Debug)]
pub struct SearchLimits {
    pub max_depth: u8,
    pub soft_time_ms: Option<u64>,
    pub hard_time_ms: Option<u64>,
    pub max_nodes: Option<u64>,
    pub multi_pv: usize,
    pub emit_info: bool,
    pub show_wdl: bool,
    pub live_broadcast: bool,
    pub ponder: Option<Arc<AtomicBool>>,
    /// Optional `(soft_ms, hard_ms)` atomic override updated on `PonderHit` before
    /// releasing `ponder` so the running search adopts the exact post-ponder clock budget.
    pub ponder_budget: Option<Arc<(AtomicU64, AtomicU64)>>,
}

impl Default for SearchLimits {
    fn default() -> Self {
        Self {
            max_depth: MAX_DEPTH,
            soft_time_ms: None,
            hard_time_ms: None,
            max_nodes: None,
            multi_pv: 1,
            emit_info: true,
            show_wdl: false,
            live_broadcast: false,
            ponder: None,
            ponder_budget: None,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct PvLine {
    pub mv: Move,
    pub score: i32,
    pub depth: u8,
    pub pv: Vec<Move>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best_move: Move,
    pub score: i32,
    pub depth: u8,
    pub seldepth: u8,
    pub nodes: u64,
    pub time_ms: u64,
    pub pv_lines: Vec<PvLine>,
    pub shallow_scores: Vec<(Move, i32)>,
    /// Cumulative root subtree node counts per legal root move (sorted descending by nodes).
    pub root_nodes: Vec<(Move, u64)>,
    /// Per-root-move PV score trajectory across `d1..=depth` (0-indexed: `scores[d - 1]` = score at depth `d`).
    pub depth_scores: Vec<(Move, Vec<i32>)>,
    /// Whether this search hit a Syzygy tablebase at root or inside the tree.
    pub tb_hit: bool,
    /// Soft move time budget in milliseconds (`0` for fixed depth/nodes/infinite).
    pub move_budget_ms: u64,
    /// Whether a `ponderhit` was received during this search.
    pub ponder_hit: bool,
}

impl SearchResult {
    #[inline]
    pub fn root_nodes_for(&self, mv: Move) -> u64 {
        self.root_nodes
            .iter()
            .find_map(|&(m, n)| (m == mv).then_some(n))
            .unwrap_or(0)
    }

    #[inline]
    pub fn depth_scores_for(&self, mv: Move) -> Option<&[i32]> {
        self.depth_scores
            .iter()
            .find_map(|(m, scores)| (*m == mv).then_some(scores.as_slice()))
    }
}

/// Runs Lazy SMP multi-core search across `threads` worker threads sharing one lock-free TT.
pub fn run_parallel_search(
    board: &Board,
    tt: Arc<TranspositionTable>,
    threads: usize,
    limits: SearchLimits,
    stop: Arc<AtomicBool>,
    live_human: Option<&HumanConfig>,
) -> SearchResult {
    run_parallel_search_with_tb(board, tt, threads, limits, stop, live_human, None)
}

/// Runs Lazy SMP multi-core search across `threads` worker threads with optional Syzygy TB probing.
pub fn run_parallel_search_with_tb(
    board: &Board,
    tt: Arc<TranspositionTable>,
    threads: usize,
    limits: SearchLimits,
    stop: Arc<AtomicBool>,
    live_human: Option<&HumanConfig>,
    tb: Option<Arc<SyzygyTablebase>>,
) -> SearchResult {
    let num_threads = threads.clamp(1, 64);
    tt.new_search();
    let shared_nodes = Arc::new(AtomicU64::new(0));

    if num_threads == 1 {
        let mut main_board = board.clone();
        let mut searcher = Searcher::new_with_tb(
            &tt,
            limits,
            stop,
            None,
            shared_nodes.clone(),
            0,
            tb.as_deref(),
        );
        let mut res = searcher.search(&mut main_board, live_human);
        res.nodes = shared_nodes.load(Ordering::Relaxed);
        return res;
    }

    let helper_stop = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::with_capacity(num_threads - 1);

    for tid in 1..num_threads {
        let mut helper_board = board.clone();
        let tt_clone = tt.clone();
        let stop_clone = stop.clone();
        let helper_stop_clone = helper_stop.clone();
        let nodes_clone = shared_nodes.clone();
        let tb_clone = tb.clone();
        let mut helper_limits = limits.clone();
        helper_limits.multi_pv = 1;
        helper_limits.emit_info = false;
        helper_limits.live_broadcast = false;
        helper_limits.soft_time_ms = None;
        helper_limits.hard_time_ms = None;

        handles.push(
            thread::Builder::new()
                .name(format!("shamata-w{tid}"))
                .stack_size(8 * 1024 * 1024)
                .spawn(move || {
                    let mut searcher = Searcher::new_with_tb(
                        &tt_clone,
                        helper_limits,
                        stop_clone,
                        Some(helper_stop_clone),
                        nodes_clone,
                        tid,
                        tb_clone.as_deref(),
                    );
                    let _ = searcher.search(&mut helper_board, None);
                })
                .expect("spawn shamata helper thread"),
        );
    }

    let mut main_board = board.clone();
    let mut main_searcher = Searcher::new_with_tb(
        &tt,
        limits,
        stop,
        None,
        shared_nodes.clone(),
        0,
        tb.as_deref(),
    );
    let mut res = main_searcher.search(&mut main_board, live_human);

    helper_stop.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }

    res.nodes = shared_nodes.load(Ordering::Relaxed);
    res
}

pub struct Searcher<'a> {
    tt: &'a TranspositionTable,
    tb: Option<&'a SyzygyTablebase>,
    limits: SearchLimits,
    stop: Arc<AtomicBool>,
    helper_stop: Option<Arc<AtomicBool>>,
    shared_nodes: Arc<AtomicU64>,
    thread_id: usize,
    start: Instant,
    pondering: bool,
    ponder_hit: bool,
    tb_hit: bool,
    mate_found: bool,
    local_nodes: u64,
    flushed_nodes: u64,
    seldepth: usize,
    root_depth: u8,
    aborted: bool,
    pv_length: [usize; MAX_PLY],
    killers: [[Move; 2]; MAX_PLY],
    mem: MemSlot<'a>,
    nnue_net: Arc<NnueNetwork>,
    pin_nnue: bool,
    eval_stack: [i32; MAX_PLY],
    move_stack: [Move; MAX_PLY],
    piece_stack: [u8; MAX_PLY],
    excluded_move: [Move; MAX_PLY],
    excluded_root: Vec<Move>,
    current_pv_idx: usize,
    root_hint_move: Move,
    root_moves_list: [Move; MAX_MOVES],
    root_moves_count: usize,
    root_move_nodes: [u64; MAX_MOVES],
    pv1_root_nodes: [u64; MAX_MOVES],
}

impl<'a> Searcher<'a> {
    pub fn new(
        tt: &'a TranspositionTable,
        limits: SearchLimits,
        stop: Arc<AtomicBool>,
        shared_nodes: Arc<AtomicU64>,
        thread_id: usize,
    ) -> Self {
        Self::new_with_tb(tt, limits, stop, None, shared_nodes, thread_id, None)
    }

    pub fn new_with_tb(
        tt: &'a TranspositionTable,
        limits: SearchLimits,
        stop: Arc<AtomicBool>,
        helper_stop: Option<Arc<AtomicBool>>,
        shared_nodes: Arc<AtomicU64>,
        thread_id: usize,
        tb: Option<&'a SyzygyTablebase>,
    ) -> Self {
        Self::new_inner(
            tt,
            limits,
            stop,
            helper_stop,
            shared_nodes,
            thread_id,
            tb,
            MemSlot::Owned(Box::default()),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_mem(
        tt: &'a TranspositionTable,
        limits: SearchLimits,
        stop: Arc<AtomicBool>,
        helper_stop: Option<Arc<AtomicBool>>,
        shared_nodes: Arc<AtomicU64>,
        thread_id: usize,
        tb: Option<&'a SyzygyTablebase>,
        mem: &'a mut SearchMemory,
    ) -> Self {
        Self::new_inner(
            tt,
            limits,
            stop,
            helper_stop,
            shared_nodes,
            thread_id,
            tb,
            MemSlot::Borrowed(mem),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn new_inner(
        tt: &'a TranspositionTable,
        limits: SearchLimits,
        stop: Arc<AtomicBool>,
        helper_stop: Option<Arc<AtomicBool>>,
        shared_nodes: Arc<AtomicU64>,
        thread_id: usize,
        tb: Option<&'a SyzygyTablebase>,
        mem: MemSlot<'a>,
    ) -> Self {
        Self {
            tt,
            tb,
            limits,
            stop,
            helper_stop,
            shared_nodes,
            thread_id,
            start: Instant::now(),
            pondering: false,
            ponder_hit: false,
            tb_hit: false,
            mate_found: false,
            local_nodes: 0,
            flushed_nodes: 0,
            seldepth: 0,
            root_depth: 0,
            aborted: false,
            pv_length: [0; MAX_PLY],
            killers: [[Move::NONE; 2]; MAX_PLY],
            mem,
            nnue_net: active_network(),
            pin_nnue: false,
            eval_stack: [0; MAX_PLY],
            move_stack: [Move::NONE; MAX_PLY],
            piece_stack: [255; MAX_PLY],
            excluded_move: [Move::NONE; MAX_PLY],
            excluded_root: Vec::new(),
            current_pv_idx: 0,
            root_hint_move: Move::NONE,
            root_moves_list: [Move::NONE; MAX_MOVES],
            root_moves_count: 0,
            root_move_nodes: [0; MAX_MOVES],
            pv1_root_nodes: [0; MAX_MOVES],
        }
    }

    /// Pins a pre-loaded `NnueNetwork` so repeated searches reuse it without acquiring the global `RwLock`.
    pub fn pin_nnue(&mut self, net: Arc<NnueNetwork>) {
        self.nnue_net = net;
        self.pin_nnue = true;
    }

    /// Ages the borrowed `SearchMemory` tables between searches when reusing a `Searcher`.
    pub fn age_mem_for_new_search(&mut self) {
        self.mem.as_mut().age_for_new_search();
    }

    #[inline(always)]
    fn record_root_move_nodes(&mut self, mv: Move, spent: u64) {
        for i in 0..self.root_moves_count {
            if self.root_moves_list[i] == mv {
                self.root_move_nodes[i] = self.root_move_nodes[i].saturating_add(spent);
                if self.current_pv_idx == 0 {
                    self.pv1_root_nodes[i] = self.pv1_root_nodes[i].saturating_add(spent);
                }
                break;
            }
        }
    }

    #[inline]
    fn pv1_node_permille(&self, best_mv: Move) -> u64 {
        let mut total = 0u64;
        let mut best_n = 0u64;
        for i in 0..self.root_moves_count {
            let n = self.pv1_root_nodes[i];
            total = total.saturating_add(n);
            if self.root_moves_list[i] == best_mv {
                best_n = n;
            }
        }
        best_n
            .saturating_mul(1000)
            .checked_div(total)
            .unwrap_or(1000)
    }

    fn build_root_nodes(&self, best_mv: Move) -> Vec<(Move, u64)> {
        let mut out = Vec::with_capacity(self.root_moves_count);
        for i in 0..self.root_moves_count {
            out.push((self.root_moves_list[i], self.root_move_nodes[i]));
        }
        out.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| (b.0 == best_mv).cmp(&(a.0 == best_mv)))
        });
        out
    }

    fn build_depth_scores(
        &self,
        completed_depth: u8,
        final_lines: &[PvLine],
        raw_history: &[Vec<Option<i32>>],
    ) -> Vec<(Move, Vec<i32>)> {
        let target_len = completed_depth as usize;
        if target_len == 0 {
            return Vec::new();
        }

        let mut ordered_indices = Vec::with_capacity(self.root_moves_count);
        for line in final_lines {
            if let Some(idx) =
                (0..self.root_moves_count).find(|&i| self.root_moves_list[i] == line.mv)
            {
                if !ordered_indices.contains(&idx) {
                    ordered_indices.push(idx);
                }
            }
        }
        for (idx, hist) in raw_history.iter().enumerate().take(self.root_moves_count) {
            if hist.iter().any(|s| s.is_some()) && !ordered_indices.contains(&idx) {
                ordered_indices.push(idx);
            }
        }

        let mut out = Vec::with_capacity(ordered_indices.len());
        for idx in ordered_indices {
            let hist = &raw_history[idx];
            let Some(first_known) = hist.iter().flatten().copied().next() else {
                continue;
            };
            let mut cur = first_known;
            let mut scores = Vec::with_capacity(target_len);
            for d_idx in 0..target_len {
                if let Some(Some(s)) = hist.get(d_idx) {
                    cur = *s;
                }
                scores.push(cur);
            }
            out.push((self.root_moves_list[idx], scores));
        }
        out
    }

    #[inline(always)]
    fn flush_nodes(&mut self) {
        let delta = self.local_nodes.saturating_sub(self.flushed_nodes);
        if delta > 0 {
            self.shared_nodes.fetch_add(delta, Ordering::Relaxed);
            self.flushed_nodes = self.local_nodes;
        }
    }

    #[inline(always)]
    fn evaluate_nnue(&mut self, board: &Board, ply: usize) -> i32 {
        let net = &self.nnue_net;
        let score = self.mem.as_mut().nnue_stack.evaluate(ply, board, net);
        #[cfg(debug_assertions)]
        if self.local_nodes.is_multiple_of(64) {
            debug_assert_eq!(
                score,
                crate::nnue::evaluate_board_full(board, net),
                "NNUE incremental eval mismatch at ply {ply} on FEN {}",
                board.to_fen()
            );
        }
        score.clamp(-MATE_THRESHOLD + 1, MATE_THRESHOLD - 1)
    }

    pub fn search(&mut self, board: &mut Board, live_human: Option<&HumanConfig>) -> SearchResult {
        self.start = Instant::now();
        if !self.pin_nnue {
            self.nnue_net = active_network();
        }
        self.mem
            .as_mut()
            .nnue_stack
            .reset_root(board, &self.nnue_net);
        self.pondering = self
            .limits
            .ponder
            .as_ref()
            .is_some_and(|p| p.load(Ordering::Acquire));
        self.mate_found = false;
        self.local_nodes = 0;
        self.flushed_nodes = 0;
        self.aborted = false;
        self.pv_length.fill(0);
        self.killers.fill([Move::NONE; 2]);

        let legal_root_moves = generate_legal_moves(board);
        let wdl_material = board.wdl_material();
        if legal_root_moves.is_empty() {
            return SearchResult {
                best_move: Move::NONE,
                score: 0,
                depth: 0,
                seldepth: 0,
                nodes: 0,
                time_ms: 0,
                pv_lines: Vec::new(),
                shallow_scores: Vec::new(),
                root_nodes: Vec::new(),
                depth_scores: Vec::new(),
                tb_hit: self.tb_hit,
                move_budget_ms: self.limits.soft_time_ms.unwrap_or(0),
                ponder_hit: self.ponder_hit,
            };
        }

        self.root_moves_count = legal_root_moves.len().min(MAX_MOVES);
        for i in 0..self.root_moves_count {
            self.root_moves_list[i] = legal_root_moves[i];
            self.root_move_nodes[i] = 0;
            self.pv1_root_nodes[i] = 0;
        }
        self.current_pv_idx = 0;
        self.root_hint_move = Move::NONE;
        let mut raw_depth_scores: Vec<Vec<Option<i32>>> = vec![Vec::new(); self.root_moves_count];

        let mut best_move = legal_root_moves[0];
        let mut best_score = 0;
        let mut completed_depth = 0;
        let mut final_lines: Vec<PvLine> = Vec::new();
        let mut shallow_scores: Vec<(Move, i32)> = Vec::new();
        let multi_pv = self.limits.multi_pv.clamp(1, legal_root_moves.len());

        let forced_single = legal_root_moves.len() == 1 && self.limits.soft_time_ms.is_some();
        let max_depth = if forced_single {
            self.limits.max_depth.min(4)
        } else {
            self.limits.max_depth.min(MAX_DEPTH)
        };

        let mut prev_score: i32 = 0;
        let mut prev_best_move = Move::NONE;
        let mut stability: u32 = 0;
        let start_depth = if self.thread_id == 0 {
            1
        } else {
            1 + ((self.thread_id % 2) as u8)
        };

        for depth in start_depth..=max_depth {
            if self.thread_id > 0
                && depth > 3
                && (depth as usize + self.thread_id).is_multiple_of(3)
            {
                continue;
            }

            self.seldepth = 0;
            self.root_depth = depth;
            self.excluded_root.clear();
            let mut iter_lines: Vec<PvLine> = Vec::with_capacity(multi_pv);

            for pv_idx in 0..multi_pv {
                self.current_pv_idx = pv_idx;
                let prev_line = final_lines
                    .iter()
                    .find(|l| !self.excluded_root.contains(&l.mv));
                self.root_hint_move = prev_line.map_or(Move::NONE, |l| l.mv);
                let asp_center = if depth >= 5 {
                    prev_line
                        .map(|l| l.score)
                        .or_else(|| (pv_idx == 0 && completed_depth >= 4).then_some(prev_score))
                        .filter(|s| s.abs() < MATE_THRESHOLD)
                } else {
                    None
                };

                let score = if let Some(center) = asp_center {
                    let mut delta = asp_delta() + ((self.thread_id % 3) as i32) * 8;
                    let mut alpha = (center - delta).max(-INF);
                    let mut beta = (center + delta).min(INF);
                    loop {
                        let s = self.pvs(board, depth, alpha, beta, 0, true, false, 0);
                        if self.aborted {
                            break s;
                        }
                        if s <= alpha {
                            beta = (alpha + beta) / 2;
                            alpha = (alpha - delta).max(-INF);
                            delta += delta / 2 + 10;
                        } else if s >= beta {
                            if self.pv_length[0] > 0 {
                                let fh_mv = self.mem.as_ref().pv_table[0][0];
                                if fh_mv != Move::NONE && !self.excluded_root.contains(&fh_mv) {
                                    self.root_hint_move = fh_mv;
                                }
                            }
                            beta = (beta + delta).min(INF);
                            delta += delta / 2 + 10;
                        } else {
                            break s;
                        }
                    }
                } else {
                    self.pvs(board, depth, -INF, INF, 0, true, false, 0)
                };

                if self.aborted {
                    break;
                }

                let pv_len = self.pv_length[0].min(PV_WIDTH);
                let pv: Vec<Move> = self.mem.as_ref().pv_table[0][..pv_len].to_vec();
                let root_mv = pv.first().copied().unwrap_or(Move::NONE);
                if root_mv == Move::NONE {
                    break;
                }

                self.excluded_root.push(root_mv);
                iter_lines.push(PvLine {
                    mv: root_mv,
                    score,
                    depth,
                    pv,
                });

                // In MultiPV > 1 under clock control, once PV1 at `depth` has already
                // consumed our soft time budget, don't burn 2x extra clock on secondary PVs.
                if pv_idx + 1 < multi_pv
                    && !self.pondering
                    && completed_depth >= 4
                    && self
                        .limits
                        .soft_time_ms
                        .is_some_and(|soft| self.start.elapsed().as_millis() as u64 >= soft)
                {
                    break;
                }
            }
            self.root_hint_move = Move::NONE;

            self.flush_nodes();

            if self.aborted && iter_lines.is_empty() {
                break;
            }

            if !iter_lines.is_empty() {
                iter_lines.sort_by_key(|a| std::cmp::Reverse(a.score));
                if iter_lines.len() < multi_pv {
                    for prev_l in &final_lines {
                        if iter_lines.len() >= multi_pv {
                            break;
                        }
                        if !iter_lines.iter().any(|l| l.mv == prev_l.mv) {
                            iter_lines.push(prev_l.clone());
                        }
                    }
                }
                let score_drop = if completed_depth >= 4 {
                    prev_score - iter_lines[0].score
                } else {
                    0
                };
                best_move = iter_lines[0].mv;
                best_score = iter_lines[0].score;
                let pv_switched = completed_depth >= 4
                    && prev_best_move != Move::NONE
                    && best_move != prev_best_move;
                if best_move == prev_best_move {
                    stability += 1;
                } else {
                    stability = 0;
                    prev_best_move = best_move;
                }
                prev_score = best_score;
                completed_depth = depth;
                for line in &iter_lines {
                    if line.depth != depth {
                        continue;
                    }
                    if let Some(idx) =
                        (0..self.root_moves_count).find(|&i| self.root_moves_list[i] == line.mv)
                    {
                        if raw_depth_scores[idx].len() < depth as usize {
                            raw_depth_scores[idx].resize(depth as usize, None);
                        }
                        raw_depth_scores[idx][(depth - 1) as usize] = Some(line.score);
                    }
                }
                if depth == 3 || (depth == 4 && shallow_scores.is_empty()) {
                    shallow_scores = iter_lines.iter().map(|l| (l.mv, l.score)).collect();
                }
                final_lines = iter_lines;

                if self.limits.emit_info {
                    self.print_uci_info(board, depth, &final_lines, wdl_material);
                }

                if self.aborted {
                    break;
                }

                if self.thread_id == 0 && self.limits.live_broadcast && depth >= 5 && depth % 2 == 1
                {
                    if let Some(hcfg) = live_human {
                        let snapshot = SearchResult {
                            best_move,
                            score: best_score,
                            depth: completed_depth,
                            seldepth: (self.seldepth as u8).max(completed_depth),
                            nodes: self.shared_nodes.load(Ordering::Relaxed),
                            time_ms: self.start.elapsed().as_millis().max(1) as u64,
                            pv_lines: final_lines.clone(),
                            shallow_scores: shallow_scores.clone(),
                            root_nodes: self.build_root_nodes(best_move),
                            depth_scores: self.build_depth_scores(
                                completed_depth,
                                &final_lines,
                                &raw_depth_scores,
                            ),
                            tb_hit: self.tb_hit,
                            move_budget_ms: self.limits.soft_time_ms.unwrap_or(0),
                            ponder_hit: self.ponder_hit,
                        };
                        let mut board_copy = board.clone();
                        let _ = decide_human_move(&mut board_copy, &snapshot, self.tt, hcfg, true);
                        let _ = io::stdout().flush();
                    }
                }

                // Dynamic smart time management: ignore clock while pondering; start clock on ponderhit
                if self.pondering {
                    if !self
                        .limits
                        .ponder
                        .as_ref()
                        .is_some_and(|p| p.load(Ordering::Acquire))
                    {
                        self.finish_ponder();
                    }
                } else if let Some(soft) = self.limits.soft_time_ms {
                    let hard = self.limits.hard_time_ms.unwrap_or(soft * 2);
                    let best_node_permille = self.pv1_node_permille(best_move);
                    let pv_gap_cp = (final_lines.len() >= 2)
                        .then(|| (final_lines[0].score - final_lines[1].score).max(0));
                    let is_good_capture = best_move.is_capture() && see_ge(board, best_move, 0);
                    let effective_soft = compute_effective_soft_ms(
                        soft,
                        hard,
                        depth,
                        stability,
                        pv_switched,
                        score_drop,
                        is_good_capture,
                        best_node_permille,
                        pv_gap_cp,
                    );
                    let stop_budget = if forced_single {
                        25.min(soft)
                    } else if multi_pv > 1 {
                        ((effective_soft * 70) / 100).max(15)
                    } else {
                        effective_soft
                    };
                    if self.start.elapsed().as_millis() as u64 >= stop_budget {
                        break;
                    }
                }
            }

            let mate_plies = (MATE_SCORE - best_score.abs()).max(0) as u8;
            let proven_mate = if best_score > MATE_THRESHOLD {
                // Never abort on depth 1..3 via a stale TT mate hit (prevents mate-cycle 3-fold draws).
                completed_depth >= mate_plies.clamp(4, 12)
            } else if multi_pv == 1 && best_score < -MATE_THRESHOLD {
                completed_depth >= 6
            } else {
                false
            };
            if proven_mate {
                self.mate_found = true;
            }
            if !self.pondering && proven_mate && self.limits.soft_time_ms.is_some() {
                break;
            }
        }

        self.flush_nodes();
        let root_nodes = self.build_root_nodes(best_move);
        let depth_scores =
            self.build_depth_scores(completed_depth, &final_lines, &raw_depth_scores);

        SearchResult {
            best_move,
            score: best_score,
            depth: completed_depth,
            seldepth: (self.seldepth as u8).max(completed_depth),
            nodes: self.local_nodes,
            time_ms: self.start.elapsed().as_millis().max(1) as u64,
            pv_lines: final_lines,
            shallow_scores,
            root_nodes,
            depth_scores,
            tb_hit: self.tb_hit,
            move_budget_ms: self.limits.soft_time_ms.unwrap_or(0),
            ponder_hit: self.ponder_hit,
        }
    }

    pub fn qsearch_eval(&mut self, board: &mut Board) -> i32 {
        if !self.pin_nnue {
            self.nnue_net = active_network();
        }
        self.mem
            .as_mut()
            .nnue_stack
            .reset_root(board, &self.nnue_net);
        self.aborted = false;
        self.local_nodes = 0;
        self.qsearch(board, -INF, INF, 0, 1)
    }

    /// Evaluates quiescence score and ply-0 static NNUE eval from a single root accumulator reset.
    pub fn qsearch_eval_and_static(&mut self, board: &mut Board) -> (i32, i32) {
        if !self.pin_nnue {
            self.nnue_net = active_network();
        }
        self.mem
            .as_mut()
            .nnue_stack
            .reset_root(board, &self.nnue_net);
        let static_ev = self.evaluate_nnue(board, 0);
        self.aborted = false;
        self.local_nodes = 0;
        let q_ev = self.qsearch(board, -INF, INF, 0, 1);
        (q_ev, static_ev)
    }

    fn print_uci_info(&self, board: &Board, depth: u8, lines: &[PvLine], wdl_material: u32) {
        let elapsed_ms = self.start.elapsed().as_millis().max(1) as u64;
        let total_nodes = self
            .shared_nodes
            .load(Ordering::Relaxed)
            .max(self.local_nodes);
        let nps = (total_nodes * 1000) / elapsed_ms;
        let hashfull = self.tt.hashfull_permille();
        let multi = lines.len() > 1;

        for (i, line) in lines.iter().enumerate() {
            let score_str = format_uci_score(line.score);
            let wdl_str = if self.limits.show_wdl {
                let (w, d, l) = compute_objective_wdl_with_material(line.score, wdl_material);
                format!(" wdl {w} {d} {l}")
            } else {
                String::new()
            };
            let pv_str: String = line
                .pv
                .iter()
                .map(|m| board.move_to_uci(*m))
                .collect::<Vec<_>>()
                .join(" ");

            if multi {
                println!(
                    "info depth {} seldepth {} multipv {} score {}{} nodes {} nps {} hashfull {} time {} pv {}",
                    depth,
                    self.seldepth,
                    i + 1,
                    score_str,
                    wdl_str,
                    total_nodes,
                    nps,
                    hashfull,
                    elapsed_ms,
                    pv_str
                );
            } else {
                println!(
                    "info depth {} seldepth {} score {}{} nodes {} nps {} hashfull {} time {} pv {}",
                    depth,
                    self.seldepth,
                    score_str,
                    wdl_str,
                    total_nodes,
                    nps,
                    hashfull,
                    elapsed_ms,
                    pv_str
                );
            }
        }
        let _ = io::stdout().flush();
    }

    #[inline]
    fn finish_ponder(&mut self) {
        self.pondering = false;
        self.ponder_hit = true;
        self.start = Instant::now();
        if let Some(ref pb) = self.limits.ponder_budget {
            let s = pb.0.load(Ordering::Relaxed);
            let h = pb.1.load(Ordering::Relaxed);
            if s > 0 && h > 0 {
                self.limits.soft_time_ms = Some(s);
                self.limits.hard_time_ms = Some(h.max(s));
            }
        }
    }

    #[inline(always)]
    fn check_limits(&mut self) {
        let mask = if self.limits.max_nodes.is_some() {
            255
        } else {
            2047
        };
        if (self.local_nodes & mask) == 0 {
            self.flush_nodes();
            if self.stop.load(Ordering::Relaxed) {
                self.aborted = true;
                return;
            }
            if let Some(ref hs) = self.helper_stop {
                if hs.load(Ordering::Relaxed) {
                    self.aborted = true;
                    return;
                }
            }
            if self.thread_id == 0 {
                if self.pondering {
                    if !self
                        .limits
                        .ponder
                        .as_ref()
                        .is_some_and(|p| p.load(Ordering::Acquire))
                    {
                        self.finish_ponder();
                        if self.mate_found && self.limits.soft_time_ms.is_some() {
                            self.aborted = true;
                        }
                    }
                } else {
                    if let Some(hard) = self.limits.hard_time_ms {
                        if self.start.elapsed().as_millis() as u64 >= hard {
                            self.aborted = true;
                        }
                    }
                    if let Some(max_nodes) = self.limits.max_nodes {
                        if self.shared_nodes.load(Ordering::Relaxed) >= max_nodes {
                            self.aborted = true;
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pvs(
        &mut self,
        board: &mut Board,
        mut depth: u8,
        mut alpha: i32,
        mut beta: i32,
        ply: usize,
        allow_null: bool,
        cut_node: bool,
        double_ext: u8,
    ) -> i32 {
        if ply >= MAX_PLY - 1 {
            return self.evaluate_nnue(board, ply);
        }

        self.pv_length[ply] = 0;
        self.local_nodes += 1;
        if ply > self.seldepth {
            self.seldepth = ply;
        }
        self.check_limits();
        if self.aborted {
            return 0;
        }

        let is_root = ply == 0;
        let is_pv = beta - alpha > 1;

        if !is_root {
            if board.halfmove >= 100
                || board.is_search_repetition(ply)
                || board.is_insufficient_material()
            {
                return 0;
            }

            // Syzygy WDL tablebase probe inside search
            if depth >= 2 && self.excluded_move[ply] == Move::NONE {
                if let Some(tb) = self.tb {
                    if let Some(tb_score) = tb.probe_wdl(board, ply as i32) {
                        self.tb_hit = true;
                        return tb_score;
                    }
                }
            }

            alpha = alpha.max(-MATE_SCORE + ply as i32);
            beta = beta.min(MATE_SCORE - ply as i32 - 1);
            if alpha >= beta {
                return alpha;
            }
        }

        let in_check = board.in_check(board.side);
        if in_check
            && depth < MAX_DEPTH
            && ply < (self.root_depth as usize).saturating_mul(2).max(12)
        {
            depth += 1;
        }

        if depth == 0 {
            return self.qsearch(board, alpha, beta, ply, 0);
        }

        // Transposition Table probe
        let excluded_here = self.excluded_move[ply];
        let mut tt_move = Move::NONE;
        let mut tt_depth = 0u8;
        let mut tt_flag = 0u8;
        let mut tt_score_val = 0i32;
        let mut tt_entry_pv = false;
        let skip_tt = excluded_here != Move::NONE || (is_root && !self.excluded_root.is_empty());
        if !skip_tt {
            if let Some(entry) = self.tt.probe(board.hash) {
                tt_move = Move(entry.mv);
                tt_depth = entry.depth;
                tt_flag = entry.flag;
                tt_entry_pv = entry.tt_pv;
                tt_score_val = score_from_tt(entry.score as i32, ply as i32);
                let tt_mate_ok = tt_score_val.abs() <= MATE_THRESHOLD
                    || (100u16.saturating_sub(board.halfmove) as i32)
                        >= (MATE_SCORE - tt_score_val.abs()).max(0);
                if !is_pv && entry.depth >= depth && tt_mate_ok {
                    match entry.flag {
                        TT_EXACT => return tt_score_val,
                        TT_LOWER if tt_score_val >= beta => return tt_score_val,
                        TT_UPPER if tt_score_val <= alpha => return tt_score_val,
                        _ => {}
                    }
                }
            }
        }
        let tt_pv = is_pv || tt_entry_pv;

        // Internal Iterative Reductions (IIR): never reduce at root (MultiPV > 1 skips root TT)
        if !is_root
            && depth >= 4
            && tt_move == Move::NONE
            && excluded_here == Move::NONE
            && !in_check
        {
            depth -= 1;
        }

        // Static eval + Multi-Table Correction History (Pawn + W/B Non-Pawn + Minor/King) + TT-refined eval & Improving
        let corr_keys = CorrHist::keys(board);
        let side_idx_now = board.side.index();
        let corr = if in_check {
            0
        } else {
            self.mem
                .as_ref()
                .corr_hist
                .adjustment(corr_keys, side_idx_now)
        };
        let raw_eval = if in_check {
            -INF
        } else {
            damp_rule50(self.evaluate_nnue(board, ply), board.halfmove)
        };
        let mut static_eval = if in_check {
            -INF
        } else {
            (raw_eval + corr).clamp(-MATE_THRESHOLD + 1, MATE_THRESHOLD - 1)
        };
        let unrefined_eval = static_eval;
        self.eval_stack[ply] = unrefined_eval;
        let improving = if in_check {
            false
        } else if ply >= 2 && self.eval_stack[ply - 2] > -MATE_THRESHOLD {
            unrefined_eval > self.eval_stack[ply - 2]
        } else if ply >= 4 && self.eval_stack[ply - 4] > -MATE_THRESHOLD {
            unrefined_eval > self.eval_stack[ply - 4]
        } else {
            false
        };

        // Refine static_eval using valid TT bound for sharper pruning decisions
        if !in_check
            && tt_flag != 0
            && tt_score_val.abs() < MATE_THRESHOLD
            && (tt_flag == TT_EXACT
                || (tt_flag == TT_LOWER && tt_score_val > static_eval)
                || (tt_flag == TT_UPPER && tt_score_val < static_eval))
        {
            static_eval = tt_score_val;
        }

        if !is_pv && !in_check && excluded_here == Move::NONE {
            // Reverse Futility Pruning (never statically prune if opponent just invaded our king zone!)
            let prev_invaded_king = ply > 0 && self.move_stack[ply - 1] != Move::NONE && {
                let own_k = board.king_square(board.side) as usize;
                let kz = KING_ATTACKS[own_k];
                let ext_kz = kz | (kz << 8) | (kz >> 8);
                (bit(self.move_stack[ply - 1].to_sq()) & ext_kz) != 0
            };
            if !prev_invaded_king && depth <= 7 && beta.abs() < MATE_THRESHOLD {
                let rfp_margin =
                    rfp_mult() * (depth as i32) - if improving { rfp_imp() } else { 0 };
                if static_eval - rfp_margin >= beta {
                    return static_eval;
                }
            }

            // Razoring (depth <= 2; qply = 0 so quiet/capture checkmates after sacrifices are never pruned)
            if depth <= 2 && static_eval + razor_mult() * (depth as i32) <= alpha {
                let q = self.qsearch(board, alpha, beta, ply, 0);
                if q <= alpha {
                    return q;
                }
            }

            // Null Move Pruning with high-depth verification to avoid zugzwang blunders
            if allow_null
                && depth >= 3
                && static_eval >= beta
                && beta > -MATE_THRESHOLD
                && board.has_non_pawn_material(board.side)
            {
                let r = 2 + (depth / 4) + ((static_eval - beta) / nmp_eval_div()).min(2) as u8;
                let null_depth = depth
                    .saturating_sub(1 + r)
                    .max(if depth >= 4 { 1 } else { 0 });
                let (prev_ep, prev_hash, prev_plies) = board.make_null_move();
                self.tt.prefetch(board.hash);
                self.mem.as_mut().nnue_stack.record_null_move(ply + 1);
                self.move_stack[ply] = Move::NONE;
                self.piece_stack[ply] = 255;
                let score = -self.pvs(
                    board,
                    null_depth,
                    -beta,
                    -beta + 1,
                    ply + 1,
                    false,
                    !cut_node,
                    double_ext,
                );
                board.unmake_null_move(prev_ep, prev_hash, prev_plies);

                if self.aborted {
                    return 0;
                }
                if score >= beta && score < MATE_THRESHOLD {
                    if depth < 12 {
                        return beta;
                    }
                    // Verification search at high depth (depth >= 12) prevents endgame zugzwang blunders
                    let saved_pv_len = self.pv_length[ply];
                    let saved_eval = self.eval_stack[ply];
                    let saved_killers = self.killers[ply];
                    let verify = self.pvs(
                        board,
                        null_depth,
                        beta - 1,
                        beta,
                        ply,
                        false,
                        false,
                        double_ext,
                    );
                    self.pv_length[ply] = saved_pv_len;
                    self.eval_stack[ply] = saved_eval;
                    self.killers[ply] = saved_killers;
                    if self.aborted {
                        return 0;
                    }
                    if verify >= beta {
                        return beta;
                    }
                }
            }

            // SEE-Filtered ProbCut: fast shallow tactical cutoff on winning captures (depth >= 6)
            let pc_margin = probcut_margin();
            if depth >= 6
                && beta.abs() < MATE_THRESHOLD
                && !(tt_flag != 0 && tt_depth >= depth - 3 && tt_score_val < beta + pc_margin)
            {
                let pc_beta = (beta + pc_margin).min(MATE_THRESHOLD - 1);
                let pc_depth = depth - 4;
                let see_thresh = (pc_beta - static_eval).max(1);
                let mut pc_moves = MoveList::new();
                generate_tactical(board, &mut pc_moves);
                for &mv in pc_moves.as_slice() {
                    if !see_ge(board, mv, see_thresh) {
                        continue;
                    }
                    let moved_p =
                        board.mailbox[mv.from_sq() as usize].map_or(Piece::Pawn, |(_, p)| p);
                    let Some(undo) = board.make_move(mv) else {
                        continue;
                    };
                    self.tt.prefetch(board.hash);
                    self.mem
                        .as_mut()
                        .nnue_stack
                        .record_move(ply + 1, board, mv, &undo);
                    self.move_stack[ply] = mv;
                    self.piece_stack[ply] = (side_idx_now * 6 + moved_p.index()) as u8;
                    let mut pc_score = -self.qsearch(board, -pc_beta, -pc_beta + 1, ply + 1, 0);
                    if pc_score >= pc_beta && !self.aborted {
                        pc_score = -self.pvs(
                            board,
                            pc_depth,
                            -pc_beta,
                            -pc_beta + 1,
                            ply + 1,
                            true,
                            !cut_node,
                            double_ext,
                        );
                    }
                    board.unmake_move(mv, undo);
                    if self.aborted {
                        return 0;
                    }
                    if pc_score >= pc_beta {
                        self.tt
                            .store(board.hash, pc_depth, pc_score, TT_LOWER, mv, ply as i32);
                        return pc_score;
                    }
                }
            }
        }

        // Staged Move Picker (TT move -> Good Tacticals -> Quiets -> Bad Captures)
        let countermove = if ply > 0 && self.move_stack[ply - 1] != Move::NONE {
            let pm = self.move_stack[ply - 1];
            self.mem.as_ref().countermoves[pm.from_sq() as usize][pm.to_sq() as usize]
        } else {
            Move::NONE
        };

        let orig_alpha = alpha;
        let mut best_move = Move::NONE;
        let mut best_score = -INF;
        let mut legal_moves = 0usize;
        let mut quiet_moves_searched = 0usize;
        let mut quiet_tried = [(Move::NONE, 0usize); 64];
        let mut quiet_count = 0usize;
        let mut cap_tried = [(Move::NONE, 0usize, 0usize); 32];
        let mut cap_count = 0usize;

        let lmp_limit = (lmp_base() as usize)
            + (depth as usize) * (depth as usize) / if improving { 1 } else { 2 };
        let futility_base = static_eval + futility_mult() * (depth as i32);
        let own_king_ring = KING_ATTACKS[board.king_square(board.side) as usize];
        let opp_king_ring = KING_ATTACKS[board.king_square(board.side.opposite()) as usize];
        let own_ext_kz = if side_idx_now == 0 {
            own_king_ring | (own_king_ring << 8)
        } else {
            own_king_ring | (own_king_ring >> 8)
        };
        let opp_ext_kz = opp_king_ring | (opp_king_ring << 8) | (opp_king_ring >> 8);
        let opp_queens = board.pieces[side_idx_now ^ 1][Piece::Queen.index()];
        let queen_attack_masks = if !in_check && opp_queens != 0 {
            let all_occ = board.occupied[0] | board.occupied[1];
            let mut masks = [0u64; 6];
            let mut qbb = opp_queens;
            while qbb != 0 {
                let qsq = pop_lsb(&mut qbb) as usize;
                let b_att = bishop_attacks(qsq as u8, all_occ);
                let r_att = rook_attacks(qsq as u8, all_occ);
                masks[0] |= PAWN_ATTACKS[side_idx_now ^ 1][qsq];
                masks[1] |= KNIGHT_ATTACKS[qsq];
                masks[2] |= b_att;
                masks[3] |= r_att;
                masks[4] |= b_att | r_att;
            }
            masks
        } else {
            [0u64; 6]
        };
        let check_masks = if !in_check && depth <= 4 {
            direct_check_masks(board)
        } else {
            [0u64; 6]
        };
        let own_high_danger =
            !in_check && depth >= 3 && is_king_in_high_danger(board, side_idx_now);
        let opp_high_danger =
            !in_check && depth >= 3 && is_king_in_high_danger(board, side_idx_now ^ 1);
        let prev_mv = if ply > 0 {
            self.move_stack[ply - 1]
        } else {
            Move::NONE
        };
        let prev_is_quiet =
            prev_mv != Move::NONE && !prev_mv.is_capture() && !prev_mv.is_promotion();
        let is_calm_node = !in_check
            && !own_high_danger
            && !opp_high_danger
            && prev_is_quiet
            && ply >= 1
            && self.eval_stack[ply - 1] > -MATE_THRESHOLD
            && (unrefined_eval + self.eval_stack[ply - 1] - 2 * crate::eval::TEMPO).abs() <= 28;

        let first_move = if is_root
            && self.root_hint_move != Move::NONE
            && !self.excluded_root.contains(&self.root_hint_move)
        {
            self.root_hint_move
        } else {
            tt_move
        };
        let mut picker = MovePicker::new(first_move, countermove);
        while let Some((mv, best_sc, cached_qh)) = picker.next(self, board, ply) {
            if mv == excluded_here || (is_root && self.excluded_root.contains(&mv)) {
                continue;
            }

            let is_quiet = !mv.is_capture() && !mv.is_promotion();
            let moved_piece = board.mailbox[mv.from_sq() as usize].map_or(Piece::Pawn, |(_, p)| p);
            let moved_p_idx = moved_piece.index();
            let quiet_hist_total = if is_quiet {
                if cached_qh != i32::MIN {
                    cached_qh
                } else {
                    self.quiet_history_score(side_idx_now, ply, mv, moved_p_idx)
                }
            } else {
                0
            };

            let is_free_eg_passer = is_quiet
                && moved_piece == Piece::Pawn
                && is_unblockaded_eg_passer_push(board, side_idx_now, mv);

            let attacks_opp_queen =
                is_quiet && (bit(mv.to_sq()) & queen_attack_masks[moved_p_idx]) != 0;

            // Pre-move pruning (never prune direct quiet checks at depth <= 4, moves into enemy king ring, queen threats, or 6th/7th-rank passer pushes!)
            if !is_root
                && !is_pv
                && !in_check
                && excluded_here == Move::NONE
                && best_score > -MATE_THRESHOLD
            {
                if is_quiet {
                    let gives_direct_check =
                        depth <= 4 && (bit(mv.to_sq()) & check_masks[moved_p_idx]) != 0;
                    let defends_danger_king =
                        own_high_danger && (bit(mv.to_sq()) & own_ext_kz) != 0;
                    if !gives_direct_check
                        && !is_free_eg_passer
                        && !attacks_opp_queen
                        && !defends_danger_king
                        && (bit(mv.to_sq()) & opp_king_ring) == 0
                    {
                        if depth <= 4 && quiet_moves_searched >= lmp_limit {
                            continue;
                        }
                        if depth <= 4 && legal_moves > 0 && futility_base <= alpha {
                            continue;
                        }
                        if depth <= 3
                            && legal_moves >= 4
                            && quiet_hist_total < -hist_prune_mult() * (depth as i32)
                        {
                            continue;
                        }
                    }
                } else {
                    let cap_gives_direct_check =
                        depth <= 3 && (bit(mv.to_sq()) & check_masks[moved_p_idx]) != 0;
                    if depth <= 3
                        && !mv.is_promotion()
                        && !cap_gives_direct_check
                        && !see_ge(board, mv, -cap_see_mult() * (depth as i32))
                    {
                        continue;
                    }
                }
            }

            // Singular Extensions (+ Double Extensions & Negative Extensions)
            let mut extension: i8 = 0;
            if !is_root
                && !in_check
                && mv == tt_move
                && excluded_here == Move::NONE
                && depth >= 7
                && tt_depth >= depth - 3
                && tt_flag != TT_UPPER
                && tt_score_val.abs() < MATE_THRESHOLD
            {
                let singular_beta =
                    (tt_score_val - (se_margin_mult() * (depth as i32)) / 100).max(-MATE_THRESHOLD);
                let singular_depth = (depth - 1) / 2;
                let saved_pv_len = self.pv_length[ply];
                let saved_eval = self.eval_stack[ply];
                let saved_killers = self.killers[ply];
                self.excluded_move[ply] = mv;
                let s_score = self.pvs(
                    board,
                    singular_depth,
                    singular_beta - 1,
                    singular_beta,
                    ply,
                    false,
                    cut_node,
                    double_ext,
                );
                self.excluded_move[ply] = Move::NONE;
                self.pv_length[ply] = saved_pv_len;
                self.eval_stack[ply] = saved_eval;
                self.killers[ply] = saved_killers;
                if self.aborted {
                    return 0;
                }
                if s_score < singular_beta {
                    extension = if !is_pv
                        && s_score + double_ext_margin() < singular_beta
                        && depth < 16
                        && double_ext < 6
                    {
                        2
                    } else {
                        1
                    };
                } else if singular_beta >= beta {
                    return singular_beta;
                } else if tt_score_val >= beta {
                    extension = -1;
                }
            }

            // Passed Pawn Push Extension (7th-rank pawn pushes in PV or endgame)
            if extension == 0
                && depth >= 6
                && moved_piece == Piece::Pawn
                && (is_pv || board.phase <= 10)
            {
                let to_r = mv.to_sq() / 8;
                if (side_idx_now == 0 && to_r == 6) || (side_idx_now == 1 && to_r == 1) {
                    extension = 1;
                }
            }

            let cap_victim_idx = if mv.is_capture() {
                if mv.flag() == Move::FLAG_EP_CAPTURE {
                    Piece::Pawn.index()
                } else {
                    board.mailbox[mv.to_sq() as usize].map_or(0, |(_, p)| p.index())
                }
            } else {
                0
            };

            let is_pv_recapture = is_pv
                && mv.is_capture()
                && prev_mv != Move::NONE
                && prev_mv.is_capture()
                && mv.to_sq() == prev_mv.to_sq();

            let root_nodes_before = if is_root { self.local_nodes } else { 0 };
            let Some(undo) = board.make_move(mv) else {
                continue;
            };
            self.tt.prefetch(board.hash);
            self.mem
                .as_mut()
                .nnue_stack
                .record_move(ply + 1, board, mv, &undo);
            let gives_check = board.in_check(board.side);
            legal_moves += 1;
            if is_quiet {
                quiet_moves_searched += 1;
            }
            self.move_stack[ply] = mv;
            self.piece_stack[ply] = (side_idx_now * 6 + moved_p_idx) as u8;
            let new_depth =
                ((depth as i32) - 1 + (extension as i32)).clamp(0, MAX_DEPTH as i32) as u8;
            let child_double_ext = double_ext.saturating_add(u8::from(extension == 2));

            let tt_capture = tt_move != Move::NONE && tt_move.is_capture();
            let score = if legal_moves == 1 {
                -self.pvs(
                    board,
                    new_depth,
                    -beta,
                    -alpha,
                    ply + 1,
                    true,
                    false,
                    child_double_ext,
                )
            } else {
                let is_bad_capture = mv.is_capture() && best_sc < -50_000;
                let do_lmr = depth >= 3
                    && legal_moves >= 3
                    && !in_check
                    && !gives_check
                    && (is_quiet || is_bad_capture)
                    && !is_pv_recapture
                    && !is_free_eg_passer
                    && !attacks_opp_queen
                    && extension <= 0;

                let mut s = if do_lmr {
                    let mut r = if is_bad_capture {
                        LMR_SCALE + ((depth / 6) as i32) * LMR_SCALE
                    } else {
                        lmr_base(depth, legal_moves)
                    };
                    if is_pv {
                        r -= LMR_SCALE;
                    } else if tt_pv {
                        r -= tt_pv_lmr_bonus();
                    }
                    if improving {
                        r -= LMR_SCALE;
                    }
                    if cut_node {
                        r += LMR_SCALE;
                    }
                    if !is_pv && tt_capture {
                        r += LMR_SCALE;
                    }
                    let is_killer_or_counter = mv == self.killers[ply][0]
                        || mv == self.killers[ply][1]
                        || mv == countermove;
                    if is_killer_or_counter {
                        r -= LMR_SCALE;
                    }
                    // Shamata Tension & King-Zone Threat-Aware LMR (C1)
                    let in_opp_kz = (bit(mv.to_sq()) & opp_ext_kz) != 0;
                    let in_own_kz = (bit(mv.to_sq()) & own_ext_kz) != 0;
                    if in_opp_kz
                        || (own_high_danger && (legal_moves <= 8 || in_own_kz))
                        || (opp_high_danger && legal_moves <= 8)
                    {
                        r -= LMR_SCALE;
                    } else if !is_pv
                        && is_calm_node
                        && !improving
                        && is_quiet
                        && !is_killer_or_counter
                        && legal_moves >= 6
                        && quiet_hist_total <= 0
                    {
                        r += LMR_SCALE;
                    }
                    r -= (quiet_hist_total * 100) / hist_lmr_div100();
                    if is_root && self.limits.multi_pv > 1 {
                        r = (r - LMR_SCALE).min(LMR_SCALE);
                    }

                    let r = ((r + 256) >> 10).clamp(0, (new_depth as i32) - 1) as u8;
                    if r > 0 {
                        self.pvs_zero(board, new_depth - r, alpha, ply + 1, true, child_double_ext)
                    } else {
                        alpha + 1
                    }
                } else {
                    alpha + 1
                };

                if s > alpha {
                    s = self.pvs_zero(
                        board,
                        new_depth,
                        alpha,
                        ply + 1,
                        !cut_node,
                        child_double_ext,
                    );
                    if s > alpha && s < beta {
                        s = -self.pvs(
                            board,
                            new_depth,
                            -beta,
                            -alpha,
                            ply + 1,
                            true,
                            false,
                            child_double_ext,
                        );
                    }
                }
                s
            };

            board.unmake_move(mv, undo);
            if is_root {
                let spent = self.local_nodes.saturating_sub(root_nodes_before);
                self.record_root_move_nodes(mv, spent);
            }

            if self.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                best_move = mv;

                if score > alpha {
                    alpha = score;
                    self.update_pv(ply, mv);

                    if alpha >= beta {
                        let bonus = (hist_bonus_mult() * (depth as i32) * (depth as i32))
                            .min(hist_bonus_max());
                        if is_quiet {
                            self.record_killer(ply, mv);
                            if ply > 0 && self.move_stack[ply - 1] != Move::NONE {
                                let pm = self.move_stack[ply - 1];
                                self.mem.as_mut().countermoves[pm.from_sq() as usize]
                                    [pm.to_sq() as usize] = mv;
                            }
                            self.update_quiet_histories(side_idx_now, ply, mv, moved_p_idx, bonus);
                            for &(failed_mv, fp_idx) in &quiet_tried[..quiet_count] {
                                self.update_quiet_histories(
                                    side_idx_now,
                                    ply,
                                    failed_mv,
                                    fp_idx,
                                    -bonus,
                                );
                            }
                        } else if mv.is_capture() {
                            let att_id = side_idx_now * 6 + moved_p_idx;
                            self.update_cap_hist(
                                att_id,
                                mv.to_sq() as usize,
                                cap_victim_idx,
                                bonus,
                            );
                            for &(fmv, fatt, fvic) in &cap_tried[..cap_count] {
                                self.update_cap_hist(fatt, fmv.to_sq() as usize, fvic, -bonus);
                            }
                        }
                        break;
                    }
                }
            }

            if is_quiet && quiet_count < quiet_tried.len() {
                quiet_tried[quiet_count] = (mv, moved_p_idx);
                quiet_count += 1;
            } else if mv.is_capture() && cap_count < cap_tried.len() {
                let att_id = side_idx_now * 6 + moved_p_idx;
                cap_tried[cap_count] = (mv, att_id, cap_victim_idx);
                cap_count += 1;
            }
        }

        if legal_moves == 0 {
            if in_check {
                return -MATE_SCORE + ply as i32;
            }
            if excluded_here != Move::NONE {
                return alpha;
            }
            return 0;
        }

        let skip_root_excluded_tt = is_root && !self.excluded_root.is_empty();
        if !self.aborted && !skip_tt && !skip_root_excluded_tt {
            let flag = if best_score <= orig_alpha {
                TT_UPPER
            } else if best_score >= beta {
                TT_LOWER
            } else {
                TT_EXACT
            };
            self.tt.store_pv(
                board.hash, depth, best_score, flag, best_move, ply as i32, tt_pv,
            );

            // Update Multi-Table Correction History on quiet non-mate nodes
            let best_is_tactical =
                best_move != Move::NONE && (best_move.is_capture() || best_move.is_promotion());
            if !in_check
                && !best_is_tactical
                && best_score.abs() < MATE_THRESHOLD
                && !(flag == TT_LOWER && best_score <= static_eval)
                && !(flag == TT_UPPER && best_score >= static_eval)
            {
                let diff = (best_score - raw_eval).clamp(-200, 200) * CORR_GRAIN;
                let weight = ((depth as i32) * (depth as i32) + 1).min(corr_weight_max());
                self.mem
                    .as_mut()
                    .corr_hist
                    .update(corr_keys, side_idx_now, diff, weight);
            }
        }

        best_score
    }

    #[inline(always)]
    fn pvs_zero(
        &mut self,
        board: &mut Board,
        depth: u8,
        alpha: i32,
        ply: usize,
        cut_node: bool,
        double_ext: u8,
    ) -> i32 {
        -self.pvs(
            board,
            depth,
            -alpha - 1,
            -alpha,
            ply,
            true,
            cut_node,
            double_ext,
        )
    }

    fn qsearch(
        &mut self,
        board: &mut Board,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        qply: u8,
    ) -> i32 {
        self.local_nodes += 1;
        if ply > self.seldepth {
            self.seldepth = ply;
        }
        self.check_limits();
        if self.aborted {
            return 0;
        }

        if board.halfmove >= 100
            || board.is_search_repetition(ply)
            || board.is_insufficient_material()
        {
            return 0;
        }

        let in_check = board.in_check(board.side);
        let orig_alpha = alpha;

        // Transposition Table probe in Quiescence Search
        let mut tt_move = Move::NONE;
        if let Some(entry) = self.tt.probe(board.hash) {
            tt_move = Move(entry.mv);
            let tt_score = score_from_tt(entry.score as i32, ply as i32);
            let tt_mate_ok = tt_score.abs() <= MATE_THRESHOLD
                || (100u16.saturating_sub(board.halfmove) as i32)
                    >= (MATE_SCORE - tt_score.abs()).max(0);
            if tt_mate_ok {
                match entry.flag {
                    TT_EXACT => return tt_score,
                    TT_LOWER if tt_score >= beta => return tt_score,
                    TT_UPPER if tt_score <= alpha => return tt_score,
                    _ => {}
                }
            }
        }

        let mut stand_pat = -INF;
        let mut best_score = -INF;

        if !in_check {
            let corr_keys = CorrHist::keys(board);
            let side_idx = board.side.index();
            let corr = self.mem.as_ref().corr_hist.adjustment(corr_keys, side_idx);
            let raw_eval = damp_rule50(self.evaluate_nnue(board, ply), board.halfmove);
            stand_pat = (raw_eval + corr).clamp(-MATE_THRESHOLD + 1, MATE_THRESHOLD - 1);
            best_score = stand_pat;
            if ply >= MAX_PLY - 1 {
                return stand_pat;
            }
            if stand_pat >= beta {
                return stand_pat;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        } else if ply >= MAX_PLY - 1 || qply >= 8 {
            let mut evasions = MoveList::new();
            generate_pseudo_legal(board, &mut evasions);
            let mut has_legal = false;
            for &mv in evasions.as_slice() {
                if let Some(u) = board.make_move(mv) {
                    board.unmake_move(mv, u);
                    has_legal = true;
                    break;
                }
            }
            return if has_legal {
                self.evaluate_nnue(board, ply)
            } else {
                -MATE_SCORE + (ply as i32)
            };
        }

        let check_masks = if qply == 0 && !in_check {
            direct_check_masks(board)
        } else {
            [0u64; 6]
        };

        let mut moves = MoveList::new();
        if in_check {
            generate_pseudo_legal(board, &mut moves);
        } else {
            generate_tactical(board, &mut moves);
            if qply == 0 {
                append_quiet_checks(board, &check_masks, &mut moves);
            }
        }

        let mut scores = [0i32; MAX_MOVES];
        for i in 0..moves.len {
            let mv = moves.moves[i];
            scores[i] = if mv == tt_move {
                2_000_000
            } else if mv.is_capture() || mv.is_promotion() {
                100_000 + mvv_lva_score(board, mv)
            } else {
                self.mem.as_ref().history[board.side.index()][mv.from_sq() as usize]
                    [mv.to_sq() as usize] as i32
            };
        }

        let mut legal_moves = 0usize;
        let mut best_move = Move::NONE;

        for i in 0..moves.len {
            let mut best_idx = i;
            let mut best_sc = scores[i];
            for (j, &sc) in scores.iter().enumerate().take(moves.len).skip(i + 1) {
                if sc > best_sc {
                    best_sc = sc;
                    best_idx = j;
                }
            }
            if best_idx != i {
                moves.moves.swap(i, best_idx);
                scores.swap(i, best_idx);
            }
            let mv = moves.moves[i];

            if !in_check {
                let is_tactical = mv.is_capture() || mv.is_promotion();
                let p_idx = board.mailbox[mv.from_sq() as usize].map_or(0, |(_, p)| p.index());
                let is_direct_check = qply == 0 && (bit(mv.to_sq()) & check_masks[p_idx]) != 0;
                if !is_tactical {
                    // At qply == 0, only allow SEE >= 0 direct checking quiet moves
                    if !is_direct_check || !see_ge(board, mv, 0) {
                        continue;
                    }
                } else if !mv.is_promotion() && !is_direct_check {
                    let victim_val = captured_value(board, mv);
                    if stand_pat + victim_val + 180 < alpha {
                        continue;
                    }
                    if !see_ge(board, mv, 0) {
                        continue;
                    }
                }
            }

            let Some(undo) = board.make_move(mv) else {
                continue;
            };
            self.tt.prefetch(board.hash);
            self.mem
                .as_mut()
                .nnue_stack
                .record_move(ply + 1, board, mv, &undo);
            legal_moves += 1;
            let score = -self.qsearch(board, -beta, -alpha, ply + 1, qply.saturating_add(1));
            board.unmake_move(mv, undo);

            if self.aborted {
                return 0;
            }
            if score > best_score {
                best_score = score;
                best_move = mv;
                if score > alpha {
                    alpha = score;
                    if alpha >= beta {
                        break;
                    }
                }
            }
        }

        if in_check && legal_moves == 0 {
            return -MATE_SCORE + ply as i32;
        }

        if !self.aborted {
            let flag = if best_score <= orig_alpha {
                TT_UPPER
            } else if best_score >= beta {
                TT_LOWER
            } else {
                TT_EXACT
            };
            self.tt
                .store(board.hash, 0, best_score, flag, best_move, ply as i32);
        }

        best_score
    }

    #[inline(always)]
    fn quiet_hist_ctx(&self, side_idx: usize, ply: usize) -> QuietHistCtx<'_> {
        let mem = self.mem.as_ref();
        let c1 = if ply >= 1 && self.piece_stack[ply - 1] < 12 {
            let p1 = self.piece_stack[ply - 1] as usize;
            let t1 = self.move_stack[ply - 1].to_sq() as usize;
            Some(&mem.cont_hist[p1][t1])
        } else {
            None
        };
        let c2 = if ply >= 2 && self.piece_stack[ply - 2] < 12 {
            let p2 = self.piece_stack[ply - 2] as usize;
            let t2 = self.move_stack[ply - 2].to_sq() as usize;
            Some(&mem.cont_hist[p2][t2])
        } else {
            None
        };
        let c4 = if ply >= 4 && self.piece_stack[ply - 4] < 12 {
            let p4 = self.piece_stack[ply - 4] as usize;
            let t4 = self.move_stack[ply - 4].to_sq() as usize;
            Some(&mem.cont_hist[p4][t4])
        } else {
            None
        };
        QuietHistCtx {
            butterfly: &mem.history[side_idx],
            c1,
            c2,
            c4,
        }
    }

    #[inline(always)]
    fn quiet_history_score(
        &self,
        side_idx: usize,
        ply: usize,
        mv: Move,
        moved_p_idx: usize,
    ) -> i32 {
        self.quiet_hist_ctx(side_idx, ply).score(mv, moved_p_idx)
    }

    #[inline(always)]
    fn update_quiet_histories(
        &mut self,
        side_idx: usize,
        ply: usize,
        mv: Move,
        moved_p_idx: usize,
        bonus: i32,
    ) {
        let from = mv.from_sq() as usize;
        let to = mv.to_sq() as usize;
        let p1 = if ply >= 1 {
            self.piece_stack[ply - 1]
        } else {
            255
        };
        let t1 = if ply >= 1 {
            self.move_stack[ply - 1].to_sq() as usize
        } else {
            0
        };
        let p2 = if ply >= 2 {
            self.piece_stack[ply - 2]
        } else {
            255
        };
        let t2 = if ply >= 2 {
            self.move_stack[ply - 2].to_sq() as usize
        } else {
            0
        };
        let p4 = if ply >= 4 {
            self.piece_stack[ply - 4]
        } else {
            255
        };
        let t4 = if ply >= 4 {
            self.move_stack[ply - 4].to_sq() as usize
        } else {
            0
        };

        let mem = self.mem.as_mut();
        let cur = mem.history[side_idx][from][to] as i32;
        let next = cur + bonus - (cur * bonus.abs()) / MAX_HISTORY;
        mem.history[side_idx][from][to] = next.clamp(-MAX_HISTORY, MAX_HISTORY) as i16;

        if p1 < 12 {
            let c1 = mem.cont_hist[p1 as usize][t1][moved_p_idx][to] as i32;
            let n1 = c1 + bonus - (c1 * bonus.abs()) / MAX_HISTORY;
            mem.cont_hist[p1 as usize][t1][moved_p_idx][to] =
                n1.clamp(-MAX_HISTORY, MAX_HISTORY) as i16;
        }
        if p2 < 12 {
            let b2 = bonus / 2;
            let c2 = mem.cont_hist[p2 as usize][t2][moved_p_idx][to] as i32;
            let n2 = c2 + b2 - (c2 * b2.abs()) / MAX_HISTORY;
            mem.cont_hist[p2 as usize][t2][moved_p_idx][to] =
                n2.clamp(-MAX_HISTORY, MAX_HISTORY) as i16;
        }
        if p4 < 12 {
            let b4 = bonus / 3;
            let c4 = mem.cont_hist[p4 as usize][t4][moved_p_idx][to] as i32;
            let n4 = c4 + b4 - (c4 * b4.abs()) / MAX_HISTORY;
            mem.cont_hist[p4 as usize][t4][moved_p_idx][to] =
                n4.clamp(-MAX_HISTORY, MAX_HISTORY) as i16;
        }
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn score_move(
        &self,
        board: &Board,
        mv: Move,
        tt_move: Move,
        countermove: Move,
        opp_pawn_att: u64,
        ply: usize,
        qh_ctx: &QuietHistCtx<'_>,
    ) -> (i32, i32) {
        if mv == tt_move {
            return (2_000_000, i32::MIN);
        }
        let side_idx = board.side.index();
        let moved_p = board.mailbox[mv.from_sq() as usize].map_or(Piece::Pawn, |(_, p)| p);
        if mv.is_capture() {
            let mvv = mvv_lva_score(board, mv);
            let victim = captured_value(board, mv);
            let attacker = PIECE_VALUES[moved_p.index()];
            let vic_idx = if mv.flag() == Move::FLAG_EP_CAPTURE {
                Piece::Pawn.index()
            } else {
                board.mailbox[mv.to_sq() as usize].map_or(0, |(_, p)| p.index())
            };
            let ch = self.mem.as_ref().cap_hist[side_idx * 6 + moved_p.index()][mv.to_sq() as usize]
                [vic_idx] as i32;
            if victim >= attacker || see_ge(board, mv, 0) {
                return (1_000_000 + mvv + ch / 8, i32::MIN);
            } else {
                return (-100_000 + mvv + ch / 8, i32::MIN);
            }
        }
        if mv.is_promotion() {
            let p = mv.promo_piece().map_or(0, |p| PIECE_VALUES[p.index()]);
            return (900_000 + p, i32::MIN);
        }
        if mv == self.killers[ply][0] {
            return (800_000, i32::MIN);
        }
        if mv == self.killers[ply][1] {
            return (750_000, i32::MIN);
        }
        if mv == countermove {
            return (700_000, i32::MIN);
        }
        let qh = qh_ctx.score(mv, moved_p.index());
        let mut h = qh;
        // Pawn-threat-aware quiet move ordering: rescue attacked pieces, avoid walking into pawns
        if moved_p != Piece::Pawn && moved_p != Piece::King {
            let from_att = (bit(mv.from_sq()) & opp_pawn_att) != 0;
            let to_att = (bit(mv.to_sq()) & opp_pawn_att) != 0;
            if from_att && !to_att {
                h += 12_000;
            } else if to_att {
                h -= 10_000;
            }
        }
        (h, qh)
    }

    #[inline(always)]
    fn record_killer(&mut self, ply: usize, mv: Move) {
        if self.killers[ply][0] != mv {
            self.killers[ply][1] = self.killers[ply][0];
            self.killers[ply][0] = mv;
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum PickStage {
    TtMove,
    GenTacticals,
    GoodTacticals,
    GenQuiets,
    Quiets,
    BadCaptures,
    Done,
}

struct QuietHistCtx<'a> {
    butterfly: &'a [[i16; 64]; 64],
    c1: Option<&'a [[i16; 64]; 6]>,
    c2: Option<&'a [[i16; 64]; 6]>,
    c4: Option<&'a [[i16; 64]; 6]>,
}

impl<'a> QuietHistCtx<'a> {
    #[inline(always)]
    fn score(&self, mv: Move, moved_p_idx: usize) -> i32 {
        let to = mv.to_sq() as usize;
        let mut h = self.butterfly[mv.from_sq() as usize][to] as i32;
        if let Some(c) = self.c1 {
            h += c[moved_p_idx][to] as i32;
        }
        if let Some(c) = self.c2 {
            h += (c[moved_p_idx][to] as i32) / 2;
        }
        if let Some(c) = self.c4 {
            h += (c[moved_p_idx][to] as i32) / 3;
        }
        h
    }
}

/// 4-stage MovePicker: TT -> Good Tacticals -> Quiets -> Bad Captures.
/// Avoids generating or scoring quiet moves whenever the TT move or a good tactical cuts off.
struct MovePicker {
    stage: PickStage,
    tt_move: Move,
    countermove: Move,
    moves: MoveList,
    scores: [i32; MAX_MOVES],
    quiet_hist: [i32; MAX_MOVES],
    bad_caps: [Move; 64],
    bad_scores: [i32; 64],
    bad_len: usize,
    bad_cur: usize,
    cur: usize,
}

impl MovePicker {
    #[inline(always)]
    fn new(tt_move: Move, countermove: Move) -> Self {
        Self {
            stage: PickStage::TtMove,
            tt_move,
            countermove,
            moves: MoveList::new(),
            scores: [0; MAX_MOVES],
            quiet_hist: [i32::MIN; MAX_MOVES],
            bad_caps: [Move::NONE; 64],
            bad_scores: [0; 64],
            bad_len: 0,
            bad_cur: 0,
            cur: 0,
        }
    }

    #[inline]
    fn next(
        &mut self,
        searcher: &Searcher<'_>,
        board: &Board,
        ply: usize,
    ) -> Option<(Move, i32, i32)> {
        loop {
            match self.stage {
                PickStage::TtMove => {
                    self.stage = PickStage::GenTacticals;
                    if self.tt_move != Move::NONE && is_pseudo_legal(board, self.tt_move) {
                        return Some((self.tt_move, 2_000_000, i32::MIN));
                    }
                }
                PickStage::GenTacticals => {
                    generate_tactical_all(board, &mut self.moves);
                    let side_idx = board.side.index();
                    let mut good_len = 0usize;
                    self.bad_len = 0;
                    for i in 0..self.moves.len {
                        let mv = self.moves.moves[i];
                        if mv == self.tt_move {
                            continue;
                        }
                        let moved_p =
                            board.mailbox[mv.from_sq() as usize].map_or(Piece::Pawn, |(_, p)| p);
                        let sc = if mv.is_capture() {
                            let mvv = mvv_lva_score(board, mv);
                            let victim = captured_value(board, mv);
                            let attacker = PIECE_VALUES[moved_p.index()];
                            let vic_idx = if mv.flag() == Move::FLAG_EP_CAPTURE {
                                Piece::Pawn.index()
                            } else {
                                board.mailbox[mv.to_sq() as usize].map_or(0, |(_, p)| p.index())
                            };
                            let ch = searcher.mem.as_ref().cap_hist[side_idx * 6 + moved_p.index()]
                                [mv.to_sq() as usize][vic_idx]
                                as i32;
                            if victim >= attacker || see_ge(board, mv, 0) {
                                1_000_000 + mvv + ch / 8
                            } else {
                                -100_000 + mvv + ch / 8
                            }
                        } else {
                            let p = mv.promo_piece().map_or(0, |p| PIECE_VALUES[p.index()]);
                            900_000 + p
                        };

                        if sc >= 0 {
                            self.moves.moves[good_len] = mv;
                            self.scores[good_len] = sc;
                            good_len += 1;
                        } else if self.bad_len < 64 {
                            self.bad_caps[self.bad_len] = mv;
                            self.bad_scores[self.bad_len] = sc;
                            self.bad_len += 1;
                        } else {
                            // Overflow guard: never drop a legal move in exotic multi-queen positions
                            self.moves.moves[good_len] = mv;
                            self.scores[good_len] = sc;
                            good_len += 1;
                        }
                    }
                    self.moves.len = good_len;
                    self.cur = 0;
                    self.bad_cur = 0;
                    self.stage = PickStage::GoodTacticals;
                }
                PickStage::GoodTacticals => {
                    if self.cur < self.moves.len {
                        let mut best_idx = self.cur;
                        let mut best_sc = self.scores[self.cur];
                        for (j, &sc) in self
                            .scores
                            .iter()
                            .enumerate()
                            .take(self.moves.len)
                            .skip(self.cur + 1)
                        {
                            if sc > best_sc {
                                best_sc = sc;
                                best_idx = j;
                            }
                        }
                        if best_idx != self.cur {
                            self.moves.moves.swap(self.cur, best_idx);
                            self.scores.swap(self.cur, best_idx);
                        }
                        let mv = self.moves.moves[self.cur];
                        self.cur += 1;
                        return Some((mv, best_sc, i32::MIN));
                    }
                    self.stage = PickStage::GenQuiets;
                }
                PickStage::GenQuiets => {
                    generate_quiets(board, &mut self.moves);
                    let side_idx = board.side.index();
                    let opp_pawns = board.pieces[side_idx ^ 1][Piece::Pawn.index()];
                    let opp_pawn_att = if side_idx == 0 {
                        ((opp_pawns & NOT_FILE_H) >> 7) | ((opp_pawns & NOT_FILE_A) >> 9)
                    } else {
                        ((opp_pawns & NOT_FILE_A) << 7) | ((opp_pawns & NOT_FILE_H) << 9)
                    };
                    let qh_ctx = searcher.quiet_hist_ctx(side_idx, ply);
                    let mut out_len = 0usize;
                    for i in 0..self.moves.len {
                        let mv = self.moves.moves[i];
                        if mv == self.tt_move {
                            continue;
                        }
                        let (sc, qh) = searcher.score_move(
                            board,
                            mv,
                            Move::NONE,
                            self.countermove,
                            opp_pawn_att,
                            ply,
                            &qh_ctx,
                        );
                        self.moves.moves[out_len] = mv;
                        self.scores[out_len] = sc;
                        self.quiet_hist[out_len] = qh;
                        out_len += 1;
                    }
                    self.moves.len = out_len;
                    self.cur = 0;
                    self.stage = PickStage::Quiets;
                }
                PickStage::Quiets => {
                    if self.cur < self.moves.len {
                        let mut best_idx = self.cur;
                        let mut best_sc = self.scores[self.cur];
                        for (j, &sc) in self
                            .scores
                            .iter()
                            .enumerate()
                            .take(self.moves.len)
                            .skip(self.cur + 1)
                        {
                            if sc > best_sc {
                                best_sc = sc;
                                best_idx = j;
                            }
                        }
                        if best_idx != self.cur {
                            self.moves.moves.swap(self.cur, best_idx);
                            self.scores.swap(self.cur, best_idx);
                            self.quiet_hist.swap(self.cur, best_idx);
                        }
                        let mv = self.moves.moves[self.cur];
                        let qh = self.quiet_hist[self.cur];
                        self.cur += 1;
                        return Some((mv, best_sc, qh));
                    }
                    self.stage = PickStage::BadCaptures;
                }
                PickStage::BadCaptures => {
                    if self.bad_cur < self.bad_len {
                        let mut best_idx = self.bad_cur;
                        let mut best_sc = self.bad_scores[self.bad_cur];
                        for (j, &sc) in self
                            .bad_scores
                            .iter()
                            .enumerate()
                            .take(self.bad_len)
                            .skip(self.bad_cur + 1)
                        {
                            if sc > best_sc {
                                best_sc = sc;
                                best_idx = j;
                            }
                        }
                        if best_idx != self.bad_cur {
                            self.bad_caps.swap(self.bad_cur, best_idx);
                            self.bad_scores.swap(self.bad_cur, best_idx);
                        }
                        let mv = self.bad_caps[self.bad_cur];
                        self.bad_cur += 1;
                        return Some((mv, best_sc, i32::MIN));
                    }
                    self.stage = PickStage::Done;
                }
                PickStage::Done => return None,
            }
        }
    }
}

impl<'a> Searcher<'a> {
    #[inline(always)]
    fn update_cap_hist(&mut self, att_id: usize, to_sq: usize, vic_idx: usize, bonus: i32) {
        let mem = self.mem.as_mut();
        let cur = mem.cap_hist[att_id][to_sq][vic_idx] as i32;
        let next = cur + bonus - (cur * bonus.abs()) / MAX_HISTORY;
        mem.cap_hist[att_id][to_sq][vic_idx] = next.clamp(-MAX_HISTORY, MAX_HISTORY) as i16;
    }

    #[inline(always)]
    fn update_pv(&mut self, ply: usize, mv: Move) {
        let child_len = self.pv_length[ply + 1].min(PV_WIDTH - 1);
        let pv_table = &mut self.mem.as_mut().pv_table;
        pv_table[ply][0] = mv;
        for i in 0..child_len {
            pv_table[ply][i + 1] = pv_table[ply + 1][i];
        }
        self.pv_length[ply] = child_len + 1;
    }
}

#[inline(always)]
fn append_quiet_checks(board: &Board, check_masks: &[u64; 6], moves: &mut MoveList) {
    let side = board.side.index();
    let all_occ = board.occupied[0] | board.occupied[1];
    let empty = !all_occ;

    let nm = check_masks[Piece::Knight.index()] & empty;
    if nm != 0 {
        let mut bb = board.pieces[side][Piece::Knight.index()];
        while bb != 0 {
            let from = pop_lsb(&mut bb);
            let mut att = KNIGHT_ATTACKS[from as usize] & nm;
            while att != 0 {
                moves.push(Move::new(from, pop_lsb(&mut att), Move::FLAG_QUIET));
            }
        }
    }

    let bm = check_masks[Piece::Bishop.index()] & empty;
    if bm != 0 {
        let mut b = board.pieces[side][Piece::Bishop.index()];
        while b != 0 {
            let from = pop_lsb(&mut b);
            let mut att = bishop_attacks(from, all_occ) & bm;
            while att != 0 {
                moves.push(Move::new(from, pop_lsb(&mut att), Move::FLAG_QUIET));
            }
        }
    }

    let rm = check_masks[Piece::Rook.index()] & empty;
    if rm != 0 {
        let mut r = board.pieces[side][Piece::Rook.index()];
        while r != 0 {
            let from = pop_lsb(&mut r);
            let mut att = rook_attacks(from, all_occ) & rm;
            while att != 0 {
                moves.push(Move::new(from, pop_lsb(&mut att), Move::FLAG_QUIET));
            }
        }
    }

    let qm = (bm | rm) & empty;
    if qm != 0 {
        let mut q = board.pieces[side][Piece::Queen.index()];
        while q != 0 {
            let from = pop_lsb(&mut q);
            let mut att = (bishop_attacks(from, all_occ) | rook_attacks(from, all_occ)) & qm;
            while att != 0 {
                moves.push(Move::new(from, pop_lsb(&mut att), Move::FLAG_QUIET));
            }
        }
    }
}

#[inline(always)]
fn captured_value(board: &Board, mv: Move) -> i32 {
    if mv.flag() == Move::FLAG_EP_CAPTURE {
        return PIECE_VALUES[Piece::Pawn.index()];
    }
    board.mailbox[mv.to_sq() as usize].map_or(0, |(_, p)| PIECE_VALUES[p.index()])
}

#[inline(always)]
fn mvv_lva_score(board: &Board, mv: Move) -> i32 {
    let victim = captured_value(board, mv);
    let attacker = board.mailbox[mv.from_sq() as usize].map_or(0, |(_, p)| PIECE_VALUES[p.index()]);
    let promo = mv.promo_piece().map_or(0, |p| PIECE_VALUES[p.index()]);
    victim * 16 - attacker + promo
}

pub fn format_uci_score(score: i32) -> String {
    if score > MATE_THRESHOLD {
        let plies = MATE_SCORE - score;
        let moves = (plies + 1) / 2;
        format!("mate {moves}")
    } else if score < -MATE_THRESHOLD {
        let plies = MATE_SCORE + score;
        let moves = (plies + 1) / 2;
        format!("mate -{moves}")
    } else {
        format!("cp {score}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_mate_in_one() {
        let board = Board::from_fen("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(4));
        let stop = Arc::new(AtomicBool::new(false));
        let limits = SearchLimits {
            max_depth: 4,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt, 1, limits, stop, None);
        assert_eq!(res.best_move.to_uci(), "d1d8");
        assert!(res.score > MATE_THRESHOLD);
    }

    #[test]
    fn finds_mate_in_two() {
        let board = Board::from_fen("r5k1/5ppp/8/8/8/8/4QPPP/4R1K1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(4));
        let stop = Arc::new(AtomicBool::new(false));
        let limits = SearchLimits {
            max_depth: 5,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt, 2, limits, stop, None);
        assert_eq!(res.best_move.to_uci(), "e2e8");
        assert!(res.score > MATE_THRESHOLD);
    }

    #[test]
    fn avoids_blundering_queen() {
        let board = Board::from_fen("4k3/8/8/3r4/8/8/3Q4/4K3 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(4));
        let stop = Arc::new(AtomicBool::new(false));
        let limits = SearchLimits {
            max_depth: 4,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt, 2, limits, stop, None);
        assert_eq!(res.best_move.to_uci(), "d2d5");
    }

    #[test]
    fn solves_wac_tactic_smothered_or_fork() {
        // Classic WAC.002-style royal fork / winning tactic: White plays Qg6! (2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1 -> Qg6! threatens Qh7# and Qxf7)
        let board =
            Board::from_fen("2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(16));
        let stop = Arc::new(AtomicBool::new(false));
        let limits = SearchLimits {
            max_depth: 8,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt, 2, limits, stop, None);
        assert_eq!(res.best_move.to_uci(), "g3g6");
    }

    #[test]
    fn multipv_reports_equal_depth_and_ordered_lines() {
        let board = Board::from_fen(
            "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQK2R w KQkq - 2 6",
        )
        .unwrap();
        let tt = Arc::new(TranspositionTable::new(8));
        let stop = Arc::new(AtomicBool::new(false));
        let limits = SearchLimits {
            max_depth: 6,
            multi_pv: 3,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt, 1, limits, stop, None);
        assert_eq!(res.depth, 6);
        assert_eq!(res.pv_lines.len(), 3);
        let mut seen = Vec::new();
        for (idx, line) in res.pv_lines.iter().enumerate() {
            assert_eq!(line.depth, res.depth, "line {idx} depth mismatch");
            assert!(!line.pv.is_empty());
            assert_eq!(line.pv[0], line.mv);
            assert!(!seen.contains(&line.mv), "duplicate MultiPV root move");
            seen.push(line.mv);
            if idx > 0 {
                assert!(
                    res.pv_lines[idx - 1].score >= line.score,
                    "MultiPV lines out of score order: {} < {}",
                    res.pv_lines[idx - 1].score,
                    line.score
                );
            }
        }
        assert_eq!(res.best_move, res.pv_lines[0].mv);
        assert_eq!(res.score, res.pv_lines[0].score);
    }

    #[test]
    fn multipv3_ocb_endgame_does_not_panic() {
        let board = Board::from_fen("8/1p3pk1/p2b2p1/3P4/8/2B3P1/PP3PK1/8 w - - 0 42").unwrap();
        let tt = Arc::new(TranspositionTable::new(64));
        let stop = Arc::new(AtomicBool::new(false));
        let limits = SearchLimits {
            max_depth: 15,
            multi_pv: 3,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt, 1, limits, stop, None);
        assert_ne!(res.best_move, Move::NONE);
        assert_eq!(res.pv_lines.len(), 3);
    }

    #[test]
    fn multipv2_aspiration_consistent_and_populates_telemetry() {
        // Balanced 22-piece late middlegame so synthetic `bootstrap.nnue` stays below QA=255 saturation
        let mut board =
            Board::from_fen("2r3k1/1p3ppp/p2qpn2/3p4/3P4/P1N1P3/1PQ2PPP/2R3K1 w - - 0 22").unwrap();
        let legal_cnt = generate_legal_moves(&mut board).len();

        let tt_single = Arc::new(TranspositionTable::new(16));
        let res_single = run_parallel_search(
            &board,
            tt_single,
            1,
            SearchLimits {
                max_depth: 7,
                multi_pv: 1,
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );

        let tt_multi = Arc::new(TranspositionTable::new(16));
        let res_multi = run_parallel_search(
            &board,
            tt_multi,
            1,
            SearchLimits {
                max_depth: 7,
                multi_pv: 3,
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );

        assert_eq!(res_multi.depth, 7);
        assert_eq!(res_multi.pv_lines.len(), 3);
        assert_eq!(res_multi.root_nodes.len(), legal_cnt);
        assert!(
            res_multi.root_nodes.windows(2).all(|w| w[0].1 >= w[1].1),
            "root_nodes must be sorted descending"
        );
        let sum_root_nodes: u64 = res_multi.root_nodes.iter().map(|&(_, n)| n).sum();
        assert!(sum_root_nodes > 0 && sum_root_nodes <= res_multi.nodes);
        assert!(res_multi.root_nodes_for(res_multi.best_move) > 0);

        for (idx, line) in res_multi.pv_lines.iter().enumerate() {
            let traj = res_multi
                .depth_scores_for(line.mv)
                .expect("every final MultiPV line must have depth_scores");
            assert_eq!(
                traj.len(),
                7,
                "depth_scores length must match completed depth"
            );
            assert_eq!(
                *traj.last().unwrap(),
                line.score,
                "final depth_scores entry for line {idx} must match line.score"
            );
        }
        assert_eq!(res_multi.depth_scores[0].0, res_multi.best_move);
        assert!(
            (res_multi.score - res_single.score).abs() <= 25,
            "MultiPV 2.0 best score ({}) diverged too far from Single-PV ({})",
            res_multi.score,
            res_single.score
        );
    }

    #[test]
    fn low_depth_direct_check_guard_preserves_distant_quiet_checks() {
        // Verify direct_check_masks covers both distant slider checks and knight checks outside king ring
        let mask_board = Board::from_fen("6rk/6pp/p7/8/4N3/8/4Q1PP/6K1 w - - 0 1").unwrap();
        let masks = direct_check_masks(&mask_board);
        let opp_ring = KING_ATTACKS[mask_board.king_square(mask_board.side.opposite()) as usize];
        let f7_sq = 53u8; // f7 knight check square vs Kh8 (outside KING_ATTACKS[h8])
        assert_eq!(bit(f7_sq) & opp_ring, 0);
        assert_ne!(bit(f7_sq) & masks[Piece::Knight.index()], 0);

        // Forced 2-move mate where ply-2 mating move is a distance-7 quiet rook check (Ra7-a8#)
        // outside KING_ATTACKS[h8] after quiet knight clearance (1. Nb6/Nc7 ... 2. Ra8#).
        let mate_board = Board::from_fen("N6k/R6p/p4PpP/8/8/1B6/6P1/6K1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(8));
        let res = run_parallel_search(
            &mate_board,
            tt,
            1,
            SearchLimits {
                max_depth: 4,
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );
        assert!(
            res.score > MATE_THRESHOLD,
            "expected forced mate via distant quiet check at depth 4, got {} ({})",
            res.score,
            res.best_move.to_uci()
        );
        assert!(
            matches!(res.best_move.to_uci().as_str(), "a8b6" | "a8c7" | "a7g7"),
            "unexpected first move: {}",
            res.best_move.to_uci()
        );
    }

    #[test]
    fn critical_time_management_scales_recapture_vs_crossroads() {
        let soft = 1_000u64;
        let hard = 3_000u64;

        // Obvious recapture: good capture, stable, 90% root nodes, large PV1-PV2 gap -> 0.45x (450 ms)
        let recap_ms = compute_effective_soft_ms(soft, hard, 9, 4, false, 0, true, 900, Some(180));
        assert_eq!(recap_ms, 450);

        // Critical crossroads: top candidates within 25 cp -> >= tm_instab_pct
        let min_close = (TM_INSTAB_PCT_DEFAULT as u64) * 10;
        let close_ms = compute_effective_soft_ms(soft, hard, 9, 3, false, 0, false, 520, Some(14));
        assert!((min_close..=2_000).contains(&close_ms), "got {close_ms}");

        // Severe crossroads: PV switch + tight gap + contested node split -> 2.00x (2000 ms)
        let switch_ms = compute_effective_soft_ms(soft, hard, 10, 0, true, 35, false, 310, Some(6));
        assert_eq!(switch_ms, 2_000);
    }

    #[test]
    fn tension_helpers_detect_endgame_passer_and_king_danger() {
        // Endgame (phase <= 8): White passed pawn e5->e6 unblockaded vs blockaded
        let mut free_eg = Board::from_fen("8/8/8/4P2k/8/8/8/4K3 w - - 0 1").unwrap();
        let e5e6 = generate_legal_moves(&mut free_eg)
            .into_iter()
            .find(|m| m.to_uci() == "e5e6")
            .unwrap();
        assert!(is_unblockaded_eg_passer_push(&free_eg, 0, e5e6));

        let mut blocked_eg = Board::from_fen("8/4k3/8/4P3/8/8/8/4K3 w - - 0 1").unwrap();
        let e5e6_blk = generate_legal_moves(&mut blocked_eg)
            .into_iter()
            .find(|m| m.to_uci() == "e5e6")
            .unwrap();
        assert!(!is_unblockaded_eg_passer_push(&blocked_eg, 0, e5e6_blk));

        // King safety detector: calm startpos vs heavy king assault (WAC.002-like exposed king)
        let start = Board::startpos();
        assert!(!is_king_in_high_danger(&start, 0));
        assert!(!is_king_in_high_danger(&start, 1));

        let exposed = Board::from_fen("5rk1/pp3p2/3qbN1p/8/8/6Q1/PPB3PP/R4RK1 b - - 0 1").unwrap();
        assert!(is_king_in_high_danger(&exposed, 1));
    }

    #[test]
    fn qsearch_eval_initializes_nnue_root_without_panic() {
        let mut board = Board::startpos();
        let tt = TranspositionTable::new(1);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let mut searcher = Searcher::new(&tt, SearchLimits::default(), stop, nodes, 0);
        let score = searcher.qsearch_eval(&mut board);
        assert!(
            (-500..=500).contains(&score),
            "expected reasonable startpos qsearch_eval score, got {score}"
        );
    }

    #[test]
    fn lazy_smp_4t_rapid_stop_ucinewgame_and_hash_resize_stress() {
        crate::attacks::init_attacks();
        let boards = [
            Board::startpos(),
            Board::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1")
                .unwrap(),
        ];

        let mut pool = SearchPool::new(4);
        let mut tt = Arc::new(TranspositionTable::new(1));

        for cycle in 0..8usize {
            // Alternate Hash size (1 MB <-> 64 MB) and ucinewgame (`pool.clear()` + `tt.clear()`)
            let hash_mb = if cycle.is_multiple_of(2) { 1 } else { 64 };
            if cycle.is_multiple_of(3) {
                tt = Arc::new(TranspositionTable::new(hash_mb));
            } else {
                tt.clear();
            }
            pool.clear();

            let mut board = boards[cycle % boards.len()].clone();
            let legal = generate_legal_moves(&mut board);
            let stop = Arc::new(AtomicBool::new(false));
            let stop_trigger = stop.clone();
            let killer = thread::spawn(move || {
                thread::sleep(std::time::Duration::from_millis(3));
                stop_trigger.store(true, Ordering::Relaxed);
            });

            let limits = SearchLimits {
                max_depth: 20,
                emit_info: false,
                ..Default::default()
            };
            let res = pool.search(&board, tt.clone(), 4, limits, stop, None, None);
            let _ = killer.join();

            if res.best_move != Move::NONE {
                assert!(
                    legal.contains(&res.best_move),
                    "4T stress cycle {cycle} returned illegal move {}",
                    res.best_move.to_uci()
                );
            }
        }

        // Also exercise one-shot `run_parallel_search` at 4T with immediate/short stop and post-stress sanity
        let stop_imm = Arc::new(AtomicBool::new(true));
        let _ = run_parallel_search(
            &boards[0],
            tt.clone(),
            4,
            SearchLimits {
                max_depth: 10,
                emit_info: false,
                ..Default::default()
            },
            stop_imm,
            None,
        );

        // Final clean 4T search must solve mate-in-one cleanly with zero worker/TT corruption
        tt.clear();
        pool.clear();
        let mate_board = Board::from_fen("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1").unwrap();
        let res = pool.search(
            &mate_board,
            tt,
            4,
            SearchLimits {
                max_depth: 4,
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
            None,
        );
        assert_eq!(res.best_move.to_uci(), "d1d8");
        assert!(res.score > MATE_THRESHOLD);
    }

    #[test]
    fn qsearch_caps_check_evasions_on_multi_queen_endgame() {
        let board = Board::from_fen("6rQ/5R2/3k3P/p6q/8/6K1/3n4/8 w - - 0 61").unwrap();
        let tt = Arc::new(TranspositionTable::new(16));
        let res = run_parallel_search(
            &board,
            tt,
            1,
            SearchLimits {
                max_depth: 7,
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );
        assert_eq!(res.depth, 7);
        assert_ne!(res.best_move, Move::NONE);
        assert!(
            res.nodes < 2_000_000,
            "unexpected tree explosion: {}",
            res.nodes
        );
    }

    #[test]
    fn damp_rule50_preserves_early_halfmove_and_mate_scores() {
        assert_eq!(damp_rule50(400, 0), 400);
        assert_eq!(damp_rule50(400, 24), 400);
        assert_eq!(damp_rule50(-400, 24), -400);
        assert_eq!(damp_rule50(400, 100), 300);
        assert_eq!(damp_rule50(-400, 100), -300);
        assert_eq!(damp_rule50(400, 140), 300);
        assert_eq!(damp_rule50(MATE_SCORE - 5, 100), MATE_SCORE - 5);
        assert_eq!(damp_rule50(-MATE_SCORE + 5, 100), -MATE_SCORE + 5);
        assert_eq!(damp_rule50(20_000, 100), 20_000);
        assert!(damp_rule50(400, 62) < 400 && damp_rule50(400, 62) > 300);
    }

    #[test]
    fn spsa_default_matches_const_lmr_and_hist_div() {
        let tbl = lmr_table();
        for (d, row) in tbl.iter().enumerate().skip(1) {
            for (m, &expected) in row.iter().enumerate().skip(1) {
                assert_eq!(lmr_base(d as u8, m), expected);
            }
        }
        for h in [-81_920i32, -16_384, -7, -1, 0, 1, 7, 16_384, 81_920] {
            assert_eq!(
                (h * 100) / hist_lmr_div100(),
                (h * 100) / HIST_LMR_DIV100_DEFAULT
            );
        }
        #[cfg(feature = "spsa")]
        {
            assert!(set_spsa_param("SpsaRfpMult", 95));
            assert_eq!(rfp_mult(), 95);
            assert!(set_spsa_param("SpsaRfpMult", RFP_MULT_DEFAULT));
            assert!(!set_spsa_param("NoSuchParam", 1));
        }
    }

    #[test]
    fn proven_mate_does_not_abort_on_stale_d1_tt_mate() {
        let board = Board::from_fen("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(16));
        let mut b2 = board.clone();
        let mv = crate::movegen::generate_legal_moves(&mut b2)[0];
        let u = b2.make_move(mv).unwrap();
        // Prime a fake deep mate score on ply 1 to simulate a stale TT mate hit
        tt.store(b2.hash, 8, MATE_SCORE - 5, TT_EXACT, Move::NONE, 1);
        b2.unmake_move(mv, u);

        let res = run_parallel_search(
            &board,
            tt,
            1,
            SearchLimits {
                max_depth: 5,
                soft_time_ms: Some(500),
                hard_time_ms: Some(1000),
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );
        assert!(
            res.depth >= 4,
            "must not abort at depth 1 on stale TT mate (got depth={})",
            res.depth
        );
    }

    #[test]
    fn forced_single_move_resolves_mate_beyond_d1() {
        // Exactly 1 legal move: black must play Rf8xf7
        let board = Board::from_fen("5rrk/5Npp/8/8/8/8/8/6K1 b - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(4));
        let res = run_parallel_search(
            &board,
            tt,
            1,
            SearchLimits {
                max_depth: 12,
                soft_time_ms: Some(1_000),
                hard_time_ms: Some(2_000),
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );
        assert_eq!(res.best_move.to_uci(), "f8f7");
        assert!(
            (2..=4).contains(&res.depth),
            "forced single move should resolve beyond d=1 up to d=4, got d={}",
            res.depth
        );
    }

    #[test]
    fn nbnwom9j_m28_and_no_spurious_d1_0ms_mate() {
        // Real live Lichess position NbnWom9J_m28 (horizon swing after ...Rd2 29.Bf1!)
        let fen = "3r2k1/1p3ppp/pb3n2/4PR2/2Q5/1P4PP/P3N1BK/4q3 b - - 0 28";
        let board = Board::from_fen(fen).expect("valid NbnWom9J_m28 FEN");
        let tt = Arc::new(TranspositionTable::new(16));

        // 1. A depth-1 search must never emit a spurious mate score on a non-forced sharp position.
        let d1 = run_parallel_search(
            &board,
            tt.clone(),
            1,
            SearchLimits {
                max_depth: 1,
                soft_time_ms: Some(500),
                hard_time_ms: Some(1_000),
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );
        assert!(
            d1.score.abs() < MATE_THRESHOLD,
            "NbnWom9J_m28 depth=1 must not emit spurious mate score (got {})",
            d1.score
        );

        // 2. Even with a stale ply-1 TT mate hit, a timed search must verify beyond depth=1.
        let mut b2 = board.clone();
        let mv = crate::movegen::generate_legal_moves(&mut b2)[0];
        let u = b2.make_move(mv).unwrap();
        tt.store(b2.hash, 6, MATE_SCORE - 7, TT_EXACT, Move::NONE, 1);
        b2.unmake_move(mv, u);

        let timed = run_parallel_search(
            &board,
            tt,
            1,
            SearchLimits {
                max_depth: 6,
                soft_time_ms: Some(1_000),
                hard_time_ms: Some(2_000),
                emit_info: false,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
            None,
        );
        assert!(
            timed.depth >= 4 && timed.score.abs() < MATE_THRESHOLD,
            "must resolve NbnWom9J_m28 beyond d=1 without spurious mate (depth={}, score={})",
            timed.depth,
            timed.score
        );
    }
}
