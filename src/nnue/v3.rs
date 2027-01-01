//! Shamata NNUE v3 (`ARCH_ID = 3`: `HalfKAv2-hm` + residual `L2(768 -> 16 -> 1)` +
//! root-only `WDL(3)` and `Sharpness(1)` auxiliary heads).
//!
//! Strictly conforms to `Docs/NNUE_SPEC.md` §9:
//! - Total binary size: `64 + 14_282_064 = 14_282_128` bytes.
//! - Reuses `NnueWeightsV2`, `AccumulatorStackV2`, Finny-tables, and `piece_attribution_v2`.
//! - Search forward pass returns `linear_cp + l2_delta_cp` with bit-identical integer math
//!   across `Scalar`, `SSE4.1`, `AVX2`, `AVX-512BW`, and `ARM64 NEON`.
//! - `wdl_weights` and `sharpness_weights` are **never** touched during search.

use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};

use super::v2::{
    king_bucket_and_mirror, output_bucket, refresh_perspective_full_v2, AccumulatorStackV2,
    NnueWeightsV2, V2_HL, V2_INPUT_FEATURES, V2_OUTPUT_BUCKETS, V2_PAYLOAD_SIZE,
};
use super::{simd, EVAL_SCALE, HEADER_SIZE, QA, QB};
use crate::board::Board;
use crate::types::{Color, Piece};

pub const V3_FORMAT_VERSION: u32 = 3;
pub const V3_ARCH_ID: u32 = 3;
pub const V3_L2_INPUT: usize = V2_HL; // 384 STM pairwise + 384 NTM pairwise
pub const V3_L2_CHUNKS: usize = V3_L2_INPUT / 4; // 192 4-byte input chunks
pub const V3_L2_HIDDEN: usize = 16;
pub const V3_L2_WEIGHT_MAX: i8 = 64;
pub const V3_L2_EVAL_MAX: i16 = 127;

/// Cache-line aligned transposed `L2` weights: `[bucket][chunk_idx][neuron * 4 + lane]`.
/// Each 4-byte input chunk across all 16 output neurons occupies **one single 64-byte cache line**.
#[repr(C, align(64))]
pub struct AlignedL2WeightsT(pub [[[i8; 64]; V3_L2_CHUNKS]; V2_OUTPUT_BUCKETS]);

/// Branchless lookup table mapping an 8-bit non-zero chunk mask to packed bit offsets (`0..=7`).
const NNZ_LUT: [[u8; 8]; 256] = {
    let mut table = [[0u8; 8]; 256];
    let mut mask = 0usize;
    while mask < 256 {
        let mut out = 0usize;
        let mut bit = 0usize;
        while bit < 8 {
            if (mask & (1usize << bit)) != 0 {
                table[mask][out] = bit as u8;
                out += 1;
            }
            bit += 1;
        }
        mask += 1;
    }
    table
};

pub const V3_L2_BYTES: usize = V2_OUTPUT_BUCKETS * V3_L2_HIDDEN * V3_L2_INPUT // 98,304
    + V2_OUTPUT_BUCKETS * V3_L2_HIDDEN * 4 // 512
    + V2_OUTPUT_BUCKETS * V3_L2_HIDDEN * 2 // 256
    + V2_OUTPUT_BUCKETS * 3 * V3_L2_HIDDEN * 2 // 768
    + V2_OUTPUT_BUCKETS * 3 * 2 // 48
    + V2_OUTPUT_BUCKETS * V3_L2_HIDDEN * 2 // 256
    + V2_OUTPUT_BUCKETS * 2; // 16

pub const V3_PAYLOAD_SIZE: usize = V2_PAYLOAD_SIZE + V3_L2_BYTES; // 14,282,064
pub const V3_EXPECTED_FILE_SIZE: usize = HEADER_SIZE + V3_PAYLOAD_SIZE; // 14,282,128

/// Heap-allocated 64-byte aligned `SHNN` v3 weights (`~14.28 MB`).
#[repr(C, align(64))]
pub struct NnueWeightsV3 {
    pub base: NnueWeightsV2,
    pub l2_weights: [[[i8; V3_L2_INPUT]; V3_L2_HIDDEN]; V2_OUTPUT_BUCKETS],
    pub l2_weights_t: AlignedL2WeightsT,
    pub l2_biases: [[i32; V3_L2_HIDDEN]; V2_OUTPUT_BUCKETS],
    pub l2_eval_weights: [[i16; V3_L2_HIDDEN]; V2_OUTPUT_BUCKETS],
    pub wdl_weights: [[[i16; V3_L2_HIDDEN]; 3]; V2_OUTPUT_BUCKETS],
    pub wdl_biases: [[i16; 3]; V2_OUTPUT_BUCKETS],
    pub sharpness_weights: [[i16; V3_L2_HIDDEN]; V2_OUTPUT_BUCKETS],
    pub sharpness_biases: [i16; V2_OUTPUT_BUCKETS],
}

impl NnueWeightsV3 {
    pub fn new_zeroed_box() -> Box<Self> {
        let layout = Layout::new::<Self>();
        // SAFETY: `NnueWeightsV3` is `#[repr(C, align(64))]` composed strictly of POD integer arrays.
        unsafe {
            let ptr = alloc_zeroed(layout) as *mut Self;
            if ptr.is_null() {
                handle_alloc_error(layout);
            }
            Box::from_raw(ptr)
        }
    }

    /// Populates the cache-line aligned transposed `l2_weights_t` table from `l2_weights`.
    /// Must be called whenever `l2_weights` is loaded or modified.
    pub fn sync_transposed(&mut self) {
        for b in 0..V2_OUTPUT_BUCKETS {
            let src = &self.l2_weights[b];
            let dst = &mut self.l2_weights_t.0[b];
            for (c, chunk) in dst.iter_mut().enumerate() {
                let off = c * 4;
                for (k, row) in src.iter().enumerate() {
                    let d = k * 4;
                    for j in 0..4 {
                        let w = row[off + j];
                        debug_assert!(
                            (-V3_L2_WEIGHT_MAX..=V3_L2_WEIGHT_MAX).contains(&w),
                            "L2 weight out of safe paired-i16 bound: {w}"
                        );
                        chunk[d + j] = w;
                    }
                }
            }
        }
    }
}

#[inline(always)]
fn king_sq(board: &Board, color: Color) -> u8 {
    let kbb = board.pieces[color.index()][Piece::King.index()];
    debug_assert!(kbb != 0, "board must contain king");
    kbb.trailing_zeros() as u8
}

/// Scalar pairwise product quantization: `p[0..384]` = STM, `p[384..768]` = NTM (`0..=127`).
#[inline]
pub fn pack_pairwise_scalar(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    out: &mut [u8; V3_L2_INPUT],
) {
    const HALF: usize = V2_HL / 2;
    for i in 0..HALF {
        let a = stm_acc[i].clamp(0, QA) as u32;
        let b = stm_acc[i + HALF].clamp(0, QA) as u32;
        out[i] = ((a * b) >> 9) as u8;
    }
    for i in 0..HALF {
        let a = ntm_acc[i].clamp(0, QA) as u32;
        let b = ntm_acc[i + HALF].clamp(0, QA) as u32;
        out[HALF + i] = ((a * b) >> 9) as u8;
    }
}

/// AVX2 pairwise product quantization (`_mm256_permute4x64_epi64(..., 0xD8)` preserves exact `0..32` order).
///
/// # Safety
/// Caller must guarantee CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn pack_pairwise_avx2(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    out: &mut [u8; V3_L2_INPUT],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    const HALF: usize = V2_HL / 2;
    let zero = _mm256_setzero_si256();
    let qa = _mm256_set1_epi16(QA);
    let out_ptr = out.as_mut_ptr();

    for (src, dst_off) in [(stm_acc, 0usize), (ntm_acc, HALF)] {
        let s_ptr = src.as_ptr();
        let mut i = 0usize;
        while i < HALF {
            let lo0 = _mm256_min_epi16(
                _mm256_max_epi16(_mm256_loadu_si256(s_ptr.add(i) as *const __m256i), zero),
                qa,
            );
            let hi0 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(s_ptr.add(i + HALF) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let p0 = _mm256_mulhi_epi16(_mm256_slli_epi16(lo0, 4), _mm256_slli_epi16(hi0, 3));

            let lo1 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(s_ptr.add(i + 16) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let hi1 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(s_ptr.add(i + HALF + 16) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let p1 = _mm256_mulhi_epi16(_mm256_slli_epi16(lo1, 4), _mm256_slli_epi16(hi1, 3));

            let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(p0, p1), 0xD8);
            _mm256_storeu_si256(out_ptr.add(dst_off + i) as *mut __m256i, packed);
            i += 32;
        }
    }
}

/// SSE4.1 pairwise product quantization.
///
/// # Safety
/// Caller must guarantee CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn pack_pairwise_sse41(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    out: &mut [u8; V3_L2_INPUT],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    const HALF: usize = V2_HL / 2;
    let zero = _mm_setzero_si128();
    let qa = _mm_set1_epi16(QA);
    let out_ptr = out.as_mut_ptr();

    for (src, dst_off) in [(stm_acc, 0usize), (ntm_acc, HALF)] {
        let s_ptr = src.as_ptr();
        let mut i = 0usize;
        while i < HALF {
            let lo0 = _mm_min_epi16(
                _mm_max_epi16(_mm_loadu_si128(s_ptr.add(i) as *const __m128i), zero),
                qa,
            );
            let hi0 = _mm_min_epi16(
                _mm_max_epi16(_mm_loadu_si128(s_ptr.add(i + HALF) as *const __m128i), zero),
                qa,
            );
            let p0 = _mm_mulhi_epi16(_mm_slli_epi16(lo0, 4), _mm_slli_epi16(hi0, 3));

            let lo1 = _mm_min_epi16(
                _mm_max_epi16(_mm_loadu_si128(s_ptr.add(i + 8) as *const __m128i), zero),
                qa,
            );
            let hi1 = _mm_min_epi16(
                _mm_max_epi16(
                    _mm_loadu_si128(s_ptr.add(i + HALF + 8) as *const __m128i),
                    zero,
                ),
                qa,
            );
            let p1 = _mm_mulhi_epi16(_mm_slli_epi16(lo1, 4), _mm_slli_epi16(hi1, 3));

            _mm_storeu_si128(
                out_ptr.add(dst_off + i) as *mut __m128i,
                _mm_packus_epi16(p0, p1),
            );
            i += 16;
        }
    }
}

#[inline]
pub fn dot_u8_i8_scalar(p: &[u8; V3_L2_INPUT], w: &[i8; V3_L2_INPUT]) -> i32 {
    let mut sum = 0i32;
    for i in 0..V3_L2_INPUT {
        sum += (p[i] as i32) * (w[i] as i32);
    }
    sum
}

/// # Safety
/// Caller must guarantee CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn dot_u8_i8_avx2(p: &[u8; V3_L2_INPUT], w: &[i8; V3_L2_INPUT]) -> i32 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    let ones = _mm256_set1_epi16(1);
    let mut acc0 = _mm256_setzero_si256();
    let mut acc1 = _mm256_setzero_si256();
    let p_ptr = p.as_ptr();
    let w_ptr = w.as_ptr();
    let mut i = 0usize;
    while i < V3_L2_INPUT {
        let pv0 = _mm256_loadu_si256(p_ptr.add(i) as *const __m256i);
        let wv0 = _mm256_loadu_si256(w_ptr.add(i) as *const __m256i);
        let pv1 = _mm256_loadu_si256(p_ptr.add(i + 32) as *const __m256i);
        let wv1 = _mm256_loadu_si256(w_ptr.add(i + 32) as *const __m256i);
        acc0 = _mm256_add_epi32(
            acc0,
            _mm256_madd_epi16(_mm256_maddubs_epi16(pv0, wv0), ones),
        );
        acc1 = _mm256_add_epi32(
            acc1,
            _mm256_madd_epi16(_mm256_maddubs_epi16(pv1, wv1), ones),
        );
        i += 64;
    }
    let total = _mm256_add_epi32(acc0, acc1);
    let mut lanes = [0i32; 8];
    _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, total);
    lanes.iter().sum()
}

/// # Safety
/// Caller must guarantee CPU supports `sse4.1` (includes `ssse3` for `_mm_maddubs_epi16`).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn dot_u8_i8_sse41(p: &[u8; V3_L2_INPUT], w: &[i8; V3_L2_INPUT]) -> i32 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    let ones = _mm_set1_epi16(1);
    let mut acc0 = _mm_setzero_si128();
    let mut acc1 = _mm_setzero_si128();
    let p_ptr = p.as_ptr();
    let w_ptr = w.as_ptr();
    let mut i = 0usize;
    while i < V3_L2_INPUT {
        let pv0 = _mm_loadu_si128(p_ptr.add(i) as *const __m128i);
        let wv0 = _mm_loadu_si128(w_ptr.add(i) as *const __m128i);
        let pv1 = _mm_loadu_si128(p_ptr.add(i + 16) as *const __m128i);
        let wv1 = _mm_loadu_si128(w_ptr.add(i + 16) as *const __m128i);
        acc0 = _mm_add_epi32(acc0, _mm_madd_epi16(_mm_maddubs_epi16(pv0, wv0), ones));
        acc1 = _mm_add_epi32(acc1, _mm_madd_epi16(_mm_maddubs_epi16(pv1, wv1), ones));
        i += 32;
    }
    let total = _mm_add_epi32(acc0, acc1);
    let mut lanes = [0i32; 4];
    _mm_storeu_si128(lanes.as_mut_ptr() as *mut __m128i, total);
    lanes.iter().sum()
}

#[inline]
pub fn compute_l2_activations_scalar(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    weights: &NnueWeightsV3,
    out_b: usize,
) -> [i32; V3_L2_HIDDEN] {
    let mut p = [0u8; V3_L2_INPUT];
    pack_pairwise_scalar(stm_acc, ntm_acc, &mut p);
    let mut act = [0i32; V3_L2_HIDDEN];
    for k in 0..V3_L2_HIDDEN {
        let raw = weights.l2_biases[out_b][k] + dot_u8_i8_scalar(&p, &weights.l2_weights[out_b][k]);
        act[k] = (raw >> 6).clamp(0, 127);
    }
    act
}

#[inline]
pub fn compute_l2_activations(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    weights: &NnueWeightsV3,
    out_b: usize,
) -> [i32; V3_L2_HIDDEN] {
    let mut p = [0u8; V3_L2_INPUT];
    let mut act = [0i32; V3_L2_HIDDEN];
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    match simd::detected_simd_tier() {
        simd::SimdTier::Avx2 | simd::SimdTier::Avx512 => unsafe {
            return compute_l2_activations_avx2(stm_acc, ntm_acc, weights, out_b, &mut p);
        },
        simd::SimdTier::Sse41 => unsafe {
            pack_pairwise_sse41(stm_acc, ntm_acc, &mut p);
            for k in 0..V3_L2_HIDDEN {
                let raw = weights.l2_biases[out_b][k]
                    + dot_u8_i8_sse41(&p, &weights.l2_weights[out_b][k]);
                act[k] = (raw >> 6).clamp(0, 127);
            }
            return act;
        },
        _ => {}
    }

    pack_pairwise_scalar(stm_acc, ntm_acc, &mut p);
    for k in 0..V3_L2_HIDDEN {
        let raw = weights.l2_biases[out_b][k] + dot_u8_i8_scalar(&p, &weights.l2_weights[out_b][k]);
        act[k] = (raw >> 6).clamp(0, 127);
    }
    act
}

/// Fused AVX2 `L2` layer: packs pairwise `p[0..768]`, records non-zero 32-byte blocks (`nnz`),
/// and multiplies **all 16 output neurons simultaneously** only over non-zero blocks!
/// Pairwise `SCReLU` activations are typically 70–90% zero, cutting `98 KB` L2 weight fetches
/// and multiply-adds dramatically while staying 100% bit-identical to `Scalar`.
///
/// # Safety
/// Caller must guarantee CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn compute_l2_activations_avx2(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    weights: &NnueWeightsV3,
    out_b: usize,
    p: &mut [u8; V3_L2_INPUT],
) -> [i32; V3_L2_HIDDEN] {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    const HALF: usize = V2_HL / 2;
    const N_BLOCKS: usize = V3_L2_INPUT / 32; // 24 blocks of 32 bytes
    let zero = _mm256_setzero_si256();
    let qa = _mm256_set1_epi16(QA);
    let out_ptr = p.as_mut_ptr();
    let mut nnz_mask: u32 = 0;

    for (src, dst_off) in [(stm_acc, 0usize), (ntm_acc, HALF)] {
        let s_ptr = src.as_ptr();
        let mut i = 0usize;
        while i < HALF {
            let lo0 = _mm256_min_epi16(
                _mm256_max_epi16(_mm256_loadu_si256(s_ptr.add(i) as *const __m256i), zero),
                qa,
            );
            let hi0 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(s_ptr.add(i + HALF) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let p0 = _mm256_mulhi_epi16(_mm256_slli_epi16(lo0, 4), _mm256_slli_epi16(hi0, 3));

            let lo1 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(s_ptr.add(i + 16) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let hi1 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(s_ptr.add(i + HALF + 16) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let p1 = _mm256_mulhi_epi16(_mm256_slli_epi16(lo1, 4), _mm256_slli_epi16(hi1, 3));

            let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(p0, p1), 0xD8);
            let off = dst_off + i;
            _mm256_storeu_si256(out_ptr.add(off) as *mut __m256i, packed);
            if _mm256_testz_si256(packed, packed) == 0 {
                nnz_mask |= 1u32 << (off >> 5);
            }
            i += 32;
        }
    }

    let mut acc = [_mm256_setzero_si256(); V3_L2_HIDDEN];
    let ones = _mm256_set1_epi16(1);
    let p_ptr = p.as_ptr();
    let bucket_w = &weights.l2_weights[out_b];

    let mut m = nnz_mask;
    while m != 0 {
        let blk = m.trailing_zeros() as usize;
        m &= m - 1;
        debug_assert!(blk < N_BLOCKS);
        let off = blk << 5;
        let pv = _mm256_loadu_si256(p_ptr.add(off) as *const __m256i);
        for k in 0..V3_L2_HIDDEN {
            let wv = _mm256_loadu_si256(bucket_w[k].as_ptr().add(off) as *const __m256i);
            acc[k] = _mm256_add_epi32(
                acc[k],
                _mm256_madd_epi16(_mm256_maddubs_epi16(pv, wv), ones),
            );
        }
    }

    let mut act = [0i32; V3_L2_HIDDEN];
    let mut lanes = [0i32; 8];
    for k in 0..V3_L2_HIDDEN {
        _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, acc[k]);
        let dot: i32 = lanes.iter().sum();
        let raw = weights.l2_biases[out_b][k] + dot;
        act[k] = (raw >> 6).clamp(0, 127);
    }
    act
}

#[inline]
pub fn l2_delta_from_act(act: &[i32; V3_L2_HIDDEN], weights: &NnueWeightsV3, out_b: usize) -> i32 {
    let mut l2_sum = 0i64;
    for k in 0..V3_L2_HIDDEN {
        let a = act[k] as i64;
        l2_sum += (a * a) * (weights.l2_eval_weights[out_b][k] as i64);
    }
    ((l2_sum * (EVAL_SCALE as i64)) / (127 * 127 * 64)) as i32
}

/// Bit-identical scalar `SHNN` v3 forward pass (for tests & scalar fallback).
#[inline]
pub fn forward_v3_scalar(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    weights: &NnueWeightsV3,
    out_b: usize,
) -> i32 {
    let linear_cp = simd::forward_scalar_n::<V2_HL>(
        stm_acc,
        ntm_acc,
        &weights.base.output_stm[out_b],
        &weights.base.output_ntm[out_b],
        weights.base.output_biases[out_b],
    );
    let act = compute_l2_activations_scalar(stm_acc, ntm_acc, weights, out_b);
    linear_cp + l2_delta_from_act(&act, weights, out_b)
}

/// Hot-path `SHNN` v3 forward pass (dispatches via cached `SimdTier`, never touches auxiliary heads).
#[inline]
pub fn forward_v3(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    weights: &NnueWeightsV3,
    out_b: usize,
) -> i32 {
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    if matches!(
        simd::detected_simd_tier(),
        simd::SimdTier::Avx2 | simd::SimdTier::Avx512
    ) {
        // SAFETY: `detected_simd_tier()` verified AVX2 support.
        return unsafe { forward_v3_avx2(stm_acc, ntm_acc, weights, out_b) };
    }

    let linear_cp = simd::forward_n::<V2_HL>(
        stm_acc,
        ntm_acc,
        &weights.base.output_stm[out_b],
        &weights.base.output_ntm[out_b],
        weights.base.output_biases[out_b],
    );
    let act = compute_l2_activations(stm_acc, ntm_acc, weights, out_b);
    linear_cp + l2_delta_from_act(&act, weights, out_b)
}

/// Fused single-pass AVX2 `SHNN` v3 forward pass using the cache-line aligned
/// transposed `[8][192][64]` L2 weight table:
/// 1. Loads `stm_acc` and `ntm_acc` **once**, accumulating the exact overflow-proof
///    linear skip (`lin0..lin3`) while simultaneously packing pairwise `u8` inputs
///    into `p_u32` and recording 4-byte non-zero chunk masks in `nz_bits`.
/// 2. Runs the sparse `L2` GEMV with **only 2 YMM accumulators** (`acc_lo`, `acc_hi`)
///    preloaded with `l2_biases`, touching exactly **1 cache line (64 B)** per
///    non-zero 4-byte input chunk across all 16 neurons.
/// 3. Projects `SCReLU(act)` directly into `l2_sum` with vectorized `i32` math and
///    only **one** horizontal sum at the very end.
///
/// Bit-identical to `forward_v3_scalar`.
///
/// # Safety
/// Caller must guarantee CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn forward_v3_avx2(
    stm_acc: &[i16; V2_HL],
    ntm_acc: &[i16; V2_HL],
    weights: &NnueWeightsV3,
    out_b: usize,
) -> i32 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    const HALF: usize = V2_HL / 2;
    let zero = _mm256_setzero_si256();
    let qa = _mm256_set1_epi16(QA);

    let mut lin0 = _mm256_setzero_si256();
    let mut lin1 = _mm256_setzero_si256();
    let mut lin2 = _mm256_setzero_si256();
    let mut lin3 = _mm256_setzero_si256();

    let mut p_u32 = [0u32; V3_L2_CHUNKS];
    let p_ptr = p_u32.as_mut_ptr() as *mut u8;
    // 192 max indices + 8-byte tail headroom for branchless unaligned `u64` LUT stores.
    let mut nnz_idx = [0u8; V3_L2_CHUNKS + 8];
    let mut nnz_len = 0usize;

    let out_stm = weights.base.output_stm[out_b].as_ptr();
    let out_ntm = weights.base.output_ntm[out_b].as_ptr();

    // Pass 1: single load of `stm_acc` & `ntm_acc` -> linear skip + pairwise pack + branchless NNZ list
    for (src, w_ptr, chunk_base) in [
        (stm_acc.as_ptr(), out_stm, 0usize),
        (ntm_acc.as_ptr(), out_ntm, HALF / 4),
    ] {
        let mut i = 0usize;
        while i < HALF {
            let lo0 = _mm256_min_epi16(
                _mm256_max_epi16(_mm256_loadu_si256(src.add(i) as *const __m256i), zero),
                qa,
            );
            let hi0 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(src.add(i + HALF) as *const __m256i),
                    zero,
                ),
                qa,
            );
            let lo1 = _mm256_min_epi16(
                _mm256_max_epi16(_mm256_loadu_si256(src.add(i + 16) as *const __m256i), zero),
                qa,
            );
            let hi1 = _mm256_min_epi16(
                _mm256_max_epi16(
                    _mm256_loadu_si256(src.add(i + HALF + 16) as *const __m256i),
                    zero,
                ),
                qa,
            );

            // Linear skip `(x * w) * x` (overflow-proof, max 48 pairs/lane)
            let w_lo0 = _mm256_loadu_si256(w_ptr.add(i) as *const __m256i);
            let w_hi0 = _mm256_loadu_si256(w_ptr.add(i + HALF) as *const __m256i);
            let w_lo1 = _mm256_loadu_si256(w_ptr.add(i + 16) as *const __m256i);
            let w_hi1 = _mm256_loadu_si256(w_ptr.add(i + HALF + 16) as *const __m256i);
            lin0 = _mm256_add_epi32(lin0, _mm256_madd_epi16(_mm256_mullo_epi16(lo0, w_lo0), lo0));
            lin1 = _mm256_add_epi32(lin1, _mm256_madd_epi16(_mm256_mullo_epi16(hi0, w_hi0), hi0));
            lin2 = _mm256_add_epi32(lin2, _mm256_madd_epi16(_mm256_mullo_epi16(lo1, w_lo1), lo1));
            lin3 = _mm256_add_epi32(lin3, _mm256_madd_epi16(_mm256_mullo_epi16(hi1, w_hi1), hi1));

            // Pairwise product quantization preserving exact `0..32` byte order
            let p0 = _mm256_mulhi_epi16(_mm256_slli_epi16(lo0, 4), _mm256_slli_epi16(hi0, 3));
            let p1 = _mm256_mulhi_epi16(_mm256_slli_epi16(lo1, 4), _mm256_slli_epi16(hi1, 3));
            let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(p0, p1), 0xD8);

            let c_off = chunk_base + (i >> 2);
            _mm256_storeu_si256(p_ptr.add(c_off << 2) as *mut __m256i, packed);

            // Branchless NNZ index emission via 256-entry LUT (max `nnz_len <= 192`, 8B tail safe)
            let is_zero = _mm256_cmpeq_epi32(packed, zero);
            let nz_mask =
                ((!(_mm256_movemask_ps(_mm256_castsi256_ps(is_zero)) as u32)) & 0xFF) as usize;
            let lut_u64 = u64::from_ne_bytes(NNZ_LUT[nz_mask]);
            let base_u64 = (c_off as u64).wrapping_mul(0x0101_0101_0101_0101u64);
            (nnz_idx.as_mut_ptr().add(nnz_len) as *mut u64)
                .write_unaligned(lut_u64.wrapping_add(base_u64));
            nnz_len += nz_mask.count_ones() as usize;

            i += 32;
        }
    }

    // Reduce linear skip -> `linear_cp` and free `lin0..lin3` registers
    let lin_sum01 = _mm256_add_epi32(lin0, lin1);
    let lin_sum23 = _mm256_add_epi32(lin2, lin3);
    let lin_total = _mm256_add_epi32(lin_sum01, lin_sum23);
    let mut lin_lanes = [0i32; 8];
    _mm256_storeu_si256(lin_lanes.as_mut_ptr() as *mut __m256i, lin_total);
    let lin_dot: i64 = lin_lanes.iter().map(|&v| v as i64).sum();
    let linear_cp = simd::scale_dot_to_cp(lin_dot, weights.base.output_biases[out_b]);

    // Pass 2: 4x unrolled sparse GEMV with paired `i16` sums (`±16_256 + ±16_256 = ±32_512 <= i16::MAX`),
    // halving `vpmaddwd` and `vpaddd` instructions with zero risk of overflow.
    let bias_ptr = weights.l2_biases[out_b].as_ptr();
    let mut acc_lo0 = _mm256_loadu_si256(bias_ptr as *const __m256i);
    let mut acc_hi0 = _mm256_loadu_si256(bias_ptr.add(8) as *const __m256i);
    let mut acc_lo1 = _mm256_setzero_si256();
    let mut acc_hi1 = _mm256_setzero_si256();
    let ones = _mm256_set1_epi16(1);
    let bucket_wt = &weights.l2_weights_t.0[out_b];

    let mut k = 0usize;
    while k + 4 <= nnz_len {
        let c0 = *nnz_idx.get_unchecked(k) as usize;
        let c1 = *nnz_idx.get_unchecked(k + 1) as usize;
        let c2 = *nnz_idx.get_unchecked(k + 2) as usize;
        let c3 = *nnz_idx.get_unchecked(k + 3) as usize;

        let pv0 = _mm256_set1_epi32(*p_u32.get_unchecked(c0) as i32);
        let pv1 = _mm256_set1_epi32(*p_u32.get_unchecked(c1) as i32);
        let w0_ptr = bucket_wt.get_unchecked(c0).as_ptr();
        let w1_ptr = bucket_wt.get_unchecked(c1).as_ptr();
        let lo01 = _mm256_add_epi16(
            _mm256_maddubs_epi16(pv0, _mm256_load_si256(w0_ptr as *const __m256i)),
            _mm256_maddubs_epi16(pv1, _mm256_load_si256(w1_ptr as *const __m256i)),
        );
        let hi01 = _mm256_add_epi16(
            _mm256_maddubs_epi16(pv0, _mm256_load_si256(w0_ptr.add(32) as *const __m256i)),
            _mm256_maddubs_epi16(pv1, _mm256_load_si256(w1_ptr.add(32) as *const __m256i)),
        );
        acc_lo0 = _mm256_add_epi32(acc_lo0, _mm256_madd_epi16(lo01, ones));
        acc_hi0 = _mm256_add_epi32(acc_hi0, _mm256_madd_epi16(hi01, ones));

        let pv2 = _mm256_set1_epi32(*p_u32.get_unchecked(c2) as i32);
        let pv3 = _mm256_set1_epi32(*p_u32.get_unchecked(c3) as i32);
        let w2_ptr = bucket_wt.get_unchecked(c2).as_ptr();
        let w3_ptr = bucket_wt.get_unchecked(c3).as_ptr();
        let lo23 = _mm256_add_epi16(
            _mm256_maddubs_epi16(pv2, _mm256_load_si256(w2_ptr as *const __m256i)),
            _mm256_maddubs_epi16(pv3, _mm256_load_si256(w3_ptr as *const __m256i)),
        );
        let hi23 = _mm256_add_epi16(
            _mm256_maddubs_epi16(pv2, _mm256_load_si256(w2_ptr.add(32) as *const __m256i)),
            _mm256_maddubs_epi16(pv3, _mm256_load_si256(w3_ptr.add(32) as *const __m256i)),
        );
        acc_lo1 = _mm256_add_epi32(acc_lo1, _mm256_madd_epi16(lo23, ones));
        acc_hi1 = _mm256_add_epi32(acc_hi1, _mm256_madd_epi16(hi23, ones));

        k += 4;
    }
    if k + 2 <= nnz_len {
        let c0 = *nnz_idx.get_unchecked(k) as usize;
        let c1 = *nnz_idx.get_unchecked(k + 1) as usize;
        let pv0 = _mm256_set1_epi32(*p_u32.get_unchecked(c0) as i32);
        let pv1 = _mm256_set1_epi32(*p_u32.get_unchecked(c1) as i32);
        let w0_ptr = bucket_wt.get_unchecked(c0).as_ptr();
        let w1_ptr = bucket_wt.get_unchecked(c1).as_ptr();
        let lo01 = _mm256_add_epi16(
            _mm256_maddubs_epi16(pv0, _mm256_load_si256(w0_ptr as *const __m256i)),
            _mm256_maddubs_epi16(pv1, _mm256_load_si256(w1_ptr as *const __m256i)),
        );
        let hi01 = _mm256_add_epi16(
            _mm256_maddubs_epi16(pv0, _mm256_load_si256(w0_ptr.add(32) as *const __m256i)),
            _mm256_maddubs_epi16(pv1, _mm256_load_si256(w1_ptr.add(32) as *const __m256i)),
        );
        acc_lo0 = _mm256_add_epi32(acc_lo0, _mm256_madd_epi16(lo01, ones));
        acc_hi0 = _mm256_add_epi32(acc_hi0, _mm256_madd_epi16(hi01, ones));
        k += 2;
    }
    if k < nnz_len {
        let c0 = *nnz_idx.get_unchecked(k) as usize;
        let pv0 = _mm256_set1_epi32(*p_u32.get_unchecked(c0) as i32);
        let w0_ptr = bucket_wt.get_unchecked(c0).as_ptr();
        acc_lo0 = _mm256_add_epi32(
            acc_lo0,
            _mm256_madd_epi16(
                _mm256_maddubs_epi16(pv0, _mm256_load_si256(w0_ptr as *const __m256i)),
                ones,
            ),
        );
        acc_hi0 = _mm256_add_epi32(
            acc_hi0,
            _mm256_madd_epi16(
                _mm256_maddubs_epi16(pv0, _mm256_load_si256(w0_ptr.add(32) as *const __m256i)),
                ones,
            ),
        );
    }

    let acc_lo = _mm256_add_epi32(acc_lo0, acc_lo1);
    let acc_hi = _mm256_add_epi32(acc_hi0, acc_hi1);

    // Pass 3: vectorized SCReLU activation & output projection (single horizontal sum!)
    let max127 = _mm256_set1_epi32(127);
    let act_lo = _mm256_min_epi32(_mm256_max_epi32(_mm256_srai_epi32(acc_lo, 6), zero), max127);
    let act_hi = _mm256_min_epi32(_mm256_max_epi32(_mm256_srai_epi32(acc_hi, 6), zero), max127);
    let act_sq_lo = _mm256_mullo_epi32(act_lo, act_lo);
    let act_sq_hi = _mm256_mullo_epi32(act_hi, act_hi);

    let ew_ptr = weights.l2_eval_weights[out_b].as_ptr();
    let ew_lo = _mm256_cvtepi16_epi32(_mm_loadu_si128(ew_ptr as *const __m128i));
    let ew_hi = _mm256_cvtepi16_epi32(_mm_loadu_si128(ew_ptr.add(8) as *const __m128i));

    let prod = _mm256_add_epi32(
        _mm256_mullo_epi32(act_sq_lo, ew_lo),
        _mm256_mullo_epi32(act_sq_hi, ew_hi),
    );
    let mut prod_lanes = [0i32; 8];
    _mm256_storeu_si256(prod_lanes.as_mut_ptr() as *mut __m256i, prod);
    let l2_sum: i64 = prod_lanes.iter().map(|&v| v as i64).sum();
    let l2_delta = ((l2_sum * (EVAL_SCALE as i64)) / (127 * 127 * 64)) as i32;

    linear_cp + l2_delta
}

/// Evaluates `SHNN` v3 using `AccumulatorStackV2`.
#[inline]
pub fn evaluate_stack_v3(
    stack: &mut AccumulatorStackV2,
    ply: usize,
    board: &Board,
    weights: &NnueWeightsV3,
) -> i32 {
    let out_b = output_bucket(board.all_occupied.count_ones());
    let (w_acc, b_acc) = stack.materialize_both(ply, board, &weights.base);
    let (stm_acc, ntm_acc) = if board.side == Color::White {
        (w_acc, b_acc)
    } else {
        (b_acc, w_acc)
    };
    forward_v3(stm_acc, ntm_acc, weights, out_b)
}

/// Full from-scratch `SHNN` v3 evaluation (reference / CLI / parity testing).
pub fn evaluate_board_full_v3(board: &Board, weights: &NnueWeightsV3) -> i32 {
    let mut vals_w = [0i16; V2_HL];
    let mut vals_b = [0i16; V2_HL];
    let (wb, wm) = king_bucket_and_mirror(Color::White, king_sq(board, Color::White));
    let (bb, bm) = king_bucket_and_mirror(Color::Black, king_sq(board, Color::Black));
    refresh_perspective_full_v2(
        &mut vals_w,
        board,
        &weights.base,
        Color::White,
        wb as u8,
        wm,
    );
    refresh_perspective_full_v2(
        &mut vals_b,
        board,
        &weights.base,
        Color::Black,
        bb as u8,
        bm,
    );
    let out_b = output_bucket(board.all_occupied.count_ones());
    let (stm_v, ntm_v) = if board.side == Color::White {
        (&vals_w, &vals_b)
    } else {
        (&vals_b, &vals_w)
    };
    forward_v3(stm_v, ntm_v, weights, out_b)
}

/// Root-only `SHNN` v3 evaluation returning `(eval_cp, (win, draw, loss), neural_sharpness_0_100)`.
/// Auxiliary WDL & sharpness heads are strictly excluded from search hot paths.
pub fn evaluate_v3_heads(board: &Board, weights: &NnueWeightsV3) -> (i32, (u16, u16, u16), u8) {
    let mut vals_w = [0i16; V2_HL];
    let mut vals_b = [0i16; V2_HL];
    let (wb, wm) = king_bucket_and_mirror(Color::White, king_sq(board, Color::White));
    let (bb, bm) = king_bucket_and_mirror(Color::Black, king_sq(board, Color::Black));
    refresh_perspective_full_v2(
        &mut vals_w,
        board,
        &weights.base,
        Color::White,
        wb as u8,
        wm,
    );
    refresh_perspective_full_v2(
        &mut vals_b,
        board,
        &weights.base,
        Color::Black,
        bb as u8,
        bm,
    );
    let out_b = output_bucket(board.all_occupied.count_ones());
    let (stm_v, ntm_v) = if board.side == Color::White {
        (&vals_w, &vals_b)
    } else {
        (&vals_b, &vals_w)
    };

    let linear_cp = simd::forward_n::<V2_HL>(
        stm_v,
        ntm_v,
        &weights.base.output_stm[out_b],
        &weights.base.output_ntm[out_b],
        weights.base.output_biases[out_b],
    );
    let act = compute_l2_activations(stm_v, ntm_v, weights, out_b);
    let eval_cp = linear_cp + l2_delta_from_act(&act, weights, out_b);

    let mut logits = [0.0f32; 3];
    for (c, logit) in logits.iter_mut().enumerate() {
        let mut dot = 0i32;
        for (k, &a) in act.iter().enumerate() {
            dot += a * (weights.wdl_weights[out_b][c][k] as i32);
        }
        *logit = (weights.wdl_biases[out_b][c] as f32 + dot as f32 / 127.0) / 64.0;
    }
    let max_l = logits[0].max(logits[1]).max(logits[2]);
    let e0 = (logits[0] - max_l).exp();
    let e1 = (logits[1] - max_l).exp();
    let e2 = (logits[2] - max_l).exp();
    let denom = (e0 + e1 + e2).max(1e-9);
    // Class ordering matches BulletRecord result: 0=loss, 1=draw, 2=win -> output (win, draw, loss)
    let p_win = ((e2 / denom) * 1000.0).round().clamp(0.0, 1000.0) as i32;
    let p_loss = ((e0 / denom) * 1000.0).round().clamp(0.0, 1000.0) as i32;
    let p_loss = p_loss.min(1000 - p_win);
    let p_draw = (1000 - p_loss - p_win) as u16;
    let wdl = (p_win as u16, p_draw, p_loss as u16);

    let mut s_dot = 0i32;
    for (k, &a) in act.iter().enumerate() {
        s_dot += a * (weights.sharpness_weights[out_b][k] as i32);
    }
    let s_raw = (weights.sharpness_biases[out_b] as f32 + s_dot as f32 / 127.0) / 64.0;
    let sharp = (100.0 / (1.0 + (-s_raw).exp())).round().clamp(0.0, 100.0) as u8;

    (eval_cp, wdl, sharp)
}

/// Converts a `SHNN` v2 byte buffer into a zero-`L2` `SHNN` v3 byte buffer (`14,282,128` bytes).
/// Evaluates identically to the source `v2` network (used for unit tests and NPS overhead checks).
#[cfg(test)]
pub fn upgrade_v2_bytes_to_zero_l2_v3(v2_bytes: &[u8]) -> Vec<u8> {
    assert_eq!(v2_bytes.len(), super::v2::V2_EXPECTED_FILE_SIZE);
    let mut out = Vec::with_capacity(V3_EXPECTED_FILE_SIZE);
    out.extend_from_slice(&v2_bytes[..HEADER_SIZE]);
    out[4..8].copy_from_slice(&V3_FORMAT_VERSION.to_le_bytes());
    out[8..12].copy_from_slice(&V3_ARCH_ID.to_le_bytes());
    out.extend_from_slice(&v2_bytes[HEADER_SIZE..]);
    out.resize(V3_EXPECTED_FILE_SIZE, 0u8);
    out
}

#[allow(dead_code)]
fn _assert_constants() {
    let _ = (V2_INPUT_FEATURES, QA, QB);
}
