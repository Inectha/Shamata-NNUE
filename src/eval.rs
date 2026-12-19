//! NNUE evaluation entry point for Shamata NNUE.
//!
//! Search nodes use the ply-indexed lazy `AccumulatorStack` directly on `Searcher`.
//! `eval::evaluate(&Board)` provides the standalone full-recompute NNUE evaluation
//! used by `human.rs` and root/diagnostic callers.

use crate::board::Board;
use crate::nnue;

pub const TEMPO: i32 = 15;

/// Evaluates the position from the side-to-move's perspective in centipawns
/// using the currently active NNUE network.
#[inline]
pub fn evaluate(board: &Board) -> i32 {
    let net = nnue::active_network();
    nnue::evaluate_board_full(board, &net).clamp(-30_000, 30_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startpos_evaluates_symmetrically_within_opening_range() {
        crate::attacks::init_attacks();
        let w_board = Board::startpos();
        let b_board =
            Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1").unwrap();
        let w_eval = evaluate(&w_board);
        let b_eval = evaluate(&b_board);
        assert_eq!(
            w_eval, b_eval,
            "startpos eval must be perspective-symmetric (w={w_eval}, b={b_eval})"
        );
        assert!(
            (-150..=150).contains(&w_eval),
            "expected sane NNUE startpos eval, got {w_eval}"
        );
    }

    #[test]
    fn material_advantage_is_reflected_for_side_to_move() {
        crate::attacks::init_attacks();
        let board = Board::from_fen("4k3/8/8/8/8/8/4Q3/4K3 w - - 0 1").unwrap();
        let w_eval = evaluate(&board);
        assert!(
            w_eval > 800 && w_eval < 3_000,
            "expected winning eval for white queen advantage, got {w_eval}"
        );

        let black_stm = Board::from_fen("4k3/8/8/8/8/8/4Q3/4K3 b - - 0 1").unwrap();
        let b_eval = evaluate(&black_stm);
        assert!(
            b_eval < -800 && b_eval > -3_000,
            "expected losing eval for black STM down a queen, got {b_eval}"
        );
    }
}
