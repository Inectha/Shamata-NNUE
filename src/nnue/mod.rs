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

use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use crate::types::{Color, Piece};

pub use accumulator::{
    evaluate_board_full, Accumulator, AccumulatorStack, DirtyPiece, ACC_STACK_SIZE,
};
pub use network::{build_bootstrap_bytes, NnueError, NnueNetwork, NnueWeights};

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

/// Resets the active NNUE network to the compile-time embedded `nets/gen9_p26.nnue`.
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
        assert_eq!(parsed.weights.feature_weights.as_ptr() as usize % 64, 0);
        assert_eq!(parsed.weights.feature_biases.as_ptr() as usize % 64, 0);
    }

    #[test]
    fn embedded_network_alignment_and_loader_contract() {
        crate::attacks::init_attacks();
        assert_eq!(NnueNetwork::embedded_bytes().len(), EXPECTED_FILE_SIZE);
        assert_eq!(NnueNetwork::embedded_bytes().as_ptr() as usize % 64, 0);

        let net = NnueNetwork::embedded();
        assert_eq!(net.name, "shamata-gen9-p26");
        assert_eq!(net.weights.feature_weights.as_ptr() as usize % 64, 0);
        assert_eq!(net.weights.feature_biases.as_ptr() as usize % 64, 0);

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
        let net = NnueNetwork::embedded();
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
}
