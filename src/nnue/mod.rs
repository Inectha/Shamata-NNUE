//! Shamata NNUE (`ARCH_ID = 1`: Dual-Perspective `(768 -> 512)x2 -> 1` `Chess768` `SCReLU`).
//!
//! Conforms strictly to `Docs/NNUE_SPEC.md`:
//! - Zero NNUE state inside `Board`.
//! - 64-byte aligned weights and ply-indexed lazy `AccumulatorStack` for `Searcher`.
//! - Overflow-proof `(x * w) * x` AVX2 `SCReLU` inference bit-identical to scalar.
//! - Lock-free per-node access: `Searcher` borrows `&NnueNetwork` / `Arc<NnueNetwork>` once per search.

pub mod accumulator;
pub mod network;
pub mod simd;
pub mod v2;

use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use crate::board::{Board, UndoInfo};
use crate::types::{Color, Move, Piece};

pub use accumulator::{
    evaluate_board_full as evaluate_board_full_v1, Accumulator, AccumulatorStack, DirtyPiece,
    ACC_STACK_SIZE,
};
pub use network::{build_bootstrap_bytes, NnueError, NnueNetwork, NnueWeights};
pub use v2::{
    build_bootstrap_v2_bytes, evaluate_board_full_v2, king_bucket_and_mirror, output_bucket,
    piece_attribution_v2, v2_feature_index, AccumulatorStackV2, NnueWeightsV2, V2_ARCH_ID,
    V2_EXPECTED_FILE_SIZE, V2_FORMAT_VERSION, V2_HL, V2_INPUT_FEATURES, V2_KING_BUCKETS,
    V2_OUTPUT_BUCKETS,
};

/// Counterfactual root-only NNUE piece attribution entry (`delta_cp = base_cp - without_piece_cp`
/// from side-to-move's perspective with frozen `output_bucket`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceAttribution {
    pub sq: u8,
    pub color: Color,
    pub piece: Piece,
    pub delta_cp: i32,
}

/// Computes root-only counterfactual piece attribution for the active network (`0%` search cost).
pub fn piece_attribution(board: &Board, net: &NnueNetwork) -> Vec<PieceAttribution> {
    if let Some(w2) = net.as_v2() {
        piece_attribution_v2(board, w2)
    } else {
        Vec::new()
    }
}

/// Returns the active SIMD inference tier string for the `uci` capability banner.
pub fn active_simd_tier() -> &'static str {
    #[cfg(feature = "scalar-nnue")]
    {
        "scalar"
    }
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            "avx2"
        } else {
            "scalar"
        }
    }
    #[cfg(all(
        not(feature = "scalar-nnue"),
        not(any(target_arch = "x86", target_arch = "x86_64"))
    ))]
    {
        "scalar"
    }
}

/// Dual-format full from-scratch evaluation (dispatches V1 or V2 cleanly).
pub fn evaluate_board_full(board: &Board, net: &NnueNetwork) -> i32 {
    if let Some(w2) = net.as_v2() {
        evaluate_board_full_v2(board, w2)
    } else {
        evaluate_board_full_v1(board, net)
    }
}

/// Per-searcher lazy NNUE state isolating `SHNN` v1 (`HL=512`) and `SHNN` v2 (`HL=768` + Finny)
/// without monomorphizing `search.rs` or polluting `V1` cache layout.
pub enum NnueState {
    V1(Box<AccumulatorStack>),
    V2(Box<AccumulatorStackV2>),
}

impl Default for NnueState {
    fn default() -> Self {
        Self::new()
    }
}

impl NnueState {
    pub fn new() -> Self {
        Self::V1(Box::default())
    }

    #[inline]
    pub fn reset_root(&mut self, board: &Board, net: &NnueNetwork) {
        if let Some(w2) = net.as_v2() {
            if !matches!(self, Self::V2(_)) {
                *self = Self::V2(Box::default());
            }
            if let Self::V2(stack) = self {
                stack.reset_root(board, w2, net.net_id);
            }
        } else {
            if !matches!(self, Self::V1(_)) {
                *self = Self::V1(Box::default());
            }
            if let Self::V1(stack) = self {
                stack.reset_root(board, net);
            }
        }
    }

    #[inline(always)]
    pub fn record_move(&mut self, next_ply: usize, board_after: &Board, mv: Move, undo: &UndoInfo) {
        match self {
            Self::V1(stack) => {
                let dirty = DirtyPiece::from_made_move(board_after, mv, undo);
                stack.record_move(next_ply, dirty);
            }
            Self::V2(stack) => stack.record_move(next_ply, board_after, mv, undo),
        }
    }

    #[inline(always)]
    pub fn record_null_move(&mut self, next_ply: usize) {
        match self {
            Self::V1(stack) => stack.record_null_move(next_ply),
            Self::V2(stack) => stack.record_null_move(next_ply),
        }
    }

    #[inline(always)]
    pub fn evaluate(&mut self, ply: usize, board: &Board, net: &NnueNetwork) -> i32 {
        match self {
            Self::V1(stack) => stack.evaluate(ply, board.side, net),
            Self::V2(stack) => {
                let w2 = net.as_v2().expect("NnueState::V2 requires SHNN v2 network");
                stack.evaluate(ply, board, w2)
            }
        }
    }
}

pub const MAGIC: [u8; 4] = *b"SHNN";
pub const FORMAT_VERSION: u32 = 1;
pub const ARCH_ID: u32 = 1;
pub const INPUT_FEATURES: usize = 768;
pub const HL: usize = 512;
pub const OUTPUT_BUCKETS: usize = 1;
pub const QA: i16 = 255;
pub const QB: i16 = 64;
pub const OUT_WEIGHT_MAX: i16 = 127;
pub const EVAL_SCALE: i32 = 400;

pub const HEADER_SIZE: usize = 64;
pub const PAYLOAD_SIZE: usize = (INPUT_FEATURES * HL + HL + 2 * HL + 1) * 2;
pub const EXPECTED_FILE_SIZE: usize = HEADER_SIZE + PAYLOAD_SIZE;

/// Computes the `Chess768` feature index (`0..768`) for a piece from `perspective`.
#[inline(always)]
pub const fn feature_index(perspective: Color, piece_color: Color, piece: Piece, sq: u8) -> usize {
    let p = perspective as usize;
    let rel_color = (piece_color as usize) ^ p;
    let rel_sq = (sq ^ ((56 * p) as u8)) as usize;
    384 * rel_color + 64 * (piece as usize) + rel_sq
}

/// Precomputes `[white_feature_idx, black_feature_idx]` for `DirtyPiece` deltas.
#[inline(always)]
pub const fn feature_pair(piece_color: Color, piece: Piece, sq: u8) -> [u16; 2] {
    [
        feature_index(Color::White, piece_color, piece, sq) as u16,
        feature_index(Color::Black, piece_color, piece, sq) as u16,
    ]
}

static ACTIVE_NETWORK: OnceLock<RwLock<Arc<NnueNetwork>>> = OnceLock::new();

fn network_slot() -> &'static RwLock<Arc<NnueNetwork>> {
    ACTIVE_NETWORK.get_or_init(|| RwLock::new(NnueNetwork::embedded()))
}

/// Returns a thread-safe `Arc` handle to the active NNUE network (acquired once per search, never per node).
pub fn active_network() -> Arc<NnueNetwork> {
    network_slot()
        .read()
        .expect("NNUE RwLock not poisoned")
        .clone()
}

/// Resets the active NNUE network to the compile-time embedded `nets/gen13_v2.nnue`.
pub fn load_embedded_network() -> Result<Arc<NnueNetwork>, NnueError> {
    let net = NnueNetwork::embedded();
    *network_slot().write().expect("NNUE RwLock not poisoned") = net.clone();
    Ok(net)
}

/// Loads and validates an external `.nnue` file and activates it if valid.
/// On error, the previously active network remains intact.
pub fn load_network_from_path(path: &Path) -> Result<Arc<NnueNetwork>, NnueError> {
    let net = NnueNetwork::from_file(path)?;
    *network_slot().write().expect("NNUE RwLock not poisoned") = net.clone();
    Ok(net)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::movegen::generate_legal_moves;
    use std::path::PathBuf;

    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    }

    #[test]
    fn deterministic_bootstrap_generator_produces_valid_shnn_v1() {
        crate::attacks::init_attacks();
        let expected = build_bootstrap_bytes();
        assert_eq!(expected.len(), EXPECTED_FILE_SIZE);
        let parsed = NnueNetwork::from_bytes(&expected)
            .expect("generated bootstrap bytes must validate as SHNN v1");
        assert_eq!(parsed.name, "shamata-bootstrap-v1");
        assert_eq!(parsed.as_v1().feature_weights.as_ptr() as usize % 64, 0);
        assert_eq!(parsed.as_v1().feature_biases.as_ptr() as usize % 64, 0);
    }

    #[test]
    fn embedded_network_alignment_and_loader_contract() {
        crate::attacks::init_attacks();
        assert_eq!(NnueNetwork::embedded_bytes().len(), V2_EXPECTED_FILE_SIZE);
        assert_eq!(NnueNetwork::embedded_bytes().as_ptr() as usize % 64, 0);

        let net = NnueNetwork::embedded();
        assert!(net.is_v2());
        assert_eq!(net.name, "gen13-v2-58m");
        let w2 = net.as_v2().expect("embedded net must be SHNN v2");
        assert_eq!(w2.feature_weights.as_ptr() as usize % 64, 0);
        assert_eq!(w2.feature_biases.as_ptr() as usize % 64, 0);

        let acc = Accumulator { vals: [[0; HL]; 2] };
        assert_eq!((&acc as *const Accumulator as usize) % 64, 0);
    }

    #[test]
    fn bootstrap_network_evaluates_symmetry_and_material_hierarchy() {
        crate::attacks::init_attacks();
        let net = NnueNetwork::from_bytes(&build_bootstrap_bytes())
            .expect("bootstrap bytes must validate as SHNN v1");

        let start = Board::startpos();
        assert_eq!(evaluate_board_full(&start, &net), 15);

        let start_black =
            Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1").unwrap();
        assert_eq!(evaluate_board_full(&start_black, &net), 15);

        let kp = evaluate_board_full(
            &Board::from_fen("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").unwrap(),
            &net,
        );
        let kn = evaluate_board_full(
            &Board::from_fen("4k3/8/8/8/8/8/4N3/4K3 w - - 0 1").unwrap(),
            &net,
        );
        let kb = evaluate_board_full(
            &Board::from_fen("4k3/8/8/8/8/8/4B3/4K3 w - - 0 1").unwrap(),
            &net,
        );
        let kr = evaluate_board_full(
            &Board::from_fen("4k3/8/8/8/8/8/4R3/4K3 w - - 0 1").unwrap(),
            &net,
        );
        let kq = evaluate_board_full(
            &Board::from_fen("4k3/8/8/8/8/8/4Q3/4K3 w - - 0 1").unwrap(),
            &net,
        );
        let kq_black_stm = evaluate_board_full(
            &Board::from_fen("4k3/8/8/8/8/8/4Q3/4K3 b - - 0 1").unwrap(),
            &net,
        );

        assert!(kp > 60 && kp < 180, "unexpected pawn eval: {kp}");
        assert!(kn > kp + 150, "knight ({kn}) should beat pawn ({kp})");
        assert!(kb >= kn, "bishop ({kb}) should be >= knight ({kn})");
        assert!(kr > kb + 120, "rook ({kr}) should beat bishop ({kb})");
        assert!(kq > kr + 250, "queen ({kq}) should beat rook ({kr})");
        assert!(
            kq_black_stm < -700,
            "black STM down a queen: {kq_black_stm}"
        );
    }

    #[test]
    fn loader_rejects_corrupt_headers_sizes_and_unsafe_output_weights() {
        let valid = build_bootstrap_bytes();

        // 1. File too small
        assert_eq!(
            NnueNetwork::from_bytes(&valid[..32]).err(),
            Some(NnueError::FileTooSmall {
                actual: 32,
                min: HEADER_SIZE
            })
        );

        // 2. Bad magic
        let mut bad_magic = valid.clone();
        bad_magic[0..4].copy_from_slice(b"BAD!");
        assert_eq!(
            NnueNetwork::from_bytes(&bad_magic).err(),
            Some(NnueError::InvalidMagic(*b"BAD!"))
        );

        // 3. Unsupported version
        let mut bad_ver = valid.clone();
        bad_ver[4..8].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(
            NnueNetwork::from_bytes(&bad_ver).err(),
            Some(NnueError::UnsupportedVersion(99))
        );

        // 4. Unsupported arch
        let mut bad_arch = valid.clone();
        bad_arch[8..12].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(
            NnueNetwork::from_bytes(&bad_arch).err(),
            Some(NnueError::UnsupportedArch(99))
        );

        // 5. Truncated payload
        assert_eq!(
            NnueNetwork::from_bytes(&valid[..EXPECTED_FILE_SIZE - 2]).err(),
            Some(NnueError::SizeMismatch {
                actual: EXPECTED_FILE_SIZE - 2,
                expected: EXPECTED_FILE_SIZE,
            })
        );

        // 6. Output weight out of SIMD-safe [-127, 127] range
        let out_weights_offset = HEADER_SIZE + (INPUT_FEATURES * HL + HL) * 2;
        let mut overflow_w = valid.clone();
        overflow_w[out_weights_offset..out_weights_offset + 2]
            .copy_from_slice(&128i16.to_le_bytes());
        assert_eq!(
            NnueNetwork::from_bytes(&overflow_w).err(),
            Some(NnueError::OutputWeightOutOfRange {
                index: 0,
                value: 128
            })
        );

        let mut underflow_w = valid;
        let ntm_last_offset = out_weights_offset + (2 * HL - 1) * 2;
        underflow_w[ntm_last_offset..ntm_last_offset + 2].copy_from_slice(&(-128i16).to_le_bytes());
        assert_eq!(
            NnueNetwork::from_bytes(&underflow_w).err(),
            Some(NnueError::OutputWeightOutOfRange {
                index: 2 * HL - 1,
                value: -128
            })
        );

        // 7. Missing file fallback keeps active network working
        let before = active_network();
        let res = load_network_from_path(&PathBuf::from("nets/non_existent_test_file.nnue"));
        assert!(res.is_err());
        let after = active_network();
        assert_eq!(before.name, after.name);
    }

    #[test]
    fn avx2_matches_scalar_on_real_and_extreme_adversarial_inputs() {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            if !std::arch::is_x86_feature_detected!("avx2") {
                return;
            }

            // Extreme corner cases: all-max 255 * +127, all-max 255 * -127, negatives, over-saturated
            type BoundaryCase = ([i16; HL], [i16; HL], [i16; HL], [i16; HL], i16);
            let cases: &[BoundaryCase] = &[
                ([0; HL], [0; HL], [127; HL], [-127; HL], 0),
                ([255; HL], [255; HL], [127; HL], [127; HL], i16::MAX),
                ([255; HL], [255; HL], [-127; HL], [-127; HL], i16::MIN),
                ([i16::MAX; HL], [i16::MIN; HL], [127; HL], [-127; HL], 612),
                ([-1; HL], [256; HL], [-127; HL], [127; HL], -612),
            ];

            for (stm, ntm, w_stm, w_ntm, bias) in cases {
                let expected = simd::forward_scalar(stm, ntm, w_stm, w_ntm, *bias);
                let actual = unsafe { simd::forward_avx2(stm, ntm, w_stm, w_ntm, *bias) };
                assert_eq!(actual, expected, "AVX2 != Scalar on extreme boundary case");
            }

            // 500 randomized stress vectors + fused accumulator update kernels
            let mut rng = SplitMix64(0x5A17_A7A0_2026_0001);
            let mut stm = [0i16; HL];
            let mut ntm = [0i16; HL];
            let mut w_stm = [0i16; HL];
            let mut w_ntm = [0i16; HL];

            for _ in 0..500 {
                for i in 0..HL {
                    stm[i] = ((rng.next() % 1000) as i16) - 300;
                    ntm[i] = ((rng.next() % 1000) as i16) - 300;
                    w_stm[i] = ((rng.next() % 255) as i16) - 127;
                    w_ntm[i] = ((rng.next() % 255) as i16) - 127;
                }
                let bias = (rng.next() & 0xFFFF) as i16;
                let expected = simd::forward_scalar(&stm, &ntm, &w_stm, &w_ntm, bias);
                let actual = unsafe { simd::forward_avx2(&stm, &ntm, &w_stm, &w_ntm, bias) };
                assert_eq!(actual, expected);
            }

            // Verify fused accumulator update AVX2 kernels against scalar
            let mut dst_s = [0i16; HL];
            let mut dst_v = [0i16; HL];
            simd::update_add2_sub2_scalar(&mut dst_s, &stm, &ntm, &w_stm, &w_ntm, &stm);
            unsafe { simd::update_add2_sub2_avx2(&mut dst_v, &stm, &ntm, &w_stm, &w_ntm, &stm) };
            assert_eq!(dst_v, dst_s);

            simd::update_add1_sub2_scalar(&mut dst_s, &stm, &ntm, &w_stm, &w_ntm);
            unsafe { simd::update_add1_sub2_avx2(&mut dst_v, &stm, &ntm, &w_stm, &w_ntm) };
            assert_eq!(dst_v, dst_s);

            simd::update_add1_sub1_scalar(&mut dst_s, &stm, &ntm, &w_stm);
            unsafe { simd::update_add1_sub1_avx2(&mut dst_v, &stm, &ntm, &w_stm) };
            assert_eq!(dst_v, dst_s);
        }
    }

    fn verify_branching_depth(
        board: &mut Board,
        stack: &mut AccumulatorStack,
        net: &NnueNetwork,
        ply: usize,
        depth: u8,
        rng: &mut SplitMix64,
    ) {
        // Deliberately evaluate only ~60% of interior nodes so multi-ply lazy chains get exercised
        if depth == 0 || !rng.next().is_multiple_of(5) {
            let inc_eval = stack.evaluate(ply, board.side, net);
            let full_eval = evaluate_board_full(board, net);
            assert_eq!(
                inc_eval,
                full_eval,
                "Incremental != Full at ply {ply} on FEN {}",
                board.to_fen()
            );
            let acc_ref = stack.materialize(ply, net);
            assert_eq!(
                inc_eval,
                net.evaluate_accumulator_scalar(acc_ref, board.side)
            );
        }
        if depth == 0 {
            return;
        }

        let moves = generate_legal_moves(board);
        for mv in moves {
            let undo = board.make_move(mv).expect("legal move must succeed");
            let dirty = DirtyPiece::from_made_move(board, mv, &undo);
            stack.record_move(ply + 1, dirty);
            verify_branching_depth(board, stack, net, ply + 1, depth - 1, rng);
            board.unmake_move(mv, undo);
        }
    }

    #[test]
    fn lazy_incremental_accumulator_matches_full_recompute_on_special_fens_and_250_games() {
        crate::attacks::init_attacks();
        let net = NnueNetwork::from_bytes(&build_bootstrap_bytes())
            .expect("SHNN v1 bootstrap bytes must validate");
        let mut stack = AccumulatorStack::new();
        let mut rng = SplitMix64(0xCAFE_BABE_1234_5678);

        // 1. Exhaustive depth-3 branching over tactical FENs covering WK/WQ/BK/BQ castling,
        //    en-passant captures, quiet promotions, and capture-underpromotions.
        let special_fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "r3k2r/pppq1ppp/2npbn2/2b1p3/2B1P3/2NPBN2/PPPQ1PPP/R3K2R w KQkq - 4 8",
        ];

        for fen in special_fens {
            let mut board = Board::from_fen(fen).unwrap();
            stack.reset_root(&board, &net);
            verify_branching_depth(&mut board, &mut stack, &net, 0, 2, &mut rng);
        }

        // 2. 250 random games up to 64 plies with random lazy skipping, sibling backtracking, and null-moves
        for game_idx in 0..250 {
            let start_fen = special_fens[game_idx % special_fens.len()];
            let mut board = Board::from_fen(start_fen).unwrap();
            stack.reset_root(&board, &net);

            for ply in 0..60usize {
                // Test null-move parity whenever side to move is not in check
                if !board.in_check(board.side) && rng.next().is_multiple_of(4) {
                    let (prev_ep, prev_hash) = board.make_null_move();
                    stack.record_null_move(ply + 1);
                    let inc_null = stack.evaluate(ply + 1, board.side, &net);
                    let full_null = evaluate_board_full(&board, &net);
                    assert_eq!(
                        inc_null, full_null,
                        "Null-move mismatch at game {game_idx} ply {ply}"
                    );
                    board.unmake_null_move(prev_ep, prev_hash);
                }

                let moves = generate_legal_moves(&mut board);
                if moves.is_empty() {
                    break;
                }

                // Try a sibling move first and unmake it to stress stale `computed` flags
                if moves.len() >= 2 && rng.next().is_multiple_of(3) {
                    let alt_mv = moves[(rng.next() as usize) % moves.len()];
                    let alt_undo = board.make_move(alt_mv).unwrap();
                    let alt_dirty = DirtyPiece::from_made_move(&board, alt_mv, &alt_undo);
                    stack.record_move(ply + 1, alt_dirty);
                    let _ = stack.evaluate(ply + 1, board.side, &net);
                    board.unmake_move(alt_mv, alt_undo);
                }

                let chosen = moves[(rng.next() as usize) % moves.len()];
                let undo = board.make_move(chosen).unwrap();
                let dirty = DirtyPiece::from_made_move(&board, chosen, &undo);
                stack.record_move(ply + 1, dirty);

                // Skip materialization on ~50% of plies to force multi-ply lazy catch-up
                if rng.next().is_multiple_of(2) {
                    let inc_eval = stack.evaluate(ply + 1, board.side, &net);
                    let full_eval = evaluate_board_full(&board, &net);
                    assert_eq!(
                        inc_eval,
                        full_eval,
                        "Random game {game_idx} ply {} mismatch on FEN {}",
                        ply + 1,
                        board.to_fen()
                    );
                }
            }
        }
    }

    #[test]
    fn shnn_v2_loader_validates_format_alignment_and_output_bounds() {
        crate::attacks::init_attacks();
        let bytes = build_bootstrap_v2_bytes();
        assert_eq!(bytes.len(), V2_EXPECTED_FILE_SIZE);

        let net = NnueNetwork::from_bytes(&bytes).expect("SHNN v2 bootstrap bytes must validate");
        assert!(net.is_v2());
        assert!(net.try_as_v1().is_none());
        assert_eq!(net.name, "shamata-bootstrap-v2");
        let w2 = net.as_v2().expect("v2 weights must be present");
        assert_eq!(w2.feature_weights.as_ptr() as usize % 64, 0);
        assert_eq!(w2.feature_biases.as_ptr() as usize % 64, 0);

        // Out-of-range output weight in bucket 7 must fail cleanly
        let out_off = HEADER_SIZE + (V2_INPUT_FEATURES * V2_HL + V2_HL) * 2;
        let last_w_off = out_off + (V2_OUTPUT_BUCKETS * 2 * V2_HL - 1) * 2;
        let mut bad = bytes.clone();
        bad[last_w_off..last_w_off + 2].copy_from_slice(&128i16.to_le_bytes());
        assert_eq!(
            NnueNetwork::from_bytes(&bad).err(),
            Some(NnueError::OutputWeightOutOfRange {
                index: V2_OUTPUT_BUCKETS * 2 * V2_HL - 1,
                value: 128
            })
        );

        // Truncated file fails cleanly
        assert_eq!(
            NnueNetwork::from_bytes(&bytes[..V2_EXPECTED_FILE_SIZE - 2]).err(),
            Some(NnueError::SizeMismatch {
                actual: V2_EXPECTED_FILE_SIZE - 2,
                expected: V2_EXPECTED_FILE_SIZE,
            })
        );

        // Direct `from_bytes_v2` calls must guard truncated buffers, bad magic, and wrong version
        assert_eq!(
            NnueNetwork::from_bytes_v2(&[]).err(),
            Some(NnueError::FileTooSmall {
                actual: 0,
                min: HEADER_SIZE,
            })
        );
        let mut bad_magic = bytes[..HEADER_SIZE].to_vec();
        bad_magic[0..4].copy_from_slice(b"NOPE");
        assert_eq!(
            NnueNetwork::from_bytes_v2(&bad_magic).err(),
            Some(NnueError::InvalidMagic(*b"NOPE"))
        );
        let mut bad_ver = bytes[..HEADER_SIZE].to_vec();
        bad_ver[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(
            NnueNetwork::from_bytes_v2(&bad_ver).err(),
            Some(NnueError::UnsupportedVersion(1))
        );

        // King-bucket mirroring sanity: e1/d1, h1/a1 map identically with opposite mirror flag
        assert_eq!(
            king_bucket_and_mirror(Color::White, 4), // e1
            (3, true)
        );
        assert_eq!(
            king_bucket_and_mirror(Color::White, 3), // d1
            (3, false)
        );
        assert_eq!(output_bucket(2), 0);
        assert_eq!(output_bucket(32), 7);
    }

    #[test]
    fn shnn_v2_avx2_matches_scalar_on_extreme_and_random_inputs() {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            if !std::arch::is_x86_feature_detected!("avx2") {
                return;
            }
            type Case = ([i16; V2_HL], [i16; V2_HL], [i16; V2_HL], [i16; V2_HL], i16);
            let cases: &[Case] = &[
                ([0; V2_HL], [0; V2_HL], [127; V2_HL], [-127; V2_HL], 0),
                (
                    [255; V2_HL],
                    [255; V2_HL],
                    [127; V2_HL],
                    [127; V2_HL],
                    i16::MAX,
                ),
                (
                    [255; V2_HL],
                    [255; V2_HL],
                    [-127; V2_HL],
                    [-127; V2_HL],
                    i16::MIN,
                ),
                (
                    [i16::MAX; V2_HL],
                    [i16::MIN; V2_HL],
                    [127; V2_HL],
                    [-127; V2_HL],
                    612,
                ),
            ];
            for (stm, ntm, ws, wn, bias) in cases {
                let expected = simd::forward_scalar_n::<V2_HL>(stm, ntm, ws, wn, *bias);
                let actual = unsafe { simd::forward_avx2_n::<V2_HL>(stm, ntm, ws, wn, *bias) };
                assert_eq!(actual, expected, "SHNN v2 AVX2 != Scalar on extreme case");
            }

            let mut rng = SplitMix64(0xB007_CAFE_2026_0002);
            let mut stm = [0i16; V2_HL];
            let mut ntm = [0i16; V2_HL];
            let mut ws = [0i16; V2_HL];
            let mut wn = [0i16; V2_HL];
            for _ in 0..200 {
                for i in 0..V2_HL {
                    stm[i] = ((rng.next() % 1000) as i16) - 300;
                    ntm[i] = ((rng.next() % 1000) as i16) - 300;
                    ws[i] = ((rng.next() % 255) as i16) - 127;
                    wn[i] = ((rng.next() % 255) as i16) - 127;
                }
                let bias = (rng.next() & 0xFFFF) as i16;
                let expected = simd::forward_scalar_n::<V2_HL>(&stm, &ntm, &ws, &wn, bias);
                let actual = unsafe { simd::forward_avx2_n::<V2_HL>(&stm, &ntm, &ws, &wn, bias) };
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn shnn_v2_lazy_finny_matches_full_recompute_on_special_fens_and_250_games() {
        crate::attacks::init_attacks();
        let bytes = build_bootstrap_v2_bytes();
        let boot_net = NnueNetwork::from_bytes(&bytes).expect("SHNN v2 bootstrap must validate");
        let boot_w2 = boot_net.as_v2().unwrap();
        let net = NnueNetwork::embedded();
        let w2 = net.as_v2().expect("embedded net must be SHNN v2");
        let mut stack = AccumulatorStackV2::new();
        let mut rng = SplitMix64(0xFEED_FACE_8765_4321);

        let special_fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "4k3/8/8/8/8/8/4P3/3RK2R w K - 0 1",
        ];

        // 1. Direct root parity + symmetry on both bootstrap_v2 and embedded SHNN v2
        let b0 = evaluate_board_full_v2(&Board::startpos(), boot_w2);
        let b1 = evaluate_board_full_v2(
            &Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1").unwrap(),
            boot_w2,
        );
        assert_eq!(b0, b1, "SHNN v2 bootstrap startpos must be STM-symmetric");
        let s0 = evaluate_board_full_v2(&Board::startpos(), w2);
        let s1 = evaluate_board_full_v2(
            &Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1").unwrap(),
            w2,
        );
        assert_eq!(s0, s1, "SHNN v2 embedded startpos must be STM-symmetric");

        // 2. 250 random games stressing king-bucket & mirror crossings, castling, EP, promo, null-moves, lazy skip
        for game_idx in 0..250 {
            let start_fen = special_fens[game_idx % special_fens.len()];
            let mut board = Board::from_fen(start_fen).unwrap();
            stack.reset_root(&board, w2, net.net_id);

            for ply in 0..60usize {
                if !board.in_check(board.side) && rng.next().is_multiple_of(4) {
                    let (prev_ep, prev_hash) = board.make_null_move();
                    stack.record_null_move(ply + 1);
                    let inc_null = stack.evaluate(ply + 1, &board, w2);
                    let full_null = evaluate_board_full_v2(&board, w2);
                    assert_eq!(
                        inc_null, full_null,
                        "V2 null-move mismatch at game {game_idx} ply {ply}"
                    );
                    board.unmake_null_move(prev_ep, prev_hash);
                }

                let moves = generate_legal_moves(&mut board);
                if moves.is_empty() {
                    break;
                }

                if moves.len() >= 2 && rng.next().is_multiple_of(3) {
                    let alt_mv = moves[(rng.next() as usize) % moves.len()];
                    let alt_undo = board.make_move(alt_mv).unwrap();
                    stack.record_move(ply + 1, &board, alt_mv, &alt_undo);
                    let _ = stack.evaluate(ply + 1, &board, w2);
                    board.unmake_move(alt_mv, alt_undo);
                }

                let chosen = moves[(rng.next() as usize) % moves.len()];
                let undo = board.make_move(chosen).unwrap();
                stack.record_move(ply + 1, &board, chosen, &undo);

                if rng.next().is_multiple_of(2) {
                    let inc = stack.evaluate(ply + 1, &board, w2);
                    let sc = stack.evaluate_scalar(ply + 1, &board, w2);
                    let full = evaluate_board_full_v2(&board, w2);
                    assert_eq!(
                        inc,
                        sc,
                        "V2 AVX2 != scalar at game {game_idx} ply {}",
                        ply + 1
                    );
                    assert_eq!(
                        inc,
                        full,
                        "V2 Finny mismatch at game {game_idx} ply {} on FEN {}",
                        ply + 1,
                        board.to_fen()
                    );
                }
            }
        }
    }

    #[test]
    fn shnn_v2_finny_cache_invalidates_cleanly_on_evalfile_hot_swap() {
        crate::attacks::init_attacks();
        let bytes_a = build_bootstrap_v2_bytes();
        let mut bytes_b = bytes_a.clone();
        // Perturb feature weights and biases across buckets to force distinct outputs
        let fw_start = HEADER_SIZE;
        let fw_bytes = V2_INPUT_FEATURES * V2_HL * 2;
        for off in (fw_start..fw_start + fw_bytes).step_by(382) {
            let cur = i16::from_le_bytes([bytes_b[off], bytes_b[off + 1]]);
            let perturbed = cur.wrapping_add(37).clamp(-12_000, 12_000);
            bytes_b[off..off + 2].copy_from_slice(&perturbed.to_le_bytes());
        }
        let fb_start = fw_start + fw_bytes;
        for idx in 0..V2_HL {
            let off = fb_start + idx * 2;
            let cur = i16::from_le_bytes([bytes_b[off], bytes_b[off + 1]]);
            let perturbed = cur.wrapping_add(((idx % 13) as i16) - 6);
            bytes_b[off..off + 2].copy_from_slice(&perturbed.to_le_bytes());
        }

        let net_a = NnueNetwork::from_bytes(&bytes_a).expect("net_a valid");
        let net_b = NnueNetwork::from_bytes(&bytes_b).expect("net_b valid");
        assert_ne!(net_a.net_id, net_b.net_id);

        let fens = [
            Board::START_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "4k3/8/8/8/8/8/4P3/3RK2R w K - 0 1",
        ];

        let mut state = NnueState::new();
        // 1. Warm Finny slots with net_a across king-bucket / mirror transitions
        for fen in fens {
            let mut board = Board::from_fen(fen).unwrap();
            state.reset_root(&board, &net_a);
            assert_eq!(
                state.evaluate(0, &board, &net_a),
                evaluate_board_full(&board, &net_a)
            );
            let moves = generate_legal_moves(&mut board);
            for mv in moves.into_iter().take(6) {
                let undo = board.make_move(mv).unwrap();
                state.record_move(1, &board, mv, &undo);
                assert_eq!(
                    state.evaluate(1, &board, &net_a),
                    evaluate_board_full(&board, &net_a)
                );
                board.unmake_move(mv, undo);
            }
        }

        // 2. Hot-swap to net_b on the exact same `NnueState` and verify stale Finny entries refresh
        let mut saw_diff = false;
        for fen in fens {
            let mut board = Board::from_fen(fen).unwrap();
            let eval_a = evaluate_board_full(&board, &net_a);
            let eval_b = evaluate_board_full(&board, &net_b);
            if eval_a != eval_b {
                saw_diff = true;
            }
            state.reset_root(&board, &net_b);
            assert_eq!(
                state.evaluate(0, &board, &net_b),
                eval_b,
                "stale Finny entry leaked after EvalFile hot-swap on root {fen}"
            );
            let moves = generate_legal_moves(&mut board);
            for mv in moves.into_iter().take(8) {
                let undo = board.make_move(mv).unwrap();
                state.record_move(1, &board, mv, &undo);
                assert_eq!(
                    state.evaluate(1, &board, &net_b),
                    evaluate_board_full(&board, &net_b),
                    "stale Finny entry leaked after EvalFile hot-swap on move {} ({fen})",
                    mv.to_uci()
                );
                board.unmake_move(mv, undo);
            }
        }
        assert!(saw_diff, "net_a and net_b must differ on at least one FEN");
    }

    #[test]
    fn piece_attribution_v2_rates_queen_above_pawn() {
        crate::attacks::init_attacks();
        let net = active_network();
        assert!(net.as_v2().is_some(), "embedded net must be SHNN v2");
        let board = Board::startpos();
        let attrs = piece_attribution(&board, &net);
        assert_eq!(attrs.len(), 30, "startpos has 30 non-king pieces");
        let wq = attrs
            .iter()
            .find(|a| a.color == Color::White && a.piece == Piece::Queen)
            .expect("white queen present");
        let bq = attrs
            .iter()
            .find(|a| a.color == Color::Black && a.piece == Piece::Queen)
            .expect("black queen present");
        assert!(
            wq.delta_cp > 400,
            "white queen delta too low: {}",
            wq.delta_cp
        );
        assert!(
            bq.delta_cp < -400,
            "black queen delta too high: {}",
            bq.delta_cp
        );
    }

    #[test]
    fn chess960_fuzz_1000_games_zobrist_unmake_and_nnue_v2_finny_parity() {
        crate::attacks::init_attacks();
        let net = active_network();
        let w2 = net.as_v2().expect("embedded net must be SHNN v2");
        let mut rng = SplitMix64(0x960F_0500_2026_1228);
        let mut state = NnueState::new();
        let mut fresh = NnueState::new();
        let mut castles_tested = 0usize;

        for game in 0..1000u16 {
            let fen = Board::scharnagl_fen(game % 960);
            let mut board = Board::from_fen(&fen).unwrap();
            assert!(board.chess960);
            state.reset_root(&board, &net);

            for ply in 1..=40usize {
                let legal = generate_legal_moves(&mut board);
                if legal.is_empty() {
                    break;
                }
                // Strongly prefer castling moves when available so DirtyPiece FRC paths get heavy coverage
                let mv = legal
                    .iter()
                    .copied()
                    .find(|m| m.is_castle())
                    .unwrap_or_else(|| legal[(rng.next() as usize) % legal.len()]);

                let pre_fen = board.to_fen();
                let pre_hash = board.hash;
                let pre_phase = board.phase;
                let pre_castling = board.castling;
                let is_castle = mv.is_castle();

                let undo = board.make_move(mv).unwrap();
                assert_eq!(
                    board.hash,
                    board.compute_hash(),
                    "hash drift g={game} p={ply}"
                );
                assert_eq!(
                    board.phase,
                    board.compute_phase(),
                    "phase drift g={game} p={ply}"
                );

                if is_castle {
                    castles_tested += 1;
                    // Verify make/unmake restoration on castling moves
                    board.unmake_move(mv, undo);
                    assert_eq!(
                        board.to_fen(),
                        pre_fen,
                        "unmake FEN drift on castle g={game} p={ply}"
                    );
                    assert_eq!(board.hash, pre_hash);
                    assert_eq!(board.phase, pre_phase);
                    assert_eq!(board.castling, pre_castling);
                    let _ = board.make_move(mv).unwrap();
                }

                state.record_move(ply, &board, mv, &undo);
                if is_castle || ply % 4 == 0 {
                    let inc_eval = state.evaluate(ply, &board, &net);
                    fresh.reset_root(&board, &net);
                    let full_eval = fresh.evaluate(0, &board, &net);
                    assert_eq!(
                        inc_eval,
                        full_eval,
                        "Finny vs full mismatch g={game} p={ply} mv={} fen={}",
                        board.move_to_uci(mv),
                        board.to_fen()
                    );
                    let scalar_eval = match &mut fresh {
                        NnueState::V2(s) => s.evaluate_scalar(0, &board, w2),
                        _ => unreachable!(),
                    };
                    assert_eq!(
                        full_eval, scalar_eval,
                        "SIMD vs scalar mismatch g={game} p={ply}"
                    );
                }
            }
        }
        assert!(
            castles_tested > 0,
            "expected castling moves in 1000 FRC games"
        );
    }
}
