//! Multi-threaded NNUE self-play data generator for Shamata NNUE.
//!
//! Generates filtered `(position, search_score, game_wdl)` records in either:
//! - `bullet` (`32`-byte `ChessBoard` binary stream compatible with `bulletformat` / `bullet`)
//! - `text` (`<FEN> | <score_cp> | <wdl>` lines)
//!
//! Usage:
//!   cargo run --release --bin datagen -- --games 1000 --nodes 5000 --threads 4 --out data/train.bin

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use shakmaty::fen::Fen;
use shakmaty::san::San;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position};

use shamata::attacks::init_attacks;
use shamata::bitboard::{lsb, pop_lsb};
use shamata::board::Board;
use shamata::movegen::generate_legal_moves;
use shamata::nnue::{active_network, load_network_from_path, NnueNetwork};
use shamata::search::{SearchLimits, SearchMemory, Searcher, MAX_DEPTH};
use shamata::tt::{TranspositionTable, MATE_THRESHOLD};
use shamata::types::{Color, Move, Piece};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputFormat {
    Bullet,
    Text,
}

#[derive(Clone, Debug)]
struct DatagenConfig {
    games: u64,
    threads: usize,
    nodes: Option<u64>,
    depth: Option<u8>,
    hash_mb: usize,
    book_path: Option<PathBuf>,
    pgn_paths: Vec<PathBuf>,
    eval_file: Option<PathBuf>,
    teacher_exe: Option<PathBuf>,
    out_path: PathBuf,
    format: OutputFormat,
    random_plies: usize,
    stride: usize,
    seed: u64,
    frc_ratio: f64,
    max_score: i32,
}

impl Default for DatagenConfig {
    fn default() -> Self {
        let default_threads = thread::available_parallelism()
            .map(|n| n.get().saturating_sub(1).max(1))
            .unwrap_or(1);
        let default_book = PathBuf::from("tools/openings.epd");
        Self {
            games: 1000,
            threads: default_threads,
            nodes: Some(5000),
            depth: None,
            hash_mb: 2,
            book_path: default_book.exists().then_some(default_book),
            pgn_paths: Vec::new(),
            eval_file: None,
            teacher_exe: None,
            out_path: PathBuf::from("data/train.bin"),
            format: OutputFormat::Bullet,
            random_plies: 2,
            stride: 2,
            seed: 0x54A7_A7A0_2026_0001,
            frc_ratio: 0.0,
            max_score: MATE_THRESHOLD - 100,
        }
    }
}

struct SplitMix64(u64);

impl SplitMix64 {
    #[inline]
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    fn range(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            0
        } else {
            (self.next() as usize) % upper
        }
    }
}

/// Packed 32-byte `bulletformat::ChessBoard` record (`#[repr(C)]`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BulletRecord {
    occ: u64,
    pcs: [u8; 16],
    score: i16,
    result: u8,
    ksq: u8,
    opp_ksq: u8,
    extra: [u8; 3],
}

impl BulletRecord {
    #[cfg(test)]
    fn from_board(board: &Board, score_stm: i32, wdl_stm: u8) -> Self {
        Self::from_board_with_static(board, score_stm, score_stm, wdl_stm)
    }

    /// Frozen 32-byte `BulletRecord` contract:
    /// `extra = [halfmove_u8, sharpness_u8 (|search - static| / 4), chess960_flag]`.
    fn from_board_with_static(board: &Board, score_stm: i32, static_stm: i32, wdl_stm: u8) -> Self {
        let stm = board.side;
        let flip: u8 = if stm == Color::White { 0 } else { 56 };

        let mut occ: u64 = 0;
        let mut pcs = [0u8; 16];

        // Build STM-relative occupancy bitboard
        let mut raw_occ = board.all_occupied;
        while raw_occ != 0 {
            let sq = pop_lsb(&mut raw_occ);
            let rel_sq = sq ^ flip;
            occ |= 1u64 << rel_sq;
        }

        // Pack 4-bit piece nibbles in ascending bit order of STM-relative `occ`
        let mut iter_occ = occ;
        let mut idx = 0usize;
        while iter_occ != 0 {
            let rel_sq = pop_lsb(&mut iter_occ);
            let raw_sq = rel_sq ^ flip;
            let (color, piece) =
                board.mailbox[raw_sq as usize].expect("occupied square in mailbox");
            let rel_color = (color as u8) ^ (stm as u8);
            let nibble = (rel_color << 3) | (piece as u8);
            if idx.is_multiple_of(2) {
                pcs[idx / 2] |= nibble;
            } else {
                pcs[idx / 2] |= nibble << 4;
            }
            idx += 1;
        }

        let our_k_raw = lsb(board.pieces[stm.index()][Piece::King.index()]);
        let opp_k_raw = lsb(board.pieces[stm.opposite().index()][Piece::King.index()]);

        let sharpness_u8 = ((score_stm.saturating_sub(static_stm)).abs() / 4).clamp(0, 255) as u8;
        let frc_flag = u8::from(board.chess960);

        Self {
            occ,
            pcs,
            score: score_stm.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            result: wdl_stm,
            ksq: our_k_raw ^ flip,
            opp_ksq: opp_k_raw ^ (56 * (stm.opposite() as u8)),
            extra: [board.halfmove.min(255) as u8, sharpness_u8, frc_flag],
        }
    }

    #[inline]
    fn to_bytes(self) -> [u8; 32] {
        let mut out = [0u8; 32];
        out[0..8].copy_from_slice(&self.occ.to_le_bytes());
        out[8..24].copy_from_slice(&self.pcs);
        out[24..26].copy_from_slice(&self.score.to_le_bytes());
        out[26] = self.result;
        out[27] = self.ksq;
        out[28] = self.opp_ksq;
        out[29..32].copy_from_slice(&self.extra);
        out
    }
}

struct RecordedPos {
    board: Board,
    score_stm: i32,
}

struct UciTeacher {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    line_buf: String,
}

impl UciTeacher {
    fn spawn(exe_path: &Path, hash_mb: usize, chess960: bool) -> Result<Self, String> {
        let mut child = Command::new(exe_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn teacher {}: {e}", exe_path.display()))?;

        let stdin = BufWriter::new(
            child
                .stdin
                .take()
                .ok_or_else(|| "failed to open teacher stdin".to_string())?,
        );
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| "failed to open teacher stdout".to_string())?,
        );

        let mut teacher = Self {
            child,
            stdin,
            stdout,
            line_buf: String::with_capacity(256),
        };
        writeln!(teacher.stdin, "uci").map_err(|e| e.to_string())?;
        writeln!(teacher.stdin, "setoption name TelemetryLog value <empty>")
            .map_err(|e| e.to_string())?;
        writeln!(teacher.stdin, "setoption name Hash value {hash_mb}")
            .map_err(|e| e.to_string())?;
        writeln!(teacher.stdin, "setoption name Threads value 1").map_err(|e| e.to_string())?;
        if chess960 {
            writeln!(teacher.stdin, "setoption name UCI_Chess960 value true")
                .map_err(|e| e.to_string())?;
        }
        writeln!(teacher.stdin, "isready").map_err(|e| e.to_string())?;
        teacher.stdin.flush().map_err(|e| e.to_string())?;

        loop {
            teacher.line_buf.clear();
            let n = teacher
                .stdout
                .read_line(&mut teacher.line_buf)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("teacher exited during UCI handshake".to_string());
            }
            if teacher.line_buf.trim() == "readyok" {
                break;
            }
        }
        Ok(teacher)
    }

    fn search_fen(
        &mut self,
        board: &Board,
        fen: &str,
        nodes: Option<u64>,
        depth: Option<u8>,
        legal: &[Move],
    ) -> (Move, i32) {
        if writeln!(self.stdin, "position fen {fen}").is_err() {
            return (Move::NONE, 0);
        }
        let go_cmd = if let Some(n) = nodes {
            format!("go nodes {n}")
        } else {
            format!("go depth {}", depth.unwrap_or(6))
        };
        if writeln!(self.stdin, "{go_cmd}").is_err() || self.stdin.flush().is_err() {
            return (Move::NONE, 0);
        }

        let mut last_score = 0i32;
        loop {
            self.line_buf.clear();
            let Ok(n) = self.stdout.read_line(&mut self.line_buf) else {
                return (Move::NONE, 0);
            };
            if n == 0 {
                return (Move::NONE, 0);
            }
            let line = self.line_buf.trim();
            if line.starts_with("info ") {
                let mut tokens = line.split_whitespace();
                while let Some(tok) = tokens.next() {
                    if tok == "score" {
                        if let Some(kind) = tokens.next() {
                            if let Some(val_str) = tokens.next() {
                                if let Ok(val) = val_str.parse::<i32>() {
                                    last_score = match kind {
                                        "cp" => val,
                                        "mate" => {
                                            if val > 0 {
                                                MATE_THRESHOLD - val
                                            } else {
                                                -MATE_THRESHOLD - val
                                            }
                                        }
                                        _ => last_score,
                                    };
                                }
                            }
                        }
                    }
                }
            } else if let Some(rest) = line.strip_prefix("bestmove ") {
                let mv_str = rest.split_whitespace().next().unwrap_or("");
                let mv = legal
                    .iter()
                    .copied()
                    .find(|m| board.move_to_uci(*m) == mv_str || m.to_uci() == mv_str)
                    .unwrap_or(Move::NONE);
                return (mv, last_score);
            }
        }
    }
}

impl Drop for UciTeacher {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

enum EngineBackend<'a, 's> {
    Internal {
        tt: &'a TranspositionTable,
        searcher: &'a mut Searcher<'s>,
        shared_nodes: &'a Arc<AtomicU64>,
    },
    Teacher {
        teacher: &'a mut UciTeacher,
        nodes: Option<u64>,
        depth: Option<u8>,
    },
}

impl<'a, 's> EngineBackend<'a, 's> {
    fn search_pos(
        &mut self,
        board: &mut Board,
        fen_opt: Option<&str>,
        legal: &[Move],
    ) -> (Move, i32) {
        match self {
            Self::Internal {
                tt,
                searcher,
                shared_nodes,
            } => {
                tt.new_search();
                searcher.age_mem_for_new_search();
                shared_nodes.store(0, Ordering::Relaxed);
                let res = searcher.search(board, None);
                (res.best_move, res.score)
            }
            Self::Teacher {
                teacher,
                nodes,
                depth,
            } => {
                let owned_fen;
                let fen = match fen_opt {
                    Some(f) => f,
                    None => {
                        owned_fen = board.to_fen();
                        &owned_fen
                    }
                };
                teacher.search_fen(board, fen, *nodes, *depth, legal)
            }
        }
    }
}

enum OpeningSource {
    Startpos,
    BookFile { path: PathBuf, file_len: u64 },
}

impl OpeningSource {
    fn from_path(path: Option<&Path>) -> Result<Self, String> {
        let Some(p) = path else {
            return Ok(Self::Startpos);
        };
        let meta = fs::metadata(p).map_err(|e| format!("failed to stat {}: {e}", p.display()))?;
        if meta.len() == 0 {
            return Ok(Self::Startpos);
        }
        Ok(Self::BookFile {
            path: p.to_path_buf(),
            file_len: meta.len(),
        })
    }

    fn sample_board(&self, rng: &mut SplitMix64, cached_file: &mut Option<File>) -> Board {
        let Self::BookFile { path, file_len } = self else {
            return Board::startpos();
        };

        if cached_file.is_none() {
            *cached_file = File::open(path).ok();
        }
        let Some(file) = cached_file.as_mut() else {
            return Board::startpos();
        };

        for _ in 0..8 {
            let offset = rng.next() % (*file_len).max(1);
            if file.seek(SeekFrom::Start(offset)).is_err() {
                continue;
            }
            let mut reader = BufReader::with_capacity(512, Read::by_ref(file));
            let mut line = String::new();
            // Discard partial line when seeking into the middle of a file
            if offset > 0 && reader.read_line(&mut line).is_err() {
                continue;
            }
            line.clear();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                let _ = file.seek(SeekFrom::Start(0));
                line.clear();
                if BufReader::new(Read::by_ref(file))
                    .read_line(&mut line)
                    .unwrap_or(0)
                    == 0
                {
                    continue;
                }
            }
            if let Some(board) = parse_epd_or_fen_line(&line) {
                return board;
            }
        }

        Board::startpos()
    }
}

fn parse_epd_or_fen_line(line: &str) -> Option<Board> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let fen_part = trimmed.split(';').next()?.trim();
    let mut fields = fen_part.split_whitespace();
    let f0 = fields.next()?;
    let f1 = fields.next()?;
    let f2 = fields.next()?;
    let f3 = fields.next()?;
    let normalized = format!("{f0} {f1} {f2} {f3} 0 1");
    Board::from_fen(&normalized).ok()
}

const MAX_OPENING_SAMPLE_ATTEMPTS: usize = 16;

fn sample_playable_start_board<F>(
    rng: &mut SplitMix64,
    mut sample_fn: F,
    random_plies: usize,
) -> Board
where
    F: FnMut(&mut SplitMix64) -> Board,
{
    for _ in 0..MAX_OPENING_SAMPLE_ATTEMPTS {
        let mut board = sample_fn(rng);
        let mut valid = true;
        for _ in 0..random_plies {
            let legal = generate_legal_moves(&mut board);
            if legal.is_empty() {
                valid = false;
                break;
            }
            let mv = legal[rng.range(legal.len())];
            if board.make_move(mv).is_none() {
                valid = false;
                break;
            }
        }
        if valid
            && !generate_legal_moves(&mut board).is_empty()
            && !board.is_insufficient_material()
            && board.halfmove < 100
        {
            return board;
        }
    }

    // Fallback: startpos with `random_plies` random moves (retrying if a rare mate occurs)
    for _ in 0..MAX_OPENING_SAMPLE_ATTEMPTS {
        let mut board = Board::startpos();
        let mut valid = true;
        for _ in 0..random_plies {
            let legal = generate_legal_moves(&mut board);
            if legal.is_empty() {
                valid = false;
                break;
            }
            let mv = legal[rng.range(legal.len())];
            if board.make_move(mv).is_none() {
                valid = false;
                break;
            }
        }
        if valid && !generate_legal_moves(&mut board).is_empty() {
            return board;
        }
    }

    Board::startpos()
}

fn play_single_game(
    rng: &mut SplitMix64,
    opening: &OpeningSource,
    book_file: &mut Option<File>,
    backend: &mut EngineBackend<'_, '_>,
    random_plies: usize,
    frc_ratio: f64,
    max_score: i32,
) -> (Vec<RecordedPos>, u8) {
    let use_frc = frc_ratio > 0.0 && ((rng.next() as f64) / (u64::MAX as f64)) < frc_ratio;
    let mut board = if use_frc {
        let idx = rng.range(960) as u16;
        sample_playable_start_board(
            rng,
            |_| {
                Board::from_fen_ext(&Board::scharnagl_fen(idx), true)
                    .unwrap_or_else(|_| Board::startpos())
            },
            random_plies,
        )
    } else {
        sample_playable_start_board(rng, |r| opening.sample_board(r, book_file), random_plies)
    };

    let mut samples: Vec<RecordedPos> = Vec::with_capacity(96);
    let mut win_streak_white = 0u32;
    let mut win_streak_black = 0u32;
    let mut draw_streak = 0u32;

    // `white_wdl`: 2 = White win, 1 = Draw, 0 = Black win
    let white_wdl: u8;

    loop {
        if board.halfmove >= 100 || board.is_repetition() || board.is_insufficient_material() {
            white_wdl = 1;
            break;
        }

        let legal = generate_legal_moves(&mut board);
        if legal.is_empty() {
            white_wdl = if board.in_check(board.side) {
                if board.side == Color::White {
                    0
                } else {
                    2
                }
            } else {
                1
            };
            break;
        }

        let (mv, score_stm) = backend.search_pos(&mut board, None, &legal);
        if mv == Move::NONE {
            white_wdl = 1;
            break;
        }
        let score_white = if board.side == Color::White {
            score_stm
        } else {
            -score_stm
        };

        // Filter noisy positions: never record in-check, tactical best moves, mates, or <= 3 pieces
        let piece_count = board.all_occupied.count_ones();
        let is_quiet_best = !mv.is_capture() && !mv.is_promotion();
        if !board.in_check(board.side)
            && is_quiet_best
            && score_stm.abs() < max_score
            && piece_count > 3
        {
            samples.push(RecordedPos {
                board: board.clone(),
                score_stm,
            });
        }

        // Fortress-safe adjudication: never stamp a high-halfmove blockade (`>= 24`)
        // as a decisive win without letting it play out to conversion or draw.
        if board.halfmove >= 24 {
            win_streak_white = 0;
            win_streak_black = 0;
            if samples.len() >= 64 && score_white.abs() <= 12 {
                draw_streak += 1;
                if draw_streak >= 10 {
                    white_wdl = 1;
                    break;
                }
            } else {
                draw_streak = 0;
            }
        } else if piece_count > 5 && score_white >= 2000 {
            win_streak_white += 1;
            win_streak_black = 0;
            draw_streak = 0;
            if win_streak_white >= 4 {
                white_wdl = 2;
                break;
            }
        } else if piece_count > 5 && score_white <= -2000 {
            win_streak_black += 1;
            win_streak_white = 0;
            draw_streak = 0;
            if win_streak_black >= 4 {
                white_wdl = 0;
                break;
            }
        } else if samples.len() >= 64 && score_white.abs() <= 12 {
            draw_streak += 1;
            win_streak_white = 0;
            win_streak_black = 0;
            if draw_streak >= 10 {
                white_wdl = 1;
                break;
            }
        } else {
            win_streak_white = 0;
            win_streak_black = 0;
            draw_streak = 0;
        }

        if board.fullmove >= 300 {
            white_wdl = 1;
            break;
        }

        if board.make_move(mv).is_none() {
            white_wdl = 1;
            break;
        }
    }

    (samples, white_wdl)
}

struct PgnGame {
    white_wdl: u8,
    fen: Option<String>,
    movetext: String,
}

fn collect_pgn_files(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            let entries = fs::read_dir(p)
                .map_err(|e| format!("failed to read PGN dir {}: {e}", p.display()))?;
            for entry in entries.flatten() {
                let ep = entry.path();
                if ep
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("pgn"))
                {
                    files.push(ep);
                }
            }
        } else {
            files.push(p.clone());
        }
    }
    files.sort();
    Ok(files)
}

fn load_pgn_games(paths: &[PathBuf], max_games: u64) -> Result<VecDeque<PgnGame>, String> {
    let files = collect_pgn_files(paths)?;
    let mut games = VecDeque::new();

    for path in files {
        let f =
            File::open(&path).map_err(|e| format!("failed to open PGN {}: {e}", path.display()))?;
        let reader = BufReader::with_capacity(256 * 1024, f);

        let mut white_wdl: Option<u8> = None;
        let mut fen: Option<String> = None;
        let mut movetext = String::new();
        let mut in_movetext = false;

        for line_res in reader.lines() {
            let Ok(line) = line_res else { break };
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                if in_movetext {
                    if let Some(wdl) = white_wdl {
                        if !movetext.is_empty() {
                            games.push_back(PgnGame {
                                white_wdl: wdl,
                                fen: fen.take(),
                                movetext: std::mem::take(&mut movetext),
                            });
                            if max_games > 0 && (games.len() as u64) >= max_games {
                                return Ok(games);
                            }
                        }
                    }
                    white_wdl = None;
                    fen = None;
                    movetext.clear();
                    in_movetext = false;
                }
                if let Some(rest) = trimmed.strip_prefix("[Result \"") {
                    if let Some(val) = rest.strip_suffix("\"]") {
                        white_wdl = match val {
                            "1-0" => Some(2),
                            "1/2-1/2" => Some(1),
                            "0-1" => Some(0),
                            _ => None,
                        };
                    }
                } else if let Some(rest) = trimmed.strip_prefix("[FEN \"") {
                    if let Some(val) = rest.strip_suffix("\"]") {
                        fen = Some(val.to_string());
                    }
                }
            } else if !trimmed.is_empty() {
                in_movetext = true;
                if !movetext.is_empty() {
                    movetext.push(' ');
                }
                movetext.push_str(trimmed);
            }
        }

        if in_movetext {
            if let Some(wdl) = white_wdl {
                if !movetext.is_empty() && (max_games == 0 || (games.len() as u64) < max_games) {
                    games.push_back(PgnGame {
                        white_wdl: wdl,
                        fen,
                        movetext,
                    });
                }
            }
        }
        if max_games > 0 && (games.len() as u64) >= max_games {
            break;
        }
    }

    Ok(games)
}

fn rescore_pgn_game(
    game: &PgnGame,
    backend: &mut EngineBackend<'_, '_>,
    stride: usize,
    max_score: i32,
) -> (Vec<RecordedPos>, u8) {
    let mut pos = if let Some(ref fen_str) = game.fen {
        let Ok(fen) = fen_str.parse::<Fen>() else {
            return (Vec::new(), game.white_wdl);
        };
        let Ok(p) = fen.into_position::<Chess>(CastlingMode::Standard) else {
            return (Vec::new(), game.white_wdl);
        };
        p
    } else {
        Chess::default()
    };

    let mut samples = Vec::with_capacity(48);
    let mut brace_depth = 0u32;
    let mut paren_depth = 0u32;
    let mut ply = 0usize;

    let bytes = game.movetext.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'{' {
            brace_depth += 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if brace_depth > 0 {
            i += 1;
            continue;
        }
        if b == b'(' {
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if paren_depth > 0 || b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'{'
            && bytes[i] != b'('
            && bytes[i] != b')'
        {
            i += 1;
        }
        let tok = &game.movetext[start..i];
        if tok.starts_with('$')
            || tok.ends_with('.')
            || matches!(tok, "1-0" | "0-1" | "1/2-1/2" | "*")
        {
            continue;
        }
        // Strip leading move numbers like "12.Nf3" or "12...Nf6"
        let san_tok = tok.rsplit('.').next().unwrap_or(tok);
        if san_tok.is_empty() {
            continue;
        }

        let Ok(san) = San::from_ascii(san_tok.as_bytes()) else {
            break;
        };
        let Ok(mv_sh) = san.to_move(&pos) else {
            break;
        };
        pos.play_unchecked(mv_sh);
        ply += 1;

        if ply < 10 || !ply.is_multiple_of(stride.max(1)) {
            continue;
        }
        if pos.is_check() {
            continue;
        }

        let fen_str = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
        let Ok(mut board) = Board::from_fen(&fen_str) else {
            continue;
        };
        if board.all_occupied.count_ones() <= 3 {
            continue;
        }

        let legal = generate_legal_moves(&mut board);
        let (best_mv, score_stm) = backend.search_pos(&mut board, Some(&fen_str), &legal);
        if best_mv == Move::NONE {
            continue;
        }
        let is_quiet_best = !best_mv.is_capture() && !best_mv.is_promotion();
        if is_quiet_best && score_stm.abs() < max_score {
            samples.push(RecordedPos { board, score_stm });
        }
    }

    (samples, game.white_wdl)
}

fn parse_args() -> Result<DatagenConfig, String> {
    let mut games_explicit = false;
    let mut cfg = DatagenConfig::default();
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--games" => {
                i += 1;
                cfg.games = args
                    .get(i)
                    .ok_or("--games requires a value")?
                    .parse()
                    .map_err(|_| "invalid --games value")?;
                games_explicit = true;
            }
            "--threads" => {
                i += 1;
                cfg.threads = args
                    .get(i)
                    .ok_or("--threads requires a value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid --threads value")?
                    .max(1);
            }
            "--nodes" => {
                i += 1;
                let n: u64 = args
                    .get(i)
                    .ok_or("--nodes requires a value")?
                    .parse()
                    .map_err(|_| "invalid --nodes value")?;
                cfg.nodes = Some(n);
                cfg.depth = None;
            }
            "--depth" => {
                i += 1;
                let d: u8 = args
                    .get(i)
                    .ok_or("--depth requires a value")?
                    .parse()
                    .map_err(|_| "invalid --depth value")?;
                cfg.depth = Some(d.clamp(1, MAX_DEPTH));
                cfg.nodes = None;
            }
            "--hash" => {
                i += 1;
                cfg.hash_mb = args
                    .get(i)
                    .ok_or("--hash requires a value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid --hash value")?
                    .clamp(1, 512);
            }
            "--book" => {
                i += 1;
                let val = args.get(i).ok_or("--book requires a path")?;
                cfg.book_path = if val == "none" || val == "startpos" {
                    None
                } else {
                    Some(PathBuf::from(val))
                };
            }
            "--pgn" => {
                i += 1;
                cfg.pgn_paths
                    .push(PathBuf::from(args.get(i).ok_or("--pgn requires a path")?));
            }
            "--stride" => {
                i += 1;
                cfg.stride = args
                    .get(i)
                    .ok_or("--stride requires a value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid --stride value")?
                    .max(1);
            }
            "--evalfile" => {
                i += 1;
                cfg.eval_file = Some(PathBuf::from(
                    args.get(i).ok_or("--evalfile requires a path")?,
                ));
            }
            "--teacher" => {
                i += 1;
                cfg.teacher_exe = Some(PathBuf::from(
                    args.get(i).ok_or("--teacher requires an executable path")?,
                ));
            }
            "--out" => {
                i += 1;
                cfg.out_path = PathBuf::from(args.get(i).ok_or("--out requires a path")?);
            }
            "--format" => {
                i += 1;
                let val = args.get(i).ok_or("--format requires bullet|text")?;
                cfg.format = match val.as_str() {
                    "bullet" => OutputFormat::Bullet,
                    "text" => OutputFormat::Text,
                    _ => {
                        return Err(format!(
                            "unknown --format '{val}' (expected bullet or text)"
                        ))
                    }
                };
            }
            "--random-plies" => {
                i += 1;
                cfg.random_plies = args
                    .get(i)
                    .ok_or("--random-plies requires a value")?
                    .parse()
                    .map_err(|_| "invalid --random-plies value")?;
            }
            "--seed" => {
                i += 1;
                cfg.seed = args
                    .get(i)
                    .ok_or("--seed requires a value")?
                    .parse()
                    .map_err(|_| "invalid --seed value")?;
            }
            "--frc-ratio" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or("--frc-ratio requires a value in 0.0..=1.0")?
                    .parse::<f64>()
                    .map_err(|_| "invalid --frc-ratio value")?;
                if !v.is_finite() {
                    return Err("--frc-ratio must be a finite number in 0.0..=1.0".to_string());
                }
                cfg.frc_ratio = v.clamp(0.0, 1.0);
            }
            "--max-score" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or("--max-score requires a centipawn value")?
                    .parse::<i32>()
                    .map_err(|_| "invalid --max-score value")?;
                cfg.max_score = v.clamp(100, MATE_THRESHOLD - 100);
            }
            "--help" | "-h" => {
                println!(
                    "Shamata NNUE Datagen\n\
                     Flags:\n\
                       --games <N>         Total self-play games (default: 1000)\n\
                       --threads <T>       Worker threads (default: cpu - 1)\n\
                       --nodes <N>         Node limit per move (default: 5000)\n\
                       --depth <D>         Fixed depth per move (overrides --nodes)\n\
                       --hash <MB>         Per-worker TT hash in MB (default: 2)\n\
                       --book <path|none>  EPD/FEN opening book (default: tools/openings.epd)\n\
                       --pgn <path|dir>    Rescore PGN file/dir instead of self-play (repeatable)\n\
                       --stride <N>        Sample every Nth ply in PGN mode (default: 2)\n\
                       --evalfile <path>   Optional .nnue file (default: embedded)
                       --teacher <exe>     Optional external UCI engine for labeling/self-play\n\
                       --out <path>        Output file path (default: data/train.bin)\n\
                       --format <fmt>      bullet (32B binary) | text (default: bullet)\n\
                       --random-plies <P>  Random opening plies (default: 2)\n\
                       --frc-ratio <0..1>  Fraction of Chess960 games (default: 0.0)\n\
                       --max-score <cp>    Skip recording positions with |score| >= cp (default: MATE_THRESHOLD-100)\n\
                       --seed <U64>        PRNG seed"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown flag '{other}' (use --help)")),
        }
        i += 1;
    }
    if !cfg.pgn_paths.is_empty() && !games_explicit {
        cfg.games = 0; // 0 = rescore all games in provided PGNs
    }
    Ok(cfg)
}

fn main() {
    init_attacks();
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Argument error: {e}");
            std::process::exit(2);
        }
    };

    if let Some(ref eval_path) = cfg.eval_file {
        if let Err(e) = load_network_from_path(eval_path) {
            eprintln!("Failed to load EvalFile {}: {e}", eval_path.display());
            std::process::exit(2);
        }
    } else {
        let _ = NnueNetwork::embedded();
    }

    let opening = match OpeningSource::from_path(cfg.book_path.as_deref()) {
        Ok(o) => Arc::new(o),
        Err(e) => {
            eprintln!("Opening book error: {e}");
            std::process::exit(2);
        }
    };

    if let Some(parent) = cfg.out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).expect("create output directory");
        }
    }
    let out_file = File::create(&cfg.out_path).expect("create output file");
    let writer = Arc::new(Mutex::new(BufWriter::with_capacity(256 * 1024, out_file)));

    let limits = SearchLimits {
        max_depth: cfg.depth.unwrap_or(MAX_DEPTH),
        max_nodes: cfg.nodes,
        emit_info: false,
        ..SearchLimits::default()
    };

    let pgn_queue: Option<Arc<Mutex<VecDeque<PgnGame>>>> = if cfg.pgn_paths.is_empty() {
        None
    } else {
        match load_pgn_games(&cfg.pgn_paths, cfg.games) {
            Ok(q) if !q.is_empty() => Some(Arc::new(Mutex::new(q))),
            Ok(_) => {
                eprintln!("No finished PGN games found in --pgn inputs");
                std::process::exit(2);
            }
            Err(e) => {
                eprintln!("PGN load error: {e}");
                std::process::exit(2);
            }
        }
    };

    let total_games: u64 = if let Some(ref q) = pgn_queue {
        q.lock().unwrap().len() as u64
    } else {
        cfg.games
    };

    let next_game = Arc::new(AtomicU64::new(0));
    let done_games = Arc::new(AtomicU64::new(0));
    let total_positions = Arc::new(AtomicU64::new(0));
    let high_hm_positions = Arc::new(AtomicU64::new(0));
    let w_wins = Arc::new(AtomicU64::new(0));
    let draws = Arc::new(AtomicU64::new(0));
    let b_wins = Arc::new(AtomicU64::new(0));

    println!(
        "Shamata NNUE {}: {} games | {} threads | {:?} | max_score={} | out={}",
        if pgn_queue.is_some() {
            "PGN Rescore"
        } else {
            "Datagen"
        },
        total_games,
        cfg.threads,
        cfg.format,
        cfg.max_score,
        cfg.out_path.display()
    );

    let net = active_network();
    let start = Instant::now();
    let mut handles = Vec::with_capacity(cfg.threads);

    for tid in 0..cfg.threads {
        let cfg_c = cfg.clone();
        let opening_c = opening.clone();
        let pgn_c = pgn_queue.clone();
        let writer_c = writer.clone();
        let limits_c = limits.clone();
        let net_c = net.clone();
        let next_c = next_game.clone();
        let done_c = done_games.clone();
        let pos_c = total_positions.clone();
        let hhm_c = high_hm_positions.clone();
        let ww_c = w_wins.clone();
        let d_c = draws.clone();
        let bw_c = b_wins.clone();

        handles.push(thread::spawn(move || {
            let mut rng = SplitMix64(cfg_c.seed ^ ((tid as u64 + 1) * 0x9E37_79B9_7F4A_7C15));
            let tt = TranspositionTable::new(cfg_c.hash_mb);
            let mut mem = SearchMemory::new();
            let stop = Arc::new(AtomicBool::new(false));
            let shared_nodes = Arc::new(AtomicU64::new(0));
            let mut searcher = Searcher::new_with_mem(
                &tt,
                limits_c,
                stop,
                None,
                shared_nodes.clone(),
                0,
                None,
                &mut mem,
            );
            searcher.pin_nnue(net_c);
            let mut teacher_opt = cfg_c.teacher_exe.as_ref().map(|exe| {
                UciTeacher::spawn(exe, cfg_c.hash_mb, cfg_c.frc_ratio > 0.0)
                    .expect("spawn UCI teacher engine")
            });
            let mut book_file: Option<File> = None;
            let mut local_buf: Vec<u8> = Vec::with_capacity(64 * 1024);

            loop {
                let mut backend = if let Some(ref mut teacher) = teacher_opt {
                    EngineBackend::Teacher {
                        teacher,
                        nodes: cfg_c.nodes,
                        depth: cfg_c.depth,
                    }
                } else {
                    EngineBackend::Internal {
                        tt: &tt,
                        searcher: &mut searcher,
                        shared_nodes: &shared_nodes,
                    }
                };
                let (samples, white_wdl) = if let Some(ref q) = pgn_c {
                    let game_opt = { q.lock().unwrap().pop_front() };
                    let Some(game) = game_opt else {
                        break;
                    };
                    rescore_pgn_game(&game, &mut backend, cfg_c.stride, cfg_c.max_score)
                } else {
                    let g_idx = next_c.fetch_add(1, Ordering::Relaxed);
                    if g_idx >= total_games {
                        break;
                    }
                    play_single_game(
                        &mut rng,
                        &opening_c,
                        &mut book_file,
                        &mut backend,
                        cfg_c.random_plies,
                        cfg_c.frc_ratio,
                        cfg_c.max_score,
                    )
                };

                match white_wdl {
                    2 => ww_c.fetch_add(1, Ordering::Relaxed),
                    1 => d_c.fetch_add(1, Ordering::Relaxed),
                    _ => bw_c.fetch_add(1, Ordering::Relaxed),
                };

                let count = samples.len() as u64;
                let mut local_hhm = 0u64;
                for s in samples {
                    if s.board.halfmove >= 24 {
                        local_hhm += 1;
                    }
                    let stm_wdl = if s.board.side == Color::White {
                        white_wdl
                    } else {
                        2 - white_wdl
                    };
                    match cfg_c.format {
                        OutputFormat::Bullet => {
                            let static_ev = shamata::eval::evaluate(&s.board);
                            let rec = BulletRecord::from_board_with_static(
                                &s.board,
                                s.score_stm,
                                static_ev,
                                stm_wdl,
                            );
                            local_buf.extend_from_slice(&rec.to_bytes());
                        }
                        OutputFormat::Text => {
                            let wdl_str = match stm_wdl {
                                2 => "1.0",
                                1 => "0.5",
                                _ => "0.0",
                            };
                            let line =
                                format!("{} | {} | {}\n", s.board.to_fen(), s.score_stm, wdl_str);
                            local_buf.extend_from_slice(line.as_bytes());
                        }
                    }
                }

                pos_c.fetch_add(count, Ordering::Relaxed);
                hhm_c.fetch_add(local_hhm, Ordering::Relaxed);
                done_c.fetch_add(1, Ordering::Relaxed);

                if local_buf.len() >= 32 * 1024 {
                    let mut w = writer_c.lock().unwrap();
                    w.write_all(&local_buf).expect("write datagen batch");
                    local_buf.clear();
                }
            }

            if !local_buf.is_empty() {
                let mut w = writer_c.lock().unwrap();
                w.write_all(&local_buf).expect("flush final datagen batch");
            }
        }));
    }

    // Progress reporter loop
    loop {
        let finished = done_games.load(Ordering::Relaxed);
        let pos = total_positions.load(Ordering::Relaxed);
        let elapsed = start.elapsed().as_secs_f64().max(0.001);
        let pps = (pos as f64 / elapsed) as u64;
        if finished >= total_games {
            break;
        }
        println!(
            "progress: {finished}/{} games | {pos} positions ({pps} pos/s) | W/D/L {}/{}/{}",
            total_games,
            w_wins.load(Ordering::Relaxed),
            draws.load(Ordering::Relaxed),
            b_wins.load(Ordering::Relaxed),
        );
        thread::sleep(Duration::from_secs(2));
    }

    for h in handles {
        let _ = h.join();
    }
    writer.lock().unwrap().flush().expect("flush output writer");

    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let pos = total_positions.load(Ordering::Relaxed);
    let hhm = high_hm_positions.load(Ordering::Relaxed);
    let hhm_pct = (hhm as f64 * 100.0) / (pos.max(1) as f64);
    println!(
        "DONE: {} games -> {pos} positions in {elapsed:.2}s ({} pos/s) | W/D/L {}/{}/{} | high_hm(>=24)={hhm} ({hhm_pct:.2}%)",
        total_games,
        (pos as f64 / elapsed) as u64,
        w_wins.load(Ordering::Relaxed),
        draws.load(Ordering::Relaxed),
        b_wins.load(Ordering::Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullet_record_startpos_and_black_flip_are_32_bytes_and_symmetric() {
        init_attacks();
        let w_board = Board::startpos();
        let w_rec = BulletRecord::from_board(&w_board, 15, 2);
        let w_bytes = w_rec.to_bytes();
        assert_eq!(w_bytes.len(), 32);
        assert_eq!(w_rec.occ, 0xFFFF_0000_0000_FFFF);
        assert_eq!(w_rec.ksq, 4); // e1
        assert_eq!(w_rec.opp_ksq, 4); // e8 ^ 56 == 4
        assert_eq!(w_rec.score, 15);
        assert_eq!(w_rec.result, 2);

        let b_board =
            Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1").unwrap();
        let b_rec = BulletRecord::from_board(&b_board, 15, 2);
        assert_eq!(b_rec.occ, w_rec.occ);
        assert_eq!(b_rec.ksq, w_rec.ksq);
        assert_eq!(b_rec.opp_ksq, w_rec.opp_ksq);
        assert_eq!(b_rec.pcs, w_rec.pcs);
        assert_eq!(b_rec.extra[0], 0);
    }

    #[test]
    fn bullet_record_encodes_halfmove_in_extra0_and_clamps_to_255() {
        init_attacks();
        assert_eq!(std::mem::size_of::<BulletRecord>(), 32);
        let mut board = Board::from_fen("8/8/4k3/8/8/4K3/4P3/8 w - - 42 50").unwrap();
        let rec42 = BulletRecord::from_board(&board, 120, 1);
        assert_eq!(rec42.to_bytes()[29], 42);

        board.halfmove = 300;
        let rec_clamp = BulletRecord::from_board(&board, 0, 1);
        assert_eq!(rec_clamp.to_bytes()[29], 255);
    }

    #[test]
    fn parse_epd_or_fen_line_handles_uho_and_comments() {
        init_attacks();
        let uho = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - acd 12; ce 15;";
        let b = parse_epd_or_fen_line(uho).expect("valid UHO EPD line");
        assert_eq!(b.side, Color::Black);
        assert!(parse_epd_or_fen_line("# comment").is_none());
        assert!(parse_epd_or_fen_line("   ").is_none());
    }

    #[test]
    fn sample_playable_start_board_retries_terminal_openings_and_applies_random_plies() {
        init_attacks();
        let mut rng = SplitMix64(0xDEAD_BEEF_1234_5678);

        // 1. All-terminal opening source (Fool's Mate) falls back to startpos WITH random_plies applied
        let fools_mate = "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        let mut b1 =
            sample_playable_start_board(&mut rng, |_| Board::from_fen(fools_mate).unwrap(), 4);
        assert!(!generate_legal_moves(&mut b1).is_empty());
        assert_eq!(b1.history.len(), 5);
        assert_eq!(b1.fullmove, 3);

        // 2. Terminal/1-move-to-stalemate opening followed by a valid opening retries cleanly
        let stalemate = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
        let sicilian = "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq c6 0 2";
        let mut calls = 0usize;
        let mut b2 = sample_playable_start_board(
            &mut rng,
            |_| {
                calls += 1;
                if calls <= 3 {
                    Board::from_fen(stalemate).unwrap()
                } else {
                    Board::from_fen(sicilian).unwrap()
                }
            },
            3,
        );
        assert_eq!(calls, 4);
        assert!(!generate_legal_moves(&mut b2).is_empty());
        assert_eq!(b2.history.len(), 4);
        assert_eq!(b2.side, Color::Black);
    }

    #[test]
    fn bullet_record_encodes_sharpness_and_frc_flag_in_extra1_2() {
        init_attacks();
        let std_b = Board::from_fen("8/8/4k3/8/8/4K3/4P3/8 w - - 17 50").unwrap();
        assert!(!std_b.chess960);
        let r_std = BulletRecord::from_board_with_static(&std_b, 120, 40, 2);
        assert_eq!(r_std.extra, [17, 20, 0]);
        assert_eq!(r_std.to_bytes()[29..32], [17, 20, 0]);

        let frc_b = Board::from_fen(&Board::scharnagl_fen(0)).unwrap();
        assert!(frc_b.chess960);
        let r_frc = BulletRecord::from_board_with_static(&frc_b, 1500, -100, 1);
        assert_eq!(r_frc.extra, [0, 255, 1]);
        assert_eq!(r_frc.to_bytes()[29..32], [0, 255, 1]);
    }
}
