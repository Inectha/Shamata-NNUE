//! Non-blocking Universal Chess Interface (UCI) protocol handler for Shamata
//! with Multi-Core Lazy SMP (`Threads`), instant `stop`, `UCI_ShowWDL`,
//! live `go infinite` broadcast updates, and `BroadcastJson` telemetry.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::board::Board;
use crate::book::probe_book_move_styled;
use crate::human::{
    compute_objective_wdl_with_material, decide_human_move, decide_human_move_fast_stop,
    HumanConfig, HumanDecision,
};
use crate::movegen::perft;
use crate::search::{
    run_parallel_search, PvLine, SearchLimits, SearchPool, SearchResult, MAX_DEPTH,
};
use crate::syzygy::SyzygyTablebase;
use crate::tt::TranspositionTable;
use crate::types::{Color, Move};

#[derive(Clone, Debug)]
pub struct EngineOptions {
    pub hash_mb: usize,
    pub threads: usize,
    pub multi_pv: usize,
    pub own_book: bool,
    pub book_file: String,
    pub syzygy_path: String,
    pub eval_file: String,
    pub telemetry_log: String,
    pub move_overhead_ms: u64,
    pub chess960: bool,
    pub human: HumanConfig,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            hash_mb: 64,
            threads: 1,
            multi_pv: 1,
            own_book: false,
            book_file: "books/gm2001.bin".to_string(),
            syzygy_path: "syzygy".to_string(),
            eval_file: "<embedded>".to_string(),
            telemetry_log: String::new(),
            move_overhead_ms: 30,
            chess960: false,
            human: HumanConfig::default(),
        }
    }
}

fn stop_and_join(
    stop_flag: &Arc<AtomicBool>,
    abort_silent: &Arc<AtomicBool>,
    handle: &mut Option<JoinHandle<()>>,
    silent: bool,
) {
    if let Some(h) = handle.take() {
        abort_silent.store(silent, Ordering::Relaxed);
        stop_flag.store(true, Ordering::Relaxed);
        let _ = h.join();
    }
}

fn wait_for_join(handle: &mut Option<JoinHandle<()>>) {
    if let Some(h) = handle.take() {
        let _ = h.join();
    }
}

/// Builds a synthetic `SearchResult` for an immediate root Syzygy TB hit so Studio
/// `SHAMATA_JSON` telemetry (`tb_hit: true`, WDL, move) stays accurate without a search.
fn build_root_tb_search_result(tb_mv: Move, tb_score: i32) -> SearchResult {
    SearchResult {
        best_move: tb_mv,
        score: tb_score,
        depth: 1,
        seldepth: 1,
        nodes: 1,
        time_ms: 1,
        pv_lines: vec![PvLine {
            mv: tb_mv,
            score: tb_score,
            depth: 1,
            pv: vec![tb_mv],
        }],
        shallow_scores: vec![(tb_mv, tb_score)],
        root_nodes: vec![(tb_mv, 1)],
        depth_scores: vec![(tb_mv, vec![tb_score])],
        tb_hit: true,
        move_budget_ms: 0,
        ponder_hit: false,
    }
}

/// Resolves the final UCI `bestmove` and runs Studio / `SHAMATA_JSON` telemetry when active.
/// When `HumanMode = false` (`!human_cfg.is_active()`) and `BroadcastJson = true`, emits the full
/// Studio analysis & `SHAMATA_JSON` while keeping `bestmove` strictly equal to `result.best_move`.
pub fn resolve_post_search_move(
    search_board: &Board,
    result: &SearchResult,
    tt: &TranspositionTable,
    human_cfg: &HumanConfig,
) -> (Move, Option<HumanDecision>) {
    if human_cfg.is_active() {
        let mut eval_board = search_board.clone();
        let decision = decide_human_move(&mut eval_board, result, tt, human_cfg, false);
        let chosen = decision.chosen_move;
        (chosen, Some(decision))
    } else if human_cfg.wants_studio_telemetry() {
        let mut eval_board = search_board.clone();
        let decision = decide_human_move(&mut eval_board, result, tt, human_cfg, false);
        (result.best_move, Some(decision))
    } else {
        (result.best_move, None)
    }
}

/// Fast post-`stop` variant: skips heavy risk/threat probes so `bestmove` returns promptly
/// while still emitting final `live: false` `SHAMATA_JSON` (with `< 40 us` `piece_eval`) when requested.
pub fn resolve_post_search_move_fast(
    search_board: &Board,
    result: &SearchResult,
    tt: &TranspositionTable,
    human_cfg: &HumanConfig,
) -> (Move, Option<HumanDecision>) {
    if human_cfg.is_active() {
        let mut eval_board = search_board.clone();
        let decision = decide_human_move_fast_stop(&mut eval_board, result, tt, human_cfg);
        (decision.chosen_move, Some(decision))
    } else if human_cfg.wants_studio_telemetry() {
        let mut eval_board = search_board.clone();
        let decision = decide_human_move_fast_stop(&mut eval_board, result, tt, human_cfg);
        (result.best_move, Some(decision))
    } else {
        (result.best_move, None)
    }
}

fn resolve_resource_path(raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.exists() || p.is_absolute() {
        return p;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(raw);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    p
}

fn resolve_telemetry_log_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || std::env::var_os("SHAMATA_NO_LOG").is_some() {
        return None;
    }
    let p = PathBuf::from(trimmed);
    if p.is_absolute() || PathBuf::from("data").exists() {
        return Some(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return Some(dir.join(p));
        }
    }
    Some(p)
}

const MAX_UCI_TELEMETRY_BYTES: u64 = 10 * 1024 * 1024;

fn rotate_telemetry_log_if_needed(path: &std::path::Path, max_bytes: u64) {
    let Ok(meta) = fs::metadata(path) else { return };
    if meta.len() < max_bytes {
        return;
    }
    let mut rotated = path.as_os_str().to_os_string();
    rotated.push(".1");
    let rotated_path = PathBuf::from(rotated);
    let _ = fs::remove_file(&rotated_path);
    let _ = fs::rename(path, &rotated_path);
}

fn append_uci_telemetry(
    log_path: Option<&PathBuf>,
    board: &Board,
    result: &SearchResult,
    final_move: Move,
    human_cfg: &HumanConfig,
    think_ms: u64,
) {
    let Some(path) = log_path else { return };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    rotate_telemetry_log_if_needed(path, MAX_UCI_TELEMETRY_BYTES);
    let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let ts_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let fen = board.to_fen();
    let uci = board.move_to_uci(final_move);
    let best_uci = board.move_to_uci(result.best_move);
    let pid = std::process::id();
    // Format into a single buffer so concurrent UCI processes write each line in one OS append.
    let line = format!(
        "{{\"event\":\"move\",\"ts_unix\":{ts_unix},\"game_id\":\"uci-{pid}\",\"fullmove\":{},\"fen\":\"{fen}\",\"uci\":\"{uci}\",\"best_uci\":\"{best_uci}\",\"eval_cp\":{},\"depth\":{},\"nodes\":{},\"think_ms\":{},\"human_mode\":{},\"style\":\"{}\"}}\n",
        board.fullmove,
        result.score,
        result.depth,
        result.nodes,
        think_ms,
        human_cfg.human_mode,
        human_cfg.style
    );
    let _ = f.write_all(line.as_bytes());
}

pub fn run_uci_loop() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut board = Board::startpos();
    let mut options = EngineOptions::default();
    let mut tt = Arc::new(TranspositionTable::new(options.hash_mb));
    let pool = Arc::new(Mutex::new(SearchPool::new(options.threads)));
    let mut tb: Option<Arc<SyzygyTablebase>> =
        SyzygyTablebase::load_dir(&resolve_resource_path(&options.syzygy_path).to_string_lossy())
            .ok()
            .map(Arc::new);
    let stop_flag = Arc::new(AtomicBool::new(false));
    let abort_silent = Arc::new(AtomicBool::new(false));
    let ponder_flag = Arc::new(AtomicBool::new(false));
    let ponder_budget = Arc::new((AtomicU64::new(0), AtomicU64::new(0)));
    let mut search_handle: Option<JoinHandle<()>> = None;

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let cmd = raw.trim_start_matches('\u{feff}').trim();
        if cmd.is_empty() {
            continue;
        }

        let mut tokens = cmd.split_whitespace();
        let Some(first) = tokens.next() else { continue };

        match first {
            "uci" => {
                println!(concat!("id name Shamata NNUE ", env!("CARGO_PKG_VERSION")));
                println!("id author Shamata Project");
                println!("option name Hash type spin default 64 min 1 max 16384");
                println!("option name Clear Hash type button");
                println!("option name Threads type spin default 1 min 1 max 64");
                println!("option name MultiPV type spin default 1 min 1 max 10");
                println!("option name Ponder type check default true");
                println!("option name EvalFile type string default <embedded>");
                println!("option name OwnBook type check default false");
                println!("option name BookFile type string default books/gm2001.bin");
                println!("option name SyzygyPath type string default syzygy");
                println!("option name TelemetryLog type string default <empty>");
                println!("option name UCI_ShowWDL type check default false");
                println!("option name UCI_LimitStrength type check default false");
                println!("option name UCI_Elo type spin default 2000 min 800 max 3400");
                println!("option name HumanMode type check default false");
                println!("option name BroadcastJson type check default false");
                println!(
                    "option name Style type combo default Balanced var Balanced var Attack var Defense var Practical"
                );
                println!(
                    "option name SparringFocus type combo default Normal var Normal var TestDefense var TestEndgame var TestTactics"
                );
                println!("option name TimePressure type spin default 0 min 0 max 100");
                println!("option name DynamicContempt type spin default 0 min -100 max 100");
                println!("option name HumanPacing type check default false");
                println!("option name MoveOverhead type spin default 30 min 0 max 5000");
                println!("option name UCI_Chess960 type check default false");
                #[cfg(feature = "spsa")]
                {
                    println!("option name SpsaRfpMult type spin default 55 min 40 max 110");
                    println!("option name SpsaRfpImp type spin default 21 min 5 max 40");
                    println!("option name SpsaRazorMult type spin default 178 min 120 max 330");
                    println!("option name SpsaFutilityMult type spin default 90 min 60 max 160");
                    println!("option name SpsaProbcutMargin type spin default 171 min 120 max 270");
                    println!("option name SpsaLmrBase type spin default 58 min 35 max 80");
                    println!("option name SpsaLmrDiv type spin default 254 min 190 max 310");
                    println!("option name SpsaHistLmrDiv type spin default 839 min 500 max 1200");
                    println!("option name SpsaNmpEvalDiv type spin default 220 min 140 max 320");
                    println!("option name SpsaLmpBase type spin default 3 min 2 max 6");
                    println!(
                        "option name SpsaHistPruneMult type spin default 5500 min 3000 max 8500"
                    );
                    println!("option name SpsaCapSeeMult type spin default 90 min 50 max 140");
                    println!("option name SpsaSeMarginMult type spin default 200 min 120 max 300");
                    println!(
                        "option name SpsaDoubleExtMargin type spin default 180 min 100 max 280"
                    );
                    println!("option name SpsaTtPvLmrBonus type spin default 512 min 128 max 896");
                    println!("option name SpsaAspDelta type spin default 25 min 12 max 45");
                    println!("option name SpsaHistBonusMult type spin default 16 min 10 max 26");
                    println!(
                        "option name SpsaHistBonusMax type spin default 2048 min 1200 max 3000"
                    );
                    println!("option name SpsaCorrWeightMax type spin default 64 min 32 max 112");
                    println!("option name SpsaTmInstabPct type spin default 150 min 125 max 185");
                }
                let net = crate::nnue::active_network();
                println!(
                    "info string Shamata Capabilities schema_version=2 eval_net={} simd={} chess960=true",
                    net.name,
                    crate::nnue::active_simd_tier()
                );
                println!("uciok");
            }
            "isready" => {
                println!("readyok");
            }
            "stop" => {
                ponder_flag.store(false, Ordering::Relaxed);
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, false);
            }
            "ponderhit" => {
                // Parse optional clock refresh tokens (`ponderhit wtime ... btime ... movestogo ...`) before releasing ponder.
                let mut wt: Option<u64> = None;
                let mut bt: Option<u64> = None;
                let mut wi: u64 = 0;
                let mut bi: u64 = 0;
                let mut mtg: Option<u64> = None;
                while let Some(tok) = tokens.next() {
                    match tok {
                        "wtime" => {
                            wt = tokens
                                .next()
                                .and_then(|s| s.parse::<i64>().ok())
                                .map(|v| v.max(0) as u64)
                        }
                        "btime" => {
                            bt = tokens
                                .next()
                                .and_then(|s| s.parse::<i64>().ok())
                                .map(|v| v.max(0) as u64)
                        }
                        "winc" => wi = tokens.next().and_then(|s| s.parse().ok()).unwrap_or(0),
                        "binc" => bi = tokens.next().and_then(|s| s.parse().ok()).unwrap_or(0),
                        "movestogo" => mtg = tokens.next().and_then(|s| s.parse().ok()),
                        _ => {}
                    }
                }
                let (our_t, opp_t, our_i) = match board.side {
                    Color::White => (wt, bt, wi),
                    Color::Black => (bt, wt, bi),
                };
                if let Some(t) = our_t {
                    let b = compute_move_budget(
                        t,
                        opp_t,
                        our_i,
                        options.move_overhead_ms,
                        mtg,
                        board.fullmove,
                    );
                    let raw_lim = SearchLimits {
                        max_depth: MAX_DEPTH,
                        soft_time_ms: Some(b.soft_ms),
                        hard_time_ms: Some(b.hard_ms),
                        max_nodes: None,
                        multi_pv: options.multi_pv,
                        emit_info: true,
                        show_wdl: options.human.show_wdl,
                        live_broadcast: false,
                        ponder: None,
                        ponder_budget: None,
                    };
                    let adj = options.human.adjust_limits(raw_lim);
                    let hard_raw = adj.hard_time_ms.unwrap_or(b.hard_ms).max(2);
                    let soft =
                        (adj.soft_time_ms.unwrap_or(b.soft_ms) * 85 / 100).clamp(2, hard_raw);
                    let hard = hard_raw.max(soft);
                    ponder_budget.0.store(soft, Ordering::Relaxed);
                    ponder_budget.1.store(hard, Ordering::Relaxed);
                }
                ponder_flag.store(false, Ordering::Release);
            }
            "ucinewgame" => {
                ponder_flag.store(false, Ordering::Relaxed);
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                tt.clear();
                if let Ok(mut p) = pool.lock() {
                    p.clear();
                }
                board = Board::startpos();
                board.chess960 = options.chess960;
            }
            "setoption" => {
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                if parse_setoption_is_clear_hash(cmd) {
                    tt.clear();
                    if let Ok(mut p) = pool.lock() {
                        p.clear();
                    }
                    continue;
                }
                let prev_hash = options.hash_mb;
                let prev_threads = options.threads;
                let prev_syzygy = options.syzygy_path.clone();
                let prev_eval_file = options.eval_file.clone();
                parse_setoption(cmd, &mut options);
                board.chess960 = options.chess960;
                if options.hash_mb != prev_hash {
                    tt = Arc::new(TranspositionTable::new(options.hash_mb));
                }
                if options.threads != prev_threads {
                    if let Ok(mut p) = pool.lock() {
                        p.set_threads(options.threads);
                    }
                }
                if options.syzygy_path != prev_syzygy {
                    tb = if options.syzygy_path.is_empty() {
                        None
                    } else {
                        match SyzygyTablebase::load_dir(
                            &resolve_resource_path(&options.syzygy_path).to_string_lossy(),
                        ) {
                            Ok(loaded) => {
                                println!(
                                    "info string Shamata Syzygy TB loaded (max {} pieces): {}",
                                    loaded.max_pieces(),
                                    options.syzygy_path
                                );
                                Some(Arc::new(loaded))
                            }
                            Err(err) => {
                                println!("info string Shamata SyzygyPath error: {err}");
                                None
                            }
                        }
                    };
                }
                if options.eval_file != prev_eval_file {
                    let load_res = if options.eval_file.eq_ignore_ascii_case("<embedded>") {
                        crate::nnue::load_embedded_network()
                    } else {
                        let eval_path = resolve_resource_path(&options.eval_file);
                        crate::nnue::load_network_from_path(&eval_path)
                    };
                    match load_res {
                        Ok(net) => {
                            tt.clear();
                            if let Ok(mut p) = pool.lock() {
                                p.clear();
                            }
                            println!(
                                "info string Shamata NNUE loaded: {} ({})",
                                net.name, options.eval_file
                            );
                        }
                        Err(err) => {
                            options.eval_file = prev_eval_file;
                            println!(
                                "info string Shamata NNUE EvalFile error ({err}); keeping active network"
                            );
                        }
                    }
                }
            }
            "position" => {
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                parse_position(&mut board, options.chess960, tokens);
            }
            "go" => {
                ponder_flag.store(false, Ordering::Relaxed);
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                abort_silent.store(false, Ordering::Relaxed);
                stop_flag.store(false, Ordering::Relaxed);

                let (raw_limits, is_infinite, is_ponder, auto_tp, our_time_ms, opp_time_ms) =
                    parse_go(&board, &options, tokens);
                if is_ponder {
                    ponder_flag.store(true, Ordering::Relaxed);
                }

                // Probe Polyglot opening book immediately if OwnBook is enabled and not analyzing/pondering
                if options.own_book
                    && !is_infinite
                    && !is_ponder
                    && (!options.human.limit_strength || options.human.elo >= 2450)
                {
                    let book_path = resolve_resource_path(&options.book_file);
                    let book_style = if options.human.is_active() {
                        options.human.style.as_str()
                    } else {
                        "Balanced"
                    };
                    if let Some(book_mv) =
                        probe_book_move_styled(&book_path, &mut board, false, book_style)
                    {
                        println!(
                            "info string Shamata Book: {} ({})",
                            book_mv.to_uci(),
                            options.book_file
                        );
                        println!("bestmove {}", book_mv.to_uci());
                        let _ = stdout.flush();
                        continue;
                    }
                }

                // Probe Syzygy DTZ tables at the root for instant mathematically optimal endgame moves
                if !is_infinite && !is_ponder && !options.human.limit_strength {
                    if let Some(ref tablebase) = tb {
                        if let Some((tb_mv, tb_score)) = tablebase.probe_root_move(&mut board) {
                            let wdl_str = if options.human.show_wdl {
                                let (w, d, l) = if tb_score == 0 {
                                    (0, 1000, 0)
                                } else {
                                    compute_objective_wdl_with_material(
                                        tb_score,
                                        board.wdl_material(),
                                    )
                                };
                                format!(" wdl {w} {d} {l}")
                            } else {
                                String::new()
                            };
                            println!(
                                "info depth 1 score cp {tb_score}{wdl_str} nodes 1 time 1 pv {}",
                                tb_mv.to_uci()
                            );
                            println!(
                                "info string Shamata Syzygy TB exact move: {}",
                                tb_mv.to_uci()
                            );
                            let final_move = if options.human.wants_studio_telemetry() {
                                let tb_result = build_root_tb_search_result(tb_mv, tb_score);
                                let (resolved, _) = resolve_post_search_move(
                                    &board,
                                    &tb_result,
                                    &tt,
                                    &options.human,
                                );
                                resolved
                            } else {
                                tb_mv
                            };
                            println!("bestmove {}", board.move_to_uci(final_move));
                            let _ = stdout.flush();
                            continue;
                        }
                    }
                }

                let mut human_cfg = options.human.clone();
                human_cfg.our_clock_ms = our_time_ms;
                human_cfg.opp_clock_ms = opp_time_ms;
                if (human_cfg.human_mode || human_cfg.limit_strength)
                    && human_cfg.time_pressure == 0
                    && auto_tp > 0
                {
                    // Never let clock-based auto_tp cross the 40% threshold that caps search depth
                    // (5-7 ply) and triggers softmax blunder sampling (especially in short-TC
                    // UCI_LimitStrength calibration matches; explicit TimePressure option still applies).
                    human_cfg.time_pressure = auto_tp.min(35);
                }
                let mut limits = human_cfg.adjust_limits(raw_limits);
                limits.show_wdl = human_cfg.show_wdl;
                limits.live_broadcast =
                    (human_cfg.is_active() && is_infinite) || human_cfg.broadcast_json;
                limits.ponder = if is_ponder {
                    Some(ponder_flag.clone())
                } else {
                    None
                };
                limits.ponder_budget = if is_ponder {
                    let soft = limits.soft_time_ms.unwrap_or(0) * 85 / 100;
                    let hard = limits.hard_time_ms.unwrap_or(0);
                    ponder_budget.0.store(soft, Ordering::Relaxed);
                    ponder_budget.1.store(hard, Ordering::Relaxed);
                    Some(ponder_budget.clone())
                } else {
                    None
                };

                let search_board = board.clone();
                let tt_clone = tt.clone();
                let tt_for_human = tt.clone();
                let tb_clone = tb.clone();
                let pool_clone = pool.clone();
                let threads = options.threads;
                let stop_clone = stop_flag.clone();
                let abort_silent_clone = abort_silent.clone();
                let ponder_clone = ponder_flag.clone();
                let log_path_clone = resolve_telemetry_log_path(&options.telemetry_log);

                search_handle = Some(
                    thread::Builder::new()
                        .name("shamata-main".into())
                        .stack_size(8 * 1024 * 1024)
                        .spawn(move || {
                            let think_start = Instant::now();
                            let live_ref = if limits.live_broadcast {
                                Some(&human_cfg)
                            } else {
                                None
                            };
                            let result = {
                                let mut p = pool_clone.lock().unwrap();
                                p.search(
                                    &search_board,
                                    tt_clone,
                                    threads,
                                    limits,
                                    stop_clone.clone(),
                                    live_ref,
                                    tb_clone,
                                )
                            };

                            // UCI rule: during `go ponder`, never send `bestmove` until `ponderhit` or `stop`!
                            while is_ponder
                                && ponder_clone.load(Ordering::Acquire)
                                && !stop_clone.load(Ordering::Relaxed)
                            {
                                thread::sleep(std::time::Duration::from_millis(5));
                            }

                            let (final_move, decision_opt) =
                                if abort_silent_clone.load(Ordering::Relaxed) {
                                    (result.best_move, None)
                                } else if stop_clone.load(Ordering::Relaxed) {
                                    resolve_post_search_move_fast(
                                        &search_board,
                                        &result,
                                        &tt_for_human,
                                        &human_cfg,
                                    )
                                } else {
                                    resolve_post_search_move(
                                        &search_board,
                                        &result,
                                        &tt_for_human,
                                        &human_cfg,
                                    )
                                };

                            if !is_infinite
                                && human_cfg.human_pacing
                                && !stop_clone.load(Ordering::Relaxed)
                            {
                                if let Some(ref dec) = decision_opt {
                                    let legal_cnt = crate::movegen::generate_legal_moves(
                                        &mut search_board.clone(),
                                    )
                                    .len();
                                    let elapsed_ms = think_start.elapsed().as_millis() as u64;
                                    let delay_ms = crate::human::compute_human_pacing_delay_ms(
                                        &human_cfg,
                                        &result,
                                        dec,
                                        our_time_ms,
                                        legal_cnt,
                                        elapsed_ms,
                                    );
                                    if delay_ms > 0 {
                                        let _ =
                                            crate::human::sleep_human_pacing(delay_ms, &stop_clone);
                                    }
                                }
                            }

                            let think_ms = think_start.elapsed().as_millis() as u64;
                            println!("bestmove {}", search_board.move_to_uci(final_move));
                            let _ = io::stdout().flush();
                            append_uci_telemetry(
                                log_path_clone.as_ref(),
                                &search_board,
                                &result,
                                final_move,
                                &human_cfg,
                                think_ms,
                            );
                        })
                        .expect("spawn shamata main search thread"),
                );
            }
            "bench" => {
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                let depth = tokens
                    .next()
                    .and_then(|s| s.parse::<u8>().ok())
                    .unwrap_or(9);
                run_bench(depth, options.threads);
            }
            "perft" => {
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                let depth = tokens
                    .next()
                    .and_then(|s| s.parse::<u8>().ok())
                    .unwrap_or(4);
                let start = Instant::now();
                let nodes = perft(&mut board, depth);
                let elapsed_ms = start.elapsed().as_millis().max(1);
                println!("perft({depth}) = {nodes} nodes in {elapsed_ms} ms");
            }
            "quit" => {
                stop_and_join(&stop_flag, &abort_silent, &mut search_handle, true);
                break;
            }
            _ => {}
        }
        let _ = stdout.flush();
    }

    // If stdin reaches EOF without an explicit `quit`/`stop`, allow any active finite search to complete
    wait_for_join(&mut search_handle);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveBudget {
    pub soft_ms: u64,
    pub hard_ms: u64,
    pub auto_tp: u8,
}

/// Computes `(soft_ms, hard_ms, auto_tp)` with phase-aware `movestogo`, opening/early-middlegame
/// damping, clock-balance scaling against the opponent, and a `2.0x` hard cap.
pub fn compute_move_budget(
    our_time_ms: u64,
    opp_time_ms: Option<u64>,
    our_inc_ms: u64,
    move_overhead_ms: u64,
    movestogo: Option<u64>,
    fullmove: u16,
) -> MoveBudget {
    let mtg = movestogo
        .unwrap_or(match fullmove {
            0..=8 => 45,
            9..=12 => 40,
            13..=20 => 36,
            21..=35 => 32,
            _ => 32,
        })
        .max(1);

    let usable = our_time_ms.saturating_sub(move_overhead_ms);
    let raw_inc = (our_inc_ms * 3) / 4;
    let (inc_cap_pct, soft_cap_pct, hard_cap_pct): (u64, u64, u64) = if our_time_ms <= 2_500 {
        (25, 25, 50)
    } else if our_time_ms < 15_000 {
        let span = our_time_ms - 2_500;
        (
            25 + (span * 50) / 12_500,
            25 + (span * 25) / 12_500,
            50 + (span * 30) / 12_500,
        )
    } else {
        (100, 50, 80)
    };
    let inc_contrib = if our_time_ms < 15_000 {
        raw_inc.min((usable * inc_cap_pct) / 100)
    } else {
        raw_inc
    };
    let base = usable / mtg + inc_contrib;

    // Step 2: Damp opening and early middlegame when no explicit UCI movestogo is given.
    let phase_pct: u64 = if movestogo.is_some() {
        100
    } else {
        match fullmove {
            0..=6 => 65,
            7..=10 => 75,
            11..=16 => 88,
            17..=22 => 95,
            _ => 100,
        }
    };

    // Step 3: Clock-balance scaling relative to opponent's remaining time (70%..=115%).
    let clock_pct: u64 = match opp_time_ms {
        Some(opp) if opp > 0 && our_time_ms < opp => {
            let ratio_pct = (our_time_ms.saturating_mul(100) / opp).min(100);
            70 + (ratio_pct.saturating_sub(40) * 30) / 60
        }
        Some(opp) if opp > 0 && our_time_ms > opp => {
            let ahead_pct = ((our_time_ms - opp).saturating_mul(100) / opp).min(100);
            100 + (ahead_pct * 15) / 100
        }
        _ => 100,
    };

    let scaled_base = (base.saturating_mul(phase_pct) / 100).saturating_mul(clock_pct) / 100;
    let min_floor = usable.clamp(2, 15);
    let soft_cap = ((usable * soft_cap_pct) / 100).max(min_floor);
    let soft_ms = scaled_base.clamp(min_floor, soft_cap);
    let hard_cap = ((usable * hard_cap_pct) / 100).max(soft_ms);
    let hard_ms = (scaled_base * 2).clamp(soft_ms, hard_cap);

    let base_tp: u8 = if our_time_ms < 10_000 {
        85
    } else if our_time_ms < 30_000 {
        65
    } else if our_time_ms < 60_000 {
        45
    } else if our_time_ms < 180_000 {
        20
    } else {
        0
    };
    let rel_bonus: u8 = match opp_time_ms {
        Some(opp) if our_time_ms > 0 && opp > our_time_ms.saturating_mul(3) => 15,
        _ => 0,
    };
    let auto_tp = base_tp.saturating_add(rel_bonus).min(100);

    MoveBudget {
        soft_ms,
        hard_ms,
        auto_tp,
    }
}

fn parse_go<'a>(
    board: &Board,
    options: &EngineOptions,
    mut tokens: impl Iterator<Item = &'a str>,
) -> (SearchLimits, bool, bool, u8, Option<u64>, Option<u64>) {
    let mut depth: Option<u8> = None;
    let mut movetime: Option<u64> = None;
    let mut wtime: Option<u64> = None;
    let mut btime: Option<u64> = None;
    let mut winc: u64 = 0;
    let mut binc: u64 = 0;
    let mut movestogo: Option<u64> = None;
    let mut max_nodes: Option<u64> = None;
    let mut infinite = false;
    let mut ponder = false;

    while let Some(tok) = tokens.next() {
        match tok {
            "depth" => depth = tokens.next().and_then(|s| s.parse().ok()),
            "movetime" => movetime = tokens.next().and_then(|s| s.parse().ok()),
            "wtime" => {
                wtime = tokens
                    .next()
                    .and_then(|s| s.parse::<i64>().ok())
                    .map(|v| v.max(0) as u64)
            }
            "btime" => {
                btime = tokens
                    .next()
                    .and_then(|s| s.parse::<i64>().ok())
                    .map(|v| v.max(0) as u64)
            }
            "winc" => winc = tokens.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            "binc" => binc = tokens.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            "movestogo" => movestogo = tokens.next().and_then(|s| s.parse().ok()),
            "nodes" => max_nodes = tokens.next().and_then(|s| s.parse().ok()),
            "infinite" => infinite = true,
            "ponder" => ponder = true,
            _ => {}
        }
    }

    let (our_time, opp_time, our_inc) = match board.side {
        Color::White => (wtime, btime, winc),
        Color::Black => (btime, wtime, binc),
    };

    let (soft_time_ms, hard_time_ms, auto_tp) = if let Some(mt) = movetime {
        let safe = mt.saturating_sub(options.move_overhead_ms).max(1);
        (None, Some(safe), 0)
    } else if infinite || depth.is_some() || max_nodes.is_some() {
        (None, None, 0)
    } else if let Some(t) = our_time {
        let budget = compute_move_budget(
            t,
            opp_time,
            our_inc,
            options.move_overhead_ms,
            movestogo,
            board.fullmove,
        );
        (Some(budget.soft_ms), Some(budget.hard_ms), budget.auto_tp)
    } else {
        (Some(1000), Some(2000), 0)
    };

    let (pacing_clock_ms, pacing_opp_ms) =
        if infinite || movetime.is_some() || depth.is_some() || max_nodes.is_some() {
            (None, None)
        } else {
            (our_time, opp_time)
        };
    (
        SearchLimits {
            max_depth: depth.unwrap_or(MAX_DEPTH).clamp(1, MAX_DEPTH),
            soft_time_ms,
            hard_time_ms,
            max_nodes,
            multi_pv: options.multi_pv,
            emit_info: true,
            show_wdl: options.human.show_wdl,
            live_broadcast: false,
            ponder: None,
            ponder_budget: None,
        },
        infinite,
        ponder,
        auto_tp,
        pacing_clock_ms,
        pacing_opp_ms,
    )
}

fn parse_setoption_is_clear_hash(cmd: &str) -> bool {
    let Some(name_pos) = cmd.find("name ") else {
        return false;
    };
    let rest = &cmd[name_pos + 5..];
    let name = match rest.find(" value ") {
        Some(val_pos) => rest[..val_pos].trim(),
        None => rest.trim(),
    };
    name.eq_ignore_ascii_case("Clear Hash")
}

fn parse_setoption(cmd: &str, options: &mut EngineOptions) {
    let Some(name_pos) = cmd.find("name ") else {
        return;
    };
    let rest = &cmd[name_pos + 5..];
    let (name, value) = if let Some(val_pos) = rest.find(" value ") {
        (rest[..val_pos].trim(), rest[val_pos + 7..].trim())
    } else {
        (rest.trim(), "")
    };

    match name {
        "Hash" => {
            if let Ok(mb) = value.parse::<usize>() {
                options.hash_mb = mb.clamp(1, 16384);
            }
        }
        "Threads" => {
            if let Ok(t) = value.parse::<usize>() {
                options.threads = t.clamp(1, 64);
            }
        }
        "MultiPV" => {
            if let Ok(mpv) = value.parse::<usize>() {
                options.multi_pv = mpv.clamp(1, 10);
            }
        }
        "OwnBook" => options.own_book = value == "true",
        "BookFile" => {
            if !value.is_empty() {
                options.book_file = value.to_string();
            }
        }
        "SyzygyPath" => {
            options.syzygy_path = if value.is_empty() || value.eq_ignore_ascii_case("<empty>") {
                String::new()
            } else {
                value.to_string()
            };
        }
        "EvalFile" => {
            if value.is_empty() || value.eq_ignore_ascii_case("<empty>") {
                options.eval_file = "<embedded>".to_string();
            } else {
                options.eval_file = value.to_string();
            }
        }
        "TelemetryLog" => {
            options.telemetry_log = if value == "<empty>" {
                String::new()
            } else {
                value.to_string()
            };
        }
        "UCI_ShowWDL" => options.human.show_wdl = value.eq_ignore_ascii_case("true"),
        "UCI_LimitStrength" => options.human.limit_strength = value == "true",
        "UCI_Elo" => {
            if let Ok(elo) = value.parse::<u16>() {
                options.human.elo = elo.clamp(800, 3400);
            }
        }
        "HumanMode" => options.human.human_mode = value == "true",
        "BroadcastJson" => options.human.broadcast_json = value == "true",
        "Style" => options.human.style = value.to_string(),
        "SparringFocus" => options.human.sparring_focus = value.to_string(),
        "TimePressure" => {
            if let Ok(tp) = value.parse::<u8>() {
                options.human.time_pressure = tp.clamp(0, 100);
            }
        }
        "DynamicContempt" => {
            if let Ok(c) = value.parse::<i32>() {
                options.human.dynamic_contempt = c.clamp(-100, 100);
            }
        }
        "HumanPacing" => options.human.human_pacing = value.eq_ignore_ascii_case("true"),
        "MoveOverhead" | "Move Overhead" => {
            if let Ok(ov) = value.parse::<u64>() {
                options.move_overhead_ms = ov.clamp(0, 5000);
            }
        }
        "UCI_Chess960" => options.chess960 = value.eq_ignore_ascii_case("true"),
        #[cfg(feature = "spsa")]
        spsa_name => {
            if let Ok(v) = value.parse::<i32>() {
                let _ = crate::search::set_spsa_param(spsa_name, v);
            }
        }
        #[cfg(not(feature = "spsa"))]
        _ => {}
    }
}

fn parse_position<'a>(
    board: &mut Board,
    chess960: bool,
    mut tokens: impl Iterator<Item = &'a str>,
) {
    let Some(kind) = tokens.next() else { return };
    match kind {
        "startpos" => {
            *board = Board::startpos();
            board.chess960 = chess960;
            if let Some("moves") = tokens.next() {
                apply_moves(board, &mut tokens);
            }
        }
        "fen" => {
            let mut fen_parts = Vec::with_capacity(6);
            let mut has_moves = false;
            for tok in tokens.by_ref() {
                if tok == "moves" {
                    has_moves = true;
                    break;
                }
                fen_parts.push(tok);
            }
            if let Ok(b) = Board::from_fen_ext(&fen_parts.join(" "), chess960) {
                *board = b;
                if has_moves {
                    apply_moves(board, &mut tokens);
                }
            }
        }
        _ => {}
    }
}

fn apply_moves<'a>(board: &mut Board, tokens: &mut impl Iterator<Item = &'a str>) {
    for mv_str in tokens {
        if let Some(mv) = board.parse_uci_move(mv_str) {
            let _ = board.make_move(mv);
        }
    }
}

pub fn run_bench(depth: u8, threads: usize) {
    const BENCH_FENS: [&str; 32] = [
        // 1-8: Classical & modern openings
        Board::START_FEN,
        "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQK2R w KQkq - 2 6",
        "r1bqk2r/2ppbppp/p1n2n2/1p2p3/4P3/1B3N2/PPPP1PPP/RNBQR1K1 b kq - 1 7",
        "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N1B3/PPP2PPP/R2QKB1R b KQkq - 1 6",
        "r1bqk2r/pp1nbppp/2p1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R1BQ1RK1 b kq - 2 7",
        "r1bq1rk1/ppp1npbp/3p1np1/3Pp3/2P1P3/2N2N2/PP2BPPP/R1BQ1RK1 b - - 2 8",
        "rnbq1rk1/ppp1ppbp/5np1/3p4/2PP4/2N2NP1/PP2PPBP/R1BQ1RK1 b - - 3 7",
        "r1bqk2r/pppp1ppp/2n2n2/4p3/1bP5/2N2NP1/PP1PPPBP/R1BQK2R b KQkq - 2 5",
        // 9-18: Complex middlegames, tactics, IQP, closed chains, opposite-side castling
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1",
        "r2q1rk1/1pp2ppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP2PPP/R2Q1RK1 w - - 0 9",
        "r2q1rk1/pp2ppbp/2np1np1/8/2BNP3/2N1BP2/PPPQ2PP/R3K2R w KQ - 3 9",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        "2rq1rk1/pb1nbppp/1p2pn2/3p4/3P1B2/2NBPN2/PPQ2PPP/2R2RK1 w - - 4 11",
        "r1bq1rk1/pp2ppbp/2n2np1/2pP4/2P5/2N2NP1/PP2PPBP/R1BQ1RK1 b - - 0 8",
        "r3r1k1/pp1n1ppp/2p2q2/3p4/3P2b1/2NBPN2/PPQ2PPP/R4RK1 w - - 4 12",
        "2kr3r/pp1nqppp/2p1bn2/4p3/4P3/1NN1BP2/PPPQ2PP/2KR1B1R w - - 5 11",
        "r1b2rk1/2q1bppp/p2ppn2/1p4B1/3NP3/2N2Q2/PPP2PPP/2KR1B1R w - - 0 11",
        // 19-24: Imbalances, sacrifices, pins, promotions, EP
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        "2r2rk1/1p2qppp/p3pn2/8/1b1P4/2N1B3/PPQ2PPP/R4RK1 w - - 0 15",
        "4rrk1/1pp2ppp/p1n5/3pP3/3P2q1/2P2N2/PP2Q1PP/R4RK1 b - - 0 16",
        "r2qk2r/ppp2ppp/2npbn2/4p3/2B1P1b1/2NP1N2/PPP1QPPP/R1B2RK1 b kq - 5 7",
        // 25-32: Rook, minor-piece, queen, OCB, and pure pawn endgames
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "8/1p3pk1/p2b2p1/3P4/8/2B3P1/PP3PK1/8 w - - 0 42",
        "8/5pk1/4p1p1/3pP2p/3P1P1P/6P1/5K2/8 w - - 0 38",
        "2r3k1/5ppp/p3p3/1p6/3P4/P3P3/1P3PPP/2R3K1 w - - 0 28",
        "8/6k1/1p2p1p1/p2pP1P1/P2P4/1P2B3/5K2/3b4 w - - 0 45",
        "8/2k5/1p1p4/pP1P2p1/P5P1/2K5/8/8 w - - 0 50",
        "4k3/8/3K4/4P3/8/8/8/8 w - - 0 60",
        "6k1/5p1p/4p1p1/8/3Q4/6P1/5P1P/3r2K1 w - - 0 34",
    ];

    let tt = Arc::new(TranspositionTable::new(32));
    let stop = Arc::new(AtomicBool::new(false));
    let mut total_nodes = 0u64;
    let start = Instant::now();

    for fen in BENCH_FENS {
        tt.clear();
        stop.store(false, Ordering::Relaxed);
        let board = Board::from_fen(fen).expect("valid bench FEN");
        let limits = SearchLimits {
            max_depth: depth,
            emit_info: false,
            ..Default::default()
        };
        let res = run_parallel_search(&board, tt.clone(), threads, limits, stop.clone(), None);
        total_nodes += res.nodes;
    }

    let elapsed_ms = start.elapsed().as_millis().max(1) as u64;
    let nps = (total_nodes * 1000) / elapsed_ms;
    println!(
        "Bench depth {depth} ({threads} thread(s), {} positions): {total_nodes} nodes in {elapsed_ms} ms ({nps} nps)",
        BENCH_FENS.len()
    );
    println!("{total_nodes} nodes {nps} nps");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uci_options_combine_multipv_human_mode_and_wdl_sparring_focus() {
        let mut options = EngineOptions::default();
        assert!(
            options.telemetry_log.is_empty(),
            "TelemetryLog must default to disabled (<empty>) for lock-free SPRT"
        );
        assert_eq!(options.eval_file, "<embedded>");
        parse_setoption("setoption name MultiPV value 3", &mut options);
        parse_setoption("setoption name HumanMode value true", &mut options);
        parse_setoption("setoption name UCI_ShowWDL value true", &mut options);
        parse_setoption(
            "setoption name SparringFocus value TestTactics",
            &mut options,
        );
        parse_setoption("setoption name Style value Attack", &mut options);

        assert_eq!(options.multi_pv, 3);
        assert!(options.human.human_mode);
        assert!(options.human.show_wdl);
        assert_eq!(options.human.sparring_focus, "TestTactics");
        assert_eq!(options.human.style, "Attack");
        assert!(options.human.is_active());

        let raw = SearchLimits {
            max_depth: 20,
            multi_pv: 1,
            show_wdl: options.human.show_wdl,
            ..Default::default()
        };
        let adjusted = options.human.adjust_limits(raw.clone());
        assert_eq!(
            adjusted.multi_pv, 3,
            "full GM strength must speed up to MultiPV=3"
        );
        assert!(adjusted.show_wdl);
        assert_eq!(adjusted.max_depth, 20);

        // With UCI_LimitStrength=true or TimePressure>=40, MultiPV=5 remains active
        parse_setoption("setoption name UCI_LimitStrength value true", &mut options);
        assert_eq!(options.human.adjust_limits(raw.clone()).multi_pv, 5);
        parse_setoption("setoption name UCI_LimitStrength value false", &mut options);
        parse_setoption("setoption name TimePressure value 45", &mut options);
        assert_eq!(options.human.adjust_limits(raw).multi_pv, 5);
    }

    #[test]
    fn uci_sparring_focus_activates_human_layer_with_wdl() {
        let mut options = EngineOptions::default();
        parse_setoption("setoption name UCI_ShowWDL value True", &mut options);
        parse_setoption(
            "setoption name SparringFocus value TestDefense",
            &mut options,
        );

        assert!(options.human.show_wdl);
        assert!(options.human.is_active());

        let board = Board::startpos();
        let tokens = "depth 4".split_whitespace();
        let (raw, is_inf, is_ponder, _, _, _) = parse_go(&board, &options, tokens);
        assert!(!is_inf);
        assert!(!is_ponder);

        let mut limits = options.human.adjust_limits(raw);
        limits.show_wdl = options.human.show_wdl;
        assert!(limits.show_wdl);
        assert_eq!(limits.multi_pv, 3);
        assert_eq!(limits.max_depth, 4);
    }

    #[test]
    fn broadcast_json_works_with_human_mode_false_while_preserving_objective_bestmove() {
        let mut options = EngineOptions::default();
        parse_setoption("setoption name HumanMode value false", &mut options);
        parse_setoption("setoption name BroadcastJson value true", &mut options);
        // Pick an assertive style so HumanGM recommendation could even differ within <=25cp,
        // yet UCI bestmove MUST strictly remain result.best_move!
        parse_setoption("setoption name Style value Defense", &mut options);
        options.human.emit_commentary = false;

        assert!(!options.human.human_mode);
        assert!(!options.human.is_active());
        assert!(options.human.wants_studio_telemetry());

        let board = Board::from_fen(
            "r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQK2R w KQkq - 2 6",
        )
        .unwrap();
        let (raw_limits, is_infinite, _, _, _, _) =
            parse_go(&board, &options, "depth 5".split_whitespace());
        let mut limits = options.human.adjust_limits(raw_limits);
        limits.emit_info = false;
        limits.live_broadcast =
            (options.human.is_active() && is_infinite) || options.human.broadcast_json;
        assert_eq!(
            limits.multi_pv, 3,
            "BroadcastJson=true must search at least MultiPV=3 for Studio"
        );
        assert!(
            limits.live_broadcast,
            "BroadcastJson=true must enable live broadcast even when HumanMode=false"
        );

        let tt = Arc::new(TranspositionTable::new(8));
        let stop = Arc::new(AtomicBool::new(false));
        let result = run_parallel_search(&board, tt.clone(), 1, limits, stop, None);
        assert!(result.pv_lines.len() >= 3);

        let (final_move, studio_dec) =
            resolve_post_search_move(&board, &result, &tt, &options.human);
        let dec = studio_dec.expect("Studio decision must be generated when BroadcastJson=true");
        assert_eq!(
            final_move, result.best_move,
            "bestmove must strictly remain result.best_move when HumanMode=false"
        );
        assert!(dec.candidates.len() >= 3);
    }

    #[test]
    fn compute_move_budget_damps_early_opening_and_caps_hard_time() {
        // 5+3 at move 5 (opening), move 14 (early middlegame), move 25 (middlegame)
        let opening = compute_move_budget(300_000, Some(300_000), 3_000, 120, None, 5);
        let early_mid = compute_move_budget(300_000, Some(300_000), 3_000, 120, None, 14);
        let mid = compute_move_budget(300_000, Some(300_000), 3_000, 120, None, 25);
        assert!(
            opening.soft_ms < early_mid.soft_ms,
            "opening should spend less than early middlegame"
        );
        assert!(
            early_mid.soft_ms < mid.soft_ms,
            "early middlegame should spend less than full middlegame"
        );
        assert!(opening.hard_ms <= opening.soft_ms * 2 + 1);
        assert!(mid.hard_ms <= mid.soft_ms * 2 + 1);

        // Explicit UCI movestogo overrides phase-based heuristic and damping
        let explicit = compute_move_budget(120_000, None, 0, 30, Some(10), 5);
        let implicit = compute_move_budget(120_000, None, 0, 30, None, 5);
        assert!(explicit.soft_ms > implicit.soft_ms);
    }

    #[test]
    fn compute_move_budget_scales_with_clock_balance() {
        let behind = compute_move_budget(60_000, Some(150_000), 1_000, 30, None, 25);
        let equal = compute_move_budget(60_000, Some(60_000), 1_000, 30, None, 25);
        let ahead = compute_move_budget(60_000, Some(30_000), 1_000, 30, None, 25);
        assert!(
            behind.soft_ms < equal.soft_ms,
            "behind on clock should spend less"
        );
        assert!(
            ahead.soft_ms > equal.soft_ms,
            "ahead on clock should spend slightly more"
        );
        assert!(behind.soft_ms >= equal.soft_ms * 65 / 100);
        assert!(ahead.soft_ms <= equal.soft_ms * 120 / 100);
    }

    #[test]
    fn compute_move_budget_protects_low_time_scramble() {
        // 2s left with 2s increment and 150ms overhead: must preserve a >= 50% safety buffer
        let scramble = compute_move_budget(2_000, Some(30_000), 2_000, 150, None, 40);
        let usable = 2_000 - 150;
        assert!(scramble.soft_ms <= usable / 4);
        assert!(scramble.hard_ms <= usable / 2);
    }

    #[test]
    fn rotate_telemetry_log_rotates_when_over_limit() {
        let dir = std::env::temp_dir().join(format!("shamata_uci_rot_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let log_path = dir.join("uci_telemetry.jsonl");
        let rotated_path = dir.join("uci_telemetry.jsonl.1");
        let _ = fs::remove_file(&log_path);
        let _ = fs::remove_file(&rotated_path);

        fs::write(&log_path, vec![b'x'; 64]).unwrap();
        rotate_telemetry_log_if_needed(&log_path, 128);
        assert!(log_path.exists(), "file below limit should not rotate");
        assert!(!rotated_path.exists());

        rotate_telemetry_log_if_needed(&log_path, 64);
        assert!(!log_path.exists(), "file at/above limit should be moved");
        assert!(rotated_path.exists(), "rotated .1 file should exist");

        let _ = fs::remove_file(&rotated_path);
        let _ = fs::remove_dir(&dir);
    }

    #[test]
    fn root_tb_search_result_marks_tb_hit_and_resolves_for_broadcast_json() {
        crate::attacks::init_attacks();
        let mut board = Board::from_fen("8/8/8/8/B7/N7/K2k4/8 w - - 0 1").unwrap();
        let tb_mv = board.parse_uci_move("a4b3").unwrap();
        let tb_res = build_root_tb_search_result(tb_mv, 19_980);
        assert!(tb_res.tb_hit);
        assert_eq!(tb_res.best_move, tb_mv);
        assert_eq!(tb_res.score, 19_980);

        let tt = TranspositionTable::new(1);
        let cfg = HumanConfig {
            broadcast_json: true,
            ..Default::default()
        };
        let (final_mv, decision) = resolve_post_search_move(&board, &tb_res, &tt, &cfg);
        assert_eq!(final_mv, tb_mv);
        assert!(decision.is_some());
    }

    #[test]
    fn setoption_syzygy_path_empty_clears_runtime_tablebase_path() {
        let mut opts = EngineOptions::default();
        assert_eq!(opts.syzygy_path, "syzygy");
        parse_setoption("setoption name SyzygyPath value <empty>", &mut opts);
        assert!(opts.syzygy_path.is_empty());
        parse_setoption("setoption name SyzygyPath value C:\\tb", &mut opts);
        assert_eq!(opts.syzygy_path, "C:\\tb");
        parse_setoption("setoption name SyzygyPath value ", &mut opts);
        assert!(opts.syzygy_path.is_empty());
    }

    #[test]
    fn uci_stress_zero_wtime_single_legal_multipv5_and_human_pacing_default_false() {
        crate::attacks::init_attacks();
        let mut opts = EngineOptions::default();
        assert!(!opts.human.human_pacing, "HumanPacing must default false");
        parse_setoption("setoption name HumanPacing value true", &mut opts);
        assert!(opts.human.human_pacing);
        assert!(
            !opts.human.is_active(),
            "HumanPacing alone must not activate HumanMode"
        );

        let zero_budget = compute_move_budget(0, Some(0), 0, 30, None, 1);
        assert!((2..=15).contains(&zero_budget.soft_ms));
        assert!(zero_budget.hard_ms >= zero_budget.soft_ms);

        parse_setoption("setoption name MoveOverhead value 75", &mut opts);
        assert_eq!(opts.move_overhead_ms, 75);
        parse_setoption("setoption name Move Overhead value 9000", &mut opts);
        assert_eq!(opts.move_overhead_ms, 5000);

        // Exactly 1 legal move: Kh8 is checked by Nf7, escapes blocked by Rg8/Pg7/Ph7,
        // and only Rf8xf7 can capture the checking knight.
        let mut single_board = Board::from_fen("5rrk/5Npp/8/8/8/8/8/6K1 b - - 0 1").unwrap();
        let legal = crate::movegen::generate_legal_moves(&mut single_board);
        assert_eq!(legal.len(), 1);
        assert_eq!(legal[0].to_uci(), "f8f7");

        parse_setoption("setoption name MultiPV value 5", &mut opts);
        parse_setoption("setoption name BroadcastJson value true", &mut opts);
        opts.human.emit_commentary = false;
        let (raw, _, _, _, clock_ms, _) =
            parse_go(&single_board, &opts, "depth 3".split_whitespace());
        assert_eq!(clock_ms, None);
        let tt = Arc::new(TranspositionTable::new(4));
        let stop = Arc::new(AtomicBool::new(false));
        let mut lim = opts.human.adjust_limits(raw);
        lim.emit_info = false;
        let res = run_parallel_search(&single_board, tt.clone(), 1, lim, stop, None);
        let (mv, dec_opt) = resolve_post_search_move(&single_board, &res, &tt, &opts.human);
        assert_eq!(mv.to_uci(), "f8f7");
        let dec = dec_opt.expect("BroadcastJson decision");
        assert_eq!(dec.candidates.len(), 1);
    }

    #[test]
    fn dynamic_contempt_and_ponder_clock_parsing() {
        let mut opts = EngineOptions::default();
        parse_setoption("setoption name DynamicContempt value 250", &mut opts);
        assert_eq!(opts.human.dynamic_contempt, 100);
        parse_setoption("setoption name DynamicContempt value -250", &mut opts);
        assert_eq!(opts.human.dynamic_contempt, -100);
        assert!(
            !opts.human.is_active(),
            "DynamicContempt alone must not activate HumanMode"
        );

        let board = Board::startpos();
        let (raw, _, is_ponder, _, our_t, opp_t) = parse_go(
            &board,
            &opts,
            "ponder wtime 60000 btime 15000 winc 1000 binc 500".split_whitespace(),
        );
        assert!(is_ponder);
        assert_eq!(our_t, Some(60_000));
        assert_eq!(opp_t, Some(15_000));
        assert!(
            raw.soft_time_ms.unwrap() > 0 && raw.hard_time_ms.unwrap() >= raw.soft_time_ms.unwrap()
        );
    }

    #[test]
    fn cedr_40_15_movestogo_and_uci_hardening_stress() {
        crate::attacks::init_attacks();
        let mut opts = EngineOptions::default();

        // Hash max 16384, Clear Hash button parser, UCI_Elo max 3400
        assert!(parse_setoption_is_clear_hash("setoption name Clear Hash"));
        assert!(parse_setoption_is_clear_hash("setoption name clear hash"));
        assert!(!parse_setoption_is_clear_hash(
            "setoption name Hash value 64"
        ));
        parse_setoption("setoption name Hash value 32768", &mut opts);
        assert_eq!(opts.hash_mb, 16384);
        parse_setoption("setoption name UCI_Elo value 3800", &mut opts);
        assert_eq!(opts.human.elo, 3400);

        // Adversarial 40/15 movestogo=1..=40 budget invariant across 15m -> 1s clocks
        let overhead = 30u64;
        for clock_ms in [900_000u64, 300_000, 60_000, 15_000, 5_000, 1_000] {
            for mtg in 1u64..=40 {
                let b = compute_move_budget(
                    clock_ms,
                    Some(clock_ms),
                    0,
                    overhead,
                    Some(mtg),
                    (41 - mtg) as u16,
                );
                assert!(
                    b.soft_ms >= 2 && b.soft_ms <= b.hard_ms && b.hard_ms < clock_ms,
                    "40/15 budget violation at clock={clock_ms} mtg={mtg}: {b:?}"
                );
            }
        }

        // Negative wtime clamps to Some(0), never falls back to 1000/2000ms
        let board = Board::startpos();
        let (neg_lim, _, _, _, neg_clock, _) = parse_go(
            &board,
            &opts,
            "wtime -50 btime 60000 winc 0 binc 0".split_whitespace(),
        );
        assert_eq!(neg_clock, Some(0));
        assert!(neg_lim.soft_time_ms.unwrap() <= 15);
        assert!(neg_lim.hard_time_ms.unwrap() <= 15);

        // movetime < 10ms respects MoveOverhead and does not overshoot with a 10ms floor
        let (mt_lim, _, _, _, _, _) = parse_go(&board, &opts, "movetime 5".split_whitespace());
        assert_eq!(mt_lim.soft_time_ms, None);
        assert_eq!(mt_lim.hard_time_ms, Some(1));

        // Rapid stop + MultiPV=3 on tactical & endgame FENs must always yield legal moves
        let fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ];
        let tt = Arc::new(TranspositionTable::new(4));
        for fen in fens {
            let mut b = Board::from_fen(fen).unwrap();
            let legal = crate::movegen::generate_legal_moves(&mut b);
            let stop = Arc::new(AtomicBool::new(false));
            let s2 = stop.clone();
            let t = thread::spawn(move || {
                thread::sleep(std::time::Duration::from_millis(2));
                s2.store(true, Ordering::Relaxed);
            });
            let res = run_parallel_search(
                &b,
                tt.clone(),
                1,
                SearchLimits {
                    max_depth: 16,
                    multi_pv: 3,
                    emit_info: false,
                    ..Default::default()
                },
                stop,
                None,
            );
            let _ = t.join();
            assert!(
                legal.contains(&res.best_move),
                "illegal move {} on {fen}",
                res.best_move.to_uci()
            );
        }
    }

    #[test]
    fn compute_move_budget_smooth_across_5s_boundary() {
        let mut prev_soft = 0u64;
        let mut prev_hard = 0u64;
        for t in (4_500u64..=5_500).step_by(100) {
            let b = compute_move_budget(t, Some(t), 3_000, 30, None, 50);
            assert!(
                b.soft_ms >= prev_soft && b.hard_ms >= prev_hard,
                "budget dropped at t={t}: prev=({prev_soft},{prev_hard}) cur=({},{})",
                b.soft_ms,
                b.hard_ms
            );
            if prev_hard > 0 {
                assert!(
                    b.hard_ms - prev_hard < 200,
                    "sharp cliff detected at t={t}: {prev_hard} -> {}",
                    b.hard_ms
                );
            }
            prev_soft = b.soft_ms;
            prev_hard = b.hard_ms;
        }
    }
}
