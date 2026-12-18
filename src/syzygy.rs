//! Syzygy Endgame Tablebase probing (3-4-5-6-7 piece WDL & DTZ) via `shakmaty-syzygy`.

use std::path::Path;

use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess};
use shakmaty_syzygy::{Tablebase, Wdl};

use crate::board::Board;
use crate::types::Move;

pub const TB_WIN: i32 = 20_000;

pub struct SyzygyTablebase {
    tables: Tablebase<Chess>,
    max_pieces: u32,
}

impl SyzygyTablebase {
    pub fn load_dir(path: &str) -> Result<Self, String> {
        let p = Path::new(path);
        if !p.exists() {
            return Err(format!("Syzygy directory '{path}' does not exist"));
        }
        let mut tables = Tablebase::new();
        let added = tables
            .add_directory(p)
            .map_err(|e| format!("Failed to load Syzygy tables from '{path}': {e}"))?;
        if added == 0 {
            return Err(format!("No .rtbw/.rtbz tables found in '{path}'"));
        }
        let max_pieces = tables.max_pieces() as u32;
        Ok(Self { tables, max_pieces })
    }

    #[inline(always)]
    pub fn max_pieces(&self) -> u32 {
        self.max_pieces
    }

    fn to_shakmaty(board: &Board) -> Option<Chess> {
        let fen: Fen = board.to_fen().parse().ok()?;
        fen.into_position(CastlingMode::Standard).ok()
    }

    /// Probes Syzygy WDL tables inside search (fast path: only when pieces <= max_pieces, no castling, halfmove == 0).
    #[inline]
    pub fn probe_wdl(&self, board: &Board, ply: i32) -> Option<i32> {
        if self.max_pieces == 0
            || board.castling != 0
            || board.halfmove != 0
            || board.all_occupied.count_ones() > self.max_pieces
        {
            return None;
        }
        let pos = Self::to_shakmaty(board)?;
        let wdl = self.tables.probe_wdl_after_zeroing(&pos).ok()?;
        let score = match wdl {
            Wdl::Win => TB_WIN - ply,
            Wdl::Loss => -TB_WIN + ply,
            Wdl::Draw | Wdl::CursedWin | Wdl::BlessedLoss => 0,
        };
        Some(score)
    }

    /// Probes Syzygy DTZ tables at the root to pick the exact tablebase-optimal move immediately.
    pub fn probe_root_move(&self, board: &mut Board) -> Option<(Move, i32)> {
        if self.max_pieces == 0
            || board.castling != 0
            || board.all_occupied.count_ones() > self.max_pieces
        {
            return None;
        }
        let pos = Self::to_shakmaty(board)?;
        let (smv, dtz) = self.tables.best_move(&pos).ok()??;
        let uci = smv.to_uci(CastlingMode::Standard).to_string();
        let mv = board.parse_uci_move(&uci)?;
        // `best_move` returns DTZ from the opponent's perspective after the move, so negate for side-to-move
        let dtz_val = -dtz.ignore_rounding().0;
        let score = if dtz_val > 0 {
            TB_WIN - dtz_val
        } else if dtz_val < 0 {
            -TB_WIN - dtz_val
        } else {
            0
        };
        Some((mv, score))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syzygy_probes_4_piece_endgame() {
        if Path::new("syzygy").exists() {
            if let Ok(tb) = SyzygyTablebase::load_dir("syzygy") {
                assert!(tb.max_pieces() >= 4);
                // K+B+N vs K: White to move is a theoretical win in Syzygy!
                let mut board = Board::from_fen("8/8/8/8/B7/N7/K2k4/8 w - - 0 1").unwrap();
                let wdl = tb.probe_wdl(&board, 0);
                assert_eq!(wdl, Some(TB_WIN));
                let root = tb.probe_root_move(&mut board);
                assert!(root.is_some());
                assert!(root.unwrap().1 > 0);
            }
        }
    }
}
