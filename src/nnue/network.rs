//! 64-byte aligned NNUE weights container, `"SHNN"` v1 binary loader, and
//! deterministic material-initialized bootstrap network generator.

use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

static NEXT_NET_ID: AtomicU64 = AtomicU64::new(1);

#[inline]
fn next_net_id() -> u64 {
    NEXT_NET_ID.fetch_add(1, Ordering::Relaxed)
}

use super::v2::{
    NnueWeightsV2, V2_ARCH_ID, V2_EXPECTED_FILE_SIZE, V2_FORMAT_VERSION, V2_HL, V2_INPUT_FEATURES,
    V2_OUTPUT_BUCKETS,
};
use super::v3::{
    NnueWeightsV3, V3_ARCH_ID, V3_EXPECTED_FILE_SIZE, V3_FORMAT_VERSION, V3_L2_EVAL_MAX,
    V3_L2_HIDDEN, V3_L2_INPUT, V3_L2_WEIGHT_MAX,
};
use super::{
    simd, Accumulator, ARCH_ID, EVAL_SCALE, EXPECTED_FILE_SIZE, FORMAT_VERSION, HEADER_SIZE, HL,
    INPUT_FEATURES, MAGIC, OUTPUT_BUCKETS, OUT_WEIGHT_MAX, QA, QB,
};
use crate::types::Color;

#[repr(C, align(64))]
struct AlignedEmbedded<const N: usize>([u8; N]);

static EMBEDDED_NETWORK: AlignedEmbedded<V2_EXPECTED_FILE_SIZE> =
    AlignedEmbedded(*include_bytes!("../../nets/gen13_v2.nnue"));

/// Pure-POD 64-byte aligned weight tables allocated directly on the heap
/// to prevent stack overflow (~790 KB) on Windows debug/test threads.
#[repr(C, align(64))]
pub struct NnueWeights {
    pub feature_weights: [[i16; HL]; INPUT_FEATURES],
    pub feature_biases: [i16; HL],
    pub output_stm: [i16; HL],
    pub output_ntm: [i16; HL],
    pub output_bias: i16,
}

impl NnueWeights {
    pub fn new_zeroed_box() -> Box<Self> {
        let layout = Layout::new::<Self>();
        // SAFETY: `NnueWeights` is `#[repr(C, align(64))]` composed exclusively of `i16`
        // primitives and fixed-size arrays of `i16`, for which all-zero bits are valid.
        unsafe {
            let ptr = alloc_zeroed(layout) as *mut Self;
            if ptr.is_null() {
                handle_alloc_error(layout);
            }
            Box::from_raw(ptr)
        }
    }
}

pub enum NnueWeightsKind {
    V1(Box<NnueWeights>),
    V2(Box<NnueWeightsV2>),
    V3(Box<NnueWeightsV3>),
}

pub struct NnueNetwork {
    pub net_id: u64,
    pub name: String,
    pub weights: NnueWeightsKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NnueError {
    Io(String),
    FileTooSmall {
        actual: usize,
        min: usize,
    },
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u32),
    UnsupportedArch(u32),
    DimensionMismatch {
        input_features: u32,
        hl_size: u32,
        output_buckets: u32,
    },
    QuantizationMismatch {
        qa: u16,
        qb: u16,
        eval_scale: u32,
    },
    SizeMismatch {
        actual: usize,
        expected: usize,
    },
    OutputWeightOutOfRange {
        index: usize,
        value: i16,
    },
}

impl fmt::Display for NnueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "I/O error reading .nnue file: {msg}"),
            Self::FileTooSmall { actual, min } => {
                write!(f, ".nnue file too small ({actual} B < {min} B header)")
            }
            Self::InvalidMagic(m) => write!(f, "invalid .nnue magic bytes: {m:?} (expected SHNN)"),
            Self::UnsupportedVersion(v) => {
                write!(f, "unsupported .nnue format version {v} (expected {FORMAT_VERSION})")
            }
            Self::UnsupportedArch(a) => {
                write!(f, "unsupported .nnue arch_id {a} (expected {ARCH_ID})")
            }
            Self::DimensionMismatch {
                input_features,
                hl_size,
                output_buckets,
            } => write!(
                f,
                "dimension mismatch: got ({input_features} -> {hl_size}) -> {output_buckets}, expected ({INPUT_FEATURES} -> {HL}) -> {OUTPUT_BUCKETS}"
            ),
            Self::QuantizationMismatch { qa, qb, eval_scale } => write!(
                f,
                "quantization mismatch: got QA={qa}, QB={qb}, SCALE={eval_scale}, expected QA={QA}, QB={QB}, SCALE={EVAL_SCALE}"
            ),
            Self::SizeMismatch { actual, expected } => {
                write!(f, ".nnue size mismatch: got {actual} B, expected {expected} B")
            }
            Self::OutputWeightOutOfRange { index, value } => write!(
                f,
                "output weight [{index}] = {value} exceeds SIMD overflow-safe range [-{OUT_WEIGHT_MAX}, {OUT_WEIGHT_MAX}]"
            ),
        }
    }
}

#[inline]
fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

#[inline]
fn read_i16_le(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

#[inline]
fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

impl NnueNetwork {
    /// Returns the raw embedded default network bytes (`nets/gen13_v2.nnue`, `64`-byte aligned).
    #[inline]
    pub fn embedded_bytes() -> &'static [u8] {
        &EMBEDDED_NETWORK.0
    }

    /// Parses and validates the compile-time embedded default network.
    pub fn embedded() -> Arc<Self> {
        Self::from_bytes(Self::embedded_bytes())
            .expect("embedded nets/gen13_v2.nnue must conform to SHNN v2 spec")
    }

    /// Loads and validates an external `.nnue` file from disk.
    pub fn from_file(path: &Path) -> Result<Arc<Self>, NnueError> {
        let bytes =
            fs::read(path).map_err(|e| NnueError::Io(format!("{}: {e}", path.display())))?;
        Self::from_bytes(&bytes)
    }

    /// Parses and validates a `"SHNN"` v1 binary buffer according to `Docs/NNUE_SPEC.md`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Arc<Self>, NnueError> {
        if bytes.len() < HEADER_SIZE {
            return Err(NnueError::FileTooSmall {
                actual: bytes.len(),
                min: HEADER_SIZE,
            });
        }

        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != MAGIC {
            return Err(NnueError::InvalidMagic(magic));
        }

        let version = read_u32_le(bytes, 4);
        if version == V2_FORMAT_VERSION {
            return Self::from_bytes_v2(bytes);
        }
        if version == V3_FORMAT_VERSION {
            return Self::from_bytes_v3(bytes);
        }
        if version != FORMAT_VERSION {
            return Err(NnueError::UnsupportedVersion(version));
        }

        let arch_id = read_u32_le(bytes, 8);
        if arch_id != ARCH_ID {
            return Err(NnueError::UnsupportedArch(arch_id));
        }

        let input_features = read_u32_le(bytes, 12);
        let hl_size = read_u32_le(bytes, 16);
        let output_buckets = read_u32_le(bytes, 20);
        if input_features != INPUT_FEATURES as u32
            || hl_size != HL as u32
            || output_buckets != OUTPUT_BUCKETS as u32
        {
            return Err(NnueError::DimensionMismatch {
                input_features,
                hl_size,
                output_buckets,
            });
        }

        let qa = read_u16_le(bytes, 24);
        let qb = read_u16_le(bytes, 26);
        let eval_scale = read_u32_le(bytes, 28);
        if qa != QA as u16 || qb != QB as u16 || eval_scale != EVAL_SCALE as u32 {
            return Err(NnueError::QuantizationMismatch { qa, qb, eval_scale });
        }

        if bytes.len() != EXPECTED_FILE_SIZE {
            return Err(NnueError::SizeMismatch {
                actual: bytes.len(),
                expected: EXPECTED_FILE_SIZE,
            });
        }

        let raw_name = &bytes[32..64];
        let end = raw_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(raw_name.len());
        let parsed_name = String::from_utf8_lossy(&raw_name[..end]).trim().to_string();
        let name = if parsed_name.is_empty() {
            "unnamed-shnn-v1".to_string()
        } else {
            parsed_name
        };

        let mut weights = NnueWeights::new_zeroed_box();
        let mut cursor = HEADER_SIZE;

        for row in weights.feature_weights.iter_mut() {
            for val in row.iter_mut() {
                *val = read_i16_le(bytes, cursor);
                cursor += 2;
            }
        }

        for val in weights.feature_biases.iter_mut() {
            *val = read_i16_le(bytes, cursor);
            cursor += 2;
        }

        for (idx, val) in weights.output_stm.iter_mut().enumerate() {
            let w = read_i16_le(bytes, cursor);
            cursor += 2;
            if !(-OUT_WEIGHT_MAX..=OUT_WEIGHT_MAX).contains(&w) {
                return Err(NnueError::OutputWeightOutOfRange {
                    index: idx,
                    value: w,
                });
            }
            *val = w;
        }

        for (idx, val) in weights.output_ntm.iter_mut().enumerate() {
            let w = read_i16_le(bytes, cursor);
            cursor += 2;
            if !(-OUT_WEIGHT_MAX..=OUT_WEIGHT_MAX).contains(&w) {
                return Err(NnueError::OutputWeightOutOfRange {
                    index: HL + idx,
                    value: w,
                });
            }
            *val = w;
        }

        weights.output_bias = read_i16_le(bytes, cursor);
        cursor += 2;
        debug_assert_eq!(cursor, EXPECTED_FILE_SIZE);

        Ok(Arc::new(Self {
            net_id: next_net_id(),
            name,
            weights: NnueWeightsKind::V1(weights),
        }))
    }

    /// Parses and validates a `"SHNN"` v2 binary buffer (`HalfKAv2-hm`, `14,181,968` bytes).
    pub fn from_bytes_v2(bytes: &[u8]) -> Result<Arc<Self>, NnueError> {
        if bytes.len() < HEADER_SIZE {
            return Err(NnueError::FileTooSmall {
                actual: bytes.len(),
                min: HEADER_SIZE,
            });
        }

        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != MAGIC {
            return Err(NnueError::InvalidMagic(magic));
        }

        let version = read_u32_le(bytes, 4);
        if version != V2_FORMAT_VERSION {
            return Err(NnueError::UnsupportedVersion(version));
        }

        let arch_id = read_u32_le(bytes, 8);
        if arch_id != V2_ARCH_ID {
            return Err(NnueError::UnsupportedArch(arch_id));
        }

        let input_features = read_u32_le(bytes, 12);
        let hl_size = read_u32_le(bytes, 16);
        let output_buckets = read_u32_le(bytes, 20);
        if input_features != V2_INPUT_FEATURES as u32
            || hl_size != V2_HL as u32
            || output_buckets != V2_OUTPUT_BUCKETS as u32
        {
            return Err(NnueError::DimensionMismatch {
                input_features,
                hl_size,
                output_buckets,
            });
        }

        let qa = read_u16_le(bytes, 24);
        let qb = read_u16_le(bytes, 26);
        let eval_scale = read_u32_le(bytes, 28);
        if qa != QA as u16 || qb != QB as u16 || eval_scale != EVAL_SCALE as u32 {
            return Err(NnueError::QuantizationMismatch { qa, qb, eval_scale });
        }

        if bytes.len() != V2_EXPECTED_FILE_SIZE {
            return Err(NnueError::SizeMismatch {
                actual: bytes.len(),
                expected: V2_EXPECTED_FILE_SIZE,
            });
        }

        let raw_name = &bytes[32..64];
        let end = raw_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(raw_name.len());
        let parsed_name = String::from_utf8_lossy(&raw_name[..end]).trim().to_string();
        let name = if parsed_name.is_empty() {
            "unnamed-shnn-v2".to_string()
        } else {
            parsed_name
        };

        let mut weights_v2 = NnueWeightsV2::new_zeroed_box();
        let mut cursor = HEADER_SIZE;

        for row in weights_v2.feature_weights.iter_mut() {
            for val in row.iter_mut() {
                *val = read_i16_le(bytes, cursor);
                cursor += 2;
            }
        }

        for val in weights_v2.feature_biases.iter_mut() {
            *val = read_i16_le(bytes, cursor);
            cursor += 2;
        }

        for b in 0..V2_OUTPUT_BUCKETS {
            for (idx, val) in weights_v2.output_stm[b].iter_mut().enumerate() {
                let w = read_i16_le(bytes, cursor);
                cursor += 2;
                if !(-OUT_WEIGHT_MAX..=OUT_WEIGHT_MAX).contains(&w) {
                    return Err(NnueError::OutputWeightOutOfRange {
                        index: b * (2 * V2_HL) + idx,
                        value: w,
                    });
                }
                *val = w;
            }
            for (idx, val) in weights_v2.output_ntm[b].iter_mut().enumerate() {
                let w = read_i16_le(bytes, cursor);
                cursor += 2;
                if !(-OUT_WEIGHT_MAX..=OUT_WEIGHT_MAX).contains(&w) {
                    return Err(NnueError::OutputWeightOutOfRange {
                        index: b * (2 * V2_HL) + V2_HL + idx,
                        value: w,
                    });
                }
                *val = w;
            }
        }

        for val in weights_v2.output_biases.iter_mut() {
            *val = read_i16_le(bytes, cursor);
            cursor += 2;
        }
        debug_assert_eq!(cursor, V2_EXPECTED_FILE_SIZE);

        Ok(Arc::new(Self {
            net_id: next_net_id(),
            name,
            weights: NnueWeightsKind::V2(weights_v2),
        }))
    }

    /// Parses and validates a `"SHNN"` v3 binary buffer (`HalfKAv2-hm` + `L2(16)` + heads, `14,282,128` B).
    pub fn from_bytes_v3(bytes: &[u8]) -> Result<Arc<Self>, NnueError> {
        if bytes.len() < HEADER_SIZE {
            return Err(NnueError::FileTooSmall {
                actual: bytes.len(),
                min: HEADER_SIZE,
            });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != MAGIC {
            return Err(NnueError::InvalidMagic(magic));
        }
        let version = read_u32_le(bytes, 4);
        if version != V3_FORMAT_VERSION {
            return Err(NnueError::UnsupportedVersion(version));
        }
        let arch_id = read_u32_le(bytes, 8);
        if arch_id != V3_ARCH_ID {
            return Err(NnueError::UnsupportedArch(arch_id));
        }
        let input_features = read_u32_le(bytes, 12);
        let hl_size = read_u32_le(bytes, 16);
        let output_buckets = read_u32_le(bytes, 20);
        if input_features != V2_INPUT_FEATURES as u32
            || hl_size != V2_HL as u32
            || output_buckets != V2_OUTPUT_BUCKETS as u32
        {
            return Err(NnueError::DimensionMismatch {
                input_features,
                hl_size,
                output_buckets,
            });
        }
        let qa = read_u16_le(bytes, 24);
        let qb = read_u16_le(bytes, 26);
        let eval_scale = read_u32_le(bytes, 28);
        if qa != QA as u16 || qb != QB as u16 || eval_scale != EVAL_SCALE as u32 {
            return Err(NnueError::QuantizationMismatch { qa, qb, eval_scale });
        }
        if bytes.len() != V3_EXPECTED_FILE_SIZE {
            return Err(NnueError::SizeMismatch {
                actual: bytes.len(),
                expected: V3_EXPECTED_FILE_SIZE,
            });
        }

        let raw_name = &bytes[32..64];
        let end = raw_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(raw_name.len());
        let parsed_name = String::from_utf8_lossy(&raw_name[..end]).trim().to_string();
        let name = if parsed_name.is_empty() {
            "unnamed-shnn-v3".to_string()
        } else {
            parsed_name
        };

        let mut w3 = NnueWeightsV3::new_zeroed_box();
        let mut cursor = HEADER_SIZE;

        for row in w3.base.feature_weights.iter_mut() {
            for val in row.iter_mut() {
                *val = read_i16_le(bytes, cursor);
                cursor += 2;
            }
        }
        for val in w3.base.feature_biases.iter_mut() {
            *val = read_i16_le(bytes, cursor);
            cursor += 2;
        }
        for b in 0..V2_OUTPUT_BUCKETS {
            for (idx, val) in w3.base.output_stm[b].iter_mut().enumerate() {
                let w = read_i16_le(bytes, cursor);
                cursor += 2;
                if !(-OUT_WEIGHT_MAX..=OUT_WEIGHT_MAX).contains(&w) {
                    return Err(NnueError::OutputWeightOutOfRange {
                        index: b * (2 * V2_HL) + idx,
                        value: w,
                    });
                }
                *val = w;
            }
            for (idx, val) in w3.base.output_ntm[b].iter_mut().enumerate() {
                let w = read_i16_le(bytes, cursor);
                cursor += 2;
                if !(-OUT_WEIGHT_MAX..=OUT_WEIGHT_MAX).contains(&w) {
                    return Err(NnueError::OutputWeightOutOfRange {
                        index: b * (2 * V2_HL) + V2_HL + idx,
                        value: w,
                    });
                }
                *val = w;
            }
        }
        for val in w3.base.output_biases.iter_mut() {
            *val = read_i16_le(bytes, cursor);
            cursor += 2;
        }

        // L2 weights (`i8` clamped to [-64, 64] for guaranteed non-saturating `maddubs_epi16`)
        for (b, bucket_w) in w3.l2_weights.iter_mut().enumerate() {
            for (k, row_w) in bucket_w.iter_mut().enumerate() {
                for (j, slot) in row_w.iter_mut().enumerate() {
                    let w = bytes[cursor] as i8;
                    cursor += 1;
                    if !(-V3_L2_WEIGHT_MAX..=V3_L2_WEIGHT_MAX).contains(&w) {
                        return Err(NnueError::OutputWeightOutOfRange {
                            index: 100_000 + b * V3_L2_HIDDEN * V3_L2_INPUT + k * V3_L2_INPUT + j,
                            value: w as i16,
                        });
                    }
                    *slot = w;
                }
            }
        }
        for (b, row_b) in w3.l2_biases.iter_mut().enumerate() {
            for (k, slot) in row_b.iter_mut().enumerate() {
                let bias = i32::from_le_bytes([
                    bytes[cursor],
                    bytes[cursor + 1],
                    bytes[cursor + 2],
                    bytes[cursor + 3],
                ]);
                cursor += 4;
                if bias.unsigned_abs() > 1_000_000_000 {
                    return Err(NnueError::OutputWeightOutOfRange {
                        index: 150_000 + b * V3_L2_HIDDEN + k,
                        value: bias.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                    });
                }
                *slot = bias;
            }
        }
        for (b, row_ew) in w3.l2_eval_weights.iter_mut().enumerate() {
            for (k, slot) in row_ew.iter_mut().enumerate() {
                let w = read_i16_le(bytes, cursor);
                cursor += 2;
                if !(-V3_L2_EVAL_MAX..=V3_L2_EVAL_MAX).contains(&w) {
                    return Err(NnueError::OutputWeightOutOfRange {
                        index: 200_000 + b * V3_L2_HIDDEN + k,
                        value: w,
                    });
                }
                *slot = w;
            }
        }
        for bucket_wdl in w3.wdl_weights.iter_mut() {
            for class_w in bucket_wdl.iter_mut() {
                for slot in class_w.iter_mut() {
                    *slot = read_i16_le(bytes, cursor);
                    cursor += 2;
                }
            }
        }
        for bucket_wb in w3.wdl_biases.iter_mut() {
            for slot in bucket_wb.iter_mut() {
                *slot = read_i16_le(bytes, cursor);
                cursor += 2;
            }
        }
        for row_sw in w3.sharpness_weights.iter_mut() {
            for slot in row_sw.iter_mut() {
                *slot = read_i16_le(bytes, cursor);
                cursor += 2;
            }
        }
        for slot in w3.sharpness_biases.iter_mut() {
            *slot = read_i16_le(bytes, cursor);
            cursor += 2;
        }
        debug_assert_eq!(cursor, V3_EXPECTED_FILE_SIZE);
        w3.sync_transposed();

        Ok(Arc::new(Self {
            net_id: next_net_id(),
            name,
            weights: NnueWeightsKind::V3(w3),
        }))
    }

    #[inline(always)]
    pub fn as_v1(&self) -> &NnueWeights {
        match &self.weights {
            NnueWeightsKind::V1(w) => w,
            _ => panic!("NnueNetwork::as_v1 called on non-V1 network"),
        }
    }

    #[inline(always)]
    pub fn try_as_v1(&self) -> Option<&NnueWeights> {
        match &self.weights {
            NnueWeightsKind::V1(w) => Some(w),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn as_v2(&self) -> Option<&NnueWeightsV2> {
        match &self.weights {
            NnueWeightsKind::V2(w) => Some(w),
            NnueWeightsKind::V3(w) => Some(&w.base),
            NnueWeightsKind::V1(_) => None,
        }
    }

    #[inline(always)]
    pub fn as_v3(&self) -> Option<&NnueWeightsV3> {
        match &self.weights {
            NnueWeightsKind::V3(w) => Some(w),
            _ => None,
        }
    }

    #[inline(always)]
    pub fn is_v2(&self) -> bool {
        matches!(self.weights, NnueWeightsKind::V2(_))
    }

    #[inline(always)]
    pub fn is_v3(&self) -> bool {
        matches!(self.weights, NnueWeightsKind::V3(_))
    }

    /// Evaluates a materialized dual-perspective `Accumulator` using the fastest SIMD backend.
    #[inline]
    pub fn evaluate_accumulator(&self, acc: &Accumulator, stm: Color) -> i32 {
        let w = self.as_v1();
        let stm_idx = stm.index();
        let ntm_idx = stm_idx ^ 1;
        simd::forward(
            &acc.vals[stm_idx],
            &acc.vals[ntm_idx],
            &w.output_stm,
            &w.output_ntm,
            w.output_bias,
        )
    }

    /// Evaluates a materialized `Accumulator` using the scalar reference backend.
    #[inline]
    pub fn evaluate_accumulator_scalar(&self, acc: &Accumulator, stm: Color) -> i32 {
        let w = self.as_v1();
        let stm_idx = stm.index();
        let ntm_idx = stm_idx ^ 1;
        simd::forward_scalar(
            &acc.vals[stm_idx],
            &acc.vals[ntm_idx],
            &w.output_stm,
            &w.output_ntm,
            w.output_bias,
        )
    }
}

/// Deterministic generator for `nets/bootstrap.nnue` (`SHNN` v1, `789,570` bytes).
///
/// Exercises all 512 hidden neurons (including `< 0` lower clamps and `> 255` upper clamps),
/// preserves exact STM/NTM symmetry (`startpos` evaluates to `+15 cp` tempo), and produces
/// realistic centipawn material + centralization scores (`P ~ 105, N ~ 320, B ~ 340, R ~ 525, Q ~ 890`).
pub fn build_bootstrap_bytes() -> Vec<u8> {
    let mut out = Vec::with_capacity(EXPECTED_FILE_SIZE);

    // 1. 64-byte SHNN v1 header
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&ARCH_ID.to_le_bytes());
    out.extend_from_slice(&(INPUT_FEATURES as u32).to_le_bytes());
    out.extend_from_slice(&(HL as u32).to_le_bytes());
    out.extend_from_slice(&(OUTPUT_BUCKETS as u32).to_le_bytes());
    out.extend_from_slice(&(QA as u16).to_le_bytes());
    out.extend_from_slice(&(QB as u16).to_le_bytes());
    out.extend_from_slice(&(EVAL_SCALE as u32).to_le_bytes());

    let mut name_buf = [0u8; 32];
    let label = b"shamata-bootstrap-v1";
    name_buf[..label.len()].copy_from_slice(label);
    out.extend_from_slice(&name_buf);
    debug_assert_eq!(out.len(), HEADER_SIZE);

    // Base piece deltas in QA=255 activation space around bias ~ 60:
    // [Pawn, Knight, Bishop, Rook, Queen, King]
    const BASE_DELTA: [i16; 6] = [6, 17, 18, 26, 40, 0];

    // 2. Feature weights: [768][512] i16
    for feat in 0..INPUT_FEATURES {
        let rel_color = feat / 384; // 0 = friendly, 1 = enemy
        let rem = feat % 384;
        let piece_idx = rem / 64;
        let rel_sq = rem % 64;

        let rank = (rel_sq / 8) as i16;
        let file = (rel_sq % 8) as i16;
        let file_center = 3 - (2 * file - 7).abs() / 2; // 0..3
        let rank_center = 3 - (2 * rank - 7).abs() / 2; // 0..3
        let center_bonus: i16 = match piece_idx {
            0 => (rank.saturating_sub(1)) / 2, // gentle pawn advancement bonus 0..2
            1..=4 => (file_center + rank_center) / 3, // 0..2 centralization for N/B/R/Q
            _ => 0,
        };
        let piece_delta = BASE_DELTA[piece_idx] + center_bonus;

        for h in 0..HL {
            let w: i16 = if h < 480 {
                let pair_idx = (h / 2) as i16;
                let jitter = (pair_idx % 3) - 1; // -1, 0, +1 across lanes
                let active_delta = if piece_idx == 5 {
                    0
                } else {
                    (piece_delta + jitter).max(1)
                };
                if h % 2 == 0 {
                    // Even neurons track friendly material/activity
                    if rel_color == 0 {
                        active_delta
                    } else {
                        0
                    }
                } else {
                    // Odd neurons track enemy material/activity
                    if rel_color == 1 {
                        active_delta
                    } else {
                        0
                    }
                }
            } else if h < 496 {
                // Deliberate below-zero clamp stress block (`bias = -45`)
                if piece_idx == 4 {
                    10
                } else {
                    0
                }
            } else {
                // Deliberate above-QA clamp stress block (`bias = 270`)
                if piece_idx == 4 {
                    -8
                } else {
                    0
                }
            };
            out.extend_from_slice(&w.to_le_bytes());
        }
    }

    // 3. Feature biases: [512] i16
    for h in 0..HL {
        let b: i16 = if h < 480 {
            let pair_idx = (h / 2) as i16;
            56 + (pair_idx % 9) // 56..64 deterministic spread across all lanes
        } else if h < 496 {
            -45
        } else {
            270
        };
        out.extend_from_slice(&b.to_le_bytes());
    }

    // 4. Output weights: [512] STM followed by [512] NTM (`w_ntm = -w_stm` guarantees exact symmetry)
    let mut stm_weights = [0i16; HL];
    for (h, slot) in stm_weights.iter_mut().enumerate() {
        *slot = if h < 480 {
            if h % 2 == 0 {
                3
            } else {
                -3
            }
        } else if h < 496 {
            17
        } else {
            19
        };
    }
    for &w in &stm_weights {
        out.extend_from_slice(&w.to_le_bytes());
    }
    for &w in &stm_weights {
        let ntm_w = -w;
        out.extend_from_slice(&ntm_w.to_le_bytes());
    }

    // 5. Output bias: +15 cp tempo (`round(15 * 16320 / 400) = 612`)
    let output_bias: i16 = 612;
    out.extend_from_slice(&output_bias.to_le_bytes());

    debug_assert_eq!(out.len(), EXPECTED_FILE_SIZE);
    out
}
