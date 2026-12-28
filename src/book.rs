//! Native Polyglot (`.bin`) opening book reader for Shamata.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::bitboard::{file_of, make_square, square_to_uci, PAWN_ATTACKS};
use crate::board::{Board, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ};
use crate::polyglot_keys::POLYGLOT_RANDOM;
use crate::types::{Color, Move, Piece};

#[derive(Copy, Clone, Debug)]
pub struct BookEntry {
    pub uci_move: [u8; 5],
    pub uci_len: usize,
    pub weight: u16,
}

impl BookEntry {
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.uci_move[..self.uci_len]).unwrap_or("")
    }
}

/// Computes the exact Polyglot specification 64-bit Zobrist hash for `board`.
pub fn polyglot_hash(board: &Board) -> u64 {
    let mut h = 0u64;

    for sq in 0..64u8 {
        if let Some((color, piece)) = board.mailbox[sq as usize] {
            let kind = match (color, piece) {
                (Color::Black, Piece::Pawn) => 0,
                (Color::White, Piece::Pawn) => 1,
                (Color::Black, Piece::Knight) => 2,
                (Color::White, Piece::Knight) => 3,
                (Color::Black, Piece::Bishop) => 4,
                (Color::White, Piece::Bishop) => 5,
                (Color::Black, Piece::Rook) => 6,
                (Color::White, Piece::Rook) => 7,
                (Color::Black, Piece::Queen) => 8,
                (Color::White, Piece::Queen) => 9,
                (Color::Black, Piece::King) => 10,
                (Color::White, Piece::King) => 11,
            };
            h ^= POLYGLOT_RANDOM[64 * kind + sq as usize];
        }
    }

    if (board.castling & CASTLE_WK) != 0 {
        h ^= POLYGLOT_RANDOM[768];
    }
    if (board.castling & CASTLE_WQ) != 0 {
        h ^= POLYGLOT_RANDOM[769];
    }
    if (board.castling & CASTLE_BK) != 0 {
        h ^= POLYGLOT_RANDOM[770];
    }
    if (board.castling & CASTLE_BQ) != 0 {
        h ^= POLYGLOT_RANDOM[771];
    }

    // Polyglot spec: only hash EP file if side-to-move has a pawn capable of capturing EP
    if let Some(ep_sq) = board.ep_square {
        let us = board.side;
        let them = us.opposite();
        if (PAWN_ATTACKS[them.index()][ep_sq as usize]
            & board.pieces[us.index()][Piece::Pawn.index()])
            != 0
        {
            h ^= POLYGLOT_RANDOM[772 + file_of(ep_sq) as usize];
        }
    }

    if board.side == Color::White {
        h ^= POLYGLOT_RANDOM[780];
    }

    h
}

fn decode_polyglot_move(board: &Board, raw: u16) -> String {
    let to_file = (raw & 7) as u8;
    let to_rank = ((raw >> 3) & 7) as u8;
    let from_file = ((raw >> 6) & 7) as u8;
    let from_rank = ((raw >> 9) & 7) as u8;
    let promo = (raw >> 12) & 7;

    let from_sq = make_square(from_file, from_rank);
    let mut to_sq = make_square(to_file, to_rank);

    // Convert Polyglot castling notation (king captures own rook) to standard UCI castling
    if let Some((_, Piece::King)) = board.mailbox[from_sq as usize] {
        if from_sq == 4 && to_sq == 7 {
            to_sq = 6; // e1h1 -> e1g1
        } else if from_sq == 4 && to_sq == 0 {
            to_sq = 2; // e1a1 -> e1c1
        } else if from_sq == 60 && to_sq == 63 {
            to_sq = 62; // e8h8 -> e8g8
        } else if from_sq == 60 && to_sq == 56 {
            to_sq = 58; // e8a8 -> e8c8
        }
    }

    let mut s = format!("{}{}", square_to_uci(from_sq), square_to_uci(to_sq));
    match promo {
        1 => s.push('n'),
        2 => s.push('b'),
        3 => s.push('r'),
        4 => s.push('q'),
        _ => {}
    }
    s
}

/// Probes a Polyglot `.bin` file for all matching entries at `board`.
pub fn probe_entries(path: &Path, board: &Board) -> Vec<(String, u16)> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(meta) = file.metadata() else {
        return Vec::new();
    };
    probe_entries_from_reader(&mut file, meta.len(), board)
}

/// Probes any seekable Polyglot byte stream of length `byte_len` for `board`.
pub fn probe_entries_from_reader<R: Read + Seek>(
    reader: &mut R,
    byte_len: u64,
    board: &Board,
) -> Vec<(String, u16)> {
    let num_entries = (byte_len / 16) as usize;
    if num_entries == 0 {
        return Vec::new();
    }

    let target_key = polyglot_hash(board);
    let mut lo = 0usize;
    let mut hi = num_entries;
    let mut buf = [0u8; 16];

    // Binary search for lower bound of `target_key`
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if reader.seek(SeekFrom::Start((mid * 16) as u64)).is_err()
            || reader.read_exact(&mut buf).is_err()
        {
            return Vec::new();
        }
        let key = u64::from_be_bytes(buf[0..8].try_into().unwrap());
        if key < target_key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }

    let mut results = Vec::new();
    let mut idx = lo;
    while idx < num_entries {
        if reader.seek(SeekFrom::Start((idx * 16) as u64)).is_err()
            || reader.read_exact(&mut buf).is_err()
        {
            break;
        }
        let key = u64::from_be_bytes(buf[0..8].try_into().unwrap());
        if key != target_key {
            break;
        }
        let raw_mv = u16::from_be_bytes([buf[8], buf[9]]);
        let weight = u16::from_be_bytes([buf[10], buf[11]]);
        if weight > 0 {
            results.push((decode_polyglot_move(board, raw_mv), weight));
        }
        idx += 1;
    }

    results
}

/// Picks a legal weighted book move from `path` if available (Balanced personality).
pub fn probe_book_move(path: &Path, board: &mut Board, best_only: bool) -> Option<Move> {
    probe_book_move_styled(path, board, best_only, "Balanced")
}

/// Picks a legal book move weighted by Shamata `Style` (`Balanced`, `Attack`, `Defense`, `Practical`).
/// Returns `None` cleanly when the book is missing or has no matching entries.
pub fn probe_book_move_styled(
    path: &Path,
    board: &mut Board,
    best_only: bool,
    style: &str,
) -> Option<Move> {
    if board.chess960 {
        return None;
    }
    let raw_entries = probe_entries(path, board);
    if raw_entries.is_empty() {
        return None;
    }

    let mut legal_entries: Vec<(Move, u32)> = Vec::new();
    for (uci, weight) in raw_entries {
        if weight == 0 {
            continue;
        }
        if let Some(mv) = board.parse_uci_move(&uci) {
            legal_entries.push((mv, weight as u32));
        }
    }
    select_styled_book_move(board, &legal_entries, best_only, style, None)
}

/// Pure deterministic-capable style re-weighting for Polyglot book candidates.
pub fn select_styled_book_move(
    board: &Board,
    legal_entries: &[(Move, u32)],
    best_only: bool,
    style: &str,
    fixed_seed: Option<u64>,
) -> Option<Move> {
    if legal_entries.is_empty() {
        return None;
    }
    if best_only || legal_entries.len() == 1 {
        return legal_entries
            .iter()
            .copied()
            .max_by_key(|&(_, w)| w)
            .map(|(m, _)| m);
    }

    let max_w = legal_entries
        .iter()
        .map(|&(_, w)| w)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut weighted: Vec<(Move, u64)> = Vec::with_capacity(legal_entries.len());
    for &(mv, w) in legal_entries {
        let w64 = w as u64;
        let max_w64 = max_w as u64;
        let rw: u64 = match style {
            "Defense" => {
                if w64 * 3 < max_w64 {
                    continue;
                }
                ((w64 * w64) / max_w64).max(1)
            }
            "Practical" => {
                if w64 * 8 < max_w64 {
                    continue;
                }
                w64
            }
            "Attack" => {
                if w64 * 10 < max_w64 {
                    continue;
                }
                let mut base = ((w as f64).powf(0.70) * 100.0).round().max(1.0) as u64;
                let to_r = mv.to_sq() / 8;
                let to_f = mv.to_sq() % 8;
                let is_sharp = mv.is_capture()
                    || (board.mailbox[mv.from_sq() as usize]
                        .is_some_and(|(_, p)| p == Piece::Pawn)
                        && matches!(to_r, 3 | 4)
                        && matches!(to_f, 2..=6));
                if is_sharp {
                    base = (base * 135) / 100;
                }
                base
            }
            _ => w64,
        };
        if rw > 0 {
            weighted.push((mv, rw));
        }
    }
    if weighted.is_empty() {
        return legal_entries
            .iter()
            .copied()
            .max_by_key(|&(_, w)| w)
            .map(|(m, _)| m);
    }

    let total: u64 = weighted.iter().map(|&(_, w)| w).sum();
    let mut x = fixed_seed.unwrap_or_else(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0u64, |d| d.subsec_nanos() as u64);
        board.hash ^ nanos.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    });
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    let pick = x % total;

    let mut acc = 0u64;
    for (mv, w) in weighted {
        acc += w;
        if pick < acc {
            return Some(mv);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyglot_startpos_hash_matches_spec() {
        let board = Board::startpos();
        assert_eq!(polyglot_hash(&board), 0x463b_9618_1691_fc9c);
    }

    #[test]
    fn polyglot_binary_search_and_castling_decode_in_memory() {
        use std::io::Cursor;

        fn encode_entry(
            key: u64,
            from_f: u16,
            from_r: u16,
            to_f: u16,
            to_r: u16,
            w: u16,
        ) -> [u8; 16] {
            let raw_mv = to_f | (to_r << 3) | (from_f << 6) | (from_r << 9);
            let mut rec = [0u8; 16];
            rec[0..8].copy_from_slice(&key.to_be_bytes());
            rec[8..10].copy_from_slice(&raw_mv.to_be_bytes());
            rec[10..12].copy_from_slice(&w.to_be_bytes());
            rec
        }

        let start = Board::startpos();
        let start_key = polyglot_hash(&start);
        let castle_board =
            Board::from_fen("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1").unwrap();
        let castle_key = polyglot_hash(&castle_board);

        let mut entries = vec![
            // Dummy lower & upper sentinel keys
            encode_entry(0x0000_0000_0000_0001, 0, 1, 0, 2, 10),
            encode_entry(u64::MAX - 1, 0, 1, 0, 2, 10),
            // Two startpos moves: e2e4 (4,1 -> 4,3) and d2d4 (3,1 -> 3,3)
            encode_entry(start_key, 4, 1, 4, 3, 250),
            encode_entry(start_key, 3, 1, 3, 3, 180),
            // Polyglot king-captures-rook castling: e1h1 (4,0 -> 7,0) must decode to "e1g1"
            encode_entry(castle_key, 4, 0, 7, 0, 100),
        ];
        entries.sort_by_key(|e| u64::from_be_bytes(e[0..8].try_into().unwrap()));

        let mut bytes = Vec::with_capacity(entries.len() * 16);
        for e in &entries {
            bytes.extend_from_slice(e);
        }

        let len = bytes.len() as u64;
        let mut cursor = Cursor::new(bytes);

        let start_hits = probe_entries_from_reader(&mut cursor, len, &start);
        assert_eq!(start_hits.len(), 2);
        assert!(start_hits.contains(&("e2e4".to_string(), 250)));
        assert!(start_hits.contains(&("d2d4".to_string(), 180)));

        let castle_hits = probe_entries_from_reader(&mut cursor, len, &castle_board);
        assert_eq!(castle_hits, vec![("e1g1".to_string(), 100)]);
    }

    #[test]
    fn polyglot_probes_gm2001_book() {
        let path = Path::new("books/gm2001.bin");
        if path.exists() {
            let mut board = Board::startpos();
            let entries = probe_entries(path, &board);
            assert!(
                !entries.is_empty(),
                "Expected startpos moves in books/gm2001.bin"
            );
            let mv = probe_book_move(path, &mut board, true);
            assert!(mv.is_some());
        }
    }

    #[test]
    fn polyglot_filters_zero_weight_and_handles_empty_or_corrupt_books() {
        use std::io::Cursor;

        crate::attacks::init_attacks();
        let mut board = Board::startpos();
        let start_key = polyglot_hash(&board);

        // 1. Empty stream -> no entries
        let mut empty = Cursor::new(Vec::<u8>::new());
        assert!(probe_entries_from_reader(&mut empty, 0, &board).is_empty());

        // 2. Truncated / sub-16-byte stream -> no entries, no panic
        let mut short = Cursor::new(vec![0xABu8; 11]);
        assert!(probe_entries_from_reader(&mut short, 11, &board).is_empty());

        // 3. Corrupt stream where claimed byte_len exceeds actual buffer -> graceful empty/partial
        let mut truncated = Cursor::new(vec![0u8; 10]);
        assert!(probe_entries_from_reader(&mut truncated, 64, &board).is_empty());

        // 4. Temp .bin file with only weight=0 entry -> probe_book_move returns None; empty/corrupt files return None
        let dir = std::env::temp_dir().join(format!("shamata_book_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        let zero_path = dir.join("zero_weight.bin");
        let raw_mv = 4u16 | (3u16 << 3) | (4u16 << 6) | (1u16 << 9); // e2e4
        let mut rec = [0u8; 16];
        rec[0..8].copy_from_slice(&start_key.to_be_bytes());
        rec[8..10].copy_from_slice(&raw_mv.to_be_bytes());
        rec[10..12].copy_from_slice(&0u16.to_be_bytes()); // weight = 0
        std::fs::write(&zero_path, rec).unwrap();

        assert!(probe_entries(&zero_path, &board).is_empty());
        assert!(probe_book_move(&zero_path, &mut board, false).is_none());

        let empty_path = dir.join("empty.bin");
        std::fs::write(&empty_path, []).unwrap();
        assert!(probe_book_move(&empty_path, &mut board, false).is_none());

        let corrupt_path = dir.join("corrupt.bin");
        std::fs::write(&corrupt_path, [0xFFu8; 9]).unwrap();
        assert!(probe_book_move(&corrupt_path, &mut board, false).is_none());

        let _ = std::fs::remove_file(&zero_path);
        let _ = std::fs::remove_file(&empty_path);
        let _ = std::fs::remove_file(&corrupt_path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn book_personality_reweights_defense_vs_attack_deterministically() {
        crate::attacks::init_attacks();
        let board = Board::startpos();
        let mainline = Move::new(12, 28, Move::FLAG_DOUBLE_PAWN); // e2e4 (weight 100)
        let sideline = Move::new(6, 21, Move::FLAG_QUIET); // g1f3 (weight 20)
        let gambit = Move::new(13, 29, Move::FLAG_DOUBLE_PAWN); // f2f4 (weight 15)
        let entries = [(mainline, 100), (sideline, 20), (gambit, 15)];

        let mut def_main = 0usize;
        let mut atk_non_main = 0usize;
        for seed in 0..200u64 {
            if select_styled_book_move(&board, &entries, false, "Defense", Some(seed))
                == Some(mainline)
            {
                def_main += 1;
            }
            if select_styled_book_move(&board, &entries, false, "Attack", Some(seed))
                != Some(mainline)
            {
                atk_non_main += 1;
            }
        }
        assert_eq!(def_main, 200, "Defense filters < 33% sidelines");
        assert!(
            atk_non_main > 35,
            "Attack must play sharp sidelines/gambits: {atk_non_main}"
        );
    }
}
