//! 64-byte aligned Dual-Perspective `Accumulator`, compact `DirtyPiece` deltas,
//! and zero-allocation ply-indexed lazy `AccumulatorStack` for `Searcher`.

use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};

use super::{feature_pair, simd, NnueNetwork, HL};
use crate::bitboard::pop_lsb;
use crate::board::{Board, UndoInfo};
use crate::types::{Color, Move, Piece};

/// Ply capacity for `AccumulatorStack` (covers `MAX_PLY = 64` plus deep qsearch overhang).
pub const ACC_STACK_SIZE: usize = 128;

/// 64-byte aligned dual-perspective accumulator (`[Color::White (0), Color::Black (1)]`).
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct Accumulator {
    pub vals: [[i16; HL]; 2],
}

impl Accumulator {
    /// Recomputes both White and Black accumulators from scratch by scanning the 12 piece bitboards.
    pub fn refresh_from_board(&mut self, board: &Board, net: &NnueNetwork) {
        let w = net.as_v1();
        self.vals[0] = w.feature_biases;
        self.vals[1] = w.feature_biases;

        for color in [Color::White, Color::Black] {
            let c_idx = color.index();
            for piece in [
                Piece::Pawn,
                Piece::Knight,
                Piece::Bishop,
                Piece::Rook,
                Piece::Queen,
                Piece::King,
            ] {
                let mut bb = board.pieces[c_idx][piece.index()];
                while bb != 0 {
                    let sq = pop_lsb(&mut bb);
                    let [w_feat, b_feat] = feature_pair(color, piece, sq);
                    simd::add_feature_inplace(
                        &mut self.vals[0],
                        &w.feature_weights[w_feat as usize],
                    );
                    simd::add_feature_inplace(
                        &mut self.vals[1],
                        &w.feature_weights[b_feat as usize],
                    );
                }
            }
        }
    }
}

/// Compact pre-indexed `[white_feat, black_feat]` feature delta for a single legal move.
#[repr(C, u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirtyPiece {
    /// Null-move or root position: zero features changed in either perspective.
    None,
    /// Quiet move, double pawn push, or quiet promotion (`+1, -1`).
    Add1Sub1 { add1: [u16; 2], sub1: [u16; 2] },
    /// Normal capture, en-passant capture, or capture-promotion (`+1, -2`).
    Add1Sub2 {
        add1: [u16; 2],
        sub1: [u16; 2],
        sub2: [u16; 2],
    },
    /// King-side or Queen-side castling (`+2, -2`).
    Add2Sub2 {
        add1: [u16; 2],
        add2: [u16; 2],
        sub1: [u16; 2],
        sub2: [u16; 2],
    },
}

impl DirtyPiece {
    /// Builds the exact `DirtyPiece` delta right after `board.make_move(mv)` returns `Some(undo)`.
    ///
    /// Calling this after `make_move` succeeds avoids any work on illegal pseudo-legal moves.
    #[inline]
    pub fn from_made_move(board_after: &Board, mv: Move, undo: &UndoInfo) -> Self {
        let them = board_after.side;
        let us = them.opposite();
        let from = mv.from_sq();
        let to = mv.to_sq();
        let flag = mv.flag();

        match flag {
            Move::FLAG_KING_CASTLE => {
                let (r_from, r_to) = if us == Color::White {
                    (board_after.castle_rooks[0], 5)
                } else {
                    (board_after.castle_rooks[2], 61)
                };
                Self::Add2Sub2 {
                    add1: feature_pair(us, Piece::King, to),
                    add2: feature_pair(us, Piece::Rook, r_to),
                    sub1: feature_pair(us, Piece::King, from),
                    sub2: feature_pair(us, Piece::Rook, r_from),
                }
            }
            Move::FLAG_QUEEN_CASTLE => {
                let (r_from, r_to) = if us == Color::White {
                    (board_after.castle_rooks[1], 3)
                } else {
                    (board_after.castle_rooks[3], 59)
                };
                Self::Add2Sub2 {
                    add1: feature_pair(us, Piece::King, to),
                    add2: feature_pair(us, Piece::Rook, r_to),
                    sub1: feature_pair(us, Piece::King, from),
                    sub2: feature_pair(us, Piece::Rook, r_from),
                }
            }
            Move::FLAG_EP_CAPTURE => {
                let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
                Self::Add1Sub2 {
                    add1: feature_pair(us, Piece::Pawn, to),
                    sub1: feature_pair(us, Piece::Pawn, from),
                    sub2: feature_pair(them, Piece::Pawn, cap_sq),
                }
            }
            _ if mv.is_promotion() => {
                let promo = mv.promo_piece().expect("promotion move has promo_piece");
                let add1 = feature_pair(us, promo, to);
                let sub1 = feature_pair(us, Piece::Pawn, from);
                if let Some(cap) = undo.captured {
                    Self::Add1Sub2 {
                        add1,
                        sub1,
                        sub2: feature_pair(them, cap, to),
                    }
                } else {
                    Self::Add1Sub1 { add1, sub1 }
                }
            }
            _ => {
                let (_, moved_piece) = board_after.mailbox[to as usize]
                    .expect("piece must exist on destination square after legal make_move");
                let add1 = feature_pair(us, moved_piece, to);
                let sub1 = feature_pair(us, moved_piece, from);
                if let Some(cap) = undo.captured {
                    Self::Add1Sub2 {
                        add1,
                        sub1,
                        sub2: feature_pair(them, cap, to),
                    }
                } else {
                    Self::Add1Sub1 { add1, sub1 }
                }
            }
        }
    }

    /// Applies `self` to derive `dst` from `src` using fused SIMD vector operations.
    #[inline]
    pub fn apply(&self, dst: &mut Accumulator, src: &Accumulator, net: &NnueNetwork) {
        let fw = &net.as_v1().feature_weights;
        match *self {
            Self::None => {
                *dst = *src;
            }
            Self::Add1Sub1 { add1, sub1 } => {
                for p in 0..2 {
                    simd::update_add1_sub1(
                        &mut dst.vals[p],
                        &src.vals[p],
                        &fw[add1[p] as usize],
                        &fw[sub1[p] as usize],
                    );
                }
            }
            Self::Add1Sub2 { add1, sub1, sub2 } => {
                for p in 0..2 {
                    simd::update_add1_sub2(
                        &mut dst.vals[p],
                        &src.vals[p],
                        &fw[add1[p] as usize],
                        &fw[sub1[p] as usize],
                        &fw[sub2[p] as usize],
                    );
                }
            }
            Self::Add2Sub2 {
                add1,
                add2,
                sub1,
                sub2,
            } => {
                for p in 0..2 {
                    simd::update_add2_sub2(
                        &mut dst.vals[p],
                        &src.vals[p],
                        &fw[add1[p] as usize],
                        &fw[add2[p] as usize],
                        &fw[sub1[p] as usize],
                        &fw[sub2[p] as usize],
                    );
                }
            }
        }
    }
}

#[repr(C, align(64))]
struct AccumulatorEntry {
    acc: Accumulator,
    dirty: DirtyPiece,
    computed: bool,
}

#[repr(C, align(64))]
struct AlignedEntryArray([AccumulatorEntry; ACC_STACK_SIZE]);

/// Per-thread ply-indexed lazy accumulator stack owned by `Searcher`.
pub struct AccumulatorStack {
    entries: Box<AlignedEntryArray>,
}

impl Default for AccumulatorStack {
    fn default() -> Self {
        Self::new()
    }
}

impl AccumulatorStack {
    pub fn new() -> Self {
        let layout = Layout::new::<AlignedEntryArray>();
        // SAFETY: `AlignedEntryArray` is `#[repr(C, align(64))]`; zero-initialized `i16`s,
        // `bool` (`false = 0`), and `DirtyPiece` (initialized explicitly before read; we also
        // initialize `dirty = DirtyPiece::None` below) are valid.
        let mut entries = unsafe {
            let ptr = alloc_zeroed(layout) as *mut AlignedEntryArray;
            if ptr.is_null() {
                handle_alloc_error(layout);
            }
            Box::from_raw(ptr)
        };
        for entry in entries.0.iter_mut() {
            entry.dirty = DirtyPiece::None;
            entry.computed = false;
        }
        Self { entries }
    }

    /// Initializes ply 0 with a full accumulator refresh from `board`.
    #[inline]
    pub fn reset_root(&mut self, board: &Board, net: &NnueNetwork) {
        self.entries.0[0].acc.refresh_from_board(board, net);
        self.entries.0[0].dirty = DirtyPiece::None;
        self.entries.0[0].computed = true;
    }

    /// Lazily records a made move at `next_ply` (`ply + 1`) without touching SIMD or accumulators.
    #[inline(always)]
    pub fn record_move(&mut self, next_ply: usize, dirty: DirtyPiece) {
        debug_assert!(next_ply > 0 && next_ply < ACC_STACK_SIZE);
        let entry = &mut self.entries.0[next_ply];
        entry.dirty = dirty;
        entry.computed = false;
    }

    /// Lazily records a null-move at `next_ply` (`ply + 1`).
    #[inline(always)]
    pub fn record_null_move(&mut self, next_ply: usize) {
        debug_assert!(next_ply > 0 && next_ply < ACC_STACK_SIZE);
        let entry = &mut self.entries.0[next_ply];
        entry.dirty = DirtyPiece::None;
        entry.computed = false;
    }

    /// Materializes all uncomputed ancestors up to `ply` and returns a reference to `acc[ply]`.
    #[inline]
    pub fn materialize(&mut self, ply: usize, net: &NnueNetwork) -> &Accumulator {
        debug_assert!(ply < ACC_STACK_SIZE);
        let mut anc = ply;
        while !self.entries.0[anc].computed {
            debug_assert!(anc > 0, "AccumulatorStack root (ply 0) must be initialized");
            anc -= 1;
        }

        while anc < ply {
            let (left, right) = self.entries.0.split_at_mut(anc + 1);
            let parent_acc = &left[anc].acc;
            let child = &mut right[0];
            let dirty = child.dirty;
            dirty.apply(&mut child.acc, parent_acc, net);
            child.computed = true;
            anc += 1;
        }

        &self.entries.0[ply].acc
    }

    /// Materializes `ply` (if needed) and runs the NNUE `SCReLU` forward pass for `stm`.
    #[inline]
    pub fn evaluate(&mut self, ply: usize, stm: Color, net: &NnueNetwork) -> i32 {
        let acc = self.materialize(ply, net);
        net.evaluate_accumulator(acc, stm)
    }
}

/// Full from-scratch NNUE evaluation of `board` (used for root checks and incremental parity tests).
pub fn evaluate_board_full(board: &Board, net: &NnueNetwork) -> i32 {
    let mut acc = Accumulator { vals: [[0; HL]; 2] };
    acc.refresh_from_board(board, net);
    net.evaluate_accumulator(&acc, board.side)
}
