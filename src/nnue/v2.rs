//! Shamata NNUE v2 (`ARCH_ID = 2`: `HalfKAv2-hm`, `12` king-buckets, `HL = 768`,
//! `8` output-buckets, perspective-split lazy Finny-tables).
//!
//! Strictly conforms to `Docs/NNUE_SPEC.md` §7:
//! - Total binary size: `64 + 14_181_904 = 14_181_968` bytes.
//! - Zero NNUE state inside `Board`: Finny-tables live exclusively inside `SearchMemory`.
//! - Overflow-proof `(x * w) * x` AVX2 inference (`96 * 16_516_350 = 1_585_569_600 < i32::MAX`).

use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};

use super::{simd, ACC_STACK_SIZE, EVAL_SCALE, HEADER_SIZE, MAGIC, QA, QB};
use crate::bitboard::pop_lsb;
use crate::board::{Board, UndoInfo};
use crate::types::{Color, Move, Piece};

pub const V2_FORMAT_VERSION: u32 = 2;
pub const V2_ARCH_ID: u32 = 2;
pub const V2_KING_BUCKETS: usize = 12;
pub const V2_INPUT_FEATURES: usize = V2_KING_BUCKETS * 768; // 9,216
pub const V2_HL: usize = 768;
pub const V2_OUTPUT_BUCKETS: usize = 8;
pub const V2_PAYLOAD_SIZE: usize =
    (V2_INPUT_FEATURES * V2_HL + V2_HL + V2_OUTPUT_BUCKETS * 2 * V2_HL + V2_OUTPUT_BUCKETS) * 2;
pub const V2_EXPECTED_FILE_SIZE: usize = HEADER_SIZE + V2_PAYLOAD_SIZE; // 14,181,968

/// Horizontally mirrored 32-square king-bucket table (own king on files `A..D`).
pub const KING_BUCKET_TABLE: [u8; 32] = [
    0, 1, 2, 3, // Rank 1
    4, 5, 6, 7, // Rank 2
    8, 8, 9, 9, // Rank 3
    8, 8, 9, 9, // Rank 4
    10, 10, 11, 11, // Rank 5
    10, 10, 11, 11, // Rank 6
    10, 10, 11, 11, // Rank 7
    10, 10, 11, 11, // Rank 8
];

/// Returns `(bucket (0..12), mirror)` for `perspective`'s own king square `ksq`.
#[inline(always)]
pub const fn king_bucket_and_mirror(perspective: Color, ksq: u8) -> (usize, bool) {
    let rel_ksq = ksq ^ ((56 * (perspective as usize)) as u8);
    let file = rel_ksq & 7;
    let rank = rel_ksq >> 3;
    let mirror = file >= 4;
    let m_file = if mirror { file ^ 7 } else { file };
    let bucket = KING_BUCKET_TABLE[(rank * 4 + m_file) as usize] as usize;
    (bucket, mirror)
}

/// Combined Finny-table index `0..24` (`bucket * 2 + mirror`).
#[inline(always)]
pub const fn bucket_mirror_index(bucket: u8, mirror: bool) -> usize {
    (bucket as usize) * 2 + (mirror as usize)
}

/// Selects one of the 8 material output buckets from total piece count (`2..=32`).
#[inline(always)]
pub const fn output_bucket(piece_count: u32) -> usize {
    let b = (piece_count.saturating_sub(2)) / 4;
    if b < V2_OUTPUT_BUCKETS as u32 {
        b as usize
    } else {
        V2_OUTPUT_BUCKETS - 1
    }
}

/// Computes the `HalfKAv2-hm` feature index (`0..9216`) for a single piece & perspective.
#[inline(always)]
pub const fn v2_feature_index(
    perspective: Color,
    bucket: u8,
    mirror: bool,
    piece_color: Color,
    piece: Piece,
    sq: u8,
) -> usize {
    let p = perspective as usize;
    let rel_color = (piece_color as usize) ^ p;
    let m_mask = if mirror { 7u8 } else { 0u8 };
    let rel_sq = (sq ^ ((56 * p) as u8) ^ m_mask) as usize;
    (bucket as usize) * 768 + 384 * rel_color + 64 * (piece as usize) + rel_sq
}

/// Heap-allocated 64-byte aligned `SHNN` v2 weights (`~14.18 MB`).
#[repr(C, align(64))]
pub struct NnueWeightsV2 {
    pub feature_weights: [[i16; V2_HL]; V2_INPUT_FEATURES],
    pub feature_biases: [i16; V2_HL],
    pub output_stm: [[i16; V2_HL]; V2_OUTPUT_BUCKETS],
    pub output_ntm: [[i16; V2_HL]; V2_OUTPUT_BUCKETS],
    pub output_biases: [i16; V2_OUTPUT_BUCKETS],
}

impl NnueWeightsV2 {
    pub fn new_zeroed_box() -> Box<Self> {
        let layout = Layout::new::<Self>();
        // SAFETY: `NnueWeightsV2` is `#[repr(C, align(64))]` composed exclusively of `i16` arrays.
        unsafe {
            let ptr = alloc_zeroed(layout) as *mut Self;
            if ptr.is_null() {
                handle_alloc_error(layout);
            }
            Box::from_raw(ptr)
        }
    }
}

#[inline(always)]
fn king_sq(board: &Board, color: Color) -> u8 {
    let kbb = board.pieces[color.index()][Piece::King.index()];
    debug_assert!(kbb != 0, "board must contain king");
    kbb.trailing_zeros() as u8
}

/// Recomputes one perspective's accumulator completely from `board` (reference / Finny init).
pub fn refresh_perspective_full_v2(
    dst: &mut [i16; V2_HL],
    board: &Board,
    weights: &NnueWeightsV2,
    perspective: Color,
    bucket: u8,
    mirror: bool,
) {
    *dst = weights.feature_biases;
    for color in [Color::White, Color::Black] {
        let c_idx = color.index();
        for piece in [
            Piece::Pawn,
            Piece::Knight,
            Piece::Bishop,
            Piece::Rook,
            Piece::Queen,
            Piece::King,
        ] {
            let mut bb = board.pieces[c_idx][piece.index()];
            while bb != 0 {
                let sq = pop_lsb(&mut bb);
                let feat = v2_feature_index(perspective, bucket, mirror, color, piece, sq);
                simd::add_feature_inplace_n::<V2_HL>(dst, &weights.feature_weights[feat]);
            }
        }
    }
}

/// Cached accumulator snapshot for a single `(perspective, king_bucket, mirror)` slot.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct FinnyEntry {
    vals: [i16; V2_HL],
    by_color: [u64; 2],
    by_piece: [u64; 6],
    initialized: bool,
}

impl FinnyEntry {
    fn refresh_xor(
        &mut self,
        board: &Board,
        weights: &NnueWeightsV2,
        perspective: Color,
        bucket: u8,
        mirror: bool,
    ) {
        if !self.initialized {
            refresh_perspective_full_v2(
                &mut self.vals,
                board,
                weights,
                perspective,
                bucket,
                mirror,
            );
            self.by_color[0] = board.occupied[0];
            self.by_color[1] = board.occupied[1];
            for p_idx in 0..6 {
                self.by_piece[p_idx] = board.pieces[0][p_idx] | board.pieces[1][p_idx];
            }
            self.initialized = true;
            return;
        }

        const ALL_PIECES: [Piece; 6] = [
            Piece::Pawn,
            Piece::Knight,
            Piece::Bishop,
            Piece::Rook,
            Piece::Queen,
            Piece::King,
        ];

        let mut adds = [0u16; 64];
        let mut subs = [0u16; 64];
        let mut n_add = 0usize;
        let mut n_sub = 0usize;

        for color in [Color::White, Color::Black] {
            let c_idx = color.index();
            let prev_color = self.by_color[c_idx];
            for piece in ALL_PIECES {
                let p_idx = piece.index();
                let cur_bb = board.pieces[c_idx][p_idx];
                let prev_bb = prev_color & self.by_piece[p_idx];
                let mut added = cur_bb & !prev_bb;
                let mut removed = prev_bb & !cur_bb;
                while added != 0 {
                    let sq = pop_lsb(&mut added);
                    let feat = v2_feature_index(perspective, bucket, mirror, color, piece, sq);
                    adds[n_add] = feat as u16;
                    n_add += 1;
                }
                while removed != 0 {
                    let sq = pop_lsb(&mut removed);
                    let feat = v2_feature_index(perspective, bucket, mirror, color, piece, sq);
                    subs[n_sub] = feat as u16;
                    n_sub += 1;
                }
            }
        }

        let paired = n_add.min(n_sub);
        for i in 0..paired {
            simd::add_sub_inplace_n::<V2_HL>(
                &mut self.vals,
                &weights.feature_weights[adds[i] as usize],
                &weights.feature_weights[subs[i] as usize],
            );
        }
        for &a_idx in &adds[paired..n_add] {
            simd::add_feature_inplace_n::<V2_HL>(
                &mut self.vals,
                &weights.feature_weights[a_idx as usize],
            );
        }
        for &s_idx in &subs[paired..n_sub] {
            simd::sub_feature_inplace_n::<V2_HL>(
                &mut self.vals,
                &weights.feature_weights[s_idx as usize],
            );
        }

        self.by_color[0] = board.occupied[0];
        self.by_color[1] = board.occupied[1];
        for p_idx in 0..6 {
            self.by_piece[p_idx] = board.pieces[0][p_idx] | board.pieces[1][p_idx];
        }
    }
}

/// Per-perspective dirty delta on the `AccumulatorStackV2`.
#[repr(C, u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DirtyPerspV2 {
    None,
    /// King changed `(bucket, mirror)` for this perspective: use lazy Finny XOR refresh.
    Refresh,
    Add1Sub1 {
        add1: u16,
        sub1: u16,
    },
    Add1Sub2 {
        add1: u16,
        sub1: u16,
        sub2: u16,
    },
    Add2Sub2 {
        add1: u16,
        add2: u16,
        sub1: u16,
        sub2: u16,
    },
}

impl DirtyPerspV2 {
    #[inline]
    fn apply(
        self,
        dst: &mut [i16; V2_HL],
        src: &[i16; V2_HL],
        fw: &[[i16; V2_HL]; V2_INPUT_FEATURES],
    ) {
        match self {
            Self::None => *dst = *src,
            Self::Refresh => unreachable!("Refresh must be handled via Finny-table"),
            Self::Add1Sub1 { add1, sub1 } => {
                simd::update_add1_sub1_n::<V2_HL>(dst, src, &fw[add1 as usize], &fw[sub1 as usize]);
            }
            Self::Add1Sub2 { add1, sub1, sub2 } => {
                simd::update_add1_sub2_n::<V2_HL>(
                    dst,
                    src,
                    &fw[add1 as usize],
                    &fw[sub1 as usize],
                    &fw[sub2 as usize],
                );
            }
            Self::Add2Sub2 {
                add1,
                add2,
                sub1,
                sub2,
            } => {
                simd::update_add2_sub2_n::<V2_HL>(
                    dst,
                    src,
                    &fw[add1 as usize],
                    &fw[add2 as usize],
                    &fw[sub1 as usize],
                    &fw[sub2 as usize],
                );
            }
        }
    }
}

#[derive(Clone, Copy)]
struct EntryMetaV2 {
    bm: [(u8, bool); 2],
    dirty: [DirtyPerspV2; 2],
    slot: [u8; 2],
    computed: [bool; 2],
}

#[repr(C, align(64))]
struct AlignedValsV2([[[i16; V2_HL]; 2]; ACC_STACK_SIZE]);

#[repr(C, align(64))]
struct AlignedFinnyV2([[FinnyEntry; V2_KING_BUCKETS * 2]; 2]);

/// Heap-allocated `SHNN` v2 SoA lazy accumulator stack with perspective-split Finny-tables.
/// Splitting hot `meta` (~16 B/ply) from `vals` (3,072 B/ply) keeps `record_move` /
/// `record_null_move` completely out of 3 KB accumulator cache lines on pruned nodes.
pub struct AccumulatorStackV2 {
    vals: Box<AlignedValsV2>,
    meta: Box<[EntryMetaV2; ACC_STACK_SIZE]>,
    finny: Box<AlignedFinnyV2>,
    finny_net_id: u64,
}

impl Default for AccumulatorStackV2 {
    fn default() -> Self {
        Self::new()
    }
}

impl AccumulatorStackV2 {
    pub fn new() -> Self {
        let vals_layout = Layout::new::<AlignedValsV2>();
        let finny_layout = Layout::new::<AlignedFinnyV2>();
        // SAFETY: both structs are `#[repr(C, align(64))]` and valid when zero-initialized.
        let vals = unsafe {
            let ptr = alloc_zeroed(vals_layout) as *mut AlignedValsV2;
            if ptr.is_null() {
                handle_alloc_error(vals_layout);
            }
            Box::from_raw(ptr)
        };
        let finny = unsafe {
            let ptr = alloc_zeroed(finny_layout) as *mut AlignedFinnyV2;
            if ptr.is_null() {
                handle_alloc_error(finny_layout);
            }
            Box::from_raw(ptr)
        };
        let meta = Box::new(
            [EntryMetaV2 {
                bm: [(0, false); 2],
                dirty: [DirtyPerspV2::None; 2],
                slot: [0, 0],
                computed: [false; 2],
            }; ACC_STACK_SIZE],
        );
        Self {
            vals,
            meta,
            finny,
            finny_net_id: 0,
        }
    }

    /// Initializes ply 0 using the Finny-table cache for both perspectives.
    /// Invalidates all `48` Finny slots if `net_id` changed (e.g. live `EvalFile` hot-swap).
    #[inline]
    pub fn reset_root(&mut self, board: &Board, weights: &NnueWeightsV2, net_id: u64) {
        if self.finny_net_id != net_id {
            self.finny_net_id = net_id;
            for persp_entries in self.finny.0.iter_mut() {
                for entry in persp_entries.iter_mut() {
                    entry.initialized = false;
                }
            }
        }
        let root_vals = &mut self.vals.0[0];
        let root_meta = &mut self.meta[0];
        for (p_idx, persp) in [Color::White, Color::Black].into_iter().enumerate() {
            let (bucket, mirror) = king_bucket_and_mirror(persp, king_sq(board, persp));
            let b_u8 = bucket as u8;
            let f_idx = bucket_mirror_index(b_u8, mirror);
            let f_entry = &mut self.finny.0[p_idx][f_idx];
            f_entry.refresh_xor(board, weights, persp, b_u8, mirror);
            root_vals[p_idx] = f_entry.vals;
            root_meta.bm[p_idx] = (b_u8, mirror);
            root_meta.dirty[p_idx] = DirtyPerspV2::None;
            root_meta.slot[p_idx] = 0;
            root_meta.computed[p_idx] = true;
        }
    }

    /// Lazily records a made move at `next_ply`. Only marks `Refresh` for the perspective
    /// whose own king crossed a `(bucket, mirror)` boundary.
    #[inline]
    pub fn record_move(&mut self, next_ply: usize, board_after: &Board, mv: Move, undo: &UndoInfo) {
        debug_assert!(next_ply > 0 && next_ply < ACC_STACK_SIZE);
        let prev_bm = self.meta[next_ply - 1].bm;
        let them = board_after.side;
        let us = them.opposite();
        let from = mv.from_sq();
        let to = mv.to_sq();
        let flag = mv.flag();

        let (moved_piece, is_castle) = match flag {
            Move::FLAG_KING_CASTLE | Move::FLAG_QUEEN_CASTLE => (Piece::King, true),
            Move::FLAG_EP_CAPTURE => (Piece::Pawn, false),
            _ if mv.is_promotion() => (mv.promo_piece().expect("promo piece"), false),
            _ => (
                board_after.mailbox[to as usize]
                    .expect("piece must exist after legal make_move")
                    .1,
                false,
            ),
        };

        let us_idx = us.index();
        let mut new_bm = prev_bm;
        if moved_piece == Piece::King {
            let (nb, nm) = king_bucket_and_mirror(us, to);
            new_bm[us_idx] = (nb as u8, nm);
        }

        let mut dirty = [DirtyPerspV2::None; 2];
        for (p_idx, persp) in [Color::White, Color::Black].into_iter().enumerate() {
            if new_bm[p_idx] != prev_bm[p_idx] {
                dirty[p_idx] = DirtyPerspV2::Refresh;
                continue;
            }
            let (b, m) = new_bm[p_idx];
            dirty[p_idx] = if is_castle {
                let (r_from, r_to) = match (flag, us) {
                    (Move::FLAG_KING_CASTLE, Color::White) => (board_after.castle_rooks[0], 5),
                    (Move::FLAG_KING_CASTLE, Color::Black) => (board_after.castle_rooks[2], 61),
                    (Move::FLAG_QUEEN_CASTLE, Color::White) => (board_after.castle_rooks[1], 3),
                    _ => (board_after.castle_rooks[3], 59),
                };
                DirtyPerspV2::Add2Sub2 {
                    add1: v2_feature_index(persp, b, m, us, Piece::King, to) as u16,
                    add2: v2_feature_index(persp, b, m, us, Piece::Rook, r_to) as u16,
                    sub1: v2_feature_index(persp, b, m, us, Piece::King, from) as u16,
                    sub2: v2_feature_index(persp, b, m, us, Piece::Rook, r_from) as u16,
                }
            } else if flag == Move::FLAG_EP_CAPTURE {
                let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
                DirtyPerspV2::Add1Sub2 {
                    add1: v2_feature_index(persp, b, m, us, Piece::Pawn, to) as u16,
                    sub1: v2_feature_index(persp, b, m, us, Piece::Pawn, from) as u16,
                    sub2: v2_feature_index(persp, b, m, them, Piece::Pawn, cap_sq) as u16,
                }
            } else if mv.is_promotion() {
                let promo = mv.promo_piece().expect("promo piece");
                let add1 = v2_feature_index(persp, b, m, us, promo, to) as u16;
                let sub1 = v2_feature_index(persp, b, m, us, Piece::Pawn, from) as u16;
                if let Some(cap) = undo.captured {
                    DirtyPerspV2::Add1Sub2 {
                        add1,
                        sub1,
                        sub2: v2_feature_index(persp, b, m, them, cap, to) as u16,
                    }
                } else {
                    DirtyPerspV2::Add1Sub1 { add1, sub1 }
                }
            } else {
                let add1 = v2_feature_index(persp, b, m, us, moved_piece, to) as u16;
                let sub1 = v2_feature_index(persp, b, m, us, moved_piece, from) as u16;
                if let Some(cap) = undo.captured {
                    DirtyPerspV2::Add1Sub2 {
                        add1,
                        sub1,
                        sub2: v2_feature_index(persp, b, m, them, cap, to) as u16,
                    }
                } else {
                    DirtyPerspV2::Add1Sub1 { add1, sub1 }
                }
            };
        }

        let meta = &mut self.meta[next_ply];
        meta.bm = new_bm;
        meta.dirty = dirty;
        meta.slot = [next_ply as u8; 2];
        meta.computed = [false; 2];
    }

    /// Lazily records a null-move at `next_ply` (king buckets unchanged, zero-copy alias).
    #[inline(always)]
    pub fn record_null_move(&mut self, next_ply: usize) {
        debug_assert!(next_ply > 0 && next_ply < ACC_STACK_SIZE);
        let prev = self.meta[next_ply - 1];
        let meta = &mut self.meta[next_ply];
        meta.bm = prev.bm;
        meta.dirty = [DirtyPerspV2::None; 2];
        meta.slot = prev.slot;
        meta.computed = prev.computed;
    }

    #[inline]
    fn materialize_perspective(
        &mut self,
        ply: usize,
        p_idx: usize,
        persp: Color,
        board: &Board,
        weights: &NnueWeightsV2,
    ) {
        if self.meta[ply].computed[p_idx] {
            return;
        }
        let mut anc = ply;
        let mut needs_refresh = false;
        while !self.meta[anc].computed[p_idx] {
            if self.meta[anc].dirty[p_idx] == DirtyPerspV2::Refresh {
                needs_refresh = true;
                break;
            }
            debug_assert!(anc > 0, "AccumulatorStackV2 root (ply 0) must be computed");
            anc -= 1;
        }

        if needs_refresh {
            let (b, m) = self.meta[ply].bm[p_idx];
            let f_idx = bucket_mirror_index(b, m);
            let f_entry = &mut self.finny.0[p_idx][f_idx];
            f_entry.refresh_xor(board, weights, persp, b, m);
            self.vals.0[ply][p_idx] = f_entry.vals;
            self.meta[ply].slot[p_idx] = ply as u8;
            self.meta[ply].computed[p_idx] = true;
            return;
        }

        let fw = &weights.feature_weights;
        while anc < ply {
            let dirty = self.meta[anc + 1].dirty[p_idx];
            if dirty == DirtyPerspV2::None {
                self.meta[anc + 1].slot[p_idx] = self.meta[anc].slot[p_idx];
                self.meta[anc + 1].computed[p_idx] = true;
            } else {
                let src_slot = self.meta[anc].slot[p_idx] as usize;
                let (left, right) = self.vals.0.split_at_mut(anc + 1);
                let parent_vals = &left[src_slot][p_idx];
                let child_vals = &mut right[0][p_idx];
                dirty.apply(child_vals, parent_vals, fw);
                self.meta[anc + 1].slot[p_idx] = (anc + 1) as u8;
                self.meta[anc + 1].computed[p_idx] = true;
            }
            anc += 1;
        }
    }

    /// Materializes both perspectives and returns zero-copy borrowed accumulator slices `(white, black)`.
    #[inline]
    pub fn materialize_both(
        &mut self,
        ply: usize,
        board: &Board,
        weights: &NnueWeightsV2,
    ) -> (&[i16; V2_HL], &[i16; V2_HL]) {
        self.materialize_perspective(ply, 0, Color::White, board, weights);
        self.materialize_perspective(ply, 1, Color::Black, board, weights);
        let s0 = self.meta[ply].slot[0] as usize;
        let s1 = self.meta[ply].slot[1] as usize;
        (&self.vals.0[s0][0], &self.vals.0[s1][1])
    }

    /// Materializes both perspectives (if needed) and runs the `SHNN` v2 `SCReLU` forward pass.
    #[inline]
    pub fn evaluate(&mut self, ply: usize, board: &Board, weights: &NnueWeightsV2) -> i32 {
        let popcnt = board.all_occupied.count_ones();
        let out_b = output_bucket(popcnt);
        let (w_acc, b_acc) = self.materialize_both(ply, board, weights);
        let (stm_acc, ntm_acc) = if board.side == Color::White {
            (w_acc, b_acc)
        } else {
            (b_acc, w_acc)
        };
        simd::forward_n::<V2_HL>(
            stm_acc,
            ntm_acc,
            &weights.output_stm[out_b],
            &weights.output_ntm[out_b],
            weights.output_biases[out_b],
        )
    }

    /// Evaluates using scalar reference pass (for parity tests).
    #[cfg(test)]
    pub fn evaluate_scalar(&mut self, ply: usize, board: &Board, weights: &NnueWeightsV2) -> i32 {
        let popcnt = board.all_occupied.count_ones();
        let out_b = output_bucket(popcnt);
        let (w_acc, b_acc) = self.materialize_both(ply, board, weights);
        let (stm_acc, ntm_acc) = if board.side == Color::White {
            (w_acc, b_acc)
        } else {
            (b_acc, w_acc)
        };
        simd::forward_scalar_n::<V2_HL>(
            stm_acc,
            ntm_acc,
            &weights.output_stm[out_b],
            &weights.output_ntm[out_b],
            weights.output_biases[out_b],
        )
    }
}

/// Full from-scratch `SHNN` v2 evaluation (reference / parity testing).
pub fn evaluate_board_full_v2(board: &Board, weights: &NnueWeightsV2) -> i32 {
    let mut vals_w = [0i16; V2_HL];
    let mut vals_b = [0i16; V2_HL];
    let (wb, wm) = king_bucket_and_mirror(Color::White, king_sq(board, Color::White));
    let (bb, bm) = king_bucket_and_mirror(Color::Black, king_sq(board, Color::Black));
    refresh_perspective_full_v2(&mut vals_w, board, weights, Color::White, wb as u8, wm);
    refresh_perspective_full_v2(&mut vals_b, board, weights, Color::Black, bb as u8, bm);

    let popcnt = board.all_occupied.count_ones();
    let out_b = output_bucket(popcnt);
    let (stm_v, ntm_v) = if board.side == Color::White {
        (&vals_w, &vals_b)
    } else {
        (&vals_b, &vals_w)
    };
    simd::forward_n::<V2_HL>(
        stm_v,
        ntm_v,
        &weights.output_stm[out_b],
        &weights.output_ntm[out_b],
        weights.output_biases[out_b],
    )
}

/// Root-only counterfactual `SHNN` v2 piece attribution (`acc - W[feat]` with frozen `output_bucket`).
/// Positive `delta_cp` means the piece improves the side-to-move's evaluation; negative helps the opponent.
pub fn piece_attribution_v2(
    board: &Board,
    weights: &NnueWeightsV2,
) -> Vec<super::PieceAttribution> {
    let mut vals_w = [0i16; V2_HL];
    let mut vals_b = [0i16; V2_HL];
    let (wb, wm) = king_bucket_and_mirror(Color::White, king_sq(board, Color::White));
    let (bb, bm) = king_bucket_and_mirror(Color::Black, king_sq(board, Color::Black));
    refresh_perspective_full_v2(&mut vals_w, board, weights, Color::White, wb as u8, wm);
    refresh_perspective_full_v2(&mut vals_b, board, weights, Color::Black, bb as u8, bm);

    let out_b = output_bucket(board.all_occupied.count_ones());
    let (stm_base, ntm_base) = if board.side == Color::White {
        (&vals_w, &vals_b)
    } else {
        (&vals_b, &vals_w)
    };
    let base_cp = simd::forward_n::<V2_HL>(
        stm_base,
        ntm_base,
        &weights.output_stm[out_b],
        &weights.output_ntm[out_b],
        weights.output_biases[out_b],
    );

    let mut out = Vec::with_capacity(30);
    let mut tmp_w = [0i16; V2_HL];
    let mut tmp_b = [0i16; V2_HL];

    for sq in 0..64u8 {
        let Some((color, piece)) = board.mailbox[sq as usize] else {
            continue;
        };
        if piece == Piece::King {
            continue;
        }
        tmp_w.copy_from_slice(&vals_w);
        tmp_b.copy_from_slice(&vals_b);
        let fw = v2_feature_index(Color::White, wb as u8, wm, color, piece, sq);
        let fb = v2_feature_index(Color::Black, bb as u8, bm, color, piece, sq);
        for i in 0..V2_HL {
            tmp_w[i] = tmp_w[i].wrapping_sub(weights.feature_weights[fw][i]);
            tmp_b[i] = tmp_b[i].wrapping_sub(weights.feature_weights[fb][i]);
        }
        let (stm_t, ntm_t) = if board.side == Color::White {
            (&tmp_w, &tmp_b)
        } else {
            (&tmp_b, &tmp_w)
        };
        let without_cp = simd::forward_n::<V2_HL>(
            stm_t,
            ntm_t,
            &weights.output_stm[out_b],
            &weights.output_ntm[out_b],
            weights.output_biases[out_b],
        );
        out.push(super::PieceAttribution {
            sq,
            color,
            piece,
            delta_cp: base_cp - without_cp,
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.delta_cp.abs()));
    out
}

/// Deterministic generator for a valid `SHNN` v2 bootstrap buffer (`14,181,968` bytes).
/// Used for unit tests and the M2 `>= 1.90M NPS` speed-gate benchmark.
pub fn build_bootstrap_v2_bytes() -> Vec<u8> {
    let mut out = Vec::with_capacity(V2_EXPECTED_FILE_SIZE);

    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&V2_FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&V2_ARCH_ID.to_le_bytes());
    out.extend_from_slice(&(V2_INPUT_FEATURES as u32).to_le_bytes());
    out.extend_from_slice(&(V2_HL as u32).to_le_bytes());
    out.extend_from_slice(&(V2_OUTPUT_BUCKETS as u32).to_le_bytes());
    out.extend_from_slice(&(QA as u16).to_le_bytes());
    out.extend_from_slice(&(QB as u16).to_le_bytes());
    out.extend_from_slice(&(EVAL_SCALE as u32).to_le_bytes());

    let mut name_buf = [0u8; 32];
    let label = b"shamata-bootstrap-v2";
    name_buf[..label.len()].copy_from_slice(label);
    out.extend_from_slice(&name_buf);
    debug_assert_eq!(out.len(), HEADER_SIZE);

    const BASE_DELTA: [i16; 6] = [6, 17, 18, 26, 40, 0];

    for feat in 0..V2_INPUT_FEATURES {
        let bucket = (feat / 768) as i16;
        let rem0 = feat % 768;
        let rel_color = rem0 / 384;
        let rem = rem0 % 384;
        let piece_idx = rem / 64;
        let rel_sq = rem % 64;

        let rank = (rel_sq / 8) as i16;
        let file = (rel_sq % 8) as i16;
        let center = (3 - (2 * file - 7).abs() / 2 + 3 - (2 * rank - 7).abs() / 2) / 3;
        let piece_delta = BASE_DELTA[piece_idx] + if piece_idx == 5 { 0 } else { center };
        let b_shift = if piece_idx == 5 { 0 } else { bucket % 2 };

        for h in 0..V2_HL {
            let w: i16 = if h < 720 {
                let d = (piece_delta + b_shift + ((h / 2) as i16 % 3) - 1).max(1);
                if piece_idx == 5 {
                    0
                } else if h % 2 == 0 {
                    if rel_color == 0 {
                        d
                    } else {
                        0
                    }
                } else if rel_color == 1 {
                    d
                } else {
                    0
                }
            } else if h < 744 {
                if piece_idx == 4 {
                    9
                } else {
                    0
                }
            } else if piece_idx == 4 {
                -7
            } else {
                0
            };
            out.extend_from_slice(&w.to_le_bytes());
        }
    }

    for h in 0..V2_HL {
        let b: i16 = if h < 720 {
            56 + ((h / 2) as i16 % 9)
        } else if h < 744 {
            -40
        } else {
            268
        };
        out.extend_from_slice(&b.to_le_bytes());
    }

    let mut stm_w = [0i16; V2_HL];
    for (h, slot) in stm_w.iter_mut().enumerate() {
        *slot = if h < 720 {
            if h % 2 == 0 {
                2
            } else {
                -2
            }
        } else if h < 744 {
            15
        } else {
            17
        };
    }
    for _ob in 0..V2_OUTPUT_BUCKETS {
        for &w in &stm_w {
            out.extend_from_slice(&w.to_le_bytes());
        }
        for &w in &stm_w {
            out.extend_from_slice(&(-w).to_le_bytes());
        }
    }

    for ob in 0..V2_OUTPUT_BUCKETS {
        let bias: i16 = 612 + (ob as i16);
        out.extend_from_slice(&bias.to_le_bytes());
    }

    debug_assert_eq!(out.len(), V2_EXPECTED_FILE_SIZE);
    out
}
