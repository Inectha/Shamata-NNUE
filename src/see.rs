//! Static Exchange Evaluation (SEE) with full x-ray slider battery support.

use crate::attacks::{bishop_attacks, rook_attacks};
use crate::bitboard::{bit, lsb, Bitboard, KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKS};
use crate::board::Board;
use crate::types::{Color, Move, Piece};

pub const SEE_VALUES: [i32; 6] = [100, 320, 330, 500, 950, 20_000];

#[inline(always)]
fn all_attackers_to(board: &Board, sq: u8, occ: Bitboard) -> Bitboard {
    let s = sq as usize;
    let wp = PAWN_ATTACKS[Color::Black.index()][s] & board.pieces[0][Piece::Pawn.index()];
    let bp = PAWN_ATTACKS[Color::White.index()][s] & board.pieces[1][Piece::Pawn.index()];
    let knights = KNIGHT_ATTACKS[s]
        & (board.pieces[0][Piece::Knight.index()] | board.pieces[1][Piece::Knight.index()]);
    let kings = KING_ATTACKS[s]
        & (board.pieces[0][Piece::King.index()] | board.pieces[1][Piece::King.index()]);
    let diag = bishop_attacks(sq, occ)
        & (board.pieces[0][Piece::Bishop.index()]
            | board.pieces[1][Piece::Bishop.index()]
            | board.pieces[0][Piece::Queen.index()]
            | board.pieces[1][Piece::Queen.index()]);
    let ortho = rook_attacks(sq, occ)
        & (board.pieces[0][Piece::Rook.index()]
            | board.pieces[1][Piece::Rook.index()]
            | board.pieces[0][Piece::Queen.index()]
            | board.pieces[1][Piece::Queen.index()]);

    (wp | bp | knights | kings | diag | ortho) & occ
}

#[inline(always)]
fn least_valuable_attacker(board: &Board, side: Color, attackers: Bitboard) -> Option<(u8, Piece)> {
    let c = side.index();
    const ORDER: [Piece; 6] = [
        Piece::Pawn,
        Piece::Knight,
        Piece::Bishop,
        Piece::Rook,
        Piece::Queen,
        Piece::King,
    ];
    for p in ORDER {
        let bb = attackers & board.pieces[c][p.index()];
        if bb != 0 {
            return Some((lsb(bb), p));
        }
    }
    None
}

/// Returns true if the Static Exchange Evaluation of `mv` is >= `threshold`.
pub fn see_ge(board: &Board, mv: Move, threshold: i32) -> bool {
    // Castling (including Chess960 KxR wire encoding) is never a material capture.
    if mv.is_castle() {
        return 0 >= threshold;
    }
    let from = mv.from_sq();
    let to = mv.to_sq();
    let flag = mv.flag();

    let Some((_, moved_piece)) = board.mailbox[from as usize] else {
        return false;
    };

    // Initial captured value
    let mut value = if flag == Move::FLAG_EP_CAPTURE {
        SEE_VALUES[Piece::Pawn.index()]
    } else if let Some((_, cap)) = board.mailbox[to as usize] {
        SEE_VALUES[cap.index()]
    } else {
        0
    };

    // Promotion gain
    let mut attacker_piece = moved_piece;
    if let Some(promo) = mv.promo_piece() {
        value += SEE_VALUES[promo.index()] - SEE_VALUES[Piece::Pawn.index()];
        attacker_piece = promo;
    }

    // Even if we don't lose our piece, can we reach threshold?
    let mut balance = value - threshold;
    if balance < 0 {
        return false;
    }

    // Even if we immediately lose our moved piece for free, do we still beat threshold?
    balance -= SEE_VALUES[attacker_piece.index()];
    if balance >= 0 {
        return true;
    }

    let mut occ = (board.all_occupied ^ bit(from)) | bit(to);
    if flag == Move::FLAG_EP_CAPTURE {
        let cap_sq = if board.side == Color::White {
            to - 8
        } else {
            to + 8
        };
        occ ^= bit(cap_sq);
    }

    let diag_sliders = board.pieces[0][Piece::Bishop.index()]
        | board.pieces[1][Piece::Bishop.index()]
        | board.pieces[0][Piece::Queen.index()]
        | board.pieces[1][Piece::Queen.index()];
    let ortho_sliders = board.pieces[0][Piece::Rook.index()]
        | board.pieces[1][Piece::Rook.index()]
        | board.pieces[0][Piece::Queen.index()]
        | board.pieces[1][Piece::Queen.index()];

    let mut attackers = all_attackers_to(board, to, occ);
    let mut stm = board.side.opposite();
    let mut res = 1; // 1 = original mover currently winning, 0 = opponent winning

    loop {
        attackers &= occ;
        let own_attackers = attackers & board.occupied[stm.index()];
        if own_attackers == 0 {
            break;
        }

        let Some((att_sq, att_piece)) = least_valuable_attacker(board, stm, own_attackers) else {
            break;
        };

        res ^= 1;
        balance = -balance - 1 - SEE_VALUES[att_piece.index()];
        if balance >= 0 {
            // If king recaptures while opponent still has attackers, king capture is illegal
            if att_piece == Piece::King && (attackers & board.occupied[stm.opposite().index()]) != 0
            {
                res ^= 1;
            }
            break;
        }

        occ ^= bit(att_sq);

        // Reveal x-ray attackers behind removed piece
        if matches!(att_piece, Piece::Pawn | Piece::Bishop | Piece::Queen) {
            attackers |= bishop_attacks(to, occ) & diag_sliders;
        }
        if matches!(att_piece, Piece::Rook | Piece::Queen) {
            attackers |= rook_attacks(to, occ) & ortho_sliders;
        }

        stm = stm.opposite();
    }

    res != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn see_distinguishes_good_and_bad_captures() {
        // White Q on d1, Black pawn on d5 defended by Black pawn on e6
        let board = Board::from_fen("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1").unwrap();
        let qxd5 = Move::new(3, 35, Move::FLAG_CAPTURE);
        assert!(
            !see_ge(&board, qxd5, 0),
            "Qxd5 defended by e6 should fail SEE >= 0"
        );

        // White N on c3 takes undefended Black pawn on d5
        let board2 = Board::from_fen("4k3/8/8/3p4/8/2N5/8/4K3 w - - 0 1").unwrap();
        let nxd5 = Move::new(18, 35, Move::FLAG_CAPTURE);
        assert!(see_ge(&board2, nxd5, 0));
    }

    #[test]
    fn see_handles_xray_battery() {
        // White R on e1 + White Q on e2 attacking Black R on e7 defended by Black R on e8
        // 1. Rxe7 Rxe7 2. Qxe7 -> White wins a Rook (+500)
        let board = Board::from_fen("4r1k1/4r3/8/8/8/8/4Q3/4R1K1 w - - 0 1").unwrap();
        let rxe7 = Move::new(4, 52, Move::FLAG_CAPTURE);
        assert!(see_ge(&board, rxe7, 0));
        assert!(see_ge(&board, rxe7, 400));
    }
}
