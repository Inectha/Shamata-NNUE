//! Chess board representation, FEN parsing, incremental Zobrist hashing,
//! repetition tracking, attack detection, and make/unmake.

use crate::attacks::{bishop_attacks, queen_attacks, rook_attacks};
use crate::bitboard::{
    bit, file_of, lsb, square_to_uci, uci_to_square, Bitboard, KING_ATTACKS, KNIGHT_ATTACKS,
    PAWN_ATTACKS,
};
use crate::types::{Color, Move, Piece};
use crate::zobrist::{piece_key, ZOBRIST};

const PHASE_INC: [i32; 6] = [0, 1, 1, 2, 4, 0];

pub const WDL_MATERIAL_MIN: u32 = 17;
pub const WDL_MATERIAL_MAX: u32 = 78;
pub const WDL_MATERIAL_DEFAULT: u32 = 58;

pub const CASTLE_WK: u8 = 1;
pub const CASTLE_WQ: u8 = 2;
pub const CASTLE_BK: u8 = 4;
pub const CASTLE_BQ: u8 = 8;

const STD_CASTLE_ROOKS: [u8; 4] = [7, 0, 63, 56];

const STD_CASTLING_MASK: [u8; 64] = {
    let mut m = [0x0Fu8; 64];
    m[0] &= !CASTLE_WQ; // a1
    m[4] &= !(CASTLE_WK | CASTLE_WQ); // e1
    m[7] &= !CASTLE_WK; // h1
    m[56] &= !CASTLE_BQ; // a8
    m[60] &= !(CASTLE_BK | CASTLE_BQ); // e8
    m[63] &= !CASTLE_BK; // h8
    m
};

#[derive(Copy, Clone, Debug)]
pub struct UndoInfo {
    pub captured: Option<Piece>,
    pub castling: u8,
    pub ep_square: Option<u8>,
    pub halfmove: u16,
    pub plies_from_null: u16,
    pub hash: u64,
}

#[derive(Clone, Debug)]
pub struct Board {
    pub pieces: [[Bitboard; 6]; 2],
    pub occupied: [Bitboard; 2],
    pub all_occupied: Bitboard,
    pub mailbox: [Option<(Color, Piece)>; 64],
    pub side: Color,
    pub castling: u8,
    pub ep_square: Option<u8>,
    pub halfmove: u16,
    pub plies_from_null: u16,
    pub fullmove: u16,
    pub hash: u64,
    pub phase: i32,
    pub history: Vec<u64>,
    pub chess960: bool,
    pub castle_rooks: [u8; 4],
    pub castling_mask: [u8; 64],
}

impl Board {
    pub const START_FEN: &'static str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    pub fn empty() -> Self {
        Self {
            pieces: [[0; 6]; 2],
            occupied: [0; 2],
            all_occupied: 0,
            mailbox: [None; 64],
            side: Color::White,
            castling: 0,
            ep_square: None,
            halfmove: 0,
            plies_from_null: u16::MAX,
            fullmove: 1,
            hash: 0,
            phase: 0,
            history: Vec::with_capacity(256),
            chess960: false,
            castle_rooks: STD_CASTLE_ROOKS,
            castling_mask: STD_CASTLING_MASK,
        }
    }

    pub fn startpos() -> Self {
        Self::from_fen(Self::START_FEN).expect("valid startpos FEN")
    }

    /// Generates the Shredder-FEN for any FIDE Chess960 / Scharnagl starting position (`0..960`).
    /// Index `518` corresponds to standard chess (`rnbqkbnr/...`).
    pub fn scharnagl_fen(index: u16) -> String {
        const KNIGHT_PAIRS: [(usize, usize); 10] = [
            (0, 1),
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 2),
            (1, 3),
            (1, 4),
            (2, 3),
            (2, 4),
            (3, 4),
        ];
        let n = (index % 960) as usize;
        let mut back = [' '; 8];
        let b1 = n % 4;
        back[b1 * 2 + 1] = 'b';
        let n2 = n / 4;
        let b2 = n2 % 4;
        back[b2 * 2] = 'b';
        let n3 = n2 / 4;
        let q = n3 % 6;
        let mut empties: Vec<usize> = (0..8).filter(|&i| back[i] == ' ').collect();
        back[empties.remove(q)] = 'q';
        let n4 = n3 / 6;
        let (k1, k2) = KNIGHT_PAIRS[n4];
        back[empties[k1]] = 'n';
        back[empties[k2]] = 'n';
        let rem: Vec<usize> = (0..8).filter(|&i| back[i] == ' ').collect();
        debug_assert_eq!(rem.len(), 3);
        let r_q = rem[0];
        let k_sq = rem[1];
        let r_k = rem[2];
        back[r_q] = 'r';
        back[k_sq] = 'k';
        back[r_k] = 'r';

        let black_rank: String = back.iter().collect();
        let white_rank: String = back.iter().map(|c| c.to_ascii_uppercase()).collect();
        let c_wk = (b'A' + r_k as u8) as char;
        let c_wq = (b'A' + r_q as u8) as char;
        let c_bk = (b'a' + r_k as u8) as char;
        let c_bq = (b'a' + r_q as u8) as char;
        format!(
            "{black_rank}/pppppppp/8/8/8/8/PPPPPPPP/{white_rank} w {c_wk}{c_wq}{c_bk}{c_bq} - 0 1"
        )
    }

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        Self::from_fen_ext(fen, false)
    }

    /// Parses standard FEN, X-FEN, or Shredder-FEN, auto-enabling `chess960` whenever
    /// Shredder castling letters (`A..H`/`a..h`) or non-standard castling anchors appear.
    pub fn from_fen_ext(fen: &str, chess960: bool) -> Result<Self, String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("FEN must have at least 4 fields".to_string());
        }

        let mut board = Self::empty();
        let mut rank: i8 = 7;
        let mut file: i8 = 0;

        for ch in parts[0].chars() {
            match ch {
                '/' => {
                    rank -= 1;
                    file = 0;
                    if rank < 0 {
                        return Err("Too many ranks in FEN".to_string());
                    }
                }
                '1'..='8' => {
                    file += (ch as u8 - b'0') as i8;
                }
                _ => {
                    if !(0..8).contains(&file) || !(0..8).contains(&rank) {
                        return Err("Square out of bounds in FEN".to_string());
                    }
                    let (color, piece) = match ch {
                        'P' => (Color::White, Piece::Pawn),
                        'N' => (Color::White, Piece::Knight),
                        'B' => (Color::White, Piece::Bishop),
                        'R' => (Color::White, Piece::Rook),
                        'Q' => (Color::White, Piece::Queen),
                        'K' => (Color::White, Piece::King),
                        'p' => (Color::Black, Piece::Pawn),
                        'n' => (Color::Black, Piece::Knight),
                        'b' => (Color::Black, Piece::Bishop),
                        'r' => (Color::Black, Piece::Rook),
                        'q' => (Color::Black, Piece::Queen),
                        'k' => (Color::Black, Piece::King),
                        _ => return Err(format!("Invalid piece char '{ch}' in FEN")),
                    };
                    let sq = (rank as u8) * 8 + (file as u8);
                    board.put_piece(color, piece, sq);
                    file += 1;
                }
            }
        }

        if rank != 0 {
            return Err("FEN board must have exactly 8 ranks".to_string());
        }
        if board.pieces[Color::White.index()][Piece::King.index()].count_ones() != 1
            || board.pieces[Color::Black.index()][Piece::King.index()].count_ones() != 1
        {
            return Err("FEN must contain exactly one king per side".to_string());
        }

        board.side = match parts[1] {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return Err("Invalid side to move in FEN".to_string()),
        };

        board.chess960 = chess960;
        let has_shredder = parts[2]
            .bytes()
            .any(|b| matches!(b, b'A'..=b'H' | b'a'..=b'h'));
        let is_960 = chess960 || has_shredder;
        let wk_sq = board.king_square(Color::White);
        let bk_sq = board.king_square(Color::Black);
        let mut rooks = STD_CASTLE_ROOKS;

        if parts[2] != "-" {
            for ch in parts[2].chars() {
                match ch {
                    'K' => {
                        if (board.castling & CASTLE_WK) != 0 {
                            return Err("Duplicate White kingside castling right".to_string());
                        }
                        if is_960 {
                            if wk_sq < 8 {
                                if let Some(sq) = (file_of(wk_sq) + 1..8).rev().find(|&f| {
                                    board.mailbox[f as usize] == Some((Color::White, Piece::Rook))
                                }) {
                                    rooks[0] = sq;
                                    board.castling |= CASTLE_WK;
                                }
                            }
                        } else {
                            board.castling |= CASTLE_WK;
                        }
                    }
                    'Q' => {
                        if (board.castling & CASTLE_WQ) != 0 {
                            return Err("Duplicate White queenside castling right".to_string());
                        }
                        if is_960 {
                            if wk_sq < 8 {
                                if let Some(sq) = (0..file_of(wk_sq)).find(|&f| {
                                    board.mailbox[f as usize] == Some((Color::White, Piece::Rook))
                                }) {
                                    rooks[1] = sq;
                                    board.castling |= CASTLE_WQ;
                                }
                            }
                        } else {
                            board.castling |= CASTLE_WQ;
                        }
                    }
                    'k' => {
                        if (board.castling & CASTLE_BK) != 0 {
                            return Err("Duplicate Black kingside castling right".to_string());
                        }
                        if is_960 {
                            if bk_sq >= 56 {
                                if let Some(sq) =
                                    (file_of(bk_sq) + 1..8).rev().map(|f| 56 + f).find(|&s| {
                                        board.mailbox[s as usize]
                                            == Some((Color::Black, Piece::Rook))
                                    })
                                {
                                    rooks[2] = sq;
                                    board.castling |= CASTLE_BK;
                                }
                            }
                        } else {
                            board.castling |= CASTLE_BK;
                        }
                    }
                    'q' => {
                        if (board.castling & CASTLE_BQ) != 0 {
                            return Err("Duplicate Black queenside castling right".to_string());
                        }
                        if is_960 {
                            if bk_sq >= 56 {
                                if let Some(sq) = (0..file_of(bk_sq)).map(|f| 56 + f).find(|&s| {
                                    board.mailbox[s as usize] == Some((Color::Black, Piece::Rook))
                                }) {
                                    rooks[3] = sq;
                                    board.castling |= CASTLE_BQ;
                                }
                            }
                        } else {
                            board.castling |= CASTLE_BQ;
                        }
                    }
                    'A'..='H' => {
                        let rf = (ch as u8) - b'A';
                        if wk_sq >= 8 || rf == file_of(wk_sq) {
                            return Err(format!(
                                "Invalid Shredder castling '{ch}' for king on {wk_sq}"
                            ));
                        }
                        let r_sq = rf;
                        if board.mailbox[r_sq as usize] != Some((Color::White, Piece::Rook)) {
                            return Err(format!(
                                "Shredder castling '{ch}' has no White rook on rank 1"
                            ));
                        }
                        if rf > file_of(wk_sq) {
                            if (board.castling & CASTLE_WK) != 0 {
                                return Err("Duplicate White kingside Shredder right".to_string());
                            }
                            rooks[0] = r_sq;
                            board.castling |= CASTLE_WK;
                        } else {
                            if (board.castling & CASTLE_WQ) != 0 {
                                return Err("Duplicate White queenside Shredder right".to_string());
                            }
                            rooks[1] = r_sq;
                            board.castling |= CASTLE_WQ;
                        }
                        board.chess960 = true;
                    }
                    'a'..='h' => {
                        let rf = (ch as u8) - b'a';
                        if bk_sq < 56 || rf == file_of(bk_sq) {
                            return Err(format!(
                                "Invalid Shredder castling '{ch}' for king on {bk_sq}"
                            ));
                        }
                        let r_sq = 56 + rf;
                        if board.mailbox[r_sq as usize] != Some((Color::Black, Piece::Rook)) {
                            return Err(format!(
                                "Shredder castling '{ch}' has no Black rook on rank 8"
                            ));
                        }
                        if rf > file_of(bk_sq) {
                            if (board.castling & CASTLE_BK) != 0 {
                                return Err("Duplicate Black kingside Shredder right".to_string());
                            }
                            rooks[2] = r_sq;
                            board.castling |= CASTLE_BK;
                        } else {
                            if (board.castling & CASTLE_BQ) != 0 {
                                return Err("Duplicate Black queenside Shredder right".to_string());
                            }
                            rooks[3] = r_sq;
                            board.castling |= CASTLE_BQ;
                        }
                        board.chess960 = true;
                    }
                    _ => return Err(format!("Invalid castling char '{ch}' in FEN")),
                }
            }
        }

        board.castle_rooks = rooks;
        board.castling_mask = [0x0Fu8; 64];
        if (board.castling & (CASTLE_WK | CASTLE_WQ)) != 0 {
            board.castling_mask[wk_sq as usize] &= !(CASTLE_WK | CASTLE_WQ);
        }
        if (board.castling & CASTLE_WK) != 0 {
            board.castling_mask[rooks[0] as usize] &= !CASTLE_WK;
        }
        if (board.castling & CASTLE_WQ) != 0 {
            board.castling_mask[rooks[1] as usize] &= !CASTLE_WQ;
        }
        if (board.castling & (CASTLE_BK | CASTLE_BQ)) != 0 {
            board.castling_mask[bk_sq as usize] &= !(CASTLE_BK | CASTLE_BQ);
        }
        if (board.castling & CASTLE_BK) != 0 {
            board.castling_mask[rooks[2] as usize] &= !CASTLE_BK;
        }
        if (board.castling & CASTLE_BQ) != 0 {
            board.castling_mask[rooks[3] as usize] &= !CASTLE_BQ;
        }

        if parts[3] != "-" {
            board.ep_square = Some(
                uci_to_square(parts[3])
                    .ok_or_else(|| format!("Invalid en passant square '{}'", parts[3]))?,
            );
        }

        if parts.len() >= 5 {
            board.halfmove = parts[4].parse().unwrap_or(0);
        }
        if parts.len() >= 6 {
            board.fullmove = parts[5].parse().unwrap_or(1);
        }

        board.hash = board.compute_hash();
        board.history.clear();
        board.history.push(board.hash);
        Ok(board)
    }

    pub fn compute_hash(&self) -> u64 {
        let mut h = 0u64;
        for sq in 0..64u8 {
            if let Some((c, p)) = self.mailbox[sq as usize] {
                h ^= piece_key(c, p, sq);
            }
        }
        if self.side == Color::Black {
            h ^= ZOBRIST.side;
        }
        h ^= ZOBRIST.castling[(self.castling & 0x0F) as usize];
        if let Some(ep) = self.ep_square {
            h ^= ZOBRIST.ep_file[file_of(ep) as usize];
        }
        h
    }

    #[inline(always)]
    pub fn put_piece(&mut self, color: Color, piece: Piece, sq: u8) {
        let c = color.index();
        let p = piece.index();
        let b = bit(sq);
        self.pieces[c][p] |= b;
        self.occupied[c] |= b;
        self.all_occupied |= b;
        self.mailbox[sq as usize] = Some((color, piece));
        self.hash ^= piece_key(color, piece, sq);
        self.phase += PHASE_INC[p];
    }

    #[inline(always)]
    pub fn remove_piece(&mut self, color: Color, piece: Piece, sq: u8) {
        debug_assert!(
            piece != Piece::King,
            "attempting to remove {:?} King at sq {} (fen={})",
            color,
            sq,
            self.to_fen()
        );
        let c = color.index();
        let p = piece.index();
        let b = bit(sq);
        self.pieces[c][p] &= !b;
        self.occupied[c] &= !b;
        self.all_occupied &= !b;
        self.mailbox[sq as usize] = None;
        self.hash ^= piece_key(color, piece, sq);
        self.phase -= PHASE_INC[p];
    }

    #[inline(always)]
    pub fn move_piece(&mut self, color: Color, piece: Piece, from: u8, to: u8) {
        let c = color.index();
        let p = piece.index();
        let mask = bit(from) | bit(to);
        self.pieces[c][p] ^= mask;
        self.occupied[c] ^= mask;
        self.all_occupied ^= mask;
        self.mailbox[from as usize] = None;
        self.mailbox[to as usize] = Some((color, piece));
        self.hash ^= piece_key(color, piece, from) ^ piece_key(color, piece, to);
    }

    /// Relocates King + Rook atomically for both standard and Chess960 castling (including
    /// swap/no-op cases such as `k_from == r_to`, `r_from == k_to`, or `k_from == k_to`).
    #[inline(always)]
    fn apply_castle_pieces(&mut self, us: Color, k_from: u8, r_from: u8, k_to: u8, r_to: u8) {
        let c = us.index();
        let kf_b = bit(k_from);
        let rf_b = bit(r_from);
        let kt_b = bit(k_to);
        let rt_b = bit(r_to);
        let k_idx = Piece::King.index();
        let r_idx = Piece::Rook.index();

        self.pieces[c][k_idx] &= !kf_b;
        self.pieces[c][r_idx] &= !rf_b;
        self.occupied[c] &= !(kf_b | rf_b);
        self.all_occupied &= !(kf_b | rf_b);
        self.mailbox[k_from as usize] = None;
        self.mailbox[r_from as usize] = None;
        self.hash ^= piece_key(us, Piece::King, k_from) ^ piece_key(us, Piece::Rook, r_from);

        self.pieces[c][k_idx] |= kt_b;
        self.pieces[c][r_idx] |= rt_b;
        self.occupied[c] |= kt_b | rt_b;
        self.all_occupied |= kt_b | rt_b;
        self.mailbox[k_to as usize] = Some((us, Piece::King));
        self.mailbox[r_to as usize] = Some((us, Piece::Rook));
        self.hash ^= piece_key(us, Piece::King, k_to) ^ piece_key(us, Piece::Rook, r_to);
    }

    #[inline(always)]
    pub fn castle_rook_sq(&self, us: Color, king_side: bool) -> u8 {
        match (us, king_side) {
            (Color::White, true) => self.castle_rooks[0],
            (Color::White, false) => self.castle_rooks[1],
            (Color::Black, true) => self.castle_rooks[2],
            (Color::Black, false) => self.castle_rooks[3],
        }
    }

    /// Formats `mv` using UCI wire notation (emitting Chess960 `KxR` coordinates when `self.chess960`).
    #[inline]
    pub fn move_to_uci(&self, mv: Move) -> String {
        if self.chess960 && mv.is_castle() {
            let us = if mv.from_sq() < 8 {
                Color::White
            } else {
                Color::Black
            };
            let r_sq = self.castle_rook_sq(us, mv.flag() == Move::FLAG_KING_CASTLE);
            format!("{}{}", square_to_uci(mv.from_sq()), square_to_uci(r_sq))
        } else {
            mv.to_uci()
        }
    }

    #[allow(dead_code)]
    pub fn compute_phase(&self) -> i32 {
        let mut phase = 0i32;
        for sq in 0..64u8 {
            if let Some((_, piece)) = self.mailbox[sq as usize] {
                phase += PHASE_INC[piece.index()];
            }
        }
        phase
    }

    #[inline(always)]
    pub fn king_square(&self, color: Color) -> u8 {
        lsb(self.pieces[color.index()][Piece::King.index()])
    }

    /// Clamped Stockfish-style total piece material (`1*P + 3*N + 3*B + 5*R + 9*Q` in `17..=78`)
    /// for material-dependent WDL probability modeling.
    #[inline(always)]
    pub fn wdl_material(&self) -> u32 {
        let p = (self.pieces[0][Piece::Pawn.index()] | self.pieces[1][Piece::Pawn.index()])
            .count_ones();
        let n = (self.pieces[0][Piece::Knight.index()] | self.pieces[1][Piece::Knight.index()])
            .count_ones();
        let b = (self.pieces[0][Piece::Bishop.index()] | self.pieces[1][Piece::Bishop.index()])
            .count_ones();
        let r = (self.pieces[0][Piece::Rook.index()] | self.pieces[1][Piece::Rook.index()])
            .count_ones();
        let q = (self.pieces[0][Piece::Queen.index()] | self.pieces[1][Piece::Queen.index()])
            .count_ones();
        (p + 3 * (n + b) + 5 * r + 9 * q).clamp(WDL_MATERIAL_MIN, WDL_MATERIAL_MAX)
    }

    #[inline(always)]
    pub fn has_non_pawn_material(&self, color: Color) -> bool {
        let c = color.index();
        (self.pieces[c][Piece::Knight.index()]
            | self.pieces[c][Piece::Bishop.index()]
            | self.pieces[c][Piece::Rook.index()]
            | self.pieces[c][Piece::Queen.index()])
            != 0
    }

    /// Returns true if the current position has already occurred within the reversible window.
    pub fn is_repetition(&self) -> bool {
        let len = self.history.len();
        let max_back =
            (self.halfmove.min(self.plies_from_null) as usize).min(len.saturating_sub(1));
        if len < 5 || max_back < 4 {
            return false;
        }
        let mut back = 2;
        while back <= max_back {
            if self.history[len - 1 - back] == self.hash {
                return true;
            }
            back += 2;
        }
        false
    }

    /// Search-tree repetition check:
    /// - Returns `true` on a 2-fold repetition within the active search tree (`back <= ply`), OR
    /// - Returns `true` on an actual 3-fold repetition (`>= 2` prior matches) when counting pre-root game history.
    pub fn is_search_repetition(&self, ply: usize) -> bool {
        let len = self.history.len();
        let max_back =
            (self.halfmove.min(self.plies_from_null) as usize).min(len.saturating_sub(1));
        if len < 5 || max_back < 4 {
            return false;
        }
        let mut hits = 0u8;
        let mut back = 2;
        while back <= max_back {
            if self.history[len - 1 - back] == self.hash {
                if back <= ply {
                    return true;
                }
                hits += 1;
                if hits >= 2 {
                    return true;
                }
            }
            back += 2;
        }
        false
    }

    pub fn is_insufficient_material(&self) -> bool {
        let pawns_heavy = self.pieces[0][Piece::Pawn.index()]
            | self.pieces[1][Piece::Pawn.index()]
            | self.pieces[0][Piece::Rook.index()]
            | self.pieces[1][Piece::Rook.index()]
            | self.pieces[0][Piece::Queen.index()]
            | self.pieces[1][Piece::Queen.index()];
        if pawns_heavy != 0 {
            return false;
        }
        let minors = (self.pieces[0][Piece::Knight.index()]
            | self.pieces[0][Piece::Bishop.index()]
            | self.pieces[1][Piece::Knight.index()]
            | self.pieces[1][Piece::Bishop.index()])
        .count_ones();
        minors <= 1
    }

    #[inline(always)]
    pub fn is_square_attacked(&self, sq: u8, by: Color) -> bool {
        let c = by.index();
        let occ = self.all_occupied;

        if (PAWN_ATTACKS[by.opposite().index()][sq as usize] & self.pieces[c][Piece::Pawn.index()])
            != 0
        {
            return true;
        }
        if (KNIGHT_ATTACKS[sq as usize] & self.pieces[c][Piece::Knight.index()]) != 0 {
            return true;
        }
        if (KING_ATTACKS[sq as usize] & self.pieces[c][Piece::King.index()]) != 0 {
            return true;
        }
        let diag_sliders =
            self.pieces[c][Piece::Bishop.index()] | self.pieces[c][Piece::Queen.index()];
        if (bishop_attacks(sq, occ) & diag_sliders) != 0 {
            return true;
        }
        let ortho_sliders =
            self.pieces[c][Piece::Rook.index()] | self.pieces[c][Piece::Queen.index()];
        (rook_attacks(sq, occ) & ortho_sliders) != 0
    }

    #[inline(always)]
    pub fn in_check(&self, color: Color) -> bool {
        let king_bb = self.pieces[color.index()][Piece::King.index()];
        if king_bb == 0 {
            return false;
        }
        self.is_square_attacked(lsb(king_bb), color.opposite())
    }

    /// Attempts to make a pseudo-legal move. Returns `Some(UndoInfo)` if legal,
    /// or `None` if it leaves the moving side's king in check (restoring the board).
    pub fn make_move(&mut self, mv: Move) -> Option<UndoInfo> {
        let us = self.side;
        let them = us.opposite();
        let from = mv.from_sq();
        let to = mv.to_sq();
        let flag = mv.flag();

        let (moved_color, moved_piece) = self.mailbox[from as usize].expect("piece at from_sq");
        debug_assert_eq!(moved_color, us);

        let cap_piece = if mv.is_capture() && flag != Move::FLAG_EP_CAPTURE {
            let (_, p) = self.mailbox[to as usize].expect("captured piece at to_sq");
            if p == Piece::King {
                return None;
            }
            Some(p)
        } else {
            None
        };
        if flag == Move::FLAG_EP_CAPTURE {
            let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
            if self.mailbox[cap_sq as usize] != Some((them, Piece::Pawn)) {
                return None;
            }
        }

        let mut undo = UndoInfo {
            captured: cap_piece,
            castling: self.castling,
            ep_square: self.ep_square,
            halfmove: self.halfmove,
            plies_from_null: self.plies_from_null,
            hash: self.hash,
        };

        // Remove old castling and ep keys from hash
        self.hash ^= ZOBRIST.castling[(self.castling & 0x0F) as usize];
        if let Some(old_ep) = self.ep_square {
            self.hash ^= ZOBRIST.ep_file[file_of(old_ep) as usize];
        }

        self.ep_square = None;
        self.halfmove = if moved_piece == Piece::Pawn || mv.is_capture() {
            0
        } else {
            self.halfmove + 1
        };
        self.plies_from_null = self.plies_from_null.saturating_add(1);

        if let Some(cap) = cap_piece {
            self.remove_piece(them, cap, to);
        }

        match flag {
            Move::FLAG_DOUBLE_PAWN => {
                self.move_piece(us, Piece::Pawn, from, to);
                let ep = if us == Color::White {
                    from + 8
                } else {
                    from - 8
                };
                self.ep_square = Some(ep);
                self.hash ^= ZOBRIST.ep_file[file_of(ep) as usize];
            }
            Move::FLAG_EP_CAPTURE => {
                self.move_piece(us, Piece::Pawn, from, to);
                let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
                self.remove_piece(them, Piece::Pawn, cap_sq);
                undo.captured = Some(Piece::Pawn);
            }
            Move::FLAG_KING_CASTLE => {
                let (r_from, r_to) = if us == Color::White {
                    (self.castle_rooks[0], 5)
                } else {
                    (self.castle_rooks[2], 61)
                };
                self.apply_castle_pieces(us, from, r_from, to, r_to);
            }
            Move::FLAG_QUEEN_CASTLE => {
                let (r_from, r_to) = if us == Color::White {
                    (self.castle_rooks[1], 3)
                } else {
                    (self.castle_rooks[3], 59)
                };
                self.apply_castle_pieces(us, from, r_from, to, r_to);
            }
            _ if mv.is_promotion() => {
                let promo = mv.promo_piece().unwrap();
                self.remove_piece(us, Piece::Pawn, from);
                self.put_piece(us, promo, to);
            }
            _ => {
                self.move_piece(us, moved_piece, from, to);
            }
        }

        self.castling &= self.castling_mask[from as usize] & self.castling_mask[to as usize];
        self.hash ^= ZOBRIST.castling[(self.castling & 0x0F) as usize];
        self.side = them;
        self.hash ^= ZOBRIST.side;

        if us == Color::Black {
            self.fullmove += 1;
        }
        self.history.push(self.hash);

        if self.in_check(us) {
            self.unmake_move(mv, undo);
            return None;
        }

        Some(undo)
    }

    pub fn unmake_move(&mut self, mv: Move, undo: UndoInfo) {
        self.history.pop();
        let them = self.side;
        let us = them.opposite();
        self.side = us;
        if us == Color::Black {
            self.fullmove -= 1;
        }

        self.castling = undo.castling;
        self.ep_square = undo.ep_square;
        self.halfmove = undo.halfmove;
        self.plies_from_null = undo.plies_from_null;

        let from = mv.from_sq();
        let to = mv.to_sq();
        let flag = mv.flag();

        match flag {
            Move::FLAG_EP_CAPTURE => {
                self.move_piece(us, Piece::Pawn, to, from);
                let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
                self.put_piece(them, Piece::Pawn, cap_sq);
            }
            Move::FLAG_KING_CASTLE => {
                let (r_from, r_to) = if us == Color::White {
                    (self.castle_rooks[0], 5)
                } else {
                    (self.castle_rooks[2], 61)
                };
                self.apply_castle_pieces(us, to, r_to, from, r_from);
            }
            Move::FLAG_QUEEN_CASTLE => {
                let (r_from, r_to) = if us == Color::White {
                    (self.castle_rooks[1], 3)
                } else {
                    (self.castle_rooks[3], 59)
                };
                self.apply_castle_pieces(us, to, r_to, from, r_from);
            }
            _ if mv.is_promotion() => {
                let promo = mv.promo_piece().unwrap();
                self.remove_piece(us, promo, to);
                self.put_piece(us, Piece::Pawn, from);
                if let Some(cap) = undo.captured {
                    self.put_piece(them, cap, to);
                }
            }
            _ => {
                let (_, moved_piece) = self.mailbox[to as usize].expect("piece at to_sq");
                self.move_piece(us, moved_piece, to, from);
                if let Some(cap) = undo.captured {
                    self.put_piece(them, cap, to);
                }
            }
        }

        // Restore exact pre-move hash
        self.hash = undo.hash;
    }

    pub fn make_null_move(&mut self) -> (Option<u8>, u64, u16) {
        let prev_ep = self.ep_square;
        let prev_hash = self.hash;
        let prev_plies = self.plies_from_null;
        if let Some(ep) = self.ep_square.take() {
            self.hash ^= ZOBRIST.ep_file[file_of(ep) as usize];
        }
        self.side = self.side.opposite();
        self.hash ^= ZOBRIST.side;
        self.plies_from_null = 0;
        self.history.push(self.hash);
        (prev_ep, prev_hash, prev_plies)
    }

    pub fn unmake_null_move(&mut self, prev_ep: Option<u8>, prev_hash: u64, prev_plies: u16) {
        self.history.pop();
        self.side = self.side.opposite();
        self.ep_square = prev_ep;
        self.hash = prev_hash;
        self.plies_from_null = prev_plies;
    }

    pub fn to_fen(&self) -> String {
        let mut s = String::with_capacity(64);
        for rank in (0..8u8).rev() {
            let mut empty = 0u8;
            for file in 0..8u8 {
                let sq = rank * 8 + file;
                if let Some((color, piece)) = self.mailbox[sq as usize] {
                    if empty > 0 {
                        s.push((b'0' + empty) as char);
                        empty = 0;
                    }
                    let ch = match (color, piece) {
                        (Color::White, Piece::Pawn) => 'P',
                        (Color::White, Piece::Knight) => 'N',
                        (Color::White, Piece::Bishop) => 'B',
                        (Color::White, Piece::Rook) => 'R',
                        (Color::White, Piece::Queen) => 'Q',
                        (Color::White, Piece::King) => 'K',
                        (Color::Black, Piece::Pawn) => 'p',
                        (Color::Black, Piece::Knight) => 'n',
                        (Color::Black, Piece::Bishop) => 'b',
                        (Color::Black, Piece::Rook) => 'r',
                        (Color::Black, Piece::Queen) => 'q',
                        (Color::Black, Piece::King) => 'k',
                    };
                    s.push(ch);
                } else {
                    empty += 1;
                }
            }
            if empty > 0 {
                s.push((b'0' + empty) as char);
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push(' ');
        s.push(if self.side == Color::White { 'w' } else { 'b' });
        s.push(' ');
        if self.castling == 0 {
            s.push('-');
        } else if self.chess960 {
            if (self.castling & CASTLE_WK) != 0 {
                s.push((b'A' + file_of(self.castle_rooks[0])) as char);
            }
            if (self.castling & CASTLE_WQ) != 0 {
                s.push((b'A' + file_of(self.castle_rooks[1])) as char);
            }
            if (self.castling & CASTLE_BK) != 0 {
                s.push((b'a' + file_of(self.castle_rooks[2])) as char);
            }
            if (self.castling & CASTLE_BQ) != 0 {
                s.push((b'a' + file_of(self.castle_rooks[3])) as char);
            }
        } else {
            if (self.castling & CASTLE_WK) != 0 {
                s.push('K');
            }
            if (self.castling & CASTLE_WQ) != 0 {
                s.push('Q');
            }
            if (self.castling & CASTLE_BK) != 0 {
                s.push('k');
            }
            if (self.castling & CASTLE_BQ) != 0 {
                s.push('q');
            }
        }
        s.push(' ');
        if let Some(ep) = self.ep_square {
            s.push_str(&square_to_uci(ep));
        } else {
            s.push('-');
        }
        s.push_str(&format!(" {} {}", self.halfmove, self.fullmove));
        s
    }

    pub fn parse_uci_move(&mut self, uci: &str) -> Option<Move> {
        let moves = crate::movegen::generate_legal_moves(self);
        if let Some(m) = moves.iter().copied().find(|m| self.move_to_uci(*m) == uci) {
            return Some(m);
        }
        moves.into_iter().find(|m| m.to_uci() == uci)
    }

    #[allow(dead_code)]
    pub fn ep_uci(&self) -> String {
        self.ep_square
            .map_or_else(|| "-".to_string(), square_to_uci)
    }

    #[allow(dead_code)]
    pub fn piece_attacks(&self, piece: Piece, sq: u8, occ: Bitboard) -> Bitboard {
        match piece {
            Piece::Knight => KNIGHT_ATTACKS[sq as usize],
            Piece::Bishop => bishop_attacks(sq, occ),
            Piece::Rook => rook_attacks(sq, occ),
            Piece::Queen => queen_attacks(sq, occ),
            Piece::King => KING_ATTACKS[sq as usize],
            Piece::Pawn => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::generate_legal_moves;

    #[test]
    fn zobrist_incremental_matches_full_recompute() {
        let fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ];
        for fen in fens {
            let mut board = Board::from_fen(fen).unwrap();
            assert_eq!(board.hash, board.compute_hash());
            let moves = generate_legal_moves(&mut board);
            for mv in moves {
                let undo = board.make_move(mv).unwrap();
                assert_eq!(
                    board.hash,
                    board.compute_hash(),
                    "Hash mismatch after move {} in FEN {}",
                    mv.to_uci(),
                    fen
                );
                board.unmake_move(mv, undo);
                assert_eq!(board.hash, board.compute_hash());
            }
        }
    }

    #[test]
    fn phase_incremental_matches_full_recompute() {
        let fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        ];
        for fen in fens {
            let mut board = Board::from_fen(fen).unwrap();
            assert_eq!(board.phase, board.compute_phase());
            let moves = generate_legal_moves(&mut board);
            for mv in moves {
                let undo = board.make_move(mv).unwrap();
                assert_eq!(
                    board.phase,
                    board.compute_phase(),
                    "Phase mismatch after move {} in FEN {}",
                    mv.to_uci(),
                    fen
                );
                board.unmake_move(mv, undo);
                assert_eq!(board.phase, board.compute_phase());
            }
        }
    }

    #[test]
    fn en_passant_horizontal_diagonal_pins_and_check_resolution() {
        crate::attacks::init_attacks();

        // 1. Horizontal rank-5 pin: b5xc6 would expose White Ka5 to Black rh5 -> MUST be illegal
        let mut h_pin = Board::from_fen("7k/8/8/KPp4r/8/8/8/8 w - c6 0 1").unwrap();
        let ep_illegal = Move::new(33, 42, Move::FLAG_EP_CAPTURE); // b5c6
        assert!(!generate_legal_moves(&mut h_pin).contains(&ep_illegal));
        let hash_before = h_pin.hash;
        assert!(h_pin.make_move(ep_illegal).is_none());
        assert_eq!(h_pin.hash, hash_before);
        assert_eq!(h_pin.ep_square, Some(42));

        // 2. Diagonal pin (a2-f7): d5xc6 leaves the pin ray -> illegal; d5xe6 stays on ray -> legal
        let mut d_pin_illegal = Board::from_fen("7k/5b2/8/2pP4/8/8/K7/8 w - c6 0 1").unwrap();
        let d5c6 = Move::new(35, 42, Move::FLAG_EP_CAPTURE);
        assert!(!generate_legal_moves(&mut d_pin_illegal).contains(&d5c6));
        assert!(d_pin_illegal.make_move(d5c6).is_none());

        let mut d_pin_legal = Board::from_fen("7k/5b2/8/3Pp3/8/8/K7/8 w - e6 0 1").unwrap();
        let d5e6 = Move::new(35, 44, Move::FLAG_EP_CAPTURE);
        assert!(generate_legal_moves(&mut d_pin_legal).contains(&d5e6));

        // 3. EP capture resolving direct pawn check (Kf4 checked by e5)
        let mut check_ep = Board::from_fen("7k/8/8/3Pp3/5K2/8/8/8 w - e6 0 1").unwrap();
        assert!(check_ep.in_check(Color::White));
        let legal = generate_legal_moves(&mut check_ep);
        assert!(legal.contains(&d5e6));
        let undo = check_ep.make_move(d5e6).unwrap();
        assert!(!check_ep.in_check(Color::White));
        assert_eq!(check_ep.hash, check_ep.compute_hash());
        check_ep.unmake_move(d5e6, undo);
        assert_eq!(check_ep.hash, check_ep.compute_hash());
    }

    #[test]
    fn zobrist_and_polyglot_parity_across_make_unmake_and_null_move() {
        crate::attacks::init_attacks();
        // Position with castling rights + EP square where Black has an EP-capable pawn (c4)
        let mut board = Board::from_fen("r3k2r/8/8/8/1Pp5/8/8/R3K2R b KQkq b3 0 1").unwrap();
        let orig_hash = board.hash;
        let orig_poly = crate::book::polyglot_hash(&board);
        assert_eq!(orig_hash, board.compute_hash());

        // Null-move clears ep_square and flips side, then unmake_null_move restores both hashes
        let (prev_ep, prev_hash, prev_plies) = board.make_null_move();
        assert_eq!(board.ep_square, None);
        assert_eq!(board.hash, board.compute_hash());
        assert_ne!(board.hash, orig_hash);
        assert_ne!(crate::book::polyglot_hash(&board), orig_poly);
        board.unmake_null_move(prev_ep, prev_hash, prev_plies);
        assert_eq!(board.ep_square, Some(17)); // b3
        assert_eq!(board.hash, orig_hash);
        assert_eq!(crate::book::polyglot_hash(&board), orig_poly);

        // Exercise every legal move (including castling and EP) + nested null move
        let moves = generate_legal_moves(&mut board);
        for mv in moves {
            let undo = board.make_move(mv).unwrap();
            assert_eq!(board.hash, board.compute_hash());
            let child_poly = crate::book::polyglot_hash(&board);
            assert_ne!(child_poly, 0);
            if !board.in_check(board.side) {
                let (ep2, h2, p2) = board.make_null_move();
                assert_eq!(board.hash, board.compute_hash());
                board.unmake_null_move(ep2, h2, p2);
                assert_eq!(crate::book::polyglot_hash(&board), child_poly);
            }
            board.unmake_move(mv, undo);
            assert_eq!(board.hash, orig_hash);
            assert_eq!(crate::book::polyglot_hash(&board), orig_poly);
        }
    }

    #[test]
    fn fifty_move_rule_threefold_repetition_and_underpromotion_check() {
        crate::attacks::init_attacks();
        let mut board = Board::startpos();
        let cycle = ["g1f3", "g8f6", "f3g1", "f6g8"];

        // First 4-ply cycle -> 2-fold repetition (search detects at ply>=4, game requires 3-fold)
        for uci in cycle {
            let mv = board.parse_uci_move(uci).unwrap();
            let _ = board.make_move(mv).unwrap();
        }
        assert_eq!(board.halfmove, 4);
        assert!(board.is_repetition());
        assert!(board.is_search_repetition(4));
        assert!(!board.is_search_repetition(0)); // Only 2-fold so far

        // Second 4-ply cycle -> 3-fold repetition
        for uci in cycle {
            let mv = board.parse_uci_move(uci).unwrap();
            let _ = board.make_move(mv).unwrap();
        }
        assert_eq!(board.halfmove, 8);
        assert!(board.is_search_repetition(0));

        // Pawn move resets halfmove to 0, and unmake restores 8
        let e2e4 = board.parse_uci_move("e2e4").unwrap();
        let undo = board.make_move(e2e4).unwrap();
        assert_eq!(board.halfmove, 0);
        assert!(!board.is_repetition());
        board.unmake_move(e2e4, undo);
        assert_eq!(board.halfmove, 8);
        assert!(board.is_repetition());

        // Capture-underpromotion giving check: e7xd8=N+ vs Kf7
        let mut promo_board = Board::from_fen("3r4/4Pk2/8/8/8/8/8/4K3 w - - 12 40").unwrap();
        let pre_fen = promo_board.to_fen();
        let pre_hash = promo_board.hash;
        let pre_phase = promo_board.phase;
        let cap_under = promo_board.parse_uci_move("e7d8n").unwrap();
        let u_promo = promo_board.make_move(cap_under).unwrap();
        assert!(promo_board.in_check(Color::Black));
        assert_eq!(promo_board.halfmove, 0);
        assert_eq!(promo_board.hash, promo_board.compute_hash());
        assert_eq!(promo_board.phase, promo_board.compute_phase());
        promo_board.unmake_move(cap_under, u_promo);
        assert_eq!(promo_board.to_fen(), pre_fen);
        assert_eq!(promo_board.hash, pre_hash);
        assert_eq!(promo_board.phase, pre_phase);
    }

    #[test]
    fn from_fen_rejects_missing_or_duplicate_kings_and_bad_ranks() {
        assert!(Board::from_fen("8/8/8/8/8/8/8/4K3 w - - 0 1").is_err());
        assert!(Board::from_fen("4k3/8/8/8/8/8/8/8 w - - 0 1").is_err());
        assert!(Board::from_fen("8/8/8/8/8/8/8/8 w - - 0 1").is_err());
        assert!(Board::from_fen("4k3/4k3/8/8/8/8/8/4K3 w - - 0 1").is_err());
        assert!(Board::from_fen("4k3/8/8/8/8/8/4K3 w - - 0 1").is_err());
        assert!(Board::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").is_ok());
    }

    #[test]
    fn scharnagl_all_960_valid_and_shredder_roundtrip() {
        for idx in 0..960u16 {
            let fen = Board::scharnagl_fen(idx);
            let b = Board::from_fen(&fen).unwrap_or_else(|e| panic!("FRC #{idx} ({fen}): {e}"));
            assert!(b.chess960, "FRC #{idx} must enable chess960");
            let wk = b.king_square(Color::White);
            assert!(wk < 8);
            assert!(b.castle_rooks[1] < wk && wk < b.castle_rooks[0]);
            let wb = b.pieces[Color::White.index()][Piece::Bishop.index()];
            assert_eq!(wb.count_ones(), 2);
            let light = (wb & 0x55AA_55AA_55AA_55AA).count_ones();
            let dark = (wb & 0xAA55_AA55_AA55_AA55).count_ones();
            assert_eq!((light, dark), (1, 1), "FRC #{idx} bishops same color");
            if idx == 518 {
                assert!(fen.starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha"));
            }
            let rt = b.to_fen();
            assert_eq!(
                Board::from_fen(&rt).unwrap().to_fen(),
                rt,
                "FRC #{idx} roundtrip"
            );
        }
    }

    #[test]
    fn chess960_special_castling_modes_and_corrupt_standard_guard() {
        crate::attacks::init_attacks();
        // King-stay: Kg1 + Rh1 -> g1h1 => Kg1, Rf1
        let mut b_ks = Board::from_fen("4k3/8/8/8/8/8/8/6KR w H - 0 1").unwrap();
        let mv_ks = b_ks.parse_uci_move("g1h1").expect("g1h1 must parse");
        assert!(mv_ks.is_castle());
        assert_eq!(b_ks.move_to_uci(mv_ks), "g1h1");
        let u_ks = b_ks.make_move(mv_ks).expect("g1h1 legal");
        assert_eq!(b_ks.mailbox[6], Some((Color::White, Piece::King)));
        assert_eq!(b_ks.mailbox[5], Some((Color::White, Piece::Rook)));
        b_ks.unmake_move(mv_ks, u_ks);
        assert_eq!(b_ks.mailbox[6], Some((Color::White, Piece::King)));
        assert_eq!(b_ks.mailbox[7], Some((Color::White, Piece::Rook)));

        // Rook-stay: Ke1 + Rf1 -> e1f1 => Kg1, Rf1
        let mut b_rs = Board::from_fen("4k3/8/8/8/8/8/8/4KR2 w F - 0 1").unwrap();
        let mv_rs = b_rs.parse_uci_move("e1f1").expect("e1f1 must parse");
        let u_rs = b_rs.make_move(mv_rs).expect("e1f1 legal");
        assert_eq!(b_rs.mailbox[6], Some((Color::White, Piece::King)));
        assert_eq!(b_rs.mailbox[5], Some((Color::White, Piece::Rook)));
        b_rs.unmake_move(mv_rs, u_rs);
        assert_eq!(b_rs.mailbox[4], Some((Color::White, Piece::King)));
        assert_eq!(b_rs.mailbox[5], Some((Color::White, Piece::Rook)));

        // Swap: Rc1 + Kd1 -> d1c1 => Kc1, Rd1
        let mut b_sw = Board::from_fen("4k3/8/8/8/8/8/8/2RK4 w C - 0 1").unwrap();
        let mv_sw = b_sw.parse_uci_move("d1c1").expect("d1c1 must parse");
        let u_sw = b_sw.make_move(mv_sw).expect("d1c1 legal");
        assert_eq!(b_sw.mailbox[2], Some((Color::White, Piece::King)));
        assert_eq!(b_sw.mailbox[3], Some((Color::White, Piece::Rook)));
        b_sw.unmake_move(mv_sw, u_sw);
        assert_eq!(b_sw.mailbox[3], Some((Color::White, Piece::King)));
        assert_eq!(b_sw.mailbox[2], Some((Color::White, Piece::Rook)));

        // Attacked transit rejected (black rook attacking f1)
        let mut b_att = Board::from_fen("4kr2/8/8/8/8/8/8/4K2R w H - 0 1").unwrap();
        assert!(b_att.parse_uci_move("e1h1").is_none());

        // Pinned rook leaving king exposed on rank 1 rejected (Ra1, Rb1, Kc1 vs black rook h1)
        // Wait: b_pin uses Black rook on a1 pinning White rook on b1 to King on c1; queenside O-O-O moves rook off rank? No, castle Ra1 is Black; test Black rook attacking c1 via b1:
        let mut b_pin = Board::from_fen("4k3/8/8/8/8/8/8/rR1K4 w B - 0 1").unwrap();
        assert!(b_pin.parse_uci_move("d1b1").is_none());

        // Corrupt standard-chess FEN (Kd1, Rh1, K right, chess960=false) must NOT castle
        let mut b_std = Board::from_fen("4k3/8/8/8/8/8/8/3K3R w K - 0 1").unwrap();
        assert!(!b_std.chess960);
        assert!(!generate_legal_moves(&mut b_std)
            .iter()
            .any(|m| m.is_castle()));

        // X-FEN in Chess960 mode (`from_fen_ext(..., true)`) resolves outermost rook cleanly
        let mut b_xfen = Board::from_fen_ext("4k3/8/8/8/8/8/8/3K3R w K - 0 1", true).unwrap();
        assert!(b_xfen.chess960);
        assert_eq!(b_xfen.castle_rooks[0], 7);
        assert!(generate_legal_moves(&mut b_xfen)
            .iter()
            .any(|m| m.is_castle()));

        // Mixed X-FEN / Shredder-FEN auto-detects 960 before 'K' and round-trips cleanly
        let b_mix = Board::from_fen("4k3/8/8/8/8/8/8/RR1K2R1 w KB - 0 1").unwrap();
        assert!(b_mix.chess960);
        assert_eq!(b_mix.castle_rooks[0], 6); // g1, NOT h1!
        assert_eq!(b_mix.castle_rooks[1], 1); // b1
        let mix_rt = b_mix.to_fen();
        assert_eq!(Board::from_fen(&mix_rt).unwrap().to_fen(), mix_rt);

        // Duplicate same-side Shredder rights rejected
        assert!(Board::from_fen("4k3/8/8/8/8/8/8/RR1K4 w AB - 0 1").is_err());
    }

    #[test]
    fn null_move_blocks_false_search_repetition() {
        crate::attacks::init_attacks();
        let mut board = Board::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w - - 6 10").unwrap();
        let h0 = board.hash;
        assert_eq!(board.plies_from_null, u16::MAX);

        // m1 -> NULL -> m1^-1 -> NULL reproduces h0 across null moves (must NOT report repetition!)
        let m1 = board.parse_uci_move("a1b1").unwrap();
        let u1 = board.make_move(m1).unwrap();
        let (ep1, nh1, p1) = board.make_null_move();
        let m2 = board.parse_uci_move("b1a1").unwrap();
        let u2 = board.make_move(m2).unwrap();
        let (ep2, nh2, p2) = board.make_null_move();
        assert_eq!(board.hash, h0);
        assert_eq!(board.plies_from_null, 0);
        assert!(!board.is_search_repetition(4));
        assert!(!board.is_repetition());

        // Unmaking all 4 restores plies_from_null completely
        board.unmake_null_move(ep2, nh2, p2);
        board.unmake_move(m2, u2);
        board.unmake_null_move(ep1, nh1, p1);
        board.unmake_move(m1, u1);
        assert_eq!(board.hash, h0);
        assert_eq!(board.plies_from_null, u16::MAX);

        // Genuine 2-fold search repetition without null moves still triggers true
        let w1 = board.parse_uci_move("a1b1").unwrap();
        let uw1 = board.make_move(w1).unwrap();
        let b1 = board.parse_uci_move("a8b8").unwrap();
        let ub1 = board.make_move(b1).unwrap();
        let w2 = board.parse_uci_move("b1a1").unwrap();
        let uw2 = board.make_move(w2).unwrap();
        let b2 = board.parse_uci_move("b8a8").unwrap();
        let ub2 = board.make_move(b2).unwrap();
        assert_eq!(board.hash, h0);
        assert!(board.is_search_repetition(4));
        board.unmake_move(b2, ub2);
        board.unmake_move(w2, uw2);
        board.unmake_move(b1, ub1);
        board.unmake_move(w1, uw1);
    }
}
