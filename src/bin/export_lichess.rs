//! Exports hard positions from `data/lichess_games/telemetry.jsonl` to an `.epd` suite.
//!
//! Filters for games against `BOT` accounts (by default) and selects positions with:
//! - High `volatility_cp` (>= `--min-volatility`, default 80 cp)
//! - High `tension_cp` (>= `--min-tension`, default 120 cp)
//! - Large eval swing compared to the previous searched move in the same game
//!   (`|eval_cp - prev_eval_cp| >= --min-swing`, default 100 cp)
//!
//! Deduplicates positions by board+side+castling+ep FEN key and writes standard EPD lines
//! with informative `id`/`c0` comments.
//!
//! Usage:
//!   cargo run --release --bin export_lichess -- --in data/lichess_games/telemetry.jsonl --out data/hard_lichess.epd

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct FilterConfig {
    pub input: PathBuf,
    pub output: PathBuf,
    pub min_swing_cp: i32,
    pub min_volatility_cp: i32,
    pub min_tension_cp: i32,
    pub bots_only: bool,
    pub include_casual: bool,
    pub min_depth: u32,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            input: PathBuf::from("data/lichess_games/telemetry.jsonl"),
            output: PathBuf::from("data/hard_lichess.epd"),
            min_swing_cp: 100,
            min_volatility_cp: 80,
            min_tension_cp: 120,
            bots_only: true,
            include_casual: false,
            min_depth: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportStats {
    pub lines_read: usize,
    pub parse_errors: usize,
    pub games_seen: usize,
    pub moves_checked: usize,
    pub exported: usize,
    pub duplicates_skipped: usize,
}

/// Minimal dependency-free JSON string field extractor (supports basic escapes).
fn json_str(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = line.find(&needle)? + needle.len();
    let bytes = line.as_bytes();
    let mut i = start;
    let mut out = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            match next {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                other => out.push(other as char),
            }
            i += 2;
        } else if b == b'"' {
            return Some(out);
        } else {
            out.push(b as char);
            i += 1;
        }
    }
    None
}

/// Minimal dependency-free JSON signed integer field extractor.
fn json_i64(line: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{key}\":");
    let start = line.find(&needle)? + needle.len();
    let rest = line[start..].trim_start();
    let mut end = 0;
    for (idx, ch) in rest.char_indices() {
        if (idx == 0 && ch == '-') || ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    rest[..end].parse::<i64>().ok()
}

/// Minimal dependency-free JSON boolean field extractor.
fn json_bool(line: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\":");
    let start = line.find(&needle)? + needle.len();
    let rest = line[start..].trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Normalizes a FEN to its 4-field position key (`pieces stm castling ep`) for deduplication.
pub fn epd_position_key(fen: &str) -> Option<String> {
    let mut parts = fen.split_whitespace();
    let board = parts.next()?;
    let stm = parts.next()?;
    let castling = parts.next()?;
    let ep = parts.next()?;
    if board.split('/').count() != 8 || (stm != "w" && stm != "b") {
        return None;
    }
    Some(format!("{board} {stm} {castling} {ep}"))
}

/// Processes telemetry JSONL lines in memory and returns `(epd_lines, stats)`.
pub fn export_from_lines<'a>(
    lines: impl IntoIterator<Item = &'a str>,
    cfg: &FilterConfig,
) -> (Vec<String>, ExportStats) {
    let mut stats = ExportStats {
        lines_read: 0,
        parse_errors: 0,
        games_seen: 0,
        moves_checked: 0,
        exported: 0,
        duplicates_skipped: 0,
    };

    let mut game_is_bot: HashMap<String, bool> = HashMap::new();
    let mut game_excluded: HashSet<String> = HashSet::new();
    let mut prev_eval: HashMap<String, i32> = HashMap::new();
    let mut seen_positions: HashSet<String> = HashSet::new();
    let mut out_lines: Vec<String> = Vec::new();

    for raw in lines {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        stats.lines_read += 1;
        if !line.starts_with('{') || !line.ends_with('}') {
            stats.parse_errors += 1;
            continue;
        }

        let Some(event) = json_str(line, "event") else {
            stats.parse_errors += 1;
            continue;
        };
        let Some(game_id) = json_str(line, "game_id") else {
            stats.parse_errors += 1;
            continue;
        };

        if event == "game_start" {
            let is_bot = json_bool(line, "opponent_is_bot").unwrap_or_else(|| {
                let w = json_str(line, "white").unwrap_or_default();
                let b = json_str(line, "black").unwrap_or_default();
                w.starts_with("BOT ") && b.starts_with("BOT ")
            });
            let is_casual_or_limited = json_bool(line, "rated") == Some(false)
                || json_bool(line, "limit_strength") == Some(true);
            if !cfg.include_casual && is_casual_or_limited {
                game_excluded.insert(game_id.clone());
            }
            if game_is_bot.insert(game_id, is_bot).is_none() {
                stats.games_seen += 1;
            }
            continue;
        }

        if event != "move" {
            continue;
        }

        let src = json_str(line, "src").unwrap_or_default();
        if src != "Search" {
            continue;
        }

        if game_excluded.contains(&game_id) {
            continue;
        }

        let is_bot = game_is_bot.get(&game_id).copied().unwrap_or(false);
        if cfg.bots_only && !is_bot {
            continue;
        }

        let Some(fen) = json_str(line, "fen") else {
            stats.parse_errors += 1;
            continue;
        };
        let Some(epd_key) = epd_position_key(&fen) else {
            stats.parse_errors += 1;
            continue;
        };

        let eval_cp = json_i64(line, "eval_cp")
            .or_else(|| json_i64(line, "obj_cp"))
            .unwrap_or(0) as i32;
        let depth = json_i64(line, "depth").unwrap_or(0).max(0) as u32;
        let volatility_cp = json_i64(line, "volatility_cp").unwrap_or(0) as i32;
        let tension_cp = json_i64(line, "tension_cp").unwrap_or(0) as i32;
        let fullmove = json_i64(line, "fullmove").unwrap_or(0);
        let best_uci = json_str(line, "best_uci")
            .or_else(|| json_str(line, "uci"))
            .unwrap_or_default();

        let swing_cp = prev_eval
            .get(&game_id)
            .map(|&prev| (eval_cp - prev).abs())
            .unwrap_or(0);
        prev_eval.insert(game_id.clone(), eval_cp);

        stats.moves_checked += 1;
        if depth < cfg.min_depth {
            continue;
        }

        let mut reasons: Vec<&'static str> = Vec::new();
        if volatility_cp >= cfg.min_volatility_cp {
            reasons.push("vol");
        }
        if tension_cp >= cfg.min_tension_cp {
            reasons.push("tension");
        }
        if swing_cp >= cfg.min_swing_cp {
            reasons.push("swing");
        }
        if reasons.is_empty() {
            continue;
        }

        if !seen_positions.insert(epd_key.clone()) {
            stats.duplicates_skipped += 1;
            continue;
        }

        let bm_part = if best_uci.is_empty() {
            String::new()
        } else {
            format!(" bm {best_uci};")
        };
        let epd = format!(
            "{epd_key}{bm_part} id \"{game_id}_m{fullmove}\"; c0 \"reason={} eval={}cp swing={}cp vol={}cp tension={}cp depth={}\";",
            reasons.join("+"),
            eval_cp,
            swing_cp,
            volatility_cp,
            tension_cp,
            depth
        );
        out_lines.push(epd);
        stats.exported += 1;
    }

    (out_lines, stats)
}

fn parse_args() -> Result<FilterConfig, String> {
    let mut cfg = FilterConfig::default();
    let args: Vec<String> = env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--in" => {
                i += 1;
                cfg.input = PathBuf::from(args.get(i).ok_or("--in requires a path")?);
            }
            "--out" => {
                i += 1;
                cfg.output = PathBuf::from(args.get(i).ok_or("--out requires a path")?);
            }
            "--min-swing" => {
                i += 1;
                cfg.min_swing_cp = args
                    .get(i)
                    .ok_or("--min-swing requires a value")?
                    .parse()
                    .map_err(|_| "invalid --min-swing value")?;
            }
            "--min-volatility" => {
                i += 1;
                cfg.min_volatility_cp = args
                    .get(i)
                    .ok_or("--min-volatility requires a value")?
                    .parse()
                    .map_err(|_| "invalid --min-volatility value")?;
            }
            "--min-tension" => {
                i += 1;
                cfg.min_tension_cp = args
                    .get(i)
                    .ok_or("--min-tension requires a value")?
                    .parse()
                    .map_err(|_| "invalid --min-tension value")?;
            }
            "--min-depth" => {
                i += 1;
                cfg.min_depth = args
                    .get(i)
                    .ok_or("--min-depth requires a value")?
                    .parse()
                    .map_err(|_| "invalid --min-depth value")?;
            }
            "--include-humans" => {
                cfg.bots_only = false;
            }
            "--include-casual" => {
                cfg.include_casual = true;
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }
    Ok(cfg)
}

fn main() {
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    };

    let file = File::open(&cfg.input).unwrap_or_else(|e| {
        eprintln!("Failed to open {}: {e}", cfg.input.display());
        std::process::exit(1);
    });
    let reader = BufReader::new(file);
    let raw_lines: Vec<String> = reader.lines().map_while(Result::ok).collect();
    let refs: Vec<&str> = raw_lines.iter().map(String::as_str).collect();
    let (epd_lines, stats) = export_from_lines(refs, &cfg);

    if let Some(parent) = cfg.output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).expect("create output parent directory");
        }
    }
    let mut out = File::create(&cfg.output).unwrap_or_else(|e| {
        eprintln!("Failed to create {}: {e}", cfg.output.display());
        std::process::exit(1);
    });
    for line in &epd_lines {
        writeln!(out, "{line}").expect("write EPD line");
    }

    println!(
        "Exported {} hard position(s) to {} (games={}, checked={}, dupes_skipped={}, parse_errors={})",
        stats.exported,
        cfg.output.display(),
        stats.games_seen,
        stats.moves_checked,
        stats.duplicates_skipped,
        stats.parse_errors
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_bots_swings_volatility_tension_and_deduplicates() {
        let lines = vec![
            r#"{"event":"game_start","game_id":"g_bot","opponent_is_bot":true,"white":"BOT A","black":"BOT B"}"#,
            r#"{"event":"game_start","game_id":"g_hum","opponent_is_bot":false,"white":"BOT A","black":"Human"}"#,
            // Book move should be ignored
            r#"{"event":"move","game_id":"g_bot","src":"Book","fen":"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1","fullmove":1}"#,
            // First search move (establishes prev_eval=10, no trigger)
            r#"{"event":"move","game_id":"g_bot","src":"Search","fen":"r3k2r/pp1qbppp/2n1p3/3pP3/3P4/P4N2/1P1B1PPP/R2QR1K1 b kq - 0 13","fullmove":13,"depth":18,"eval_cp":10,"best_uci":"e8g8"}"#,
            // Large eval swing (+140 cp) -> export!
            r#"{"event":"move","game_id":"g_bot","src":"Search","fen":"r4rk1/pp1qbppp/2n1p3/3pP1B1/3P4/P4N2/1P3PPP/R2QR1K1 b - - 2 14","fullmove":14,"depth":20,"eval_cp":150,"best_uci":"e7g5"}"#,
            // Exact duplicate FEN with high volatility -> skipped as duplicate!
            r#"{"event":"move","game_id":"g_bot","src":"Search","fen":"r4rk1/pp1qbppp/2n1p3/3pP1B1/3P4/P4N2/1P3PPP/R2QR1K1 b - - 2 14","fullmove":15,"depth":20,"eval_cp":155,"volatility_cp":120,"best_uci":"e7g5"}"#,
            // High tension -> export!
            r#"{"event":"move","game_id":"g_bot","src":"Search","fen":"r4rk1/pp1q1ppp/2n1p3/3pP1N1/3P4/P7/1P3PPP/R2QR1K1 b - - 0 15","fullmove":16,"depth":16,"eval_cp":140,"tension_cp":180,"best_uci":"h7h6"}"#,
            // Human game with huge swing -> ignored under bots_only=true
            r#"{"event":"move","game_id":"g_hum","src":"Search","fen":"rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2","fullmove":2,"depth":18,"eval_cp":300,"volatility_cp":200,"best_uci":"e4d5"}"#,
            // Corrupt JSON line -> counted as parse error, no panic
            "not valid json",
        ];

        let cfg = FilterConfig::default();
        let (epd, stats) = export_from_lines(lines, &cfg);

        assert_eq!(stats.games_seen, 2);
        assert_eq!(stats.parse_errors, 1);
        assert_eq!(stats.duplicates_skipped, 1);
        assert_eq!(stats.exported, 2);
        assert_eq!(epd.len(), 2);
        assert!(epd[0].contains("reason=swing"));
        assert!(epd[0].contains("bm e7g5;"));
        assert!(epd[1].contains("reason=tension"));
        assert!(epd[1].contains("bm h7h6;"));
    }

    #[test]
    fn json_helpers_handle_negatives_and_missing_keys() {
        let s = r#"{"event":"move","eval_cp":-245,"tension_cp":0,"opponent_is_bot":true,"fen":"8/8/8/8/8/8/8/4K2k w - - 0 1"}"#;
        assert_eq!(json_i64(s, "eval_cp"), Some(-245));
        assert_eq!(json_i64(s, "tension_cp"), Some(0));
        assert_eq!(json_i64(s, "missing"), None);
        assert_eq!(json_bool(s, "opponent_is_bot"), Some(true));
        assert_eq!(
            epd_position_key("8/8/8/8/8/8/8/4K2k w - - 0 1"),
            Some("8/8/8/8/8/8/8/4K2k w - -".to_string())
        );
        assert_eq!(epd_position_key("8/8/8/8 w - -"), None);
        assert_eq!(epd_position_key("8/8/8/8/8/8/8/4K2k x - - 0 1"), None);
        assert_eq!(epd_position_key(""), None);
    }

    #[test]
    fn corrupt_empty_jsonl_and_bot_filter_edge_cases() {
        let lines = vec![
            "",
            "   \t  ",
            "{",
            "{not_closed",
            r#"{"missing_event":123}"#,
            r#"{"event":"game_start"}"#, // missing game_id -> parse error
            // Missing `opponent_is_bot`: only ONE side has "BOT " -> treated as human game
            r#"{"event":"game_start","game_id":"g_onebot","white":"BOT Shamata","black":"ClubPlayer"}"#,
            // Missing `opponent_is_bot`: BOTH sides have "BOT " -> treated as BOT game
            r#"{"event":"game_start","game_id":"g_twobot","white":"BOT Shamata","black":"BOT Stockfish"}"#,
            // Unclosed escape in `fen` on a BOT game -> parse error (no panic)
            r#"{"event":"move","game_id":"g_twobot","src":"Search","fen":"bad\"}"#,
            // Move for `g_onebot` -> skipped under bots_only=true, exported under bots_only=false
            r#"{"event":"move","game_id":"g_onebot","src":"Search","fen":"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1","fullmove":1,"depth":14,"eval_cp":12,"volatility_cp":100}"#,
            // Move for unknown game_id (no game_start) -> skipped under bots_only=true
            r#"{"event":"move","game_id":"g_unknown","src":"Search","fen":"rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2","fullmove":2,"depth":14,"eval_cp":15,"tension_cp":150}"#,
            // Move for `g_twobot` with invalid FEN -> counted as parse error
            r#"{"event":"move","game_id":"g_twobot","src":"Search","fen":"invalid_fen","fullmove":1,"depth":14,"eval_cp":15,"tension_cp":150}"#,
            // Move for `g_twobot` below min_depth -> ignored
            r#"{"event":"move","game_id":"g_twobot","src":"Search","fen":"rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2","fullmove":2,"depth":4,"eval_cp":15,"tension_cp":200}"#,
            // Move for `g_twobot` using `obj_cp` and no `best_uci` -> exported without `bm`
            r#"{"event":"move","game_id":"g_twobot","src":"Search","fen":"r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3","fullmove":3,"depth":12,"obj_cp":20,"volatility_cp":95}"#,
        ];

        let cfg_bots = FilterConfig::default();
        let (epd_bots, stats_bots) = export_from_lines(lines.iter().copied(), &cfg_bots);
        assert_eq!(stats_bots.lines_read, 12); // 2 blank lines skipped
        assert_eq!(stats_bots.parse_errors, 6);
        assert_eq!(stats_bots.games_seen, 2);
        assert_eq!(stats_bots.exported, 1);
        assert!(!epd_bots[0].contains(" bm "));
        assert!(epd_bots[0].contains("id \"g_twobot_m3\";"));

        let cfg_all = FilterConfig {
            bots_only: false,
            ..Default::default()
        };
        let (_epd_all, stats_all) = export_from_lines(lines, &cfg_all);
        assert_eq!(stats_all.exported, 3);
    }

    #[test]
    fn export_lichess_excludes_casual_and_limit_strength_games() {
        let lines = vec![
            r#"{"event":"game_start","game_id":"g_rated_full","rated":true,"limit_strength":false,"opponent_is_bot":true,"white":"BOT A","black":"BOT B"}"#,
            r#"{"event":"game_start","game_id":"g_casual","rated":false,"limit_strength":false,"opponent_is_bot":true,"white":"BOT A","black":"BOT C"}"#,
            r#"{"event":"game_start","game_id":"g_limited","rated":true,"limit_strength":true,"opponent_is_bot":true,"white":"BOT A","black":"BOT D"}"#,
            r#"{"event":"move","game_id":"g_rated_full","src":"Search","fen":"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1","fullmove":1,"depth":14,"eval_cp":20,"volatility_cp":100}"#,
            r#"{"event":"move","game_id":"g_casual","src":"Search","fen":"rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2","fullmove":2,"depth":14,"eval_cp":20,"volatility_cp":100}"#,
            r#"{"event":"move","game_id":"g_limited","src":"Search","fen":"rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2","fullmove":2,"depth":14,"eval_cp":20,"volatility_cp":100}"#,
        ];

        let cfg = FilterConfig::default();
        let (epd, stats) = export_from_lines(lines.iter().copied(), &cfg);
        assert_eq!(stats.exported, 1);
        assert!(epd[0].contains("g_rated_full"));

        let cfg_inc = FilterConfig {
            include_casual: true,
            ..Default::default()
        };
        let (_epd_inc, stats_inc) = export_from_lines(lines, &cfg_inc);
        assert_eq!(stats_inc.exported, 3);
    }
}
