//! Multi-architecture SIMD kernels for Shamata NNUE (`Scalar`, `SSE4.1`, `AVX2`, `AVX-512BW`, `ARM64 NEON`).
//!
//! Guarantees **bit-for-bit identical** output across every ISA tier via the overflow-proof
//! `(x * w) * x` ordering:
//! - `x = clamp(acc, 0, 255)` (`i16`)
//! - `w in [-127, 127]` (`i16`) -> `xw = x * w` fits in `[-32385, 32385]` (`i16`)
//! - Pairwise widening multiply-add into `i32`:
//!   - `HL = 512` (`2 * HL = 1024`): max lane sum well below `i32::MAX`
//!   - `HL = 768` (`2 * HL = 1536`):
//!     - `SSE4.1` (4 `__m128i` accumulators -> 48 pairs/lane): `792_784_800 < i32::MAX`
//!     - `AVX2` (4 `__m256i` accumulators -> 48 pairs/lane): `792_784_800 < i32::MAX`
//!     - `AVX-512` (2 `__m512i` accumulators -> 48 pairs/lane): `792_784_800 < i32::MAX`
//!     - `NEON` (4 `int32x4_t` accumulators -> 96 elements/lane): `1_585_569_600 < i32::MAX`
//! - Final horizontal reduction in `i64`.

use super::{EVAL_SCALE, HL, QA, QB};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimdTier {
    Scalar,
    Sse41,
    Avx2,
    Avx512,
    Neon,
}

impl SimdTier {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scalar => "scalar",
            Self::Sse41 => "sse4.1",
            Self::Avx2 => "avx2",
            Self::Avx512 => "avx512",
            Self::Neon => "neon",
        }
    }
}

#[cfg(all(
    not(feature = "scalar-nnue"),
    not(target_arch = "aarch64"),
    not(all(
        target_arch = "x86_64",
        feature = "avx512",
        target_feature = "avx512bw",
        target_feature = "avx512f",
        target_feature = "avx2"
    )),
    not(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        not(all(target_arch = "x86_64", feature = "avx512")),
        target_feature = "avx2"
    ))
))]
static DETECTED_SIMD: std::sync::OnceLock<SimdTier> = std::sync::OnceLock::new();

#[inline(always)]
pub fn detected_simd_tier() -> SimdTier {
    #[cfg(feature = "scalar-nnue")]
    {
        SimdTier::Scalar
    }
    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        SimdTier::Neon
    }
    #[cfg(all(
        not(feature = "scalar-nnue"),
        target_arch = "x86_64",
        feature = "avx512",
        target_feature = "avx512bw",
        target_feature = "avx512f",
        target_feature = "avx2"
    ))]
    {
        SimdTier::Avx512
    }
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(all(target_arch = "x86_64", feature = "avx512")),
        target_feature = "avx2"
    ))]
    {
        SimdTier::Avx2
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        not(target_arch = "aarch64"),
        not(all(
            target_arch = "x86_64",
            feature = "avx512",
            target_feature = "avx512bw",
            target_feature = "avx512f",
            target_feature = "avx2"
        )),
        not(all(
            any(target_arch = "x86", target_arch = "x86_64"),
            not(all(target_arch = "x86_64", feature = "avx512")),
            target_feature = "avx2"
        ))
    ))]
    {
        *DETECTED_SIMD.get_or_init(|| {
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            {
                #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
                if std::arch::is_x86_feature_detected!("avx2")
                    && std::arch::is_x86_feature_detected!("avx512f")
                    && std::arch::is_x86_feature_detected!("avx512bw")
                {
                    return SimdTier::Avx512;
                }
                if std::arch::is_x86_feature_detected!("avx2") {
                    return SimdTier::Avx2;
                }
                if std::arch::is_x86_feature_detected!("sse4.1") {
                    return SimdTier::Sse41;
                }
                SimdTier::Scalar
            }
            #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
            {
                SimdTier::Scalar
            }
        })
    }
}

#[inline]
pub fn scale_dot_to_cp(dot_sum: i64, output_bias: i16) -> i32 {
    let unsquared = (dot_sum / (QA as i64)) + (output_bias as i64);
    ((unsquared * (EVAL_SCALE as i64)) / ((QA as i64) * (QB as i64))) as i32
}

// ===========================================================================
// Scalar reference kernels
// ===========================================================================

#[inline]
pub fn forward_scalar_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    let mut dot_sum: i64 = 0;

    for (&acc_v, &w) in stm_acc.iter().zip(out_stm.iter()) {
        let x = acc_v.clamp(0, QA) as i64;
        dot_sum += (x * x) * (w as i64);
    }
    for (&acc_v, &w) in ntm_acc.iter().zip(out_ntm.iter()) {
        let x = acc_v.clamp(0, QA) as i64;
        dot_sum += (x * x) * (w as i64);
    }

    scale_dot_to_cp(dot_sum, output_bias)
}

#[inline]
pub fn add_feature_inplace_scalar_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    for (a, &w) in acc.iter_mut().zip(w_add.iter()) {
        *a = a.wrapping_add(w);
    }
}

#[inline]
pub fn sub_feature_inplace_scalar_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    for (a, &w) in acc.iter_mut().zip(w_sub.iter()) {
        *a = a.wrapping_sub(w);
    }
}

#[inline]
#[allow(clippy::needless_range_loop)]
pub fn add_sub_inplace_scalar_n<const N: usize>(
    acc: &mut [i16; N],
    w_add: &[i16; N],
    w_sub: &[i16; N],
) {
    for i in 0..N {
        acc[i] = acc[i].wrapping_add(w_add[i]).wrapping_sub(w_sub[i]);
    }
}

#[inline]
#[allow(clippy::needless_range_loop)]
pub fn update_add1_sub1_scalar_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    for i in 0..N {
        dst[i] = src[i].wrapping_add(w_add1[i]).wrapping_sub(w_sub1[i]);
    }
}

#[inline]
#[allow(clippy::needless_range_loop)]
pub fn update_add1_sub2_scalar_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    for i in 0..N {
        dst[i] = src[i]
            .wrapping_add(w_add1[i])
            .wrapping_sub(w_sub1[i])
            .wrapping_sub(w_sub2[i]);
    }
}

#[inline]
#[allow(clippy::needless_range_loop)]
pub fn update_add2_sub2_scalar_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_add2: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    for i in 0..N {
        dst[i] = src[i]
            .wrapping_add(w_add1[i])
            .wrapping_add(w_add2[i])
            .wrapping_sub(w_sub1[i])
            .wrapping_sub(w_sub2[i]);
    }
}

// ===========================================================================
// x86 SSE4.1 kernels (128-bit, `x86-64-v2`)
// ===========================================================================

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn forward_sse41_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));

    let zero = _mm_setzero_si128();
    let qa = _mm_set1_epi16(QA);

    let mut sum0 = _mm_setzero_si128();
    let mut sum1 = _mm_setzero_si128();
    let mut sum2 = _mm_setzero_si128();
    let mut sum3 = _mm_setzero_si128();

    let stm_ptr = stm_acc.as_ptr();
    let w_stm_ptr = out_stm.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let a0 = _mm_loadu_si128(stm_ptr.add(offset) as *const __m128i);
        let a1 = _mm_loadu_si128(stm_ptr.add(offset + 8) as *const __m128i);
        let a2 = _mm_loadu_si128(stm_ptr.add(offset + 16) as *const __m128i);
        let a3 = _mm_loadu_si128(stm_ptr.add(offset + 24) as *const __m128i);

        let w0 = _mm_loadu_si128(w_stm_ptr.add(offset) as *const __m128i);
        let w1 = _mm_loadu_si128(w_stm_ptr.add(offset + 8) as *const __m128i);
        let w2 = _mm_loadu_si128(w_stm_ptr.add(offset + 16) as *const __m128i);
        let w3 = _mm_loadu_si128(w_stm_ptr.add(offset + 24) as *const __m128i);

        let x0 = _mm_min_epi16(_mm_max_epi16(a0, zero), qa);
        let x1 = _mm_min_epi16(_mm_max_epi16(a1, zero), qa);
        let x2 = _mm_min_epi16(_mm_max_epi16(a2, zero), qa);
        let x3 = _mm_min_epi16(_mm_max_epi16(a3, zero), qa);

        sum0 = _mm_add_epi32(sum0, _mm_madd_epi16(_mm_mullo_epi16(x0, w0), x0));
        sum1 = _mm_add_epi32(sum1, _mm_madd_epi16(_mm_mullo_epi16(x1, w1), x1));
        sum2 = _mm_add_epi32(sum2, _mm_madd_epi16(_mm_mullo_epi16(x2, w2), x2));
        sum3 = _mm_add_epi32(sum3, _mm_madd_epi16(_mm_mullo_epi16(x3, w3), x3));

        offset += 32;
    }

    let ntm_ptr = ntm_acc.as_ptr();
    let w_ntm_ptr = out_ntm.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let a0 = _mm_loadu_si128(ntm_ptr.add(offset) as *const __m128i);
        let a1 = _mm_loadu_si128(ntm_ptr.add(offset + 8) as *const __m128i);
        let a2 = _mm_loadu_si128(ntm_ptr.add(offset + 16) as *const __m128i);
        let a3 = _mm_loadu_si128(ntm_ptr.add(offset + 24) as *const __m128i);

        let w0 = _mm_loadu_si128(w_ntm_ptr.add(offset) as *const __m128i);
        let w1 = _mm_loadu_si128(w_ntm_ptr.add(offset + 8) as *const __m128i);
        let w2 = _mm_loadu_si128(w_ntm_ptr.add(offset + 16) as *const __m128i);
        let w3 = _mm_loadu_si128(w_ntm_ptr.add(offset + 24) as *const __m128i);

        let x0 = _mm_min_epi16(_mm_max_epi16(a0, zero), qa);
        let x1 = _mm_min_epi16(_mm_max_epi16(a1, zero), qa);
        let x2 = _mm_min_epi16(_mm_max_epi16(a2, zero), qa);
        let x3 = _mm_min_epi16(_mm_max_epi16(a3, zero), qa);

        sum0 = _mm_add_epi32(sum0, _mm_madd_epi16(_mm_mullo_epi16(x0, w0), x0));
        sum1 = _mm_add_epi32(sum1, _mm_madd_epi16(_mm_mullo_epi16(x1, w1), x1));
        sum2 = _mm_add_epi32(sum2, _mm_madd_epi16(_mm_mullo_epi16(x2, w2), x2));
        sum3 = _mm_add_epi32(sum3, _mm_madd_epi16(_mm_mullo_epi16(x3, w3), x3));

        offset += 32;
    }

    // Combine in pairs before widening to `i64`: for `HL=768`, summing all 4 accumulators
    // in `i32` can reach `3_171_139_200 > i32::MAX`, whereas a pair maxes at `1_585_569_600`.
    let sum01 = _mm_add_epi32(sum0, sum1);
    let sum23 = _mm_add_epi32(sum2, sum3);
    let mut lanes01 = [0i32; 4];
    let mut lanes23 = [0i32; 4];
    _mm_storeu_si128(lanes01.as_mut_ptr() as *mut __m128i, sum01);
    _mm_storeu_si128(lanes23.as_mut_ptr() as *mut __m128i, sum23);
    let dot_sum: i64 = lanes01
        .iter()
        .chain(lanes23.iter())
        .map(|&v| v as i64)
        .sum();
    scale_dot_to_cp(dot_sum, output_bias)
}

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn add_feature_inplace_sse41_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));
    let dst_ptr = acc.as_mut_ptr();
    let add_ptr = w_add.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..32).step_by(8) {
            let v = _mm_loadu_si128(dst_ptr.add(offset + k) as *const __m128i);
            let a = _mm_loadu_si128(add_ptr.add(offset + k) as *const __m128i);
            _mm_storeu_si128(dst_ptr.add(offset + k) as *mut __m128i, _mm_add_epi16(v, a));
        }
        offset += 32;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn sub_feature_inplace_sse41_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));
    let dst_ptr = acc.as_mut_ptr();
    let sub_ptr = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..32).step_by(8) {
            let v = _mm_loadu_si128(dst_ptr.add(offset + k) as *const __m128i);
            let s = _mm_loadu_si128(sub_ptr.add(offset + k) as *const __m128i);
            _mm_storeu_si128(dst_ptr.add(offset + k) as *mut __m128i, _mm_sub_epi16(v, s));
        }
        offset += 32;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn add_sub_inplace_sse41_n<const N: usize>(
    acc: &mut [i16; N],
    w_add: &[i16; N],
    w_sub: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));
    let dst_ptr = acc.as_mut_ptr();
    let add_ptr = w_add.as_ptr();
    let sub_ptr = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..32).step_by(8) {
            let v = _mm_loadu_si128(dst_ptr.add(offset + k) as *const __m128i);
            let a = _mm_loadu_si128(add_ptr.add(offset + k) as *const __m128i);
            let s = _mm_loadu_si128(sub_ptr.add(offset + k) as *const __m128i);
            _mm_storeu_si128(
                dst_ptr.add(offset + k) as *mut __m128i,
                _mm_sub_epi16(_mm_add_epi16(v, a), s),
            );
        }
        offset += 32;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn update_add1_sub1_sse41_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..32).step_by(8) {
            let s = _mm_loadu_si128(src_ptr.add(offset + k) as *const __m128i);
            let a = _mm_loadu_si128(add1_ptr.add(offset + k) as *const __m128i);
            let b = _mm_loadu_si128(sub1_ptr.add(offset + k) as *const __m128i);
            _mm_storeu_si128(
                dst_ptr.add(offset + k) as *mut __m128i,
                _mm_sub_epi16(_mm_add_epi16(s, a), b),
            );
        }
        offset += 32;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn update_add1_sub2_sse41_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let sub2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..32).step_by(8) {
            let mut r = _mm_add_epi16(
                _mm_loadu_si128(src_ptr.add(offset + k) as *const __m128i),
                _mm_loadu_si128(add1_ptr.add(offset + k) as *const __m128i),
            );
            r = _mm_sub_epi16(
                r,
                _mm_loadu_si128(sub1_ptr.add(offset + k) as *const __m128i),
            );
            r = _mm_sub_epi16(
                r,
                _mm_loadu_si128(sub2_ptr.add(offset + k) as *const __m128i),
            );
            _mm_storeu_si128(dst_ptr.add(offset + k) as *mut __m128i, r);
        }
        offset += 32;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `sse4.1`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse4.1")]
pub unsafe fn update_add2_sub2_sse41_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_add2: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(32));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let add2_ptr = w_add2.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let sub2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..32).step_by(8) {
            let mut r = _mm_add_epi16(
                _mm_loadu_si128(src_ptr.add(offset + k) as *const __m128i),
                _mm_loadu_si128(add1_ptr.add(offset + k) as *const __m128i),
            );
            r = _mm_add_epi16(
                r,
                _mm_loadu_si128(add2_ptr.add(offset + k) as *const __m128i),
            );
            r = _mm_sub_epi16(
                r,
                _mm_loadu_si128(sub1_ptr.add(offset + k) as *const __m128i),
            );
            r = _mm_sub_epi16(
                r,
                _mm_loadu_si128(sub2_ptr.add(offset + k) as *const __m128i),
            );
            _mm_storeu_si128(dst_ptr.add(offset + k) as *mut __m128i, r);
        }
        offset += 32;
    }
}

// ===========================================================================
// x86 AVX2 kernels (256-bit, `x86-64-v3`)
// ===========================================================================

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn forward_avx2_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));

    let zero = _mm256_setzero_si256();
    let qa = _mm256_set1_epi16(QA);

    let mut sum0 = _mm256_setzero_si256();
    let mut sum1 = _mm256_setzero_si256();
    let mut sum2 = _mm256_setzero_si256();
    let mut sum3 = _mm256_setzero_si256();

    let stm_ptr = stm_acc.as_ptr();
    let w_stm_ptr = out_stm.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let a0 = _mm256_loadu_si256(stm_ptr.add(offset) as *const __m256i);
        let a1 = _mm256_loadu_si256(stm_ptr.add(offset + 16) as *const __m256i);
        let a2 = _mm256_loadu_si256(stm_ptr.add(offset + 32) as *const __m256i);
        let a3 = _mm256_loadu_si256(stm_ptr.add(offset + 48) as *const __m256i);

        let w0 = _mm256_loadu_si256(w_stm_ptr.add(offset) as *const __m256i);
        let w1 = _mm256_loadu_si256(w_stm_ptr.add(offset + 16) as *const __m256i);
        let w2 = _mm256_loadu_si256(w_stm_ptr.add(offset + 32) as *const __m256i);
        let w3 = _mm256_loadu_si256(w_stm_ptr.add(offset + 48) as *const __m256i);

        let x0 = _mm256_min_epi16(_mm256_max_epi16(a0, zero), qa);
        let x1 = _mm256_min_epi16(_mm256_max_epi16(a1, zero), qa);
        let x2 = _mm256_min_epi16(_mm256_max_epi16(a2, zero), qa);
        let x3 = _mm256_min_epi16(_mm256_max_epi16(a3, zero), qa);

        sum0 = _mm256_add_epi32(sum0, _mm256_madd_epi16(_mm256_mullo_epi16(x0, w0), x0));
        sum1 = _mm256_add_epi32(sum1, _mm256_madd_epi16(_mm256_mullo_epi16(x1, w1), x1));
        sum2 = _mm256_add_epi32(sum2, _mm256_madd_epi16(_mm256_mullo_epi16(x2, w2), x2));
        sum3 = _mm256_add_epi32(sum3, _mm256_madd_epi16(_mm256_mullo_epi16(x3, w3), x3));

        offset += 64;
    }

    let ntm_ptr = ntm_acc.as_ptr();
    let w_ntm_ptr = out_ntm.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let a0 = _mm256_loadu_si256(ntm_ptr.add(offset) as *const __m256i);
        let a1 = _mm256_loadu_si256(ntm_ptr.add(offset + 16) as *const __m256i);
        let a2 = _mm256_loadu_si256(ntm_ptr.add(offset + 32) as *const __m256i);
        let a3 = _mm256_loadu_si256(ntm_ptr.add(offset + 48) as *const __m256i);

        let w0 = _mm256_loadu_si256(w_ntm_ptr.add(offset) as *const __m256i);
        let w1 = _mm256_loadu_si256(w_ntm_ptr.add(offset + 16) as *const __m256i);
        let w2 = _mm256_loadu_si256(w_ntm_ptr.add(offset + 32) as *const __m256i);
        let w3 = _mm256_loadu_si256(w_ntm_ptr.add(offset + 48) as *const __m256i);

        let x0 = _mm256_min_epi16(_mm256_max_epi16(a0, zero), qa);
        let x1 = _mm256_min_epi16(_mm256_max_epi16(a1, zero), qa);
        let x2 = _mm256_min_epi16(_mm256_max_epi16(a2, zero), qa);
        let x3 = _mm256_min_epi16(_mm256_max_epi16(a3, zero), qa);

        sum0 = _mm256_add_epi32(sum0, _mm256_madd_epi16(_mm256_mullo_epi16(x0, w0), x0));
        sum1 = _mm256_add_epi32(sum1, _mm256_madd_epi16(_mm256_mullo_epi16(x1, w1), x1));
        sum2 = _mm256_add_epi32(sum2, _mm256_madd_epi16(_mm256_mullo_epi16(x2, w2), x2));
        sum3 = _mm256_add_epi32(sum3, _mm256_madd_epi16(_mm256_mullo_epi16(x3, w3), x3));

        offset += 64;
    }

    // Widen each pair of accumulators directly into `i64` to guarantee zero signed `i32`
    // overflow even on adversarial all-±127 weights at `HL = 768` and `HL = 1024`.
    let sum01 = _mm256_add_epi32(sum0, sum1);
    let sum23 = _mm256_add_epi32(sum2, sum3);
    let mut lanes01 = [0i32; 8];
    let mut lanes23 = [0i32; 8];
    _mm256_storeu_si256(lanes01.as_mut_ptr() as *mut __m256i, sum01);
    _mm256_storeu_si256(lanes23.as_mut_ptr() as *mut __m256i, sum23);
    let mut dot_sum = 0i64;
    for i in 0..8 {
        dot_sum += lanes01[i] as i64 + lanes23[i] as i64;
    }

    scale_dot_to_cp(dot_sum, output_bias)
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn add_feature_inplace_avx2_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = acc.as_mut_ptr();
    let add_ptr = w_add.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(16) {
            let v = _mm256_loadu_si256(dst_ptr.add(offset + k) as *const __m256i);
            let a = _mm256_loadu_si256(add_ptr.add(offset + k) as *const __m256i);
            _mm256_storeu_si256(
                dst_ptr.add(offset + k) as *mut __m256i,
                _mm256_add_epi16(v, a),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn sub_feature_inplace_avx2_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = acc.as_mut_ptr();
    let sub_ptr = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(16) {
            let v = _mm256_loadu_si256(dst_ptr.add(offset + k) as *const __m256i);
            let s = _mm256_loadu_si256(sub_ptr.add(offset + k) as *const __m256i);
            _mm256_storeu_si256(
                dst_ptr.add(offset + k) as *mut __m256i,
                _mm256_sub_epi16(v, s),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn add_sub_inplace_avx2_n<const N: usize>(
    acc: &mut [i16; N],
    w_add: &[i16; N],
    w_sub: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = acc.as_mut_ptr();
    let add_ptr = w_add.as_ptr();
    let sub_ptr = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(16) {
            let v = _mm256_loadu_si256(dst_ptr.add(offset + k) as *const __m256i);
            let a = _mm256_loadu_si256(add_ptr.add(offset + k) as *const __m256i);
            let s = _mm256_loadu_si256(sub_ptr.add(offset + k) as *const __m256i);
            _mm256_storeu_si256(
                dst_ptr.add(offset + k) as *mut __m256i,
                _mm256_sub_epi16(_mm256_add_epi16(v, a), s),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn update_add1_sub1_avx2_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let s0 = _mm256_loadu_si256(src_ptr.add(offset) as *const __m256i);
        let s1 = _mm256_loadu_si256(src_ptr.add(offset + 16) as *const __m256i);
        let s2 = _mm256_loadu_si256(src_ptr.add(offset + 32) as *const __m256i);
        let s3 = _mm256_loadu_si256(src_ptr.add(offset + 48) as *const __m256i);

        let a0 = _mm256_loadu_si256(add1_ptr.add(offset) as *const __m256i);
        let a1 = _mm256_loadu_si256(add1_ptr.add(offset + 16) as *const __m256i);
        let a2 = _mm256_loadu_si256(add1_ptr.add(offset + 32) as *const __m256i);
        let a3 = _mm256_loadu_si256(add1_ptr.add(offset + 48) as *const __m256i);

        let b0 = _mm256_loadu_si256(sub1_ptr.add(offset) as *const __m256i);
        let b1 = _mm256_loadu_si256(sub1_ptr.add(offset + 16) as *const __m256i);
        let b2 = _mm256_loadu_si256(sub1_ptr.add(offset + 32) as *const __m256i);
        let b3 = _mm256_loadu_si256(sub1_ptr.add(offset + 48) as *const __m256i);

        _mm256_storeu_si256(
            dst_ptr.add(offset) as *mut __m256i,
            _mm256_sub_epi16(_mm256_add_epi16(s0, a0), b0),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 16) as *mut __m256i,
            _mm256_sub_epi16(_mm256_add_epi16(s1, a1), b1),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 32) as *mut __m256i,
            _mm256_sub_epi16(_mm256_add_epi16(s2, a2), b2),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 48) as *mut __m256i,
            _mm256_sub_epi16(_mm256_add_epi16(s3, a3), b3),
        );
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn update_add1_sub2_avx2_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let sub2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let mut r0 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset) as *const __m256i),
        );
        let mut r1 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset + 16) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset + 16) as *const __m256i),
        );
        let mut r2 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset + 32) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset + 32) as *const __m256i),
        );
        let mut r3 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset + 48) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset + 48) as *const __m256i),
        );

        r0 = _mm256_sub_epi16(
            r0,
            _mm256_loadu_si256(sub1_ptr.add(offset) as *const __m256i),
        );
        r1 = _mm256_sub_epi16(
            r1,
            _mm256_loadu_si256(sub1_ptr.add(offset + 16) as *const __m256i),
        );
        r2 = _mm256_sub_epi16(
            r2,
            _mm256_loadu_si256(sub1_ptr.add(offset + 32) as *const __m256i),
        );
        r3 = _mm256_sub_epi16(
            r3,
            _mm256_loadu_si256(sub1_ptr.add(offset + 48) as *const __m256i),
        );

        r0 = _mm256_sub_epi16(
            r0,
            _mm256_loadu_si256(sub2_ptr.add(offset) as *const __m256i),
        );
        r1 = _mm256_sub_epi16(
            r1,
            _mm256_loadu_si256(sub2_ptr.add(offset + 16) as *const __m256i),
        );
        r2 = _mm256_sub_epi16(
            r2,
            _mm256_loadu_si256(sub2_ptr.add(offset + 32) as *const __m256i),
        );
        r3 = _mm256_sub_epi16(
            r3,
            _mm256_loadu_si256(sub2_ptr.add(offset + 48) as *const __m256i),
        );

        _mm256_storeu_si256(dst_ptr.add(offset) as *mut __m256i, r0);
        _mm256_storeu_si256(dst_ptr.add(offset + 16) as *mut __m256i, r1);
        _mm256_storeu_si256(dst_ptr.add(offset + 32) as *mut __m256i, r2);
        _mm256_storeu_si256(dst_ptr.add(offset + 48) as *mut __m256i, r3);
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn update_add2_sub2_avx2_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_add2: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let add2_ptr = w_add2.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let sub2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let mut r0 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset) as *const __m256i),
        );
        let mut r1 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset + 16) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset + 16) as *const __m256i),
        );
        let mut r2 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset + 32) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset + 32) as *const __m256i),
        );
        let mut r3 = _mm256_add_epi16(
            _mm256_loadu_si256(src_ptr.add(offset + 48) as *const __m256i),
            _mm256_loadu_si256(add1_ptr.add(offset + 48) as *const __m256i),
        );

        r0 = _mm256_add_epi16(
            r0,
            _mm256_loadu_si256(add2_ptr.add(offset) as *const __m256i),
        );
        r1 = _mm256_add_epi16(
            r1,
            _mm256_loadu_si256(add2_ptr.add(offset + 16) as *const __m256i),
        );
        r2 = _mm256_add_epi16(
            r2,
            _mm256_loadu_si256(add2_ptr.add(offset + 32) as *const __m256i),
        );
        r3 = _mm256_add_epi16(
            r3,
            _mm256_loadu_si256(add2_ptr.add(offset + 48) as *const __m256i),
        );

        r0 = _mm256_sub_epi16(
            r0,
            _mm256_loadu_si256(sub1_ptr.add(offset) as *const __m256i),
        );
        r1 = _mm256_sub_epi16(
            r1,
            _mm256_loadu_si256(sub1_ptr.add(offset + 16) as *const __m256i),
        );
        r2 = _mm256_sub_epi16(
            r2,
            _mm256_loadu_si256(sub1_ptr.add(offset + 32) as *const __m256i),
        );
        r3 = _mm256_sub_epi16(
            r3,
            _mm256_loadu_si256(sub1_ptr.add(offset + 48) as *const __m256i),
        );

        r0 = _mm256_sub_epi16(
            r0,
            _mm256_loadu_si256(sub2_ptr.add(offset) as *const __m256i),
        );
        r1 = _mm256_sub_epi16(
            r1,
            _mm256_loadu_si256(sub2_ptr.add(offset + 16) as *const __m256i),
        );
        r2 = _mm256_sub_epi16(
            r2,
            _mm256_loadu_si256(sub2_ptr.add(offset + 32) as *const __m256i),
        );
        r3 = _mm256_sub_epi16(
            r3,
            _mm256_loadu_si256(sub2_ptr.add(offset + 48) as *const __m256i),
        );

        _mm256_storeu_si256(dst_ptr.add(offset) as *mut __m256i, r0);
        _mm256_storeu_si256(dst_ptr.add(offset + 16) as *mut __m256i, r1);
        _mm256_storeu_si256(dst_ptr.add(offset + 32) as *mut __m256i, r2);
        _mm256_storeu_si256(dst_ptr.add(offset + 48) as *mut __m256i, r3);
        offset += 64;
    }
}

// ===========================================================================
// x86_64 AVX-512BW kernels (512-bit, opt-in `--features avx512` / `x86-64-v4`)
// ===========================================================================

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn forward_avx512_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));

    let zero = _mm512_setzero_si512();
    let qa = _mm512_set1_epi16(QA);
    let mut sum0 = _mm512_setzero_si512();
    let mut sum1 = _mm512_setzero_si512();

    let stm_ptr = stm_acc.as_ptr();
    let w_stm_ptr = out_stm.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let a0 = _mm512_loadu_si512(stm_ptr.add(offset) as *const __m512i);
        let a1 = _mm512_loadu_si512(stm_ptr.add(offset + 32) as *const __m512i);
        let w0 = _mm512_loadu_si512(w_stm_ptr.add(offset) as *const __m512i);
        let w1 = _mm512_loadu_si512(w_stm_ptr.add(offset + 32) as *const __m512i);

        let x0 = _mm512_min_epi16(_mm512_max_epi16(a0, zero), qa);
        let x1 = _mm512_min_epi16(_mm512_max_epi16(a1, zero), qa);
        sum0 = _mm512_add_epi32(sum0, _mm512_madd_epi16(_mm512_mullo_epi16(x0, w0), x0));
        sum1 = _mm512_add_epi32(sum1, _mm512_madd_epi16(_mm512_mullo_epi16(x1, w1), x1));
        offset += 64;
    }

    let ntm_ptr = ntm_acc.as_ptr();
    let w_ntm_ptr = out_ntm.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let a0 = _mm512_loadu_si512(ntm_ptr.add(offset) as *const __m512i);
        let a1 = _mm512_loadu_si512(ntm_ptr.add(offset + 32) as *const __m512i);
        let w0 = _mm512_loadu_si512(w_ntm_ptr.add(offset) as *const __m512i);
        let w1 = _mm512_loadu_si512(w_ntm_ptr.add(offset + 32) as *const __m512i);

        let x0 = _mm512_min_epi16(_mm512_max_epi16(a0, zero), qa);
        let x1 = _mm512_min_epi16(_mm512_max_epi16(a1, zero), qa);
        sum0 = _mm512_add_epi32(sum0, _mm512_madd_epi16(_mm512_mullo_epi16(x0, w0), x0));
        sum1 = _mm512_add_epi32(sum1, _mm512_madd_epi16(_mm512_mullo_epi16(x1, w1), x1));
        offset += 64;
    }

    let total = _mm512_add_epi32(sum0, sum1);
    let mut lanes = [0i32; 16];
    _mm512_storeu_si512(lanes.as_mut_ptr() as *mut __m512i, total);
    let dot_sum: i64 = lanes.iter().map(|&v| v as i64).sum();
    scale_dot_to_cp(dot_sum, output_bias)
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn add_feature_inplace_avx512_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = acc.as_mut_ptr();
    let add_ptr = w_add.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(32) {
            let v = _mm512_loadu_si512(dst_ptr.add(offset + k) as *const __m512i);
            let a = _mm512_loadu_si512(add_ptr.add(offset + k) as *const __m512i);
            _mm512_storeu_si512(
                dst_ptr.add(offset + k) as *mut __m512i,
                _mm512_add_epi16(v, a),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn sub_feature_inplace_avx512_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = acc.as_mut_ptr();
    let sub_ptr = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(32) {
            let v = _mm512_loadu_si512(dst_ptr.add(offset + k) as *const __m512i);
            let s = _mm512_loadu_si512(sub_ptr.add(offset + k) as *const __m512i);
            _mm512_storeu_si512(
                dst_ptr.add(offset + k) as *mut __m512i,
                _mm512_sub_epi16(v, s),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn add_sub_inplace_avx512_n<const N: usize>(
    acc: &mut [i16; N],
    w_add: &[i16; N],
    w_sub: &[i16; N],
) {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = acc.as_mut_ptr();
    let add_ptr = w_add.as_ptr();
    let sub_ptr = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(32) {
            let v = _mm512_loadu_si512(dst_ptr.add(offset + k) as *const __m512i);
            let a = _mm512_loadu_si512(add_ptr.add(offset + k) as *const __m512i);
            let s = _mm512_loadu_si512(sub_ptr.add(offset + k) as *const __m512i);
            _mm512_storeu_si512(
                dst_ptr.add(offset + k) as *mut __m512i,
                _mm512_sub_epi16(_mm512_add_epi16(v, a), s),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn update_add1_sub1_avx512_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(32) {
            let s = _mm512_loadu_si512(src_ptr.add(offset + k) as *const __m512i);
            let a = _mm512_loadu_si512(add1_ptr.add(offset + k) as *const __m512i);
            let b = _mm512_loadu_si512(sub1_ptr.add(offset + k) as *const __m512i);
            _mm512_storeu_si512(
                dst_ptr.add(offset + k) as *mut __m512i,
                _mm512_sub_epi16(_mm512_add_epi16(s, a), b),
            );
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn update_add1_sub2_avx512_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let sub2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(32) {
            let mut r = _mm512_add_epi16(
                _mm512_loadu_si512(src_ptr.add(offset + k) as *const __m512i),
                _mm512_loadu_si512(add1_ptr.add(offset + k) as *const __m512i),
            );
            r = _mm512_sub_epi16(
                r,
                _mm512_loadu_si512(sub1_ptr.add(offset + k) as *const __m512i),
            );
            r = _mm512_sub_epi16(
                r,
                _mm512_loadu_si512(sub2_ptr.add(offset + k) as *const __m512i),
            );
            _mm512_storeu_si512(dst_ptr.add(offset + k) as *mut __m512i, r);
        }
        offset += 64;
    }
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx512f` and `avx512bw`.
#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
#[target_feature(enable = "avx512f,avx512bw")]
pub unsafe fn update_add2_sub2_avx512_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_add2: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    use std::arch::x86_64::*;
    debug_assert!(N.is_multiple_of(64));
    let dst_ptr = dst.as_mut_ptr();
    let src_ptr = src.as_ptr();
    let add1_ptr = w_add1.as_ptr();
    let add2_ptr = w_add2.as_ptr();
    let sub1_ptr = w_sub1.as_ptr();
    let sub2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        for k in (0..64).step_by(32) {
            let mut r = _mm512_add_epi16(
                _mm512_loadu_si512(src_ptr.add(offset + k) as *const __m512i),
                _mm512_loadu_si512(add1_ptr.add(offset + k) as *const __m512i),
            );
            r = _mm512_add_epi16(
                r,
                _mm512_loadu_si512(add2_ptr.add(offset + k) as *const __m512i),
            );
            r = _mm512_sub_epi16(
                r,
                _mm512_loadu_si512(sub1_ptr.add(offset + k) as *const __m512i),
            );
            r = _mm512_sub_epi16(
                r,
                _mm512_loadu_si512(sub2_ptr.add(offset + k) as *const __m512i),
            );
            _mm512_storeu_si512(dst_ptr.add(offset + k) as *mut __m512i, r);
        }
        offset += 64;
    }
}

// ===========================================================================
// ARM64 NEON kernels (128-bit, Apple Silicon & Linux ARM64)
// ===========================================================================

#[cfg(target_arch = "aarch64")]
pub unsafe fn forward_neon_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(32));

    let zero = vdupq_n_s16(0);
    let qa = vdupq_n_s16(QA);
    let mut sum0 = vdupq_n_s32(0);
    let mut sum1 = vdupq_n_s32(0);
    let mut sum2 = vdupq_n_s32(0);
    let mut sum3 = vdupq_n_s32(0);

    for (acc, out_w) in [(stm_acc, out_stm), (ntm_acc, out_ntm)] {
        let a_ptr = acc.as_ptr();
        let w_ptr = out_w.as_ptr();
        let mut offset = 0usize;
        while offset < N {
            for (k, sum) in [
                (0, &mut sum0),
                (8, &mut sum1),
                (16, &mut sum2),
                (24, &mut sum3),
            ] {
                let a = vld1q_s16(a_ptr.add(offset + k));
                let w = vld1q_s16(w_ptr.add(offset + k));
                let x = vminq_s16(vmaxq_s16(a, zero), qa);
                let xw = vmulq_s16(x, w);
                *sum = vmlal_s16(*sum, vget_low_s16(xw), vget_low_s16(x));
                *sum = vmlal_high_s16(*sum, xw, x);
            }
            offset += 32;
        }
    }

    // Widen each pair directly to `i64` via `vaddlvq_s32` to avoid signed `i32` overflow
    // on both `HL=512` (all-`+127` horizontal sum > `i32::MAX`) and `HL=768`.
    let dot_sum = vaddlvq_s32(vaddq_s32(sum0, sum1)) + vaddlvq_s32(vaddq_s32(sum2, sum3));
    scale_dot_to_cp(dot_sum, output_bias)
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn add_feature_inplace_neon_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(8));
    let dst = acc.as_mut_ptr();
    let add = w_add.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let v = vld1q_s16(dst.add(offset));
        let a = vld1q_s16(add.add(offset));
        vst1q_s16(dst.add(offset), vaddq_s16(v, a));
        offset += 8;
    }
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn sub_feature_inplace_neon_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(8));
    let dst = acc.as_mut_ptr();
    let sub = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let v = vld1q_s16(dst.add(offset));
        let s = vld1q_s16(sub.add(offset));
        vst1q_s16(dst.add(offset), vsubq_s16(v, s));
        offset += 8;
    }
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn add_sub_inplace_neon_n<const N: usize>(
    acc: &mut [i16; N],
    w_add: &[i16; N],
    w_sub: &[i16; N],
) {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(8));
    let dst = acc.as_mut_ptr();
    let add = w_add.as_ptr();
    let sub = w_sub.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let v = vld1q_s16(dst.add(offset));
        let a = vld1q_s16(add.add(offset));
        let s = vld1q_s16(sub.add(offset));
        vst1q_s16(dst.add(offset), vsubq_s16(vaddq_s16(v, a), s));
        offset += 8;
    }
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn update_add1_sub1_neon_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(8));
    let d_ptr = dst.as_mut_ptr();
    let s_ptr = src.as_ptr();
    let a1_ptr = w_add1.as_ptr();
    let b1_ptr = w_sub1.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let s = vld1q_s16(s_ptr.add(offset));
        let a = vld1q_s16(a1_ptr.add(offset));
        let b = vld1q_s16(b1_ptr.add(offset));
        vst1q_s16(d_ptr.add(offset), vsubq_s16(vaddq_s16(s, a), b));
        offset += 8;
    }
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn update_add1_sub2_neon_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(8));
    let d_ptr = dst.as_mut_ptr();
    let s_ptr = src.as_ptr();
    let a1_ptr = w_add1.as_ptr();
    let b1_ptr = w_sub1.as_ptr();
    let b2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let mut r = vaddq_s16(vld1q_s16(s_ptr.add(offset)), vld1q_s16(a1_ptr.add(offset)));
        r = vsubq_s16(r, vld1q_s16(b1_ptr.add(offset)));
        r = vsubq_s16(r, vld1q_s16(b2_ptr.add(offset)));
        vst1q_s16(d_ptr.add(offset), r);
        offset += 8;
    }
}

#[cfg(target_arch = "aarch64")]
pub unsafe fn update_add2_sub2_neon_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_add2: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    use std::arch::aarch64::*;
    debug_assert!(N.is_multiple_of(8));
    let d_ptr = dst.as_mut_ptr();
    let s_ptr = src.as_ptr();
    let a1_ptr = w_add1.as_ptr();
    let a2_ptr = w_add2.as_ptr();
    let b1_ptr = w_sub1.as_ptr();
    let b2_ptr = w_sub2.as_ptr();
    let mut offset = 0usize;
    while offset < N {
        let mut r = vaddq_s16(vld1q_s16(s_ptr.add(offset)), vld1q_s16(a1_ptr.add(offset)));
        r = vaddq_s16(r, vld1q_s16(a2_ptr.add(offset)));
        r = vsubq_s16(r, vld1q_s16(b1_ptr.add(offset)));
        r = vsubq_s16(r, vld1q_s16(b2_ptr.add(offset)));
        vst1q_s16(d_ptr.add(offset), r);
        offset += 8;
    }
}

// ===========================================================================
// Runtime-dispatched public wrappers
// ===========================================================================

#[inline]
pub fn forward_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    #[cfg(feature = "scalar-nnue")]
    {
        return forward_scalar_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias);
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        return unsafe { forward_neon_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias) };
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                return forward_avx512_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias);
            },
            SimdTier::Avx2 => unsafe {
                return forward_avx2_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias);
            },
            SimdTier::Sse41 => unsafe {
                return forward_sse41_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias);
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    forward_scalar_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias)
}

#[inline]
pub fn add_feature_inplace_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    #[cfg(feature = "scalar-nnue")]
    {
        add_feature_inplace_scalar_n::<N>(acc, w_add);
        return;
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        unsafe { add_feature_inplace_neon_n::<N>(acc, w_add) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                add_feature_inplace_avx512_n::<N>(acc, w_add);
                return;
            },
            SimdTier::Avx2 => unsafe {
                add_feature_inplace_avx2_n::<N>(acc, w_add);
                return;
            },
            SimdTier::Sse41 => unsafe {
                add_feature_inplace_sse41_n::<N>(acc, w_add);
                return;
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    add_feature_inplace_scalar_n::<N>(acc, w_add);
}

#[inline]
pub fn sub_feature_inplace_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    #[cfg(feature = "scalar-nnue")]
    {
        sub_feature_inplace_scalar_n::<N>(acc, w_sub);
        return;
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        unsafe { sub_feature_inplace_neon_n::<N>(acc, w_sub) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                sub_feature_inplace_avx512_n::<N>(acc, w_sub);
                return;
            },
            SimdTier::Avx2 => unsafe {
                sub_feature_inplace_avx2_n::<N>(acc, w_sub);
                return;
            },
            SimdTier::Sse41 => unsafe {
                sub_feature_inplace_sse41_n::<N>(acc, w_sub);
                return;
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    sub_feature_inplace_scalar_n::<N>(acc, w_sub);
}

#[inline]
pub fn add_sub_inplace_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N], w_sub: &[i16; N]) {
    #[cfg(feature = "scalar-nnue")]
    {
        add_sub_inplace_scalar_n::<N>(acc, w_add, w_sub);
        return;
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        unsafe { add_sub_inplace_neon_n::<N>(acc, w_add, w_sub) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                add_sub_inplace_avx512_n::<N>(acc, w_add, w_sub);
                return;
            },
            SimdTier::Avx2 => unsafe {
                add_sub_inplace_avx2_n::<N>(acc, w_add, w_sub);
                return;
            },
            SimdTier::Sse41 => unsafe {
                add_sub_inplace_sse41_n::<N>(acc, w_add, w_sub);
                return;
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    add_sub_inplace_scalar_n::<N>(acc, w_add, w_sub);
}

#[inline]
pub fn update_add1_sub1_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    #[cfg(feature = "scalar-nnue")]
    {
        update_add1_sub1_scalar_n::<N>(dst, src, w_add1, w_sub1);
        return;
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        unsafe { update_add1_sub1_neon_n::<N>(dst, src, w_add1, w_sub1) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                update_add1_sub1_avx512_n::<N>(dst, src, w_add1, w_sub1);
                return;
            },
            SimdTier::Avx2 => unsafe {
                update_add1_sub1_avx2_n::<N>(dst, src, w_add1, w_sub1);
                return;
            },
            SimdTier::Sse41 => unsafe {
                update_add1_sub1_sse41_n::<N>(dst, src, w_add1, w_sub1);
                return;
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    update_add1_sub1_scalar_n::<N>(dst, src, w_add1, w_sub1);
}

#[inline]
pub fn update_add1_sub2_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    #[cfg(feature = "scalar-nnue")]
    {
        update_add1_sub2_scalar_n::<N>(dst, src, w_add1, w_sub1, w_sub2);
        return;
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        unsafe { update_add1_sub2_neon_n::<N>(dst, src, w_add1, w_sub1, w_sub2) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                update_add1_sub2_avx512_n::<N>(dst, src, w_add1, w_sub1, w_sub2);
                return;
            },
            SimdTier::Avx2 => unsafe {
                update_add1_sub2_avx2_n::<N>(dst, src, w_add1, w_sub1, w_sub2);
                return;
            },
            SimdTier::Sse41 => unsafe {
                update_add1_sub2_sse41_n::<N>(dst, src, w_add1, w_sub1, w_sub2);
                return;
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    update_add1_sub2_scalar_n::<N>(dst, src, w_add1, w_sub1, w_sub2);
}

#[inline]
pub fn update_add2_sub2_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_add2: &[i16; N],
    w_sub1: &[i16; N],
    w_sub2: &[i16; N],
) {
    #[cfg(feature = "scalar-nnue")]
    {
        update_add2_sub2_scalar_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
        return;
    }

    #[cfg(all(not(feature = "scalar-nnue"), target_arch = "aarch64"))]
    {
        unsafe { update_add2_sub2_neon_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        match detected_simd_tier() {
            #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
            SimdTier::Avx512 => unsafe {
                update_add2_sub2_avx512_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
                return;
            },
            SimdTier::Avx2 => unsafe {
                update_add2_sub2_avx2_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
                return;
            },
            SimdTier::Sse41 => unsafe {
                update_add2_sub2_sse41_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
                return;
            },
            _ => {}
        }
    }

    #[allow(unreachable_code)]
    update_add2_sub2_scalar_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
}

// ---------------------------------------------------------------------------
// Backwards-compatible `HL = 512` (`SHNN` v1) wrappers
// ---------------------------------------------------------------------------

#[inline]
pub fn forward_scalar(
    stm_acc: &[i16; HL],
    ntm_acc: &[i16; HL],
    out_stm: &[i16; HL],
    out_ntm: &[i16; HL],
    output_bias: i16,
) -> i32 {
    forward_scalar_n::<HL>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias)
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub unsafe fn forward_avx2(
    stm_acc: &[i16; HL],
    ntm_acc: &[i16; HL],
    out_stm: &[i16; HL],
    out_ntm: &[i16; HL],
    output_bias: i16,
) -> i32 {
    forward_avx2_n::<HL>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias)
}

#[inline]
pub fn forward(
    stm_acc: &[i16; HL],
    ntm_acc: &[i16; HL],
    out_stm: &[i16; HL],
    out_ntm: &[i16; HL],
    output_bias: i16,
) -> i32 {
    forward_n::<HL>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias)
}

#[inline]
pub fn add_feature_inplace_scalar(acc: &mut [i16; HL], w_add: &[i16; HL]) {
    add_feature_inplace_scalar_n::<HL>(acc, w_add);
}

#[inline]
pub fn update_add1_sub1_scalar(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_sub1: &[i16; HL],
) {
    update_add1_sub1_scalar_n::<HL>(dst, src, w_add1, w_sub1);
}

#[inline]
pub fn update_add1_sub2_scalar(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_sub1: &[i16; HL],
    w_sub2: &[i16; HL],
) {
    update_add1_sub2_scalar_n::<HL>(dst, src, w_add1, w_sub1, w_sub2);
}

#[inline]
pub fn update_add2_sub2_scalar(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_add2: &[i16; HL],
    w_sub1: &[i16; HL],
    w_sub2: &[i16; HL],
) {
    update_add2_sub2_scalar_n::<HL>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub unsafe fn add_feature_inplace_avx2(acc: &mut [i16; HL], w_add: &[i16; HL]) {
    add_feature_inplace_avx2_n::<HL>(acc, w_add);
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub unsafe fn update_add1_sub1_avx2(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_sub1: &[i16; HL],
) {
    update_add1_sub1_avx2_n::<HL>(dst, src, w_add1, w_sub1);
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub unsafe fn update_add1_sub2_avx2(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_sub1: &[i16; HL],
    w_sub2: &[i16; HL],
) {
    update_add1_sub2_avx2_n::<HL>(dst, src, w_add1, w_sub1, w_sub2);
}

/// # Safety
/// Caller must guarantee that the CPU supports `avx2`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub unsafe fn update_add2_sub2_avx2(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_add2: &[i16; HL],
    w_sub1: &[i16; HL],
    w_sub2: &[i16; HL],
) {
    update_add2_sub2_avx2_n::<HL>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
}

#[inline]
pub fn add_feature_inplace(acc: &mut [i16; HL], w_add: &[i16; HL]) {
    add_feature_inplace_n::<HL>(acc, w_add);
}

#[inline]
pub fn update_add1_sub1(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_sub1: &[i16; HL],
) {
    update_add1_sub1_n::<HL>(dst, src, w_add1, w_sub1);
}

#[inline]
pub fn update_add1_sub2(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_sub1: &[i16; HL],
    w_sub2: &[i16; HL],
) {
    update_add1_sub2_n::<HL>(dst, src, w_add1, w_sub1, w_sub2);
}

#[inline]
pub fn update_add2_sub2(
    dst: &mut [i16; HL],
    src: &[i16; HL],
    w_add1: &[i16; HL],
    w_add2: &[i16; HL],
    w_sub1: &[i16; HL],
    w_sub2: &[i16; HL],
) {
    update_add2_sub2_n::<HL>(dst, src, w_add1, w_add2, w_sub1, w_sub2);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_all_extreme_parity<const N: usize>() {
        let acc = [QA; N];
        for w_val in [127i16, -127i16] {
            let w = [w_val; N];
            let got = forward_n::<N>(&acc, &acc, &w, &w, 13);
            let exp = forward_scalar_n::<N>(&acc, &acc, &w, &w, 13);
            assert_eq!(
                got,
                exp,
                "SIMD forward mismatch at N={N} w={w_val} (tier={})",
                detected_simd_tier().as_str()
            );
        }
    }

    #[test]
    fn forward_n_matches_scalar_on_all_pm127_for_768_and_1024() {
        assert_all_extreme_parity::<768>();
        assert_all_extreme_parity::<1024>();
    }
}
