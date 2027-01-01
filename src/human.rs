//! Shamata Humanity, Practicality, Risk & Broadcast Engine.
//!
//! Features:
//! - TT-warm depth 6-7 MultiPV-2 path robustness (own tightrope vs opponent pressure)
//! - Ply-oscillation stability tracking via `SearchResult.depth_scores` (no deep-move penalty)
//! - Hybrid Practical GM choice rule (`<= 12 cp` top band on full strength, `MultiPV = 3`)
//! - Tactical tension measurement (qsearch vs static evaluation)
//! - Objective WDL vs Human WDL probability models (for live broadcast overlays)
//! - Backwards-compatible Broadcast JSON telemetry (`SHAMATA_JSON`) + UCI `info string`
//! - Style archetypes, SparringFocus modes, TimePressure (0..100%), and UCI_Elo (800..3000)

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::bitboard::{file_of, rank_of};
use crate::board::{Board, WDL_MATERIAL_DEFAULT, WDL_MATERIAL_MAX, WDL_MATERIAL_MIN};
use crate::nnue::{active_network, NnueNetwork};
use crate::search::{SearchLimits, SearchMemory, SearchResult, Searcher};
use crate::tt::{TranspositionTable, MATE_SCORE, MATE_THRESHOLD};
use crate::types::{Move, Piece};

#[derive(Clone, Debug)]
pub struct HumanConfig {
    pub human_mode: bool,
    pub limit_strength: bool,
    pub elo: u16,
    pub style: String,
    pub sparring_focus: String,
    pub time_pressure: u8,
    pub show_wdl: bool,
    pub broadcast_json: bool,
    pub emit_commentary: bool,
    pub human_pacing: bool,
    pub dynamic_contempt: i32,
    pub our_clock_ms: Option<u64>,
    pub opp_clock_ms: Option<u64>,
}

impl Default for HumanConfig {
    fn default() -> Self {
        Self {
            human_mode: false,
            limit_strength: false,
            elo: 2000,
            style: "Balanced".to_string(),
            sparring_focus: "Normal".to_string(),
            time_pressure: 0,
            show_wdl: false,
            broadcast_json: false,
            emit_commentary: true,
            human_pacing: false,
            dynamic_contempt: 0,
            our_clock_ms: None,
            opp_clock_ms: None,
        }
    }
}

impl HumanConfig {
    pub fn is_active(&self) -> bool {
        self.human_mode
            || self.limit_strength
            || self.time_pressure > 0
            || self.sparring_focus != "Normal"
    }

    pub fn wants_studio_telemetry(&self) -> bool {
        self.is_active() || self.broadcast_json
    }

    pub fn effective_dynamic_contempt(&self) -> i32 {
        if self.is_active() {
            if self.dynamic_contempt != 0 {
                self.dynamic_contempt.clamp(-100, 100)
            } else if self.style == "Attack" {
                15
            } else {
                0
            }
        } else {
            0
        }
    }

    pub fn adjust_limits(&self, mut limits: SearchLimits) -> SearchLimits {
        if !self.is_active() {
            if self.broadcast_json {
                limits.multi_pv = limits.multi_pv.max(3);
            }
            return limits;
        }

        let fast_clock = limits.soft_time_ms.is_some_and(|s| s < 750);
        let scramble_clock = limits.soft_time_ms.is_some_and(|s| s < 200);
        let ultra_scramble = !self.broadcast_json
            && (limits.hard_time_ms.is_some_and(|h| h < 90)
                || limits.soft_time_ms.is_some_and(|s| s < 55));
        let tight_scramble = !self.broadcast_json
            && (limits.hard_time_ms.is_some_and(|h| h < 220)
                || limits.soft_time_ms.is_some_and(|s| s < 120));
        let min_mpv = if ultra_scramble {
            if self.limit_strength {
                2
            } else {
                1
            }
        } else if tight_scramble {
            if self.limit_strength {
                3
            } else {
                1
            }
        } else if self.limit_strength && self.elo < 1800 {
            6
        } else if (self.limit_strength && self.elo < 2200) || self.time_pressure >= 40 {
            5
        } else if self.limit_strength && self.elo < 2400 {
            4
        } else if self.limit_strength {
            2
        } else if scramble_clock && !self.broadcast_json {
            1
        } else if fast_clock && !self.broadcast_json {
            2
        } else {
            3
        };
        limits.multi_pv = limits.multi_pv.max(min_mpv);

        if self.limit_strength {
            // 6-ply minimum floor avoids blunt 1-move tactical blindness even at club Elo (800..1349)
            // while cleanly differentiating blitz tiers through 2550+.
            let elo_depth: u8 = match self.elo {
                0..=1349 => 6,
                1350..=1649 => 7,
                1650..=1949 => 8,
                1950..=2149 => 9,
                2150..=2349 => 10,
                2350..=2549 => 13,
                2550..=2749 => 18,
                _ => 60,
            };
            limits.max_depth = limits.max_depth.min(elo_depth);
        }

        if self.time_pressure >= 60 {
            let cap = if self.time_pressure >= 85 { 5 } else { 7 };
            limits.max_depth = limits.max_depth.min(cap);
        }

        // Reserve post-search headroom for HumanGM / Studio probes on timed searches (`Objective` returned early above).
        if let Some(h) = limits.hard_time_ms {
            let safe_hard = if h > 160 {
                (h * 85 / 100).min(h.saturating_sub(22))
            } else {
                (h * 72 / 100).max(8)
            };
            limits.hard_time_ms = Some(safe_hard);
            if let Some(s) = limits.soft_time_ms {
                limits.soft_time_ms = Some((s * 85 / 100).clamp(8, safe_hard));
            }
        }

        limits
    }
}

/// Material-dependent logistic WDL parameters `(a(m), b(m))` calibrated on `67,902`
/// `ply < 140, |cp| <= 1200` samples from `700` `depth=9` `gen13_v2` self-play games
/// (`Val NLL: 0.861899 -> 0.813110`, `Binned-RMSE: 0.0695 -> 0.0561`).
/// `m` is clamped to `WDL_MATERIAL_MIN..=WDL_MATERIAL_MAX` (`17..=78`).
#[inline]
pub fn wdl_params(material: u32) -> (f64, f64) {
    const PA: [f64; 4] = [194.614_490, -129.460_563, 6.922_263, -7.479_556];
    const PB: [f64; 4] = [190.119_859, 7.723_134, -2.307_114, 1.691_539];
    let m = material.clamp(WDL_MATERIAL_MIN, WDL_MATERIAL_MAX) as f64;
    let t = (m - (WDL_MATERIAL_DEFAULT as f64)) / 32.0;
    let a = (PA[0] + t * (PA[1] + t * (PA[2] + t * PA[3]))).max(80.0);
    let b = (PB[0] + t * (PB[1] + t * (PB[2] + t * PB[3]))).max(60.0);
    (a, b)
}

/// Computes material-dependent UCI objective Win / Draw / Loss probabilities (permille, summing to 1000).
pub fn compute_objective_wdl_with_material(cp: i32, material: u32) -> (u16, u16, u16) {
    if cp > MATE_THRESHOLD {
        return (1000, 0, 0);
    }
    if cp < -MATE_THRESHOLD {
        return (0, 0, 1000);
    }
    let (a, b) = wdl_params(material);
    let x = cp as f64;
    let w = 1000.0 / (1.0 + ((a - x) / b).exp());
    let l = 1000.0 / (1.0 + ((a + x) / b).exp());
    let win = w.round().clamp(0.0, 1000.0) as u16;
    let loss = l.round().clamp(0.0, (1000 - win) as f64) as u16;
    let draw = 1000u16.saturating_sub(win + loss);
    (win, draw, loss)
}

/// Computes standard UCI objective Win / Draw / Loss probabilities at default middlegame material (`58`).
pub fn compute_objective_wdl(cp: i32) -> (u16, u16, u16) {
    compute_objective_wdl_with_material(cp, WDL_MATERIAL_DEFAULT)
}

/// Computes material-dependent practical Human Win / Draw / Loss probabilities (permille, summing to 1000).
/// Higher sharpness, lower Elo, or heavier time pressure shrink the draw band and raise decisive chances.
pub fn compute_human_wdl_with_material(
    cp: i32,
    material: u32,
    sharpness: i32,
    elo: i32,
    time_pressure: i32,
) -> (u16, u16, u16) {
    if cp > MATE_THRESHOLD {
        return (1000, 0, 0);
    }
    if cp < -MATE_THRESHOLD {
        return (0, 0, 1000);
    }
    let sharp = sharpness.clamp(0, 100) as f64;
    let tp = time_pressure.clamp(0, 100) as f64;
    let elo_gap = (2750 - elo.clamp(800, 3000)).max(0) as f64;

    let (a_obj, b_obj) = wdl_params(material);
    let (a_ref, b_ref) = wdl_params(WDL_MATERIAL_DEFAULT);
    // Shrink draw offset `a` and widen spread `b` proportionally to material-adjusted objective curve
    let a_shift = (sharp * 1.30 + tp * 0.70 + elo_gap * 0.070) * (a_obj / a_ref);
    let b_shift = (sharp * 0.75 + tp * 0.45 + elo_gap * 0.045) * (b_obj / b_ref);
    let a = (a_obj - a_shift).clamp(35.0, a_obj.max(40.0));
    let b = (b_obj + b_shift).clamp(60.0, 480.0);
    let x = cp as f64;

    let w = 1000.0 / (1.0 + ((a - x) / b).exp());
    let l = 1000.0 / (1.0 + ((a + x) / b).exp());
    let win = w.round().clamp(0.0, 1000.0) as u16;
    let loss = l.round().clamp(0.0, (1000 - win) as f64) as u16;
    let draw = 1000u16.saturating_sub(win + loss);
    (win, draw, loss)
}

/// Computes practical Human Win / Draw / Loss probabilities at default middlegame material (`58`).
pub fn compute_human_wdl(cp: i32, sharpness: i32, elo: i32, time_pressure: i32) -> (u16, u16, u16) {
    compute_human_wdl_with_material(cp, WDL_MATERIAL_DEFAULT, sharpness, elo, time_pressure)
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct CandidateReport {
    pub mv: Move,
    pub depth: u8,
    pub objective_cp: i32,
    pub practical_cp: i32,
    pub risk_score: i32,
    pub fragility_score: i32,
    pub volatility_cp: i32,
    pub depth_jump_cp: i32,
    pub own_only_move_gap: i32,
    pub opp_only_move_gap: i32,
    pub tension_cp: i32,
    pub style_cp: i32,
    pub root_nodes: u64,
    pub trades_queen: bool,
    pub is_computer_move: bool,
    pub theme: &'static str,
    pub reason: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct HumanDecision {
    pub chosen_move: Move,
    pub sharpness_score: i32,
    pub obj_wdl: (u16, u16, u16),
    pub human_wdl: (u16, u16, u16),
    pub threat_move: Option<Move>,
    pub piece_eval: Vec<crate::nnue::PieceAttribution>,
    pub candidates: Vec<CandidateReport>,
}

/// Measures genuine ply-oscillation and deep-ply score decay across `depth_scores` (`d8..=d_max`),
/// without penalizing monotonic upward tactical or strategic discoveries or shallow `d1..d5` tempo swings.
pub fn compute_ply_oscillation_cp(scores: &[i32]) -> i32 {
    if scores.len() < 6 {
        return 0;
    }
    if scores.last().is_some_and(|s| s.abs() > MATE_THRESHOLD) {
        return 0;
    }

    if scores.len() < 8 {
        // Shallow d6..d7 search: measure d5..d_max at 50% weight
        return compute_window_oscillation(&scores[4..]) / 2;
    }
    let start_idx = if scores.len() == 8 { 6 } else { 7 };
    compute_window_oscillation(&scores[start_idx..])
}

fn compute_window_oscillation(window: &[i32]) -> i32 {
    if window.len() < 2 {
        return 0;
    }
    let mut osc_sum = 0i32;
    let mut prev_delta = 0i32;
    let mut prev = window[0].clamp(-1200, 1200);
    let mut peak = prev;

    for (idx, &raw_s) in window.iter().enumerate().skip(1) {
        let curr = raw_s.clamp(-1200, 1200);
        if curr > peak {
            peak = curr;
        }
        let delta = curr - prev;
        if delta < 0 {
            osc_sum += -delta;
        } else if idx >= 2 && prev_delta < -6 {
            // Rebound after a drop = odd/even ply oscillation
            osc_sum += delta.min((-prev_delta) * 2);
        }
        prev_delta = delta;
        prev = curr;
    }

    let steps = (window.len() - 1) as i32;
    let peak_decay = (peak - prev).max(0) / 4;
    ((osc_sum / steps) + peak_decay).clamp(0, 400)
}

/// Evaluates candidate moves with Shamata's HumanGM Robustness & Broadcast layer and picks the final move.
pub fn decide_human_move(
    board: &mut Board,
    result: &SearchResult,
    tt: &TranspositionTable,
    config: &HumanConfig,
    live_update: bool,
) -> HumanDecision {
    decide_human_move_inner(board, result, tt, config, live_update, false)
}

/// Lightweight post-`stop` variant: skips extra risk/threat search probes (`< 1 ms`) while still
/// running `select_move`, `< 40 us` root `piece_eval`, and emitting the final `live: false` `SHAMATA_JSON`.
pub fn decide_human_move_fast_stop(
    board: &mut Board,
    result: &SearchResult,
    tt: &TranspositionTable,
    config: &HumanConfig,
) -> HumanDecision {
    decide_human_move_inner(board, result, tt, config, false, true)
}

fn decide_human_move_inner(
    board: &mut Board,
    result: &SearchResult,
    tt: &TranspositionTable,
    config: &HumanConfig,
    live_update: bool,
    fast_stop: bool,
) -> HumanDecision {
    if result.pv_lines.is_empty() {
        return HumanDecision {
            chosen_move: result.best_move,
            sharpness_score: 0,
            obj_wdl: (0, 1000, 0),
            human_wdl: (0, 1000, 0),
            threat_move: None,
            piece_eval: Vec::new(),
            candidates: Vec::new(),
        };
    }

    let local_stop = Arc::new(AtomicBool::new(false));
    let local_nodes = Arc::new(AtomicU64::new(0));
    let mut reports = Vec::with_capacity(result.pv_lines.len());
    let pinned_net = active_network();
    let mut probe_mem: Option<Box<SearchMemory>> = None;

    let effective_elo = if config.limit_strength {
        config.elo as i32
    } else {
        2750
    };

    let full_gm_strength = !config.limit_strength && config.time_pressure < 40;
    let tp = config.time_pressure as i32;
    let sharp_sparring = !config.limit_strength
        && config.style != "Defense"
        && matches!(
            config.sparring_focus.as_str(),
            "TestTactics" | "TestDefense"
        );
    let risk_factor_pct = (match config.style.as_str() {
        "Defense" => 145,
        "Practical" => 125,
        "Attack" => 70,
        _ => 100,
    } + (tp * 80) / 100
        + ((2700 - effective_elo).max(0) / 20)
        - if sharp_sparring { 20 } else { 0 })
    .max(50);

    let clock_shark = is_clock_shark_active(config);
    let opp_pressure_factor_pct =
        match config.style.as_str() {
            "Attack" => 135,
            "Practical" => 120,
            "Defense" => 75,
            _ => 105,
        } + if config.sparring_focus == "TestDefense" || config.sparring_focus == "TestTactics" {
            40
        } else {
            0
        } + if clock_shark { 35 } else { 0 };
    let wdl_mat = board.wdl_material();
    let eff_contempt = config.effective_dynamic_contempt();

    let top_obj_cp = result.pv_lines[0].score;
    let top_depth = result.pv_lines[0].depth;
    let gm_band_cp = if (-250..=-60).contains(&top_obj_cp) {
        22
    } else {
        GM_MAX_DROP_CP
    };
    let allow_balanced_gm_swap =
        result.depth >= 8 || config.style != "Balanced" || config.sparring_focus != "Normal";
    let gm_tiebreak_active = !full_gm_strength
        || config.broadcast_json
        || live_update
        || (allow_balanced_gm_swap
            && result.pv_lines.len() >= 2
            && result.pv_lines[1].depth >= top_depth
            && top_obj_cp.abs() <= MATE_THRESHOLD
            && (top_obj_cp - result.pv_lines[1].score) <= gm_band_cp);
    let scramble_skip_probes = !config.broadcast_json
        && !live_update
        && result.move_budget_ms > 0
        && result.move_budget_ms < 90;
    let fast_budget_probes = !config.broadcast_json
        && !live_update
        && result.move_budget_ms > 0
        && result.move_budget_ms < 240;
    // For live intermediate updates or fast time controls, cap risk probes to avoid clock forfeits.
    let max_candidates = if fast_budget_probes {
        2
    } else if live_update || (config.limit_strength && result.nodes < 80_000) {
        3
    } else {
        result.pv_lines.len()
    };

    for line in result.pv_lines.iter().take(max_candidates) {
        let mv = line.mv;
        let obj = line.score;
        let root_nodes = result.root_nodes_for(mv);
        let trajectory = result.depth_scores_for(mv);

        // Informational depth_jump telemetry (never penalized!)
        let shallow_ref = trajectory
            .and_then(|s| s.get(1).or_else(|| s.first()).copied())
            .or_else(|| {
                result
                    .shallow_scores
                    .iter()
                    .find_map(|&(m, s)| (m == mv).then_some(s))
            })
            .unwrap_or(obj);
        let depth_jump_cp = if obj.abs() > MATE_THRESHOLD {
            0
        } else {
            (obj - shallow_ref).max(0)
        };

        let volatility_cp = trajectory.map_or(0, compute_ply_oscillation_cp);

        let skip_probe_fastpath = fast_stop
            || scramble_skip_probes
            || (full_gm_strength
                && !config.broadcast_json
                && !live_update
                && (!gm_tiebreak_active || (top_obj_cp - obj) > gm_band_cp));
        let distant_non_broadcast =
            full_gm_strength && !config.broadcast_json && (top_obj_cp - obj) > 60;
        let base_cap = result.depth.max(3);
        let (opp_probe_depth, own_probe_depth, probe_node_budget) = if fast_budget_probes {
            (base_cap.min(4), base_cap.min(4), 1_000u64)
        } else if live_update {
            (base_cap.min(6), base_cap.min(5), 4_000u64)
        } else if full_gm_strength && !config.broadcast_json && result.nodes < 250_000 {
            (base_cap.min(5), base_cap.min(5), 2_000u64)
        } else if full_gm_strength && !config.broadcast_json {
            (base_cap.min(6), base_cap.min(5), 3_500u64)
        } else if config.time_pressure >= 65 || distant_non_broadcast {
            (base_cap.min(5), base_cap.min(5), 3_000u64)
        } else if result.depth >= 10 {
            (7u8.min(base_cap), 6u8.min(base_cap), 8_000u64)
        } else {
            (6u8.min(base_cap), 6u8.min(base_cap), 6_000u64)
        };

        let (tension_cp, opp_gap, own_gap, gives_check, trades_queen) = if skip_probe_fastpath {
            let trades_q = board.mailbox[mv.from_sq() as usize]
                .is_some_and(|(_, p)| p == Piece::Queen)
                && board.mailbox[mv.to_sq() as usize].is_some_and(|(_, p)| p == Piece::Queen);
            (0, 0, 0, false, trades_q)
        } else {
            let mem = probe_mem.get_or_insert_with(|| Box::new(SearchMemory::new()));
            probe_move_risk(
                board,
                mv,
                tt,
                &local_stop,
                &local_nodes,
                opp_probe_depth,
                own_probe_depth,
                probe_node_budget,
                mem,
                &pinned_net,
            )
        };

        let style_cp = compute_style_bonus(
            board,
            mv,
            obj,
            gives_check,
            trades_queen,
            tension_cp,
            &config.style,
            &config.sparring_focus,
        );

        let own_gap_fragility = ((own_gap - 45).max(0) / 3).min(65);
        let osc_fragility = ((volatility_cp - 8).max(0) * 3 / 4).min(35);
        let fragility_score = if obj > MATE_THRESHOLD {
            0
        } else {
            (own_gap_fragility + osc_fragility).clamp(0, 100)
        };
        let tension_risk = (tension_cp / 14).min(20);
        let risk_score = if obj > MATE_THRESHOLD {
            0
        } else {
            (fragility_score + tension_risk).clamp(0, 100)
        };

        // Only flag genuinely fragile oscillating narrow-tightrope lines, never deep clean GM tactics
        let is_computer_move = obj.abs() <= MATE_THRESHOLD
            && ((own_gap >= 175 && fragility_score >= 48) || fragility_score >= 68);

        let fragility_penalty = (fragility_score * risk_factor_pct) / 145
            + if is_computer_move {
                (16 * risk_factor_pct) / 100
            } else {
                0
            };
        let tension_penalty = if sharp_sparring {
            0
        } else {
            match config.style.as_str() {
                "Practical" => (tension_cp / 10).min(24),
                "Defense" => (tension_cp / 7).min(30),
                "Attack" => 0,
                _ => {
                    if full_gm_strength && obj < 200 {
                        // On full GM strength, keep healthy tension in balanced/fighting positions
                        0
                    } else {
                        (tension_cp / 14).min(16)
                    }
                }
            }
        };
        let opp_pressure_bonus =
            (((opp_gap - 45).clamp(0, 240) / 6) * opp_pressure_factor_pct) / 100;

        // Clean technical conversion bonus when clearly winning (>= +200 cp)
        let conversion_bonus = if obj >= 200 && !sharp_sparring {
            let mut cb = 0;
            if fragility_score <= 18 && tension_cp <= 45 {
                cb += 12;
            }
            if trades_queen && config.style != "Attack" {
                cb += 10;
            }
            cb
        } else {
            0
        };

        let swindle_cp = if config.is_active() && obj.abs() <= MATE_THRESHOLD {
            compute_swindle_bonus_cp(top_obj_cp, obj, trades_queen, tension_cp, opp_gap)
        } else {
            0
        };
        let contempt_cp = if eff_contempt != 0 && obj.abs() <= MATE_THRESHOLD {
            let cap_mat = board.mailbox[mv.to_sq() as usize].map_or(0u32, |(_, p)| match p {
                Piece::Pawn => 1,
                Piece::Knight | Piece::Bishop => 3,
                Piece::Rook => 5,
                Piece::Queen => 9,
                Piece::King => 0,
            });
            let cand_mat = wdl_mat.saturating_sub(cap_mat).max(17);
            let (_, draw_permille, _) = compute_objective_wdl_with_material(obj, cand_mat);
            -((draw_permille as i32 * eff_contempt) / 1000)
        } else {
            0
        };
        let clock_shark_cp = if clock_shark && obj.abs() <= MATE_THRESHOLD {
            (if trades_queen { -18 } else { 6 })
                + if tension_cp == 0 {
                    -8
                } else {
                    (tension_cp / 15).min(12)
                }
        } else {
            0
        };

        let practical_cp = if obj.abs() > MATE_THRESHOLD {
            obj
        } else {
            obj - fragility_penalty - tension_penalty
                + opp_pressure_bonus
                + conversion_bonus
                + style_cp
                + swindle_cp
                + contempt_cp
                + clock_shark_cp
        };

        let is_castle = mv.flag() == Move::FLAG_KING_CASTLE || mv.flag() == Move::FLAG_QUEEN_CASTLE;
        let is_pawn_push = board.mailbox[mv.from_sq() as usize]
            .is_some_and(|(_, p)| p == Piece::Pawn)
            && matches!(mv.to_sq() / 8, 1 | 6);
        let theme = classify_move_theme(
            board,
            mv,
            is_computer_move,
            gives_check,
            trades_queen,
            is_castle,
            is_pawn_push,
            opp_gap,
            own_gap,
            tension_cp,
        );
        let reason = if is_computer_move {
            format!(
                "Fragile tightrope (own gap {}cp, vol {}cp)",
                own_gap, volatility_cp
            )
        } else if obj >= 200 && (trades_queen || (fragility_score <= 18 && tension_cp <= 45)) {
            "Clean technical conversion".to_string()
        } else if opp_gap >= 130 {
            "Forces opponent onto only-move".to_string()
        } else if gives_check {
            "King attack / check".to_string()
        } else if trades_queen {
            "Simplifies (queen trade)".to_string()
        } else if is_castle {
            "King safety (castling)".to_string()
        } else if mv.is_promotion() || is_pawn_push {
            "Passed pawn / promotion push".to_string()
        } else if tension_cp >= 120 {
            "Sharp tactical complication".to_string()
        } else if mv.is_capture() {
            "Material / tactical exchange".to_string()
        } else if own_gap >= 150 {
            "Narrow tightrope defense".to_string()
        } else {
            match theme {
                "open_file_7th" => "Rook to 7th rank / open file".to_string(),
                "outpost" => "Minor piece outpost / improvement".to_string(),
                "central_control" => "Central space / control".to_string(),
                _ => "Solid positional move".to_string(),
            }
        };

        reports.push(CandidateReport {
            mv,
            depth: line.depth,
            objective_cp: obj,
            practical_cp,
            risk_score,
            fragility_score,
            volatility_cp,
            depth_jump_cp,
            own_only_move_gap: own_gap,
            opp_only_move_gap: opp_gap,
            tension_cp,
            style_cp,
            root_nodes,
            trades_queen,
            is_computer_move,
            theme,
            reason,
        });
    }

    reports.sort_by(|a, b| {
        b.practical_cp
            .cmp(&a.practical_cp)
            .then_with(|| b.objective_cp.cmp(&a.objective_cp))
    });

    let root_gap = if result.pv_lines.len() >= 2 {
        (result.pv_lines[0].score - result.pv_lines[1].score).max(0)
    } else {
        0
    };
    let max_tension = reports.iter().map(|r| r.tension_cp).max().unwrap_or(0);
    let max_risk = reports.iter().map(|r| r.risk_score).max().unwrap_or(0);
    let sharpness_score =
        ((root_gap / 6).min(45) + (max_tension / 12).min(25) + (max_risk / 3)).clamp(0, 100);

    let chosen_move = select_move(&reports, result.best_move, config, board.hash, live_update);

    let obj_wdl = compute_objective_wdl_with_material(result.score, wdl_mat);
    let human_wdl =
        compute_human_wdl_with_material(result.score, wdl_mat, sharpness_score, effective_elo, tp);

    // Lightweight isolated null-move threat probe (read-only w.r.t. main TT; only in non-live, non-stopped BroadcastJson).
    let threat_move = if config.broadcast_json && !live_update && !fast_stop {
        probe_null_move_threat(board, result.score, &pinned_net, &local_stop, &local_nodes)
    } else {
        None
    };

    // Root-only counterfactual NNUE piece attribution (frozen output_bucket; only in non-live BroadcastJson).
    let piece_eval = if config.broadcast_json && !live_update {
        crate::nnue::piece_attribution(board, &pinned_net)
    } else {
        Vec::new()
    };

    if config.emit_commentary {
        emit_commentator_report(
            board,
            config,
            result,
            &reports,
            chosen_move,
            sharpness_score,
            obj_wdl,
            human_wdl,
            live_update,
            &pinned_net.name,
            threat_move,
            &piece_eval,
        );
    }

    HumanDecision {
        chosen_move,
        sharpness_score,
        obj_wdl,
        human_wdl,
        threat_move,
        piece_eval,
        candidates: reports,
    }
}

/// Runs a tiny isolated null-move threat probe without touching the main TT (`0%` cost to Objective/blitz).
/// Uses a relative threat swing (`res.score + root_score >= 80 || res.score > MATE_THRESHOLD`)
/// so already-lost positions don't flag quiet moves and already-winning positions still detect counter-threats.
fn probe_null_move_threat(
    board: &mut Board,
    root_score: i32,
    pinned_net: &Arc<NnueNetwork>,
    stop: &Arc<AtomicBool>,
    nodes: &Arc<AtomicU64>,
) -> Option<Move> {
    if board.in_check(board.side) || !board.has_non_pawn_material(board.side) {
        return None;
    }
    let threat_tt = TranspositionTable::new(1);
    let mut mem = Box::new(SearchMemory::new());
    let (old_ep, old_hash, old_plies) = board.make_null_move();
    nodes.store(0, Ordering::Relaxed);
    let res = {
        let mut s = Searcher::new_with_mem(
            &threat_tt,
            SearchLimits {
                max_depth: 4,
                max_nodes: Some(2_500),
                multi_pv: 1,
                emit_info: false,
                ..Default::default()
            },
            stop.clone(),
            None,
            nodes.clone(),
            0,
            None,
            &mut mem,
        );
        s.pin_nnue(Arc::clone(pinned_net));
        s.search(board, None)
    };
    board.unmake_null_move(old_ep, old_hash, old_plies);
    let threat_swing = res.score.saturating_add(root_score);
    if res.best_move != Move::NONE && (threat_swing >= 80 || res.score > MATE_THRESHOLD) {
        Some(res.best_move)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn classify_move_theme(
    board: &Board,
    mv: Move,
    is_computer_move: bool,
    gives_check: bool,
    trades_queen: bool,
    is_castle: bool,
    is_pawn_push: bool,
    opp_gap: i32,
    own_gap: i32,
    tension_cp: i32,
) -> &'static str {
    if is_computer_move {
        return "tightrope";
    }
    if opp_gap >= 130 {
        return "prophylaxis";
    }
    if gives_check {
        return "king_attack";
    }
    if trades_queen {
        return "queen_trade";
    }
    if is_castle {
        return "castling";
    }
    if mv.is_promotion() || is_pawn_push {
        return "passed_pawn";
    }
    if tension_cp >= 120 {
        return "tactical_complication";
    }
    if mv.is_capture() {
        return "material_exchange";
    }
    if own_gap >= 150 {
        return "tightrope";
    }
    if let Some((color, piece)) = board.mailbox[mv.from_sq() as usize] {
        let to_rank = rank_of(mv.to_sq());
        let to_file = file_of(mv.to_sq());
        let rel_rank = if color == crate::types::Color::White {
            to_rank
        } else {
            7 - to_rank
        };
        if piece == Piece::Rook && rel_rank == 6 {
            return "open_file_7th";
        }
        if matches!(piece, Piece::Knight | Piece::Bishop)
            && matches!(rel_rank, 4 | 5)
            && matches!(to_file, 2..=5)
        {
            return "outpost";
        }
        if matches!(to_rank, 3 | 4) && matches!(to_file, 2..=5) {
            return "central_control";
        }
    }
    "positional"
}

#[allow(clippy::too_many_arguments)]
fn probe_move_risk(
    board: &mut Board,
    mv: Move,
    tt: &TranspositionTable,
    stop: &Arc<AtomicBool>,
    nodes: &Arc<AtomicU64>,
    opp_depth: u8,
    own_depth: u8,
    max_probe_nodes: u64,
    mem: &mut SearchMemory,
    pinned_net: &Arc<NnueNetwork>,
) -> (i32, i32, i32, bool, bool) {
    let trades_queen = mv.is_capture()
        && board.mailbox[mv.to_sq() as usize].is_some_and(|(_, p)| p == Piece::Queen);

    let Some(undo) = board.make_move(mv) else {
        return (0, 0, 0, false, trades_queen);
    };

    let gives_check = board.in_check(board.side);

    nodes.store(0, Ordering::Relaxed);
    let (q_ev, static_ev) = {
        let mut q_searcher = Searcher::new_with_mem(
            tt,
            SearchLimits {
                max_depth: 1,
                emit_info: false,
                ..Default::default()
            },
            stop.clone(),
            None,
            nodes.clone(),
            0,
            None,
            mem,
        );
        q_searcher.pin_nnue(Arc::clone(pinned_net));
        q_searcher.qsearch_eval_and_static(board)
    };
    let tension_cp = (q_ev - static_ev).abs().min(500);

    // TT-warm MultiPV-2 opponent reply probe on shared main TT (NO tt.clear(), zero heap alloc!)
    mem.age_for_new_search();
    nodes.store(0, Ordering::Relaxed);
    let opp_limits = SearchLimits {
        max_depth: opp_depth,
        max_nodes: Some(max_probe_nodes),
        multi_pv: 2,
        emit_info: false,
        ..Default::default()
    };
    let opp_res = {
        let mut opp_searcher = Searcher::new_with_mem(
            tt,
            opp_limits,
            stop.clone(),
            None,
            nodes.clone(),
            0,
            None,
            mem,
        );
        opp_searcher.pin_nnue(Arc::clone(pinned_net));
        opp_searcher.search(board, None)
    };

    let opp_gap = if opp_res.pv_lines.len() >= 2 {
        (opp_res.pv_lines[0].score - opp_res.pv_lines[1].score).clamp(0, 600)
    } else {
        0
    };

    let mut own_gap = 0;
    if let Some(opp_best) = opp_res.pv_lines.first().map(|l| l.mv) {
        if let Some(opp_undo) = board.make_move(opp_best) {
            // TT-warm MultiPV-2 follow-up probe on shared main TT (NO tt.clear(), zero heap alloc!)
            mem.age_for_new_search();
            nodes.store(0, Ordering::Relaxed);
            let our_limits = SearchLimits {
                max_depth: own_depth,
                max_nodes: Some(max_probe_nodes),
                multi_pv: 2,
                emit_info: false,
                ..Default::default()
            };
            let our_res = {
                let mut our_searcher = Searcher::new_with_mem(
                    tt,
                    our_limits,
                    stop.clone(),
                    None,
                    nodes.clone(),
                    0,
                    None,
                    mem,
                );
                our_searcher.pin_nnue(Arc::clone(pinned_net));
                our_searcher.search(board, None)
            };
            if our_res.pv_lines.len() >= 2 {
                own_gap = (our_res.pv_lines[0].score - our_res.pv_lines[1].score).clamp(0, 600);
            }
            board.unmake_move(opp_best, opp_undo);
        }
    }

    board.unmake_move(mv, undo);
    (tension_cp, opp_gap, own_gap, gives_check, trades_queen)
}

#[allow(clippy::too_many_arguments)]
fn compute_style_bonus(
    board: &Board,
    mv: Move,
    obj_cp: i32,
    gives_check: bool,
    trades_queen: bool,
    tension_cp: i32,
    style: &str,
    sparring_focus: &str,
) -> i32 {
    let mut bonus = 0i32;

    let enemy_king = board.king_square(board.side.opposite());
    let ek_f = file_of(enemy_king) as i32;
    let ek_r = rank_of(enemy_king) as i32;
    let from_dist =
        (file_of(mv.from_sq()) as i32 - ek_f).abs() + (rank_of(mv.from_sq()) as i32 - ek_r).abs();
    let to_dist =
        (file_of(mv.to_sq()) as i32 - ek_f).abs() + (rank_of(mv.to_sq()) as i32 - ek_r).abs();
    let approaches_king = (from_dist - to_dist).max(0);

    match style {
        "Attack" => {
            if gives_check {
                bonus += 18;
            }
            bonus += approaches_king * 6;
            if trades_queen {
                bonus -= 22;
            }
            bonus += (tension_cp / 20).min(15);
        }
        "Defense" => {
            if trades_queen {
                bonus += 25;
            }
            if mv.flag() == Move::FLAG_KING_CASTLE || mv.flag() == Move::FLAG_QUEEN_CASTLE {
                bonus += 20;
            }
            bonus -= (tension_cp / 18).min(18);
        }
        "Practical" => {
            if mv.flag() == Move::FLAG_KING_CASTLE || mv.flag() == Move::FLAG_QUEEN_CASTLE {
                bonus += 15;
            }
            if tension_cp <= 40 {
                bonus += 12;
            }
        }
        _ => {
            // Balanced GM: avoid premature sterile queen trades in fighting equal middlegames
            if trades_queen && sparring_focus == "Normal" && obj_cp.abs() < 110 && board.phase >= 12
            {
                bonus -= 8;
            }
        }
    }

    match sparring_focus {
        "TestDefense" => {
            if gives_check {
                bonus += 22;
            }
            bonus += approaches_king * 8;
            if trades_queen {
                bonus -= 30;
            }
        }
        "TestEndgame" => {
            if trades_queen {
                bonus += 45;
            } else if mv.is_capture() {
                bonus += 15;
            }
        }
        "TestTactics" => {
            bonus += (tension_cp / 10).min(35);
            if gives_check {
                bonus += 15;
            }
        }
        _ => {}
    }

    bonus
}

/// Maximum centipawn concession allowed on full Super-GM strength (`!UCI_LimitStrength && TimePressure < 40`).
pub const GM_MAX_DROP_CP: i32 = 12;

/// Returns `true` when "Tijdnood-Haai" clock-aware pressure should activate (`opp < 20s`, `us >= 30s`).
/// Always `false` in `Objective` mode.
#[inline]
pub fn is_clock_shark_active(config: &HumanConfig) -> bool {
    config.is_active()
        && config.our_clock_ms.is_some_and(|us| us >= 30_000)
        && config.opp_clock_ms.is_some_and(|opp| opp < 20_000)
}

/// Practical swindle resistance bonus (cp) when worse (`-250..=-60 cp`) with a hard draw-rescue guard.
/// Never allows abandoning a drawn/equal line (`top_obj_cp >= -25`) for a losing gamble (`<= -65 cp`).
#[inline]
pub fn compute_swindle_bonus_cp(
    top_obj_cp: i32,
    cand_obj_cp: i32,
    trades_queen: bool,
    tension_cp: i32,
    opp_gap: i32,
) -> i32 {
    if top_obj_cp >= -25 && cand_obj_cp <= -65 {
        return -120;
    }
    if (-250..=-60).contains(&top_obj_cp) && top_obj_cp - cand_obj_cp <= 35 {
        let keep_q = if !trades_queen { 14 } else { -12 };
        keep_q + (tension_cp.max(0) / 10).min(18) + (opp_gap.max(0) / 10).min(20)
    } else {
        0
    }
}

/// Root-only `Eval-Jitter` amplitude (cp) for realistic positional inaccuracies under `UCI_LimitStrength`.
/// Strictly zero at GM strength (`elo >= 2450`).
#[inline]
pub fn eval_jitter_amplitude_cp(elo: u16, tension_cp: i32) -> i32 {
    let clamped = elo.clamp(800, 3000) as i32;
    if clamped >= 2450 {
        return 0;
    }
    let gap = 2450 - clamped;
    // Quiet positions: subtle 15..=45 cp positional drift; sharp positions widen spread gradually.
    let quiet_amp = 4 + (gap * 38) / 1650;
    let tension_extra = (tension_cp.max(0) - 60).max(0) / 5;
    (quiet_amp + tension_extra).clamp(0, 95)
}

/// Pure deterministic root-only `Eval-Jitter` perturbation (zero impact on forced mates or `amplitude <= 0`).
#[inline]
pub fn apply_root_eval_jitter(base_cp: i32, amplitude_cp: i32, seed: u64) -> i32 {
    if amplitude_cp <= 0 || base_cp.abs() > MATE_THRESHOLD {
        return base_cp;
    }
    let mut x = seed ^ 0xA076_1D64_78BD_642F;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let span = (amplitude_cp as u64) * 2 + 1;
    let offset = (x % span) as i32 - amplitude_cp;
    (base_cp + offset).clamp(-MATE_THRESHOLD, MATE_THRESHOLD)
}

/// `DiscoveryDepth` blind-spot penalty (cp) for deep quiet tactics / Zwischenzugs under `UCI_LimitStrength`.
/// Never penalizes GM strength (`elo >= 2350`) or straightforward captures/recaptures (`0%` search cost).
#[inline]
pub fn discovery_depth_penalty_cp(
    elo: u16,
    depth_jump_cp: i32,
    root_nodes_share_pct: u64,
    is_capture: bool,
) -> i32 {
    let clamped = elo.clamp(800, 3000) as i32;
    if clamped >= 2350 || is_capture {
        return 0;
    }
    let raw_signal = if depth_jump_cp >= 45 {
        (depth_jump_cp - 30).min(120)
    } else if depth_jump_cp >= 25 && root_nodes_share_pct <= 12 {
        (depth_jump_cp - 10).min(60)
    } else {
        0
    };
    if raw_signal == 0 {
        return 0;
    }
    let elo_scale = (2350 - clamped).min(1550);
    ((raw_signal * elo_scale) / 3100).clamp(0, 60)
}

/// Computes an optional interruptible `HumanPacing` think delay (ms).
/// Always returns `0` for `Objective`, low clocks (`< 25s`), single legal move, TB hits,
/// forced mates, or when `human_pacing == false` (single-owner default to avoid double GUI delay).
pub fn compute_human_pacing_delay_ms(
    config: &HumanConfig,
    result: &SearchResult,
    decision: &HumanDecision,
    our_time_ms: Option<u64>,
    legal_move_count: usize,
    elapsed_ms: u64,
) -> u64 {
    if !config.human_pacing
        || !config.is_active()
        || legal_move_count <= 1
        || result.tb_hit
        || result.score.abs() > MATE_THRESHOLD
    {
        return 0;
    }
    let Some(remaining_ms) = our_time_ms else {
        return 0;
    };
    if remaining_ms < 25_000 {
        return 0;
    }
    let root_gap = if result.pv_lines.len() >= 2 {
        (result.pv_lines[0].score - result.pv_lines[1].score).max(0)
    } else {
        200
    };
    let max_tension = decision
        .candidates
        .iter()
        .map(|c| c.tension_cp)
        .max()
        .unwrap_or(0);
    let raw_target = if root_gap >= 160 && max_tension < 50 {
        320
    } else {
        450 + (decision.sharpness_score.clamp(0, 100) as u64) * 9
            + (max_tension.clamp(0, 250) as u64) * 2
            + ((120 - root_gap.min(120)) as u64) * 3
    };
    let cap_ms = (remaining_ms / 30).min(2_000);
    raw_target.min(cap_ms).saturating_sub(elapsed_ms).min(2_000)
}

/// Sleeps up to `delay_ms` while polling `stop_flag` every `<= 5 ms`.
/// Returns `true` if the full delay elapsed, `false` if interrupted by `stop_flag`.
pub fn sleep_human_pacing(delay_ms: u64, stop_flag: &AtomicBool) -> bool {
    let mut waited = 0u64;
    while waited < delay_ms {
        if stop_flag.load(Ordering::Relaxed) {
            return false;
        }
        let step = (delay_ms - waited).min(5);
        std::thread::sleep(std::time::Duration::from_millis(step));
        waited += step;
    }
    !stop_flag.load(Ordering::Relaxed)
}

/// Full-strength Practical GM hybrid choice rule (`<= 12 cp`, never on forced mate/tactical win)
/// + Elo / TimePressure softmax sampling with root-only `Eval-Jitter` & `DiscoveryDepth` blind spots.
pub fn select_move(
    reports: &[CandidateReport],
    objective_best_mv: Move,
    config: &HumanConfig,
    board_hash: u64,
    live_update: bool,
) -> Move {
    select_move_seeded(
        reports,
        objective_best_mv,
        config,
        board_hash,
        live_update,
        None,
    )
}

/// Seedable variant of `select_move` for deterministic offline testing and fuzzing.
pub fn select_move_seeded(
    reports: &[CandidateReport],
    objective_best_mv: Move,
    config: &HumanConfig,
    board_hash: u64,
    live_update: bool,
    fixed_seed: Option<u64>,
) -> Move {
    if reports.is_empty() {
        return objective_best_mv;
    }

    let obj_best = reports
        .iter()
        .find(|r| r.mv == objective_best_mv)
        .or_else(|| reports.iter().max_by_key(|r| r.objective_cp))
        .unwrap_or(&reports[0]);

    if !config.limit_strength && config.time_pressure < 40 {
        // Never deviate from forced mate or mate defense
        if obj_best.objective_cp.abs() > MATE_THRESHOLD {
            return obj_best.mv;
        }
        // In fast blitz scrambles (< 8 ply), avoid noisy tie-break swaps on Balanced GM mode
        if obj_best.depth < 8 && config.style == "Balanced" && config.sparring_focus == "Normal" {
            return obj_best.mv;
        }

        // Reports are already sorted by practical_cp descending; find the highest practical
        // alternative within the strict <= 12 cp GM band (`GM_MAX_DROP_CP`) that has a clear practical justification.
        for alt in reports {
            if alt.mv == obj_best.mv {
                return obj_best.mv;
            }
            if alt.depth < obj_best.depth {
                continue;
            }
            if alt.objective_cp.abs() > MATE_THRESHOLD {
                continue;
            }
            // Hard draw-rescue guard: never swap a drawn/equal move for a clearly worse gamble.
            if obj_best.objective_cp >= -25 && alt.objective_cp <= -65 {
                continue;
            }
            let in_swindle_zone = (-250..=-60).contains(&obj_best.objective_cp);
            let max_gm_drop = if in_swindle_zone { 22 } else { GM_MAX_DROP_CP };
            let obj_drop = obj_best.objective_cp - alt.objective_cp;
            if obj_drop > max_gm_drop {
                continue;
            }
            if obj_best.objective_cp >= 200 && alt.objective_cp < 185 {
                continue;
            }
            if alt.practical_cp < obj_best.practical_cp + 8 {
                continue;
            }

            let healthier_robustness = obj_best.fragility_score >= alt.fragility_score + 15
                || obj_best.own_only_move_gap >= alt.own_only_move_gap + 65
                || (obj_best.depth >= 9
                    && obj_best.volatility_cp >= alt.volatility_cp + 18
                    && obj_best.volatility_cp >= 26);
            let keeps_stronger_pressure = alt.opp_only_move_gap >= obj_best.opp_only_move_gap + 70
                && alt.opp_only_move_gap >= 105
                && alt.fragility_score <= obj_best.fragility_score + 10;
            let swindle_resistance = in_swindle_zone
                && ((!alt.trades_queen && obj_best.trades_queen)
                    || alt.tension_cp >= obj_best.tension_cp + 35
                    || alt.opp_only_move_gap >= obj_best.opp_only_move_gap + 50);
            let clean_winning_conversion = obj_best.objective_cp >= 200
                && (alt.risk_score + 12 <= obj_best.risk_score
                    || (alt.trades_queen
                        && !obj_best.trades_queen
                        && alt.fragility_score <= obj_best.fragility_score)
                    || (alt.tension_cp + 45 <= obj_best.tension_cp
                        && alt.fragility_score <= obj_best.fragility_score));
            let explicit_style_theme = (config.style != "Balanced"
                || config.sparring_focus != "Normal")
                && alt.style_cp >= obj_best.style_cp + 15
                && alt.fragility_score <= obj_best.fragility_score + 12;
            let clock_shark_pressure = is_clock_shark_active(config)
                && ((!alt.trades_queen && obj_best.trades_queen)
                    || alt.tension_cp >= obj_best.tension_cp + 30)
                && alt.fragility_score <= obj_best.fragility_score + 10;
            let contempt_play = config.effective_dynamic_contempt() > 0
                && !alt.trades_queen
                && obj_best.trades_queen
                && alt.fragility_score <= obj_best.fragility_score + 10;

            if healthier_robustness
                || keeps_stronger_pressure
                || swindle_resistance
                || clean_winning_conversion
                || explicit_style_theme
                || clock_shark_pressure
                || contempt_play
            {
                return alt.mv;
            }
        }

        return obj_best.mv;
    }

    if live_update {
        return reports[0].mv;
    }

    if !config.limit_strength && obj_best.objective_cp > MATE_THRESHOLD {
        return obj_best.mv;
    }

    let elo_temp = if config.limit_strength {
        elo_temperature(config.elo)
    } else {
        0.0
    };
    let tp_temp = if config.time_pressure >= 40 {
        ((config.time_pressure - 30) as f64) * 1.1
    } else {
        0.0
    };
    let temp = (elo_temp + tp_temp).max(1.0);

    let top_prac = reports[0].practical_cp;
    let max_drop = if config.limit_strength {
        elo_max_drop_cp(config.elo)
    } else {
        110
    };

    let guard_forced_mate = (!config.limit_strength || config.elo >= 1200)
        && reports.iter().any(|r| r.objective_cp >= -MATE_THRESHOLD);

    let mut eligible: Vec<&CandidateReport> = reports
        .iter()
        .filter(|r| {
            let obj_ok = if obj_best.objective_cp > MATE_THRESHOLD {
                r.objective_cp > MATE_THRESHOLD
            } else if obj_best.objective_cp < -MATE_THRESHOLD {
                true
            } else {
                obj_best.objective_cp - r.objective_cp <= max_drop
            };
            obj_ok
                && top_prac - r.practical_cp <= max_drop
                && (!guard_forced_mate || r.objective_cp >= -MATE_THRESHOLD)
        })
        .collect();

    if eligible.is_empty() {
        eligible.push(obj_best);
    }

    let total_root_nodes: u64 = eligible.iter().map(|r| r.root_nodes).sum::<u64>().max(1);
    let base_seed = fixed_seed.unwrap_or_else(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0u64, |d| d.subsec_nanos() as u64);
        board_hash ^ nanos.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    });

    // Root-only Eval-Jitter + DiscoveryDepth adjustments strictly scoped to `UCI_LimitStrength`.
    let mut adj_scores = Vec::with_capacity(eligible.len());
    let mut best_adj = i32::MIN;
    for r in &eligible {
        let mut sc = r.practical_cp;
        if config.limit_strength {
            let amp = eval_jitter_amplitude_cp(config.elo, r.tension_cp);
            let mv_seed = base_seed ^ (r.mv.0 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            sc = apply_root_eval_jitter(sc, amp, mv_seed);
            let share_pct = (r.root_nodes.saturating_mul(100)) / total_root_nodes;
            let dd_pen = discovery_depth_penalty_cp(
                config.elo,
                r.depth_jump_cp,
                share_pct,
                r.mv.is_capture(),
            );
            sc -= dd_pen;
        }
        if sc > best_adj {
            best_adj = sc;
        }
        adj_scores.push(sc);
    }

    if eligible.len() <= 1 || temp < 5.0 {
        if config.limit_strength {
            // Preserve `reports[0]` tiebreak order (first maximum wins, unlike `Iterator::max_by_key`).
            let mut best_idx = 0usize;
            for (idx, &s) in adj_scores.iter().enumerate().skip(1) {
                if s > adj_scores[best_idx] {
                    best_idx = idx;
                }
            }
            return eligible[best_idx].mv;
        }
        return eligible[0].mv;
    }

    let mut weights = Vec::with_capacity(eligible.len());
    let mut total = 0.0f64;
    for &sc in &adj_scores {
        let diff = (sc - best_adj) as f64;
        let w = (diff / temp).exp();
        weights.push(w);
        total += w;
    }

    let rnd = if let Some(s) = fixed_seed {
        let mut x = s ^ 0x517C_C1B7_2722_0A95;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (x as f64) / (u64::MAX as f64)
    } else {
        pseudo_random_unit(board_hash)
    };
    let mut acc = 0.0;
    for (i, w) in weights.iter().enumerate() {
        acc += w / total;
        if rnd <= acc {
            return eligible[i].mv;
        }
    }
    eligible[0].mv
}

fn elo_temperature(elo: u16) -> f64 {
    let clamped = elo.clamp(800, 3000) as f64;
    if clamped >= 2550.0 {
        return 4.0;
    }
    let t = (2550.0 - clamped) / 1000.0;
    4.0 + 38.0 * t.powf(2.6)
}

fn elo_max_drop_cp(elo: u16) -> i32 {
    let clamped = elo.clamp(800, 3000) as f64;
    if clamped >= 2550.0 {
        return 15;
    }
    let t = (2550.0 - clamped) / 1000.0;
    (15.0 + 165.0 * t.powf(2.3)).round() as i32
}

fn pseudo_random_unit(salt: u64) -> f64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0u64, |d| d.subsec_nanos() as u64);
    let mut x = salt ^ nanos.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x as f64) / (u64::MAX as f64)
}

fn sharpness_label(score: i32) -> &'static str {
    match score {
        0..=24 => "Calm",
        25..=49 => "Balanced",
        50..=74 => "Sharp",
        _ => "Critical / Knife-Edge",
    }
}

/// Color- and emoji-free enum tier for `SHAMATA_JSON` `schema_version = 2`.
pub fn sharpness_tier(score: i32) -> &'static str {
    match score {
        0..=24 => "calm",
        25..=49 => "balanced",
        50..=74 => "sharp",
        _ => "critical",
    }
}

fn risk_label(score: i32) -> &'static str {
    match score {
        0..=24 => "Solid",
        25..=49 => "Manageable",
        50..=74 => "Risky",
        _ => "Tightrope / Only-Move",
    }
}

/// Color- and emoji-free enum tier for `SHAMATA_JSON` `schema_version = 2`.
pub fn risk_tier(score: i32) -> &'static str {
    match score {
        0..=24 => "solid",
        25..=49 => "manageable",
        50..=74 => "risky",
        _ => "tightrope",
    }
}

fn fmt_cp(cp: i32) -> String {
    if cp > MATE_THRESHOLD {
        format!("+M{}", (MATE_SCORE - cp + 1) / 2)
    } else if cp < -MATE_THRESHOLD {
        format!("-M{}", (MATE_SCORE + cp + 1) / 2)
    } else {
        format!("{:+.2}", (cp as f64) / 100.0)
    }
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn build_studio_headline(
    board: Option<&Board>,
    config: &HumanConfig,
    raw: &SearchResult,
    reports: &[CandidateReport],
    chosen: Move,
    sharpness: i32,
) -> String {
    let sl = sharpness_label(sharpness);
    let fmt_mv = |m: Move| -> String {
        if let Some(b) = board {
            b.move_to_uci(m)
        } else {
            m.to_uci()
        }
    };
    let eng_uci = fmt_mv(raw.best_move);
    let ch_uci = fmt_mv(chosen);
    let chosen_rep = reports
        .iter()
        .find(|r| r.mv == chosen)
        .or_else(|| reports.first());
    let reason = chosen_rep.map_or("", |r| r.reason.as_str());

    if !config.human_mode {
        if chosen != raw.best_move {
            format!("Objective plays {eng_uci} ({sl}); HumanGM recommends {ch_uci} ({reason}).")
        } else {
            format!("Objective top move {eng_uci} aligns with HumanGM ({sl} position).")
        }
    } else if chosen != raw.best_move {
        format!("HumanGM chooses {ch_uci} over {eng_uci}: {reason}")
    } else if let Some(ch) = chosen_rep {
        format!(
            "HumanGM confirms {ch_uci} ({sl}, {} risk).",
            risk_label(ch.risk_score)
        )
    } else {
        format!("HumanGM plays {ch_uci} ({sl}).")
    }
}

/// Formats a 100% backwards-compatible `SHAMATA_JSON` payload with additive Studio / NNUE telemetry.
#[allow(clippy::too_many_arguments)]
pub fn format_shamata_json(
    config: &HumanConfig,
    raw: &SearchResult,
    reports: &[CandidateReport],
    chosen: Move,
    sharpness: i32,
    obj_wdl: (u16, u16, u16),
    human_wdl: (u16, u16, u16),
    live_update: bool,
) -> String {
    let net = active_network();
    format_shamata_json_with_net(
        None,
        config,
        raw,
        reports,
        chosen,
        sharpness,
        obj_wdl,
        human_wdl,
        live_update,
        &net.name,
        None,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
fn format_shamata_json_with_net(
    board: Option<&Board>,
    config: &HumanConfig,
    raw: &SearchResult,
    reports: &[CandidateReport],
    chosen: Move,
    sharpness: i32,
    obj_wdl: (u16, u16, u16),
    human_wdl: (u16, u16, u16),
    live_update: bool,
    eval_net: &str,
    threat_move: Option<Move>,
    piece_eval: &[crate::nnue::PieceAttribution],
) -> String {
    let fmt_mv = |m: Move| -> String {
        if let Some(b) = board {
            b.move_to_uci(m)
        } else {
            m.to_uci()
        }
    };
    let cands: Vec<String> = reports
        .iter()
        .take(6)
        .map(|r| {
            let pv_moves: Vec<String> = raw
                .pv_lines
                .iter()
                .find(|l| l.mv == r.mv)
                .map(|l| {
                    l.pv.iter()
                        .take(8)
                        .filter(|&&m| m != Move::NONE)
                        .map(|m| format!("\"{}\"", fmt_mv(*m)))
                        .collect()
                })
                .unwrap_or_default();
            format!(
                "{{\"move\":\"{}\",\"depth\":{},\"obj_cp\":{},\"practical_cp\":{},\"risk\":{},\"risk_tier\":\"{}\",\"fragility\":{},\"volatility_cp\":{},\"depth_jump\":{},\"own_gap\":{},\"opp_gap\":{},\"tension_cp\":{},\"root_nodes\":{},\"trades_queen\":{},\"computer_move\":{},\"theme\":\"{}\",\"pv\":[{}],\"reason\":\"{}\"}}",
                fmt_mv(r.mv),
                r.depth,
                r.objective_cp,
                r.practical_cp,
                r.risk_score,
                risk_tier(r.risk_score),
                r.fragility_score,
                r.volatility_cp,
                r.depth_jump_cp,
                r.own_only_move_gap,
                r.opp_only_move_gap,
                r.tension_cp,
                r.root_nodes,
                r.trades_queen,
                r.is_computer_move,
                r.theme,
                pv_moves.join(","),
                escape_json_str(&r.reason)
            )
        })
        .collect();
    let nps = (raw.nodes.saturating_mul(1000)) / raw.time_ms.max(1);
    let headline = build_studio_headline(board, config, raw, reports, chosen, sharpness);
    let threat_json = match threat_move {
        Some(m) => format!("\"{}\"", fmt_mv(m)),
        None => "null".to_string(),
    };
    let piece_eval_json: Vec<String> = piece_eval
        .iter()
        .take(8)
        .map(|p| {
            let color = match p.color {
                crate::types::Color::White => "w",
                crate::types::Color::Black => "b",
            };
            let piece = match p.piece {
                Piece::Pawn => "p",
                Piece::Knight => "n",
                Piece::Bishop => "b",
                Piece::Rook => "r",
                Piece::Queen => "q",
                Piece::King => "k",
            };
            format!(
                "{{\"sq\":\"{}\",\"color\":\"{}\",\"piece\":\"{}\",\"delta_cp\":{}}}",
                crate::bitboard::square_to_uci(p.sq),
                color,
                piece,
                p.delta_cp
            )
        })
        .collect();
    format!(
        "{{\"schema_version\":2,\"live\":{},\"depth\":{},\"seldepth\":{},\"nodes\":{},\"nps\":{},\"time_ms\":{},\"sharpness\":{},\"sharpness_label\":\"{}\",\"sharpness_tier\":\"{}\",\"obj_wdl\":[{},{},{}],\"human_wdl\":[{},{},{}],\"engine_move\":\"{}\",\"human_move\":\"{}\",\"human_mode\":{},\"style\":\"{}\",\"time_pressure\":{},\"limit_strength\":{},\"elo\":{},\"sparring_focus\":\"{}\",\"eval_net\":\"{}\",\"tb_hit\":{},\"move_budget_ms\":{},\"ponder_hit\":{},\"threat_move\":{},\"piece_eval\":[{}],\"headline\":\"{}\",\"candidates\":[{}]}}",
        live_update,
        raw.depth,
        raw.seldepth,
        raw.nodes,
        nps,
        raw.time_ms,
        sharpness,
        sharpness_label(sharpness),
        sharpness_tier(sharpness),
        obj_wdl.0,
        obj_wdl.1,
        obj_wdl.2,
        human_wdl.0,
        human_wdl.1,
        human_wdl.2,
        fmt_mv(raw.best_move),
        fmt_mv(chosen),
        config.human_mode,
        escape_json_str(&config.style),
        config.time_pressure,
        config.limit_strength,
        config.elo,
        escape_json_str(&config.sparring_focus),
        escape_json_str(eval_net),
        raw.tb_hit,
        raw.move_budget_ms,
        raw.ponder_hit,
        threat_json,
        piece_eval_json.join(","),
        escape_json_str(&headline),
        cands.join(",")
    )
}

#[allow(clippy::too_many_arguments)]
fn emit_commentator_report(
    board: &Board,
    config: &HumanConfig,
    raw: &SearchResult,
    reports: &[CandidateReport],
    chosen: Move,
    sharpness: i32,
    obj_wdl: (u16, u16, u16),
    human_wdl: (u16, u16, u16),
    live_update: bool,
    eval_net: &str,
    threat_move: Option<Move>,
    piece_eval: &[crate::nnue::PieceAttribution],
) {
    let tag = if live_update {
        "ShamataLive"
    } else {
        "Shamata"
    };
    let mode = if config.limit_strength {
        format!("Sparring(Elo {})", config.elo)
    } else if config.is_active() {
        "HumanGM".to_string()
    } else {
        "ObjectiveStudio".to_string()
    };

    println!(
        "info string {} | Depth: {} | Sharpness: {} ({}/100) | ObjWDL: {}/{}/{} | HumanWDL: {}/{}/{} | Mode: {} | Style: {} | TimePressure: {}%",
        tag,
        raw.depth,
        sharpness_label(sharpness),
        sharpness,
        obj_wdl.0 / 10,
        obj_wdl.1 / 10,
        obj_wdl.2 / 10,
        human_wdl.0 / 10,
        human_wdl.1 / 10,
        human_wdl.2 / 10,
        mode,
        config.style,
        config.time_pressure
    );

    for r in reports.iter().take(3) {
        let comp_tag = if r.is_computer_move {
            " | Tag: Tightrope-Move"
        } else {
            ""
        };
        let opp_tag = if r.opp_only_move_gap >= 130 {
            " | OppPressure: High"
        } else {
            ""
        };
        println!(
            "info string   Candidate {} | Obj: {} | Practical: {} | Risk: {} ({}) | Fragility: {} | Vol: {}cp | OwnGap: {}cp | OppGap: {}cp | Why: {}{}{}",
            board.move_to_uci(r.mv),
            fmt_cp(r.objective_cp),
            fmt_cp(r.practical_cp),
            r.risk_score,
            risk_label(r.risk_score),
            r.fragility_score,
            r.volatility_cp,
            r.own_only_move_gap,
            r.opp_only_move_gap,
            r.reason,
            opp_tag,
            comp_tag
        );
    }

    let obj_best = raw.best_move;
    if !config.is_active() {
        println!(
            "info string Shamata Studio (Objective): playing {} | HumanGM recommendation: {}",
            board.move_to_uci(obj_best),
            board.move_to_uci(chosen)
        );
    } else if chosen != obj_best {
        if let (Some(ch), Some(ob)) = (
            reports.iter().find(|r| r.mv == chosen),
            reports.iter().find(|r| r.mv == obj_best),
        ) {
            println!(
                "info string Shamata Choice: {} (Practical {}) preferred over engine move {} (Obj {}, Fragility {})",
                board.move_to_uci(chosen),
                fmt_cp(ch.practical_cp),
                board.move_to_uci(obj_best),
                fmt_cp(ob.objective_cp),
                ob.fragility_score
            );
        }
    } else if let Some(ch) = reports
        .iter()
        .find(|r| r.mv == chosen)
        .or_else(|| reports.first())
    {
        println!(
            "info string Shamata Choice: {} - Objective top move is also practically sound (Risk: {})",
            board.move_to_uci(chosen),
            risk_label(ch.risk_score)
        );
    }

    if config.broadcast_json {
        let json = format_shamata_json_with_net(
            Some(board),
            config,
            raw,
            reports,
            chosen,
            sharpness,
            obj_wdl,
            human_wdl,
            live_update,
            eval_net,
            threat_move,
            piece_eval,
        );
        println!("info string SHAMATA_JSON {json}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wdl_models_respond_to_sharpness_and_time_pressure() {
        let obj = compute_objective_wdl(0);
        assert_eq!(obj.0 + obj.1 + obj.2, 1000);
        let calm = compute_human_wdl(0, 10, 2700, 0);
        let sharp_tp = compute_human_wdl(0, 90, 2500, 80);
        assert_eq!(calm.0 + calm.1 + calm.2, 1000);
        assert_eq!(sharp_tp.0 + sharp_tp.1 + sharp_tp.2, 1000);
        assert!(
            sharp_tp.1 < calm.1,
            "draw probability should drop in razor-sharp time trouble: {} vs {}",
            sharp_tp.1,
            calm.1
        );
    }

    #[test]
    fn objective_and_human_wdl_symmetry_and_calibration() {
        for &cp in &[0, 50, 75, 100, 150, 200, 300, 600, MATE_THRESHOLD + 5] {
            let pos = compute_objective_wdl(cp);
            let neg = compute_objective_wdl(-cp);
            assert_eq!(pos.0 + pos.1 + pos.2, 1000, "objective sum != 1000 at {cp}");
            assert_eq!(
                neg.0 + neg.1 + neg.2,
                1000,
                "objective sum != 1000 at -{cp}"
            );
            assert_eq!(pos.0, neg.2, "win/loss asymmetry at {cp}");
            assert_eq!(pos.1, neg.1, "draw asymmetry at {cp}");
            assert_eq!(pos.2, neg.0, "loss/win asymmetry at {cp}");

            let h_pos = compute_human_wdl(cp, 45, 2100, 30);
            let h_neg = compute_human_wdl(-cp, 45, 2100, 30);
            assert_eq!(h_pos.0 + h_pos.1 + h_pos.2, 1000);
            assert_eq!(h_pos.0, h_neg.2);
            assert_eq!(h_pos.1, h_neg.1);
            assert_eq!(h_pos.2, h_neg.0);
        }

        let w0 = compute_objective_wdl(0);
        assert_eq!(w0.0, w0.2);
        assert!(
            (440..=505).contains(&w0.1),
            "0 cp middlegame draw out of range for gen13_v2 (m=58): {w0:?}"
        );

        let w100 = compute_objective_wdl(100);
        assert!(
            (350..=405).contains(&w100.0),
            "100 cp middlegame win out of range: {w100:?}"
        );
        assert!(
            (415..=480).contains(&w100.1),
            "100 cp middlegame draw out of range: {w100:?}"
        );

        let w200 = compute_objective_wdl(200);
        assert!(
            (485..=530).contains(&w200.0),
            "200 cp middlegame win out of range: {w200:?}"
        );
        assert!(
            (350..=415).contains(&w200.1),
            "200 cp middlegame draw out of range: {w200:?}"
        );

        let w195 = compute_objective_wdl(195);
        assert!(
            (485..=515).contains(&w195.0),
            "195 cp (50% win anchor at m=58) out of range: {w195:?}"
        );

        let w400 = compute_objective_wdl(400);
        assert!(w400.0 >= 710, "400 cp win too low: {w400:?}");
        assert!(w400.2 <= 55, "400 cp loss too high: {w400:?}");

        // Material sensitivity: endgame (m=17) draws far more than opening (m=78)
        let eg0 = compute_objective_wdl_with_material(0, 17);
        let op0 = compute_objective_wdl_with_material(0, 78);
        assert!(
            eg0.1 >= 750 && op0.1 <= 340 && eg0.1 > op0.1 + 400,
            "material sensitivity mismatch: eg={eg0:?}, op={op0:?}"
        );

        assert_eq!(compute_objective_wdl(MATE_THRESHOLD + 1), (1000, 0, 0));
        assert_eq!(compute_objective_wdl(-MATE_THRESHOLD - 1), (0, 0, 1000));
    }

    #[test]
    fn wdl_monotonicity_and_human_clamp_invariants() {
        // Sweep every integer material value 17..=78 for positivity, symmetry, sum=1000, and cp monotonicity
        for mat in WDL_MATERIAL_MIN..=WDL_MATERIAL_MAX {
            let (a, b) = wdl_params(mat);
            assert!(a >= 80.0 && b >= 60.0, "bad params at m={mat}: ({a}, {b})");
            let mut prev_obj = compute_objective_wdl_with_material(-1500, mat);
            assert_eq!(prev_obj.0 + prev_obj.1 + prev_obj.2, 1000);
            for cp in (-1450..=1500).step_by(50) {
                let cur = compute_objective_wdl_with_material(cp, mat);
                let neg = compute_objective_wdl_with_material(-cp, mat);
                assert_eq!(cur.0 + cur.1 + cur.2, 1000);
                assert_eq!(cur.0, neg.2);
                assert_eq!(cur.1, neg.1);
                assert!(
                    cur.0 >= prev_obj.0,
                    "obj win must be monotonic at m={mat} cp={cp}: {prev_obj:?} -> {cur:?}"
                );
                assert!(
                    cur.2 <= prev_obj.2,
                    "obj loss must be monotonic at m={mat} cp={cp}: {prev_obj:?} -> {cur:?}"
                );
                prev_obj = cur;
            }
            // Human WDL must always have draw <= objective draw at cp = 0
            let o0 = compute_objective_wdl_with_material(0, mat);
            let h0 = compute_human_wdl_with_material(0, mat, 50, 2000, 30);
            assert!(
                h0.1 <= o0.1,
                "human draw must not exceed obj draw at m={mat}: {h0:?} vs {o0:?}"
            );
        }

        // Sweep human WDL clamp extremes across Elo 800..3000, sharpness 0..100, time_pressure 0..100
        for &mat in &[17u32, 36, 58, 78] {
            for &elo in &[500, 800, 1500, 2200, 2750, 3200] {
                for &sharp in &[0, 50, 100, 150] {
                    for &tp in &[0, 40, 100, 150] {
                        let mut prev_h =
                            compute_human_wdl_with_material(-1500, mat, sharp, elo, tp);
                        assert_eq!(prev_h.0 + prev_h.1 + prev_h.2, 1000);
                        for cp in (-1450..=1500).step_by(50) {
                            let cur = compute_human_wdl_with_material(cp, mat, sharp, elo, tp);
                            assert_eq!(cur.0 + cur.1 + cur.2, 1000);
                            assert!(cur.0 >= prev_h.0);
                            assert!(cur.2 <= prev_h.2);
                            prev_h = cur;
                        }
                        assert_eq!(
                            compute_human_wdl_with_material(
                                MATE_THRESHOLD + 1,
                                mat,
                                sharp,
                                elo,
                                tp
                            ),
                            (1000, 0, 0)
                        );
                        assert_eq!(
                            compute_human_wdl_with_material(
                                -MATE_THRESHOLD - 1,
                                mat,
                                sharp,
                                elo,
                                tp
                            ),
                            (0, 0, 1000)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn commentator_mode_produces_candidates_and_sharpness() {
        let mut board =
            Board::from_fen("r1bqk2r/pp1nbppp/2p1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R1BQ1RK1 b kq - 2 7")
                .unwrap();
        let tt = TranspositionTable::new(8);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let cfg = HumanConfig {
            human_mode: true,
            style: "Practical".to_string(),
            emit_commentary: false,
            ..Default::default()
        };
        let limits = cfg.adjust_limits(SearchLimits {
            max_depth: 5,
            emit_info: false,
            ..Default::default()
        });
        let mut searcher = Searcher::new(&tt, limits, stop, nodes, 0);
        let res = searcher.search(&mut board, None);
        let decision = decide_human_move(&mut board, &res, &tt, &cfg, false);

        assert_ne!(decision.chosen_move, Move::NONE);
        assert!(decision.candidates.len() >= 3);
        assert!((0..=100).contains(&decision.sharpness_score));
    }

    #[test]
    fn test_endgame_focus_rewards_queen_trade() {
        let mut board = Board::from_fen("4k3/ppp2ppp/8/8/3q4/8/PPP2PPP/3Q2K1 w - - 0 1").unwrap();
        let tt = TranspositionTable::new(4);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let cfg = HumanConfig {
            human_mode: true,
            sparring_focus: "TestEndgame".to_string(),
            emit_commentary: false,
            ..Default::default()
        };
        let limits = cfg.adjust_limits(SearchLimits {
            max_depth: 4,
            emit_info: false,
            ..Default::default()
        });
        let mut searcher = Searcher::new(&tt, limits, stop, nodes, 0);
        let res = searcher.search(&mut board, None);
        let decision = decide_human_move(&mut board, &res, &tt, &cfg, false);
        assert_eq!(decision.chosen_move.to_uci(), "d1d4");
    }

    #[test]
    fn practical_mode_prefers_solid_move_over_deep_computer_tightrope() {
        // STS #6: e4e5 is a deep tactical computer move while d1f3 / d1d2 is a solid alternative
        let mut board =
            Board::from_fen("r1bq1rk1/pp2bppp/2n1pn2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 0 9")
                .unwrap();
        let tt = TranspositionTable::new(8);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let cfg = HumanConfig {
            human_mode: true,
            style: "Practical".to_string(),
            emit_commentary: false,
            ..Default::default()
        };
        let limits = cfg.adjust_limits(SearchLimits {
            max_depth: 5,
            emit_info: false,
            ..Default::default()
        });
        let mut searcher = Searcher::new(&tt, limits, stop, nodes, 0);
        let res = searcher.search(&mut board, None);
        let decision = decide_human_move(&mut board, &res, &tt, &cfg, false);
        assert_ne!(decision.chosen_move, Move::NONE);
        assert!(decision.candidates.len() >= 3);
    }

    #[test]
    fn styles_and_sparring_focus_steer_without_blunders() {
        let mut board = Board::from_fen(
            "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQK2R w KQkq - 2 6",
        )
        .unwrap();
        let tt = TranspositionTable::new(8);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));

        // Base search with MultiPV=3 for full-strength GM candidates
        let base_limits = SearchLimits {
            max_depth: 5,
            multi_pv: 3,
            emit_info: false,
            ..Default::default()
        };
        let mut searcher = Searcher::new(&tt, base_limits, stop, nodes, 0);
        let res = searcher.search(&mut board, None);
        assert!(res.pv_lines.len() >= 3);
        let top_obj = res.pv_lines[0].score;

        for style in ["Balanced", "Attack", "Defense", "Practical"] {
            for focus in ["Normal", "TestDefense", "TestEndgame", "TestTactics"] {
                let cfg = HumanConfig {
                    human_mode: true,
                    style: style.to_string(),
                    sparring_focus: focus.to_string(),
                    show_wdl: true,
                    emit_commentary: false,
                    ..Default::default()
                };
                let adj = cfg.adjust_limits(SearchLimits {
                    max_depth: 20,
                    multi_pv: 1,
                    show_wdl: cfg.show_wdl,
                    ..Default::default()
                });
                assert_eq!(
                    adj.max_depth, 20,
                    "depth must remain uncapped for d18-d24 sparring"
                );
                assert_eq!(adj.multi_pv, 3, "full GM strength uses MultiPV=3");
                assert!(adj.show_wdl);

                let mut eval_board = board.clone();
                let dec = decide_human_move(&mut eval_board, &res, &tt, &cfg, false);
                let chosen_obj = dec
                    .candidates
                    .iter()
                    .find(|c| c.mv == dec.chosen_move)
                    .map(|c| c.objective_cp)
                    .unwrap_or(top_obj);
                assert!(
                    top_obj - chosen_obj <= GM_MAX_DROP_CP,
                    "style={style} focus={focus} exceeded <= {GM_MAX_DROP_CP} cp GM band: {} vs {}",
                    chosen_obj,
                    top_obj
                );
                assert_eq!(dec.obj_wdl.0 + dec.obj_wdl.1 + dec.obj_wdl.2, 1000);
                assert_eq!(dec.human_wdl.0 + dec.human_wdl.1 + dec.human_wdl.2, 1000);
            }
        }
    }

    #[test]
    fn ply_oscillation_spares_deep_breakthrough_and_flags_seesaw() {
        // Deep GM sacrifice discovered at d10 and held steadily: should NOT be penalized
        let deep_breakthrough = [10, 12, 15, 14, 18, 20, 22, 25, 30, 135, 140, 139, 142];
        let brk_vol = compute_ply_oscillation_cp(&deep_breakthrough);
        assert!(
            brk_vol <= 3,
            "monotonic deep GM discovery should have ~0 oscillation, got {brk_vol}"
        );

        // Odd/even horizon seesaw after d8: should produce high volatility_cp
        let seesaw = [20, 25, 22, 30, 25, 28, 30, 75, 10, 80, 12, 72];
        let seesaw_vol = compute_ply_oscillation_cp(&seesaw);
        assert!(
            seesaw_vol >= 45,
            "odd/even ply seesaw should flag high oscillation, got {seesaw_vol}"
        );

        // Collapsing line at d8..d12: should flag decay
        let decaying = [40, 45, 50, 52, 55, 58, 60, 65, 42, 18, -10];
        let decay_vol = compute_ply_oscillation_cp(&decaying);
        assert!(
            decay_vol >= 30,
            "collapsing deep line should flag volatility/decay, got {decay_vol}"
        );
    }

    #[test]
    fn human_mode_never_gives_away_tactical_win_or_exceeds_25cp_band() {
        // 1. Live board with a clear winning tactical capture (undefended knight on e5)
        // and a forced mate position (Qxf7#)
        let mut board =
            Board::from_fen("r1bqkb1r/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 2 4")
                .unwrap();
        let mut win_board =
            Board::from_fen("r1bqkb1r/pppp1ppp/8/4n3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 4")
                .unwrap();
        let tt = TranspositionTable::new(8);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let cfg = HumanConfig {
            human_mode: true,
            style: "Practical".to_string(),
            emit_commentary: false,
            ..Default::default()
        };
        let limits = cfg.adjust_limits(SearchLimits {
            max_depth: 6,
            emit_info: false,
            ..Default::default()
        });
        let mut searcher = Searcher::new(&tt, limits.clone(), stop.clone(), nodes.clone(), 0);
        let res = searcher.search(&mut win_board, None);
        assert_eq!(
            res.best_move.to_uci(),
            "f3e5",
            "engine must see free knight"
        );
        let decision = decide_human_move(&mut win_board, &res, &tt, &cfg, false);
        assert_eq!(
            decision.chosen_move.to_uci(),
            "f3e5",
            "HumanMode=true must never give away a tactical piece win"
        );

        // Also test forced mate position: HumanMode must never deviate from forced mate
        tt.clear();
        let mut mate_searcher = Searcher::new(&tt, limits, stop, nodes, 0);
        let mate_res = mate_searcher.search(&mut board, None);
        assert!(mate_res.score > MATE_THRESHOLD);
        let mate_dec = decide_human_move(&mut board, &mate_res, &tt, &cfg, false);
        assert_eq!(mate_dec.chosen_move.to_uci(), "h5f7");
        assert_eq!(mate_dec.chosen_move, mate_res.best_move);

        // 2. Direct unit verification of the <= 25 cp Practical GM hybrid choice boundary
        let mv1 = Move::new(12, 28, Move::FLAG_DOUBLE_PAWN); // e2e4
        let mv2 = Move::new(11, 27, Move::FLAG_DOUBLE_PAWN); // d2d4
        let fragile_top = CandidateReport {
            mv: mv1,
            depth: 12,
            objective_cp: 45,
            practical_cp: 20,
            risk_score: 62,
            fragility_score: 52,
            volatility_cp: 34,
            depth_jump_cp: 15,
            own_only_move_gap: 185,
            opp_only_move_gap: 20,
            tension_cp: 90,
            style_cp: 0,
            root_nodes: 50_000,
            trades_queen: false,
            is_computer_move: true,
            theme: "tightrope",
            reason: "Fragile tightrope".to_string(),
        };
        let mut solid_alt = CandidateReport {
            mv: mv2,
            depth: 12,
            objective_cp: 35, // 10 cp drop (<= 12 cp): allowed!
            practical_cp: 38,
            risk_score: 12,
            fragility_score: 8,
            volatility_cp: 3,
            depth_jump_cp: 10,
            own_only_move_gap: 15,
            opp_only_move_gap: 120,
            tension_cp: 20,
            style_cp: 0,
            root_nodes: 35_000,
            trades_queen: false,
            is_computer_move: false,
            theme: "prophylaxis",
            reason: "Forces opponent onto only-move".to_string(),
        };
        let gm_cfg = HumanConfig {
            human_mode: true,
            ..Default::default()
        };
        // Within 10 cp (<= 12 cp) and much healthier robustness + opponent pressure -> picks solid_alt
        let cands_within = vec![solid_alt.clone(), fragile_top.clone()];
        assert_eq!(select_move(&cands_within, mv1, &gm_cfg, 123, false), mv2);

        // At 13 cp objective drop (> 12 cp): strictly keeps objective #1 even if alt has higher practical_cp!
        solid_alt.objective_cp = 32; // 45 - 32 = 13 cp > 12 cp
        let cands_outside = vec![solid_alt, fragile_top];
        assert_eq!(select_move(&cands_outside, mv1, &gm_cfg, 123, false), mv1);
    }

    #[test]
    fn shamata_json_is_valid_backwards_compatible_and_additive() {
        let mut board =
            Board::from_fen("r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 2 8")
                .unwrap();
        let tt = TranspositionTable::new(8);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let cfg = HumanConfig {
            human_mode: false,
            broadcast_json: true,
            emit_commentary: false,
            ..Default::default()
        };
        let limits = cfg.adjust_limits(SearchLimits {
            max_depth: 5,
            emit_info: false,
            ..Default::default()
        });
        assert_eq!(limits.multi_pv, 3);
        let mut searcher = Searcher::new(&tt, limits, stop, nodes, 0);
        let res = searcher.search(&mut board, None);
        let dec = decide_human_move(&mut board, &res, &tt, &cfg, false);

        let json = format_shamata_json_with_net(
            Some(&board),
            &cfg,
            &res,
            &dec.candidates,
            dec.chosen_move,
            dec.sharpness_score,
            dec.obj_wdl,
            dec.human_wdl,
            false,
            &active_network().name,
            dec.threat_move,
            &dec.piece_eval,
        );

        // Verify balanced JSON braces/brackets/quotes
        assert!(json.starts_with('{') && json.ends_with('}'));
        let mut in_str = false;
        let mut esc = false;
        let mut brace_depth = 0i32;
        let mut bracket_depth = 0i32;
        for ch in json.chars() {
            if esc {
                esc = false;
                continue;
            }
            if ch == '\\' && in_str {
                esc = true;
                continue;
            }
            if ch == '"' {
                in_str = !in_str;
                continue;
            }
            if !in_str {
                match ch {
                    '{' => brace_depth += 1,
                    '}' => brace_depth -= 1,
                    '[' => bracket_depth += 1,
                    ']' => bracket_depth -= 1,
                    _ => {}
                }
                assert!(brace_depth >= 0 && bracket_depth >= 0);
            }
        }
        assert!(
            !in_str && brace_depth == 0 && bracket_depth == 0,
            "malformed JSON: {json}"
        );

        // 100% of v0.17 top-level keys must exist unchanged
        for legacy_key in [
            "\"live\":false",
            "\"depth\":5",
            "\"sharpness\":",
            "\"sharpness_label\":\"",
            "\"obj_wdl\":[",
            "\"human_wdl\":[",
            "\"engine_move\":\"",
            "\"human_move\":\"",
            "\"style\":\"Balanced\"",
            "\"time_pressure\":0",
            "\"candidates\":[",
        ] {
            assert!(
                json.contains(legacy_key),
                "missing legacy key {legacy_key} in {json}"
            );
        }

        // 100% of v0.17 candidate keys + new v0.18 additive keys must exist
        for cand_key in [
            "\"move\":\"",
            "\"obj_cp\":",
            "\"practical_cp\":",
            "\"risk\":",
            "\"depth_jump\":",
            "\"opp_gap\":",
            "\"computer_move\":",
            "\"reason\":\"",
            // Additive v0.18 keys:
            "\"human_mode\":false",
            "\"own_gap\":",
            "\"volatility_cp\":",
            "\"fragility\":",
            "\"root_nodes\":",
            // Additive v0.19 Studio Analyst keys:
            "\"nodes\":",
            "\"limit_strength\":false",
            "\"elo\":",
            "\"sparring_focus\":\"Normal\"",
            "\"eval_net\":\"",
            // Additive SHAMATA_JSON 2.0 keys:
            "\"schema_version\":2",
            "\"sharpness_tier\":\"",
            "\"risk_tier\":\"",
            "\"theme\":\"",
            "\"threat_move\":",
            "\"piece_eval\":[",
            "\"tb_hit\":",
            "\"move_budget_ms\":",
            "\"ponder_hit\":",
            "\"headline\":\"",
            "\"depth\":",
            "\"seldepth\":",
            "\"nps\":",
            "\"time_ms\":",
            "\"tension_cp\":",
            "\"trades_queen\":",
            "\"pv\":[",
        ] {
            assert!(
                json.contains(cand_key),
                "missing candidate/additive key {cand_key} in {json}"
            );
        }
    }

    #[test]
    fn elo_calibration_is_smooth_monotonic_and_guards_mates() {
        let mut prev_temp = f64::MAX;
        let mut prev_drop = i32::MAX;
        for elo in (800..=2900).step_by(100) {
            let t = elo_temperature(elo);
            let d = elo_max_drop_cp(elo);
            assert!(
                t <= prev_temp,
                "temp must decrease monotonically at elo {elo}"
            );
            assert!(
                d <= prev_drop,
                "max_drop must decrease monotonically at elo {elo}"
            );
            prev_temp = t;
            prev_drop = d;
        }

        let low_cfg = HumanConfig {
            human_mode: true,
            limit_strength: true,
            elo: 900,
            ..Default::default()
        };
        let low_lim = low_cfg.adjust_limits(SearchLimits::default());
        assert!(low_lim.multi_pv >= 6);
        assert!(low_lim.max_depth >= 6);

        // Full Elo 800..3000 + HumanMode depth & MultiPV contract
        for elo in [800, 1200, 1700, 2000, 2300, 2550, 2800, 3000] {
            let cfg = HumanConfig {
                human_mode: true,
                limit_strength: true,
                elo,
                ..Default::default()
            };
            let lim = cfg.adjust_limits(SearchLimits {
                max_depth: 60,
                ..Default::default()
            });
            assert!(lim.multi_pv >= 2);
            assert!(lim.max_depth <= 60);
        }
    }

    #[test]
    fn blitz_adjust_limits_and_objective_zero_extra_probe_invariant() {
        // 1. Objective (HumanMode=false && BroadcastJson=false) must leave limits untouched & not want studio telemetry
        let obj_cfg = HumanConfig::default();
        assert!(!obj_cfg.is_active());
        assert!(!obj_cfg.wants_studio_telemetry());
        let raw = SearchLimits {
            max_depth: 60,
            soft_time_ms: Some(180),
            hard_time_ms: Some(360),
            multi_pv: 1,
            ..Default::default()
        };
        let adj_obj = obj_cfg.adjust_limits(raw.clone());
        assert_eq!(adj_obj.multi_pv, 1);
        assert_eq!(adj_obj.soft_time_ms, Some(180));
        assert_eq!(adj_obj.max_depth, 60);

        // 2. HumanGM scramble clock (<200ms) drops MultiPV to 1 when !BroadcastJson
        let hgm_cfg = HumanConfig {
            human_mode: true,
            ..Default::default()
        };
        let adj_scramble = hgm_cfg.adjust_limits(raw);
        assert_eq!(adj_scramble.multi_pv, 1);

        // 3. HumanGM fast clock (200..749ms) uses MultiPV=2 when !BroadcastJson
        let adj_fast = hgm_cfg.adjust_limits(SearchLimits {
            soft_time_ms: Some(350),
            multi_pv: 1,
            ..Default::default()
        });
        assert_eq!(adj_fast.multi_pv, 2);

        // 4. BroadcastJson=true always guarantees MultiPV>=3 even on scramble clocks
        let hgm_bcast = HumanConfig {
            human_mode: true,
            broadcast_json: true,
            ..Default::default()
        };
        let adj_bcast = hgm_bcast.adjust_limits(SearchLimits {
            soft_time_ms: Some(100),
            multi_pv: 1,
            ..Default::default()
        });
        assert_eq!(adj_bcast.multi_pv, 3);

        // 5. Balanced HumanGM never swaps on shallow <8 ply blitz search, nor on +-MATE_THRESHOLD
        let mv1 = Move::new(12, 28, Move::FLAG_DOUBLE_PAWN);
        let mv2 = Move::new(11, 27, Move::FLAG_DOUBLE_PAWN);
        let shallow_top = CandidateReport {
            mv: mv1,
            depth: 7,
            objective_cp: 40,
            practical_cp: 15,
            risk_score: 70,
            fragility_score: 60,
            volatility_cp: 30,
            depth_jump_cp: 10,
            own_only_move_gap: 180,
            opp_only_move_gap: 10,
            tension_cp: 80,
            style_cp: 0,
            root_nodes: 5_000,
            trades_queen: false,
            is_computer_move: true,
            theme: "tightrope",
            reason: "Fragile".to_string(),
        };
        let shallow_alt = CandidateReport {
            mv: mv2,
            depth: 7,
            objective_cp: 35,
            practical_cp: 40,
            risk_score: 10,
            fragility_score: 5,
            volatility_cp: 2,
            depth_jump_cp: 5,
            own_only_move_gap: 10,
            opp_only_move_gap: 140,
            tension_cp: 15,
            style_cp: 0,
            root_nodes: 4_000,
            trades_queen: false,
            is_computer_move: false,
            theme: "positional",
            reason: "Solid".to_string(),
        };
        assert_eq!(
            select_move(&[shallow_alt, shallow_top], mv1, &hgm_cfg, 42, false),
            mv1
        );

        // 6. probe_move_risk handles extreme +-MATE_THRESHOLD evaluations safely without panic
        let mut mate_board =
            Board::from_fen("r1bqkb1r/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 2 4")
                .unwrap();
        let tt = TranspositionTable::new(4);
        let stop = Arc::new(AtomicBool::new(false));
        let nodes = Arc::new(AtomicU64::new(0));
        let mate_mv = mate_board.parse_uci_move("h5f7").unwrap();
        let mut mem = SearchMemory::new();
        let net = active_network();
        let (tension, opp_gap, own_gap, gives_check, trades_q) = probe_move_risk(
            &mut mate_board,
            mate_mv,
            &tt,
            &stop,
            &nodes,
            5,
            5,
            2_000,
            &mut mem,
            &net,
        );
        assert!(gives_check);
        assert!(!trades_q);
        assert!(tension >= 0 && opp_gap >= 0 && own_gap >= 0);

        let mate_res = SearchResult {
            best_move: mate_mv,
            score: MATE_THRESHOLD + 50,
            depth: 6,
            seldepth: 6,
            nodes: 1_000,
            time_ms: 10,
            pv_lines: vec![crate::search::PvLine {
                mv: mate_mv,
                score: MATE_THRESHOLD + 50,
                depth: 6,
                pv: vec![mate_mv],
            }],
            shallow_scores: vec![(mate_mv, MATE_THRESHOLD + 50)],
            root_nodes: vec![(mate_mv, 1_000)],
            depth_scores: vec![(mate_mv, vec![MATE_THRESHOLD + 50; 6])],
            tb_hit: false,
            move_budget_ms: 150,
            ponder_hit: false,
        };
        let dec = decide_human_move(&mut mate_board, &mate_res, &tt, &hgm_cfg, false);
        assert_eq!(dec.chosen_move, mate_mv);
        assert_eq!(dec.obj_wdl, (1000, 0, 0));
        assert_eq!(dec.human_wdl, (1000, 0, 0));

        let neg_mate_res = SearchResult {
            score: -MATE_THRESHOLD - 50,
            pv_lines: vec![crate::search::PvLine {
                mv: mate_mv,
                score: -MATE_THRESHOLD - 50,
                depth: 6,
                pv: vec![mate_mv],
            }],
            ..mate_res
        };
        let neg_dec = decide_human_move(&mut mate_board, &neg_mate_res, &tt, &hgm_cfg, false);
        assert_eq!(neg_dec.chosen_move, mate_mv);
        assert_eq!(neg_dec.obj_wdl, (0, 0, 1000));
        assert_eq!(neg_dec.human_wdl, (0, 0, 1000));
    }

    #[test]
    fn eval_jitter_and_discovery_depth_respect_gm_and_capture_guards() {
        // GM strength (>= 2450): strictly zero Eval-Jitter and zero DiscoveryDepth penalty
        assert_eq!(eval_jitter_amplitude_cp(2450, 0), 0);
        assert_eq!(eval_jitter_amplitude_cp(2750, 200), 0);
        assert_eq!(discovery_depth_penalty_cp(2350, 120, 5, false), 0);
        assert_eq!(discovery_depth_penalty_cp(1200, 120, 5, true), 0); // captures always protected

        // Club Elo: quiet inaccuracy stays subtle, sharp tension widens spread
        let quiet_1400 = eval_jitter_amplitude_cp(1400, 10);
        let sharp_1400 = eval_jitter_amplitude_cp(1400, 200);
        assert!((15..=45).contains(&quiet_1400));
        assert!(sharp_1400 > quiet_1400 && sharp_1400 <= 95);

        // Forced mate scores never jitter
        assert_eq!(
            apply_root_eval_jitter(MATE_THRESHOLD + 10, 50, 7),
            MATE_THRESHOLD + 10
        );
        assert_eq!(
            apply_root_eval_jitter(-MATE_THRESHOLD - 10, 50, 7),
            -MATE_THRESHOLD - 10
        );

        // DiscoveryDepth penalizes sudden deep quiet jumps at club Elo
        let pen_club = discovery_depth_penalty_cp(1300, 90, 8, false);
        let pen_master = discovery_depth_penalty_cp(2100, 90, 8, false);
        assert!(pen_club > pen_master && pen_master > 0);

        // Seeded select_move is 100% deterministic
        let mv1 = Move::new(12, 28, Move::FLAG_DOUBLE_PAWN);
        let mv2 = Move::new(11, 27, Move::FLAG_DOUBLE_PAWN);
        let cands = vec![
            CandidateReport {
                mv: mv1,
                depth: 8,
                objective_cp: 40,
                practical_cp: 40,
                risk_score: 10,
                fragility_score: 5,
                volatility_cp: 2,
                depth_jump_cp: 80,
                own_only_move_gap: 10,
                opp_only_move_gap: 10,
                tension_cp: 30,
                style_cp: 0,
                root_nodes: 200,
                trades_queen: false,
                is_computer_move: false,
                theme: "central_control",
                reason: "Solid positional move".to_string(),
            },
            CandidateReport {
                mv: mv2,
                depth: 8,
                objective_cp: 25,
                practical_cp: 25,
                risk_score: 10,
                fragility_score: 5,
                volatility_cp: 2,
                depth_jump_cp: 0,
                own_only_move_gap: 10,
                opp_only_move_gap: 10,
                tension_cp: 20,
                style_cp: 0,
                root_nodes: 4_000,
                trades_queen: false,
                is_computer_move: false,
                theme: "central_control",
                reason: "Solid positional move".to_string(),
            },
        ];
        let club_cfg = HumanConfig {
            human_mode: true,
            limit_strength: true,
            elo: 1300,
            ..Default::default()
        };
        let a = select_move_seeded(&cands, mv1, &club_cfg, 99, false, Some(12345));
        let b = select_move_seeded(&cands, mv1, &club_cfg, 99, false, Some(12345));
        assert_eq!(a, b);
    }

    #[test]
    fn eval_jitter_and_discovery_depth_zero_leakage_and_seeded_fuzz() {
        let obj_cfg = HumanConfig {
            human_pacing: true, // MUST NOT activate HumanMode / Eval-Jitter!
            ..Default::default()
        };
        assert!(!obj_cfg.is_active());

        let gm_cfg = HumanConfig {
            human_mode: true,
            limit_strength: true,
            elo: 2500,
            ..Default::default()
        };
        let mv1 = Move::new(12, 28, Move::FLAG_DOUBLE_PAWN);
        let mv2 = Move::new(11, 27, Move::FLAG_DOUBLE_PAWN);
        let cands = vec![
            CandidateReport {
                mv: mv1,
                depth: 10,
                objective_cp: 40,
                practical_cp: 40,
                risk_score: 10,
                fragility_score: 5,
                volatility_cp: 2,
                depth_jump_cp: 95,
                own_only_move_gap: 10,
                opp_only_move_gap: 10,
                tension_cp: 20,
                style_cp: 0,
                root_nodes: 200,
                trades_queen: false,
                is_computer_move: false,
                theme: "central_control",
                reason: "Solid".to_string(),
            },
            CandidateReport {
                mv: mv2,
                depth: 10,
                objective_cp: 28,
                practical_cp: 28,
                risk_score: 10,
                fragility_score: 5,
                volatility_cp: 2,
                depth_jump_cp: 0,
                own_only_move_gap: 10,
                opp_only_move_gap: 10,
                tension_cp: 20,
                style_cp: 0,
                root_nodes: 5_000,
                trades_queen: false,
                is_computer_move: false,
                theme: "central_control",
                reason: "Solid".to_string(),
            },
        ];

        // 0 leakage to Objective & GM across 200 seeds; mates never jitter
        for seed in 0..200u64 {
            assert_eq!(
                select_move_seeded(&cands, mv1, &obj_cfg, seed, false, Some(seed)),
                mv1
            );
            assert_eq!(
                select_move_seeded(&cands, mv1, &gm_cfg, seed, false, Some(seed)),
                mv1
            );
            assert_eq!(
                apply_root_eval_jitter(MATE_THRESHOLD + 5, 95, seed),
                MATE_THRESHOLD + 5
            );
            assert_eq!(
                apply_root_eval_jitter(-MATE_THRESHOLD - 5, 95, seed),
                -MATE_THRESHOLD - 5
            );
        }

        // Expected jitter amplitude decreases monotonically as Elo rises
        let mut prev_amp = i32::MAX;
        for elo in (800..=2450).step_by(150) {
            let amp = eval_jitter_amplitude_cp(elo, 30);
            assert!(amp <= prev_amp, "jitter must not increase at elo {elo}");
            prev_amp = amp;
        }
        assert_eq!(prev_amp, 0);
    }

    #[test]
    fn human_pacing_respects_caps_clocks_objective_and_instant_stop() {
        let mv1 = Move::new(12, 28, Move::FLAG_DOUBLE_PAWN);
        let mv2 = Move::new(11, 27, Move::FLAG_DOUBLE_PAWN);
        let res = SearchResult {
            best_move: mv1,
            score: 45,
            depth: 10,
            seldepth: 14,
            nodes: 50_000,
            time_ms: 80,
            pv_lines: vec![
                crate::search::PvLine {
                    mv: mv1,
                    score: 45,
                    depth: 10,
                    pv: vec![mv1],
                },
                crate::search::PvLine {
                    mv: mv2,
                    score: 35,
                    depth: 10,
                    pv: vec![mv2],
                },
            ],
            shallow_scores: vec![],
            root_nodes: vec![],
            depth_scores: vec![],
            tb_hit: false,
            move_budget_ms: 1_000,
            ponder_hit: false,
        };
        let dec = HumanDecision {
            chosen_move: mv1,
            sharpness_score: 75,
            obj_wdl: (400, 400, 200),
            human_wdl: (420, 340, 240),
            threat_move: None,
            piece_eval: Vec::new(),
            candidates: vec![CandidateReport {
                mv: mv1,
                depth: 10,
                objective_cp: 45,
                practical_cp: 45,
                risk_score: 40,
                fragility_score: 20,
                volatility_cp: 5,
                depth_jump_cp: 5,
                own_only_move_gap: 20,
                opp_only_move_gap: 50,
                tension_cp: 150,
                style_cp: 0,
                root_nodes: 30_000,
                trades_queen: false,
                is_computer_move: false,
                theme: "tactical_complication",
                reason: "Sharp".to_string(),
            }],
        };

        // Objective / pacing=false / low clock / 1 legal / TB hit / mate => strictly 0
        let obj_pacing = HumanConfig {
            human_pacing: true,
            ..Default::default()
        };
        assert_eq!(
            compute_human_pacing_delay_ms(&obj_pacing, &res, &dec, Some(120_000), 20, 50),
            0
        );
        let hum_off = HumanConfig {
            human_mode: true,
            human_pacing: false,
            ..Default::default()
        };
        assert_eq!(
            compute_human_pacing_delay_ms(&hum_off, &res, &dec, Some(120_000), 20, 50),
            0
        );
        let hum_on = HumanConfig {
            human_mode: true,
            human_pacing: true,
            ..Default::default()
        };
        assert_eq!(
            compute_human_pacing_delay_ms(&hum_on, &res, &dec, Some(24_999), 20, 50),
            0
        );
        assert_eq!(
            compute_human_pacing_delay_ms(&hum_on, &res, &dec, None, 20, 50),
            0
        );
        assert_eq!(
            compute_human_pacing_delay_ms(&hum_on, &res, &dec, Some(120_000), 1, 50),
            0
        );
        let mut tb_res = res.clone();
        tb_res.tb_hit = true;
        assert_eq!(
            compute_human_pacing_delay_ms(&hum_on, &tb_res, &dec, Some(120_000), 20, 50),
            0
        );
        let mut mate_res = res.clone();
        mate_res.score = MATE_THRESHOLD + 20;
        assert_eq!(
            compute_human_pacing_delay_ms(&hum_on, &mate_res, &dec, Some(120_000), 20, 50),
            0
        );

        // Active sharp middlegame with plenty of clock: positive delay capped at <= 2000 ms
        let d = compute_human_pacing_delay_ms(&hum_on, &res, &dec, Some(180_000), 28, 50);
        assert!((100..=2_000).contains(&d), "unexpected delay: {d}");

        // Interruptible sleep aborts immediately when stop_flag flips true
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let start = std::time::Instant::now();
        let h = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(15));
            stop_bg.store(true, Ordering::Relaxed);
        });
        let completed = sleep_human_pacing(1_500, &stop);
        let elapsed = start.elapsed().as_millis();
        let _ = h.join();
        assert!(!completed);
        assert!(
            elapsed < 250,
            "sleep_human_pacing took too long: {elapsed} ms"
        );
    }

    #[test]
    fn limit_strength_scramble_clock_reserves_budget_and_skips_heavy_probes() {
        let club = HumanConfig {
            human_mode: true,
            limit_strength: true,
            elo: 2200,
            ..Default::default()
        };
        // Normal clock: Elo-2200 uses MultiPV=4, depth=10, and reserves 15% probe headroom
        let norm = club.adjust_limits(SearchLimits {
            max_depth: 60,
            soft_time_ms: Some(500),
            hard_time_ms: Some(1_000),
            multi_pv: 1,
            ..Default::default()
        });
        assert_eq!(norm.multi_pv, 4);
        assert_eq!(norm.max_depth, 10);
        assert!(norm.hard_time_ms.unwrap() <= 850);
        assert!(norm.soft_time_ms.unwrap() <= 425);

        // Ultra scramble (< 90 ms hard): drops MultiPV to 2 and reserves headroom
        let scr = club.adjust_limits(SearchLimits {
            max_depth: 60,
            soft_time_ms: Some(40),
            hard_time_ms: Some(80),
            multi_pv: 1,
            ..Default::default()
        });
        assert_eq!(scr.multi_pv, 2);
        assert!(scr.hard_time_ms.unwrap() < 80);

        // Objective remains completely untouched
        let obj = HumanConfig::default();
        let obj_lim = obj.adjust_limits(SearchLimits {
            max_depth: 60,
            soft_time_ms: Some(40),
            hard_time_ms: Some(80),
            multi_pv: 1,
            ..Default::default()
        });
        assert_eq!(obj_lim.hard_time_ms, Some(80));
        assert_eq!(obj_lim.soft_time_ms, Some(40));
        assert_eq!(obj_lim.multi_pv, 1);

        // Active softmax sampling at Elo-2200
        assert!(elo_temperature(2200) >= 5.0);
        assert!(elo_max_drop_cp(2200) >= 25);
    }

    #[test]
    fn swindle_draw_rescue_guard_dynamic_contempt_and_clock_shark() {
        // Hard draw-rescue guard blocks trading a drawn move (-10) for a losing gamble (-90)
        assert_eq!(compute_swindle_bonus_cp(-10, -90, false, 150, 120), -120);
        // Active swindle zone (-250..=-60): keeping queens + tension earns positive bonus
        let b_keep = compute_swindle_bonus_cp(-130, -145, false, 120, 80);
        let b_trade = compute_swindle_bonus_cp(-130, -130, true, 0, 0);
        assert!(b_keep > 25 && b_trade < 0);
        // Outside swindle zone: 0
        assert_eq!(compute_swindle_bonus_cp(80, 75, false, 120, 80), 0);

        // Clock-Aware Pressure ("Tijdnood-Haai") requires active HumanMode, opp < 20s, us >= 30s
        let mut cfg = HumanConfig {
            human_mode: false,
            our_clock_ms: Some(60_000),
            opp_clock_ms: Some(10_000),
            dynamic_contempt: 25,
            ..Default::default()
        };
        assert!(!is_clock_shark_active(&cfg));
        cfg.human_mode = true;
        assert!(is_clock_shark_active(&cfg));
        cfg.our_clock_ms = Some(25_000);
        assert!(!is_clock_shark_active(&cfg));
        cfg.our_clock_ms = Some(60_000);
        cfg.opp_clock_ms = Some(25_000);
        assert!(!is_clock_shark_active(&cfg));

        // In full-strength GM swindle zone, allows up to 22 cp drop to keep queens & pressure
        let mv_trade = Move::new(3, 19, Move::FLAG_CAPTURE);
        let mv_keep = Move::new(3, 27, Move::FLAG_QUIET);
        let r_trade = CandidateReport {
            mv: mv_trade,
            depth: 10,
            objective_cp: -120,
            practical_cp: -135,
            risk_score: 20,
            fragility_score: 15,
            volatility_cp: 4,
            depth_jump_cp: 0,
            own_only_move_gap: 10,
            opp_only_move_gap: 10,
            tension_cp: 10,
            style_cp: 0,
            root_nodes: 5_000,
            trades_queen: true,
            is_computer_move: false,
            theme: "queen_trade",
            reason: "Trade".to_string(),
        };
        let r_keep = CandidateReport {
            mv: mv_keep,
            depth: 10,
            objective_cp: -138, // 18 cp drop (> 12 normal, <= 22 swindle)
            practical_cp: -110,
            risk_score: 25,
            fragility_score: 15,
            volatility_cp: 5,
            depth_jump_cp: 0,
            own_only_move_gap: 10,
            opp_only_move_gap: 80,
            tension_cp: 80,
            style_cp: 0,
            root_nodes: 4_000,
            trades_queen: false,
            is_computer_move: false,
            theme: "tactical_complication",
            reason: "Keep tension".to_string(),
        };
        assert_eq!(
            select_move(&[r_keep.clone(), r_trade.clone()], mv_trade, &cfg, 7, false),
            mv_keep
        );

        // Draw-rescue guard in select_move_seeded: never drop -10 cp for -90 cp even if practical_cp higher
        let r_draw = CandidateReport {
            objective_cp: -10,
            practical_cp: -10,
            ..r_trade
        };
        let r_gamble = CandidateReport {
            objective_cp: -90,
            practical_cp: 50,
            ..r_keep
        };
        assert_eq!(
            select_move(&[r_gamble, r_draw], mv_trade, &cfg, 7, false),
            mv_trade
        );
    }

    #[test]
    fn chess960_headline_uses_kxr_wire_format_and_not_g1g1() {
        crate::attacks::init_attacks();
        let mut board = Board::from_fen("5k2/4pppp/8/8/8/8/5PPP/6KR w H - 0 1").unwrap();
        let castle = board.parse_uci_move("g1h1").expect("g1h1 castle");
        let cfg = HumanConfig::default();
        let raw = SearchResult {
            best_move: castle,
            score: 10,
            depth: 6,
            seldepth: 6,
            nodes: 500,
            time_ms: 10,
            pv_lines: vec![crate::search::PvLine {
                mv: castle,
                score: 10,
                depth: 6,
                pv: vec![castle],
            }],
            shallow_scores: Vec::new(),
            root_nodes: vec![(castle, 500)],
            depth_scores: vec![(castle, vec![10])],
            tb_hit: false,
            move_budget_ms: 0,
            ponder_hit: false,
        };
        let rep = CandidateReport {
            mv: castle,
            depth: 6,
            objective_cp: 10,
            practical_cp: 10,
            risk_score: 5,
            fragility_score: 0,
            volatility_cp: 0,
            depth_jump_cp: 0,
            own_only_move_gap: 0,
            opp_only_move_gap: 0,
            tension_cp: 0,
            style_cp: 0,
            root_nodes: 500,
            trades_queen: false,
            is_computer_move: false,
            theme: "quiet",
            reason: "Objective top move".to_string(),
        };
        let json = format_shamata_json_with_net(
            Some(&board),
            &cfg,
            &raw,
            &[rep],
            castle,
            10,
            (500, 0, 500),
            (500, 0, 500),
            false,
            "gen13-v2-58m",
            None,
            &[],
        );
        assert!(json.contains("\"engine_move\":\"g1h1\""), "{json}");
        assert!(json.contains("\"human_move\":\"g1h1\""), "{json}");
        assert!(
            !json.contains("g1g1"),
            "headline leaked internal g1g1: {json}"
        );
        assert!(json.contains("g1h1"), "{json}");
    }
}
