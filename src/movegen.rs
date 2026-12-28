//! Zero-allocation stack MoveList, pseudo-legal/legal move generation, and perft.

use crate::attacks::{bishop_attacks, queen_attacks, rook_attacks};
use crate::bitboard::{
    bit, pop_lsb, Bitboard, KING_ATTACKS, KNIGHT_ATTACKS, NOT_FILE_A, NOT_FILE_H, PAWN_ATTACKS,
    RANK_2, RANK_7,
};
use crate::board::{Board, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ};
use crate::types::{Color, Move, Piece};

pub const MAX_MOVES: usize = 256;

/// Stack-allocated fixed-capacity move list (zero heap allocations during search).
#[derive(Clone)]
pub struct MoveList {
    pub moves: [Move; MAX_MOVES],
    pub len: usize,
}

impl MoveList {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            moves: [Move::NONE; MAX_MOVES],
            len: 0,
        }
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn push(&mut self, mv: Move) {
        debug_assert!(self.len < MAX_MOVES);
        self.moves[self.len] = mv;
        self.len += 1;
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

impl Default for MoveList {
    fn default() -> Self {
        Self::new()
    }
}

pub fn generate_pseudo_legal(board: &Board, moves: &mut MoveList) {
    moves.clear();
    let us = board.side;
    let them = us.opposite();
    let us_occ = board.occupied[us.index()];
    let them_occ = board.occupied[them.index()];
    let them_king = board.pieces[them.index()][Piece::King.index()];
    let them_targets = them_occ & !them_king;
    let blocked = us_occ | them_king;
    let all_occ = board.all_occupied;
    let empty = !all_occ;

    // 1. Pawns
    let pawns = board.pieces[us.index()][Piece::Pawn.index()];
    if us == Color::White {
        let single = (pawns << 8) & empty;
        let mut quiet_push = single & !0xFF00_0000_0000_0000;
        while quiet_push != 0 {
            let to = pop_lsb(&mut quiet_push);
            moves.push(Move::new(to - 8, to, Move::FLAG_QUIET));
        }
        let mut promo_push = single & 0xFF00_0000_0000_0000;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            let from = to - 8;
            moves.push(Move::new(from, to, Move::FLAG_PROMO_Q));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_R));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_B));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_N));
        }

        let mut double_push = (((pawns & RANK_2) << 8) & empty) << 8 & empty;
        while double_push != 0 {
            let to = pop_lsb(&mut double_push);
            moves.push(Move::new(to - 16, to, Move::FLAG_DOUBLE_PAWN));
        }

        let mut left_caps = ((pawns & NOT_FILE_A) << 7) & them_targets;
        while left_caps != 0 {
            let to = pop_lsb(&mut left_caps);
            let from = to - 7;
            if to >= 56 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }

        let mut right_caps = ((pawns & NOT_FILE_H) << 9) & them_targets;
        while right_caps != 0 {
            let to = pop_lsb(&mut right_caps);
            let from = to - 9;
            if to >= 56 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
    } else {
        let single = (pawns >> 8) & empty;
        let mut quiet_push = single & !0x0000_0000_0000_00FF;
        while quiet_push != 0 {
            let to = pop_lsb(&mut quiet_push);
            moves.push(Move::new(to + 8, to, Move::FLAG_QUIET));
        }
        let mut promo_push = single & 0x0000_0000_0000_00FF;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            let from = to + 8;
            moves.push(Move::new(from, to, Move::FLAG_PROMO_Q));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_R));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_B));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_N));
        }

        let mut double_push = (((pawns & RANK_7) >> 8) & empty) >> 8 & empty;
        while double_push != 0 {
            let to = pop_lsb(&mut double_push);
            moves.push(Move::new(to + 16, to, Move::FLAG_DOUBLE_PAWN));
        }

        let mut left_caps = ((pawns & NOT_FILE_A) >> 9) & them_targets;
        while left_caps != 0 {
            let to = pop_lsb(&mut left_caps);
            let from = to + 9;
            if to < 8 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }

        let mut right_caps = ((pawns & NOT_FILE_H) >> 7) & them_targets;
        while right_caps != 0 {
            let to = pop_lsb(&mut right_caps);
            let from = to + 7;
            if to < 8 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
    }

    // En passant
    if let Some(ep_sq) = board.ep_square {
        let mut attackers = PAWN_ATTACKS[them.index()][ep_sq as usize] & pawns;
        while attackers != 0 {
            let from = pop_lsb(&mut attackers);
            moves.push(Move::new(from, ep_sq, Move::FLAG_EP_CAPTURE));
        }
    }

    // 2. Knights
    let mut knights = board.pieces[us.index()][Piece::Knight.index()];
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        push_attacks(
            from,
            KNIGHT_ATTACKS[from as usize] & !blocked,
            them_occ,
            moves,
        );
    }

    // 3. Bishops
    let mut bishops = board.pieces[us.index()][Piece::Bishop.index()];
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        push_attacks(
            from,
            bishop_attacks(from, all_occ) & !blocked,
            them_occ,
            moves,
        );
    }

    // 4. Rooks
    let mut rooks = board.pieces[us.index()][Piece::Rook.index()];
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        push_attacks(
            from,
            rook_attacks(from, all_occ) & !blocked,
            them_occ,
            moves,
        );
    }

    // 5. Queens
    let mut queens = board.pieces[us.index()][Piece::Queen.index()];
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        push_attacks(
            from,
            queen_attacks(from, all_occ) & !blocked,
            them_occ,
            moves,
        );
    }

    // 6. King + Castling
    let k_sq = board.king_square(us);
    push_attacks(
        k_sq,
        KING_ATTACKS[k_sq as usize] & !blocked,
        them_occ,
        moves,
    );

    if us == Color::White {
        if let Some(mv) = can_castle(board, Color::White, true) {
            moves.push(mv);
        }
        if let Some(mv) = can_castle(board, Color::White, false) {
            moves.push(mv);
        }
    } else {
        if let Some(mv) = can_castle(board, Color::Black, true) {
            moves.push(mv);
        }
        if let Some(mv) = can_castle(board, Color::Black, false) {
            moves.push(mv);
        }
    }
}

#[inline(always)]
fn push_attacks(from: u8, mut targets: Bitboard, them_occ: Bitboard, moves: &mut MoveList) {
    let mut caps = targets & them_occ;
    targets &= !them_occ;
    while caps != 0 {
        let to = pop_lsb(&mut caps);
        moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
    }
    while targets != 0 {
        let to = pop_lsb(&mut targets);
        moves.push(Move::new(from, to, Move::FLAG_QUIET));
    }
}

pub fn generate_legal_moves(board: &mut Board) -> Vec<Move> {
    let mut pseudo = MoveList::new();
    generate_pseudo_legal(board, &mut pseudo);
    let mut legal = Vec::with_capacity(pseudo.len);
    for &mv in pseudo.as_slice() {
        if let Some(undo) = board.make_move(mv) {
            board.unmake_move(mv, undo);
            legal.push(mv);
        }
    }
    legal
}

/// Generates pseudo-legal captures and queen promotions (for Quiescence Search).
pub fn generate_tactical(board: &Board, moves: &mut MoveList) {
    moves.clear();
    let us = board.side;
    let them = us.opposite();
    let them_occ = board.occupied[them.index()] & !board.pieces[them.index()][Piece::King.index()];
    let all_occ = board.all_occupied;
    let empty = !all_occ;

    let pawns = board.pieces[us.index()][Piece::Pawn.index()];
    if us == Color::White {
        let mut promo_push = ((pawns << 8) & empty) & 0xFF00_0000_0000_0000;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            moves.push(Move::new(to - 8, to, Move::FLAG_PROMO_Q));
        }
        let mut left_caps = ((pawns & NOT_FILE_A) << 7) & them_occ;
        while left_caps != 0 {
            let to = pop_lsb(&mut left_caps);
            let from = to - 7;
            if to >= 56 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
        let mut right_caps = ((pawns & NOT_FILE_H) << 9) & them_occ;
        while right_caps != 0 {
            let to = pop_lsb(&mut right_caps);
            let from = to - 9;
            if to >= 56 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
    } else {
        let mut promo_push = ((pawns >> 8) & empty) & 0x0000_0000_0000_00FF;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            moves.push(Move::new(to + 8, to, Move::FLAG_PROMO_Q));
        }
        let mut left_caps = ((pawns & NOT_FILE_A) >> 9) & them_occ;
        while left_caps != 0 {
            let to = pop_lsb(&mut left_caps);
            let from = to + 9;
            if to < 8 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
        let mut right_caps = ((pawns & NOT_FILE_H) >> 7) & them_occ;
        while right_caps != 0 {
            let to = pop_lsb(&mut right_caps);
            let from = to + 7;
            if to < 8 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
    }

    if let Some(ep_sq) = board.ep_square {
        let mut attackers = PAWN_ATTACKS[them.index()][ep_sq as usize] & pawns;
        while attackers != 0 {
            let from = pop_lsb(&mut attackers);
            moves.push(Move::new(from, ep_sq, Move::FLAG_EP_CAPTURE));
        }
    }

    let mut knights = board.pieces[us.index()][Piece::Knight.index()];
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut caps = KNIGHT_ATTACKS[from as usize] & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let mut bishops = board.pieces[us.index()][Piece::Bishop.index()];
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut caps = bishop_attacks(from, all_occ) & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let mut rooks = board.pieces[us.index()][Piece::Rook.index()];
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut caps = rook_attacks(from, all_occ) & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let mut queens = board.pieces[us.index()][Piece::Queen.index()];
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut caps = queen_attacks(from, all_occ) & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let k_sq = board.king_square(us);
    let mut k_caps = KING_ATTACKS[k_sq as usize] & them_occ;
    while k_caps != 0 {
        let to = pop_lsb(&mut k_caps);
        moves.push(Move::new(k_sq, to, Move::FLAG_CAPTURE));
    }
}

/// Generates all pseudo-legal tactical moves (captures, en passant, and all 4 promotion types) for staged PVS.
pub fn generate_tactical_all(board: &Board, moves: &mut MoveList) {
    moves.clear();
    let us = board.side;
    let them = us.opposite();
    let them_occ = board.occupied[them.index()] & !board.pieces[them.index()][Piece::King.index()];
    let all_occ = board.all_occupied;
    let empty = !all_occ;

    let pawns = board.pieces[us.index()][Piece::Pawn.index()];
    if us == Color::White {
        let mut promo_push = ((pawns << 8) & empty) & 0xFF00_0000_0000_0000;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            let from = to - 8;
            moves.push(Move::new(from, to, Move::FLAG_PROMO_Q));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_R));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_B));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_N));
        }
        let mut left_caps = ((pawns & NOT_FILE_A) << 7) & them_occ;
        while left_caps != 0 {
            let to = pop_lsb(&mut left_caps);
            let from = to - 7;
            if to >= 56 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
        let mut right_caps = ((pawns & NOT_FILE_H) << 9) & them_occ;
        while right_caps != 0 {
            let to = pop_lsb(&mut right_caps);
            let from = to - 9;
            if to >= 56 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
    } else {
        let mut promo_push = ((pawns >> 8) & empty) & 0x0000_0000_0000_00FF;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            let from = to + 8;
            moves.push(Move::new(from, to, Move::FLAG_PROMO_Q));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_R));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_B));
            moves.push(Move::new(from, to, Move::FLAG_PROMO_N));
        }
        let mut left_caps = ((pawns & NOT_FILE_A) >> 9) & them_occ;
        while left_caps != 0 {
            let to = pop_lsb(&mut left_caps);
            let from = to + 9;
            if to < 8 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
        let mut right_caps = ((pawns & NOT_FILE_H) >> 7) & them_occ;
        while right_caps != 0 {
            let to = pop_lsb(&mut right_caps);
            let from = to + 7;
            if to < 8 {
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_Q));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_R));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_B));
                moves.push(Move::new(from, to, Move::FLAG_PROMO_CAP_N));
            } else {
                moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
            }
        }
    }

    if let Some(ep_sq) = board.ep_square {
        let mut attackers = PAWN_ATTACKS[them.index()][ep_sq as usize] & pawns;
        while attackers != 0 {
            let from = pop_lsb(&mut attackers);
            moves.push(Move::new(from, ep_sq, Move::FLAG_EP_CAPTURE));
        }
    }

    let mut knights = board.pieces[us.index()][Piece::Knight.index()];
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut caps = KNIGHT_ATTACKS[from as usize] & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let mut bishops = board.pieces[us.index()][Piece::Bishop.index()];
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut caps = bishop_attacks(from, all_occ) & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let mut rooks = board.pieces[us.index()][Piece::Rook.index()];
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut caps = rook_attacks(from, all_occ) & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let mut queens = board.pieces[us.index()][Piece::Queen.index()];
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut caps = queen_attacks(from, all_occ) & them_occ;
        while caps != 0 {
            let to = pop_lsb(&mut caps);
            moves.push(Move::new(from, to, Move::FLAG_CAPTURE));
        }
    }

    let k_sq = board.king_square(us);
    let mut k_caps = KING_ATTACKS[k_sq as usize] & them_occ;
    while k_caps != 0 {
        let to = pop_lsb(&mut k_caps);
        moves.push(Move::new(k_sq, to, Move::FLAG_CAPTURE));
    }
}

/// Generates all pseudo-legal quiet moves (non-captures, non-promotions, plus castling) for staged PVS.
pub fn generate_quiets(board: &Board, moves: &mut MoveList) {
    moves.clear();
    let us = board.side;
    let all_occ = board.all_occupied;
    let empty = !all_occ;

    let pawns = board.pieces[us.index()][Piece::Pawn.index()];
    if us == Color::White {
        let single = (pawns << 8) & empty;
        let mut quiet_push = single & !0xFF00_0000_0000_0000;
        while quiet_push != 0 {
            let to = pop_lsb(&mut quiet_push);
            moves.push(Move::new(to - 8, to, Move::FLAG_QUIET));
        }
        let mut double_push = (((pawns & RANK_2) << 8) & empty) << 8 & empty;
        while double_push != 0 {
            let to = pop_lsb(&mut double_push);
            moves.push(Move::new(to - 16, to, Move::FLAG_DOUBLE_PAWN));
        }
    } else {
        let single = (pawns >> 8) & empty;
        let mut quiet_push = single & !0x0000_0000_0000_00FF;
        while quiet_push != 0 {
            let to = pop_lsb(&mut quiet_push);
            moves.push(Move::new(to + 8, to, Move::FLAG_QUIET));
        }
        let mut double_push = (((pawns & RANK_7) >> 8) & empty) >> 8 & empty;
        while double_push != 0 {
            let to = pop_lsb(&mut double_push);
            moves.push(Move::new(to + 16, to, Move::FLAG_DOUBLE_PAWN));
        }
    }

    let mut knights = board.pieces[us.index()][Piece::Knight.index()];
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut targets = KNIGHT_ATTACKS[from as usize] & empty;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            moves.push(Move::new(from, to, Move::FLAG_QUIET));
        }
    }

    let mut bishops = board.pieces[us.index()][Piece::Bishop.index()];
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut targets = bishop_attacks(from, all_occ) & empty;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            moves.push(Move::new(from, to, Move::FLAG_QUIET));
        }
    }

    let mut rooks = board.pieces[us.index()][Piece::Rook.index()];
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut targets = rook_attacks(from, all_occ) & empty;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            moves.push(Move::new(from, to, Move::FLAG_QUIET));
        }
    }

    let mut queens = board.pieces[us.index()][Piece::Queen.index()];
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut targets = queen_attacks(from, all_occ) & empty;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            moves.push(Move::new(from, to, Move::FLAG_QUIET));
        }
    }

    let k_sq = board.king_square(us);
    let mut k_targets = KING_ATTACKS[k_sq as usize] & empty;
    while k_targets != 0 {
        let to = pop_lsb(&mut k_targets);
        moves.push(Move::new(k_sq, to, Move::FLAG_QUIET));
    }

    if us == Color::White {
        if let Some(mv) = can_castle(board, Color::White, true) {
            moves.push(mv);
        }
        if let Some(mv) = can_castle(board, Color::White, false) {
            moves.push(mv);
        }
    } else {
        if let Some(mv) = can_castle(board, Color::Black, true) {
            moves.push(mv);
        }
        if let Some(mv) = can_castle(board, Color::Black, false) {
            moves.push(mv);
        }
    }
}

/// Validates and returns the castling `Move` for standard and Chess960/Freestyle Chess.
/// Handles king-stay, rook-stay, swap, and all path/attack checks uniformly.
#[inline]
pub fn can_castle(board: &Board, us: Color, king_side: bool) -> Option<Move> {
    let (right_bit, rook_sq, back_rank, k_to, r_to, flag) = match (us, king_side) {
        (Color::White, true) => (
            CASTLE_WK,
            board.castle_rooks[0],
            0u8,
            6u8,
            5u8,
            Move::FLAG_KING_CASTLE,
        ),
        (Color::White, false) => (
            CASTLE_WQ,
            board.castle_rooks[1],
            0u8,
            2u8,
            3u8,
            Move::FLAG_QUEEN_CASTLE,
        ),
        (Color::Black, true) => (
            CASTLE_BK,
            board.castle_rooks[2],
            7u8,
            62u8,
            61u8,
            Move::FLAG_KING_CASTLE,
        ),
        (Color::Black, false) => (
            CASTLE_BQ,
            board.castle_rooks[3],
            7u8,
            58u8,
            59u8,
            Move::FLAG_QUEEN_CASTLE,
        ),
    };
    if (board.castling & right_bit) == 0 {
        return None;
    }
    let k_from = board.king_square(us);
    if !board.chess960 && k_from != if us == Color::White { 4 } else { 60 } {
        return None;
    }
    if k_from / 8 != back_rank
        || rook_sq / 8 != back_rank
        || board.mailbox[rook_sq as usize] != Some((us, Piece::Rook))
    {
        return None;
    }

    let k_lo = k_from.min(k_to);
    let k_hi = k_from.max(k_to);
    let r_lo = rook_sq.min(r_to);
    let r_hi = rook_sq.max(r_to);

    let mut path = 0u64;
    for sq in k_lo..=k_hi {
        path |= bit(sq);
    }
    for sq in r_lo..=r_hi {
        path |= bit(sq);
    }
    let occ_without_pair = board.all_occupied & !(bit(k_from) | bit(rook_sq));
    if (occ_without_pair & path) != 0 {
        return None;
    }

    let them = us.opposite();
    for sq in k_lo..=k_hi {
        if board.is_square_attacked(sq, them) {
            return None;
        }
    }
    Some(Move::new(k_from, k_to, flag))
}

/// Validates whether a move (e.g. from the Transposition Table) is pseudo-legal on `board`.
pub fn is_pseudo_legal(board: &Board, mv: Move) -> bool {
    if mv == Move::NONE {
        return false;
    }
    let us = board.side;
    // Handle castling BEFORE `from == to` and `mailbox[to].is_some()` so Chess960
    // king-stay (`g1g1`) and rook-swap (`d1c1`) castling validate cleanly.
    if mv.is_castle() {
        let ks = mv.flag() == Move::FLAG_KING_CASTLE;
        return can_castle(board, us, ks) == Some(mv);
    }
    let from = mv.from_sq();
    let to = mv.to_sq();
    if from == to {
        return false;
    }
    let them = us.opposite();
    let Some((c, piece)) = board.mailbox[from as usize] else {
        return false;
    };
    if c != us {
        return false;
    }

    let flag = mv.flag();
    if flag == Move::FLAG_EP_CAPTURE {
        return piece == Piece::Pawn
            && board.ep_square == Some(to)
            && board.mailbox[to as usize].is_none()
            && (PAWN_ATTACKS[us.index()][from as usize] & bit(to)) != 0;
    }

    if mv.is_capture() {
        match board.mailbox[to as usize] {
            Some((tc, tp)) if tc == them && tp != Piece::King => {}
            _ => return false,
        }
    } else if board.mailbox[to as usize].is_some() {
        return false;
    }

    match piece {
        Piece::Pawn => {
            let is_promo_rank = if us == Color::White { to >= 56 } else { to < 8 };
            if is_promo_rank != mv.is_promotion() {
                return false;
            }
            if flag == Move::FLAG_DOUBLE_PAWN {
                if us == Color::White {
                    from / 8 == 1 && to == from + 16 && board.mailbox[(from + 8) as usize].is_none()
                } else {
                    from / 8 == 6 && from == to + 16 && board.mailbox[(from - 8) as usize].is_none()
                }
            } else if mv.is_capture() {
                (PAWN_ATTACKS[us.index()][from as usize] & bit(to)) != 0
            } else if !mv.is_promotion() && flag != Move::FLAG_QUIET {
                false
            } else if us == Color::White {
                to == from + 8
            } else {
                from == to + 8
            }
        }
        Piece::Knight => {
            (flag == Move::FLAG_QUIET || flag == Move::FLAG_CAPTURE)
                && (KNIGHT_ATTACKS[from as usize] & bit(to)) != 0
        }
        Piece::Bishop => {
            (flag == Move::FLAG_QUIET || flag == Move::FLAG_CAPTURE)
                && (bishop_attacks(from, board.all_occupied) & bit(to)) != 0
        }
        Piece::Rook => {
            (flag == Move::FLAG_QUIET || flag == Move::FLAG_CAPTURE)
                && (rook_attacks(from, board.all_occupied) & bit(to)) != 0
        }
        Piece::Queen => {
            (flag == Move::FLAG_QUIET || flag == Move::FLAG_CAPTURE)
                && (queen_attacks(from, board.all_occupied) & bit(to)) != 0
        }
        Piece::King => {
            (flag == Move::FLAG_QUIET || flag == Move::FLAG_CAPTURE)
                && (KING_ATTACKS[from as usize] & bit(to)) != 0
        }
    }
}

pub fn perft(board: &mut Board, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut moves = MoveList::new();
    generate_pseudo_legal(board, &mut moves);

    if depth == 1 {
        let mut count = 0;
        for &mv in moves.as_slice() {
            if let Some(undo) = board.make_move(mv) {
                board.unmake_move(mv, undo);
                count += 1;
            }
        }
        return count;
    }

    let mut nodes = 0;
    for &mv in moves.as_slice() {
        if let Some(undo) = board.make_move(mv) {
            nodes += perft(board, depth - 1);
            board.unmake_move(mv, undo);
        }
    }
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perft_startpos() {
        let mut board = Board::startpos();
        assert_eq!(perft(&mut board, 1), 20);
        assert_eq!(perft(&mut board, 2), 400);
        assert_eq!(perft(&mut board, 3), 8_902);
        assert_eq!(perft(&mut board, 4), 197_281);
    }

    #[test]
    fn perft_kiwipete() {
        let mut board =
            Board::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1")
                .unwrap();
        assert_eq!(perft(&mut board, 1), 48);
        assert_eq!(perft(&mut board, 2), 2_039);
        assert_eq!(perft(&mut board, 3), 97_862);
    }

    #[test]
    fn perft_ep_pin_and_promotions() {
        let mut board = Board::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").unwrap();
        assert_eq!(perft(&mut board, 1), 14);
        assert_eq!(perft(&mut board, 2), 191);
        assert_eq!(perft(&mut board, 3), 2_812);
        assert_eq!(perft(&mut board, 4), 43_238);
    }

    #[test]
    fn staged_movegen_matches_pseudo_legal_and_validator() {
        let fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        ];
        for fen in fens {
            let board = Board::from_fen(fen).unwrap();
            let mut full = MoveList::new();
            let mut tact = MoveList::new();
            let mut quiets = MoveList::new();
            generate_pseudo_legal(&board, &mut full);
            generate_tactical_all(&board, &mut tact);
            generate_quiets(&board, &mut quiets);

            let mut full_vec: Vec<u16> = full.as_slice().iter().map(|m| m.0).collect();
            let mut split_vec: Vec<u16> = tact
                .as_slice()
                .iter()
                .chain(quiets.as_slice().iter())
                .map(|m| m.0)
                .collect();
            full_vec.sort_unstable();
            split_vec.sort_unstable();
            assert_eq!(full_vec, split_vec, "Staged movegen mismatch on FEN {fen}");

            for &mv in full.as_slice() {
                assert!(
                    is_pseudo_legal(&board, mv),
                    "is_pseudo_legal rejected valid move {} on FEN {}",
                    mv.to_uci(),
                    fen
                );
            }
            assert!(!is_pseudo_legal(&board, Move::NONE));
        }
    }

    #[test]
    fn movegen_and_make_move_never_capture_enemy_king() {
        crate::attacks::init_attacks();
        // Position where Black king on g7 is already attacked by White bishop on c3.
        let mut board = Board::from_fen("8/1p3pk1/p2b2p1/3P4/8/2B3P1/PP3PK1/8 w - - 0 42").unwrap();
        let king_cap = Move::new(18, 54, Move::FLAG_CAPTURE); // c3g7

        let mut full = MoveList::new();
        generate_pseudo_legal(&board, &mut full);
        assert!(!full.as_slice().contains(&king_cap));

        let mut tact = MoveList::new();
        generate_tactical(&board, &mut tact);
        assert!(!tact.as_slice().contains(&king_cap));

        let mut tact_all = MoveList::new();
        generate_tactical_all(&board, &mut tact_all);
        assert!(!tact_all.as_slice().contains(&king_cap));

        assert!(!is_pseudo_legal(&board, king_cap));
        assert!(!generate_legal_moves(&mut board).contains(&king_cap));

        let hash_before = board.hash;
        assert!(board.make_move(king_cap).is_none());
        assert_eq!(board.hash, hash_before);
        assert_eq!(board.king_square(Color::Black), 54);
    }

    #[test]
    fn chess960_perft_and_castle_non_capture_invariants() {
        crate::attacks::init_attacks();
        // Position #518 matches standard chess perft(3) == 8902.
        let mut start518 = Board::from_fen(&Board::scharnagl_fen(518)).unwrap();
        assert!(start518.chess960);
        assert_eq!(perft(&mut start518, 3), 8902);

        // King-stay (g1h1), rook-stay (e1f1), swap (d1c1), and corner (b1a1) castling cases.
        let cases = [
            ("4k3/8/8/8/8/8/8/6KR w H - 0 1", "g1h1"),
            ("4k3/8/8/8/8/8/8/4KR2 w F - 0 1", "e1f1"),
            ("4k3/8/8/8/8/8/8/2RK4 w C - 0 1", "d1c1"),
            ("4k3/8/8/8/8/8/8/RK6 w A - 0 1", "b1a1"),
        ];
        for (fen, expected_uci) in cases {
            let mut b = Board::from_fen(fen).unwrap();
            assert!(b.chess960);
            let legal = generate_legal_moves(&mut b);
            let castle_mv = legal
                .iter()
                .copied()
                .find(|m| m.is_castle())
                .unwrap_or_else(|| panic!("expected castling move on {fen}"));
            assert_eq!(b.move_to_uci(castle_mv), expected_uci);
            assert!(!castle_mv.is_capture());
            assert!(is_pseudo_legal(&b, castle_mv));
            assert!(crate::see::see_ge(&b, castle_mv, 0));
            assert!(!crate::see::see_ge(&b, castle_mv, 1));

            let mut tact = MoveList::new();
            generate_tactical(&b, &mut tact);
            assert!(!tact.as_slice().contains(&castle_mv));

            let mut tact_all = MoveList::new();
            generate_tactical_all(&b, &mut tact_all);
            assert!(!tact_all.as_slice().contains(&castle_mv));
        }
    }
}
