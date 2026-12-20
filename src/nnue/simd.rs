//! Scalar reference and AVX2 SIMD kernels for Shamata NNUE (`ARCH_ID = 1` & `ARCH_ID = 2`).
//!
//! Guarantees bit-for-bit identical output between Scalar and AVX2 by using
//! the overflow-proof `(x * w) * x` ordering:
//! - `x = clamp(acc, 0, 255)` (`i16`)
//! - `w in [-127, 127]` (`i16`) -> `xw = x * w` fits in `[-32385, 32385]` (`i16`)
//! - `_mm256_madd_epi16(xw, x)` widens pairwise into `i32`
//!   - For `HL = 512` (`2 * HL = 1024`): max `64 * 16_516_350 = 1_057_046_400 < i32::MAX`
//!   - For `HL = 768` (`2 * HL = 1536`): max `96 * 16_516_350 = 1_585_569_600 < i32::MAX`
//! - Final 8-lane reduction in `i64`.

use super::{EVAL_SCALE, HL, QA, QB};

#[inline]
pub fn scale_dot_to_cp(dot_sum: i64, output_bias: i16) -> i32 {
    let unsquared = (dot_sum / (QA as i64)) + (output_bias as i64);
    ((unsquared * (EVAL_SCALE as i64)) / ((QA as i64) * (QB as i64))) as i32
}

/// Scalar reference `SCReLU` forward pass (`[STM (N), NTM (N)] -> centipawns`).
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

/// AVX2 `SCReLU` forward pass (`[STM (N), NTM (N)] -> centipawns`).
/// Requires `N % 64 == 0` and `N <= 1024` for guaranteed `i32` lane overflow freedom.
///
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

    let sum01 = _mm256_add_epi32(sum0, sum1);
    let sum23 = _mm256_add_epi32(sum2, sum3);
    let total = _mm256_add_epi32(sum01, sum23);

    let mut lanes = [0i32; 8];
    _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, total);
    let dot_sum: i64 = lanes.iter().map(|&v| v as i64).sum();

    scale_dot_to_cp(dot_sum, output_bias)
}

#[inline]
pub fn forward_n<const N: usize>(
    stm_acc: &[i16; N],
    ntm_acc: &[i16; N],
    out_stm: &[i16; N],
    out_ntm: &[i16; N],
    output_bias: i16,
) -> i32 {
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        return unsafe { forward_avx2_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias) };
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_feature = "avx2")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            return unsafe { forward_avx2_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias) };
        }
    }

    #[allow(unreachable_code)]
    forward_scalar_n::<N>(stm_acc, ntm_acc, out_stm, out_ntm, output_bias)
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
        let v0 = _mm256_loadu_si256(dst_ptr.add(offset) as *const __m256i);
        let v1 = _mm256_loadu_si256(dst_ptr.add(offset + 16) as *const __m256i);
        let v2 = _mm256_loadu_si256(dst_ptr.add(offset + 32) as *const __m256i);
        let v3 = _mm256_loadu_si256(dst_ptr.add(offset + 48) as *const __m256i);

        let a0 = _mm256_loadu_si256(add_ptr.add(offset) as *const __m256i);
        let a1 = _mm256_loadu_si256(add_ptr.add(offset + 16) as *const __m256i);
        let a2 = _mm256_loadu_si256(add_ptr.add(offset + 32) as *const __m256i);
        let a3 = _mm256_loadu_si256(add_ptr.add(offset + 48) as *const __m256i);

        _mm256_storeu_si256(
            dst_ptr.add(offset) as *mut __m256i,
            _mm256_add_epi16(v0, a0),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 16) as *mut __m256i,
            _mm256_add_epi16(v1, a1),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 32) as *mut __m256i,
            _mm256_add_epi16(v2, a2),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 48) as *mut __m256i,
            _mm256_add_epi16(v3, a3),
        );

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
        let v0 = _mm256_loadu_si256(dst_ptr.add(offset) as *const __m256i);
        let v1 = _mm256_loadu_si256(dst_ptr.add(offset + 16) as *const __m256i);
        let v2 = _mm256_loadu_si256(dst_ptr.add(offset + 32) as *const __m256i);
        let v3 = _mm256_loadu_si256(dst_ptr.add(offset + 48) as *const __m256i);

        let s0 = _mm256_loadu_si256(sub_ptr.add(offset) as *const __m256i);
        let s1 = _mm256_loadu_si256(sub_ptr.add(offset + 16) as *const __m256i);
        let s2 = _mm256_loadu_si256(sub_ptr.add(offset + 32) as *const __m256i);
        let s3 = _mm256_loadu_si256(sub_ptr.add(offset + 48) as *const __m256i);

        _mm256_storeu_si256(
            dst_ptr.add(offset) as *mut __m256i,
            _mm256_sub_epi16(v0, s0),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 16) as *mut __m256i,
            _mm256_sub_epi16(v1, s1),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 32) as *mut __m256i,
            _mm256_sub_epi16(v2, s2),
        );
        _mm256_storeu_si256(
            dst_ptr.add(offset + 48) as *mut __m256i,
            _mm256_sub_epi16(v3, s3),
        );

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

#[inline]
pub fn add_feature_inplace_n<const N: usize>(acc: &mut [i16; N], w_add: &[i16; N]) {
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        unsafe { add_feature_inplace_avx2_n::<N>(acc, w_add) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_feature = "avx2")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            unsafe { add_feature_inplace_avx2_n::<N>(acc, w_add) };
            return;
        }
    }

    #[allow(unreachable_code)]
    add_feature_inplace_scalar_n::<N>(acc, w_add);
}

#[inline]
pub fn sub_feature_inplace_n<const N: usize>(acc: &mut [i16; N], w_sub: &[i16; N]) {
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        unsafe { sub_feature_inplace_avx2_n::<N>(acc, w_sub) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_feature = "avx2")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            unsafe { sub_feature_inplace_avx2_n::<N>(acc, w_sub) };
            return;
        }
    }

    #[allow(unreachable_code)]
    sub_feature_inplace_scalar_n::<N>(acc, w_sub);
}

#[inline]
pub fn update_add1_sub1_n<const N: usize>(
    dst: &mut [i16; N],
    src: &[i16; N],
    w_add1: &[i16; N],
    w_sub1: &[i16; N],
) {
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        unsafe { update_add1_sub1_avx2_n::<N>(dst, src, w_add1, w_sub1) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_feature = "avx2")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            unsafe { update_add1_sub1_avx2_n::<N>(dst, src, w_add1, w_sub1) };
            return;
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
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        unsafe { update_add1_sub2_avx2_n::<N>(dst, src, w_add1, w_sub1, w_sub2) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_feature = "avx2")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            unsafe { update_add1_sub2_avx2_n::<N>(dst, src, w_add1, w_sub1, w_sub2) };
            return;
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
    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        unsafe { update_add2_sub2_avx2_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2) };
        return;
    }

    #[cfg(all(
        not(feature = "scalar-nnue"),
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_feature = "avx2")
    ))]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            unsafe { update_add2_sub2_avx2_n::<N>(dst, src, w_add1, w_add2, w_sub1, w_sub2) };
            return;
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
