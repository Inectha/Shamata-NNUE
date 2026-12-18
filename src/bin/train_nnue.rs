//! Multi-threaded pure-Rust NNUE trainer (`ARCH_ID = 1`: `(768 -> 512)x2 -> 1` `SCReLU`).
//!
//! Reads `32`-byte `BulletRecord` streams produced by `datagen`, trains with parallel
//! mini-batch AdamW + sigmoid WDL/eval target mix, clamps output weights to `[-1.98, 1.98]`
//! for AVX2 overflow safety, and exports a validated `"SHNN"` v1 `.nnue` network.
//!
//! Usage:
//!   cargo run --release --bin train_nnue -- --data data/train.bin --out nets/shnn-v1.nnue --epochs 10

use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use shamata::nnue::{
    NnueNetwork, ARCH_ID, EVAL_SCALE, EXPECTED_FILE_SIZE, FORMAT_VERSION, HEADER_SIZE, HL,
    INPUT_FEATURES, MAGIC, OUTPUT_BUCKETS, OUT_WEIGHT_MAX, QA, QB,
};

#[derive(Clone, Debug)]
struct TrainConfig {
    data_paths: Vec<PathBuf>,
    out_path: PathBuf,
    net_name: String,
    epochs: usize,
    batch_size: usize,
    lr: f32,
    wdl_lambda: f32,
    weight_decay: f32,
    threads: usize,
    seed: u64,
}

impl Default for TrainConfig {
    fn default() -> Self {
        let default_threads = thread::available_parallelism()
            .map(|n| n.get().saturating_sub(1).max(1))
            .unwrap_or(1);
        Self {
            data_paths: vec![PathBuf::from("data/train.bin")],
            out_path: PathBuf::from("nets/shnn-v1.nnue"),
            net_name: "shamata-shnn-v1".to_string(),
            epochs: 10,
            batch_size: 4096,
            lr: 0.003,
            wdl_lambda: 0.5,
            weight_decay: 1e-4,
            threads: default_threads,
            seed: 0x54A7_A7A0_78A1_0001,
        }
    }
}

#[derive(Clone, Copy)]
struct Sample {
    occ: u64,
    pcs: [u8; 16],
    score_cp: i16,
    result: u8,
}

impl Sample {
    #[inline]
    fn from_bytes(b: &[u8]) -> Self {
        let occ = u64::from_le_bytes(b[0..8].try_into().unwrap());
        let pcs: [u8; 16] = b[8..24].try_into().unwrap();
        let score_cp = i16::from_le_bytes(b[24..26].try_into().unwrap());
        let result = b[26];
        Self {
            occ,
            pcs,
            score_cp,
            result,
        }
    }

    /// Extracts `(stm_features, ntm_features)` into stack-allocated buffers and returns count.
    #[inline]
    fn extract_features(&self, stm_feats: &mut [u16; 32], ntm_feats: &mut [u16; 32]) -> usize {
        let mut occ = self.occ;
        let mut count = 0usize;
        while occ != 0 && count < 32 {
            let rel_sq_stm = occ.trailing_zeros() as usize;
            occ &= occ - 1;

            let byte = self.pcs[count / 2];
            let nibble = if count.is_multiple_of(2) {
                byte & 0x0F
            } else {
                byte >> 4
            };
            let rel_color_stm = ((nibble >> 3) & 1) as usize;
            let piece_idx = (nibble & 0x07) as usize;

            stm_feats[count] = (384 * rel_color_stm + 64 * piece_idx + rel_sq_stm) as u16;
            ntm_feats[count] =
                (384 * (rel_color_stm ^ 1) + 64 * piece_idx + (rel_sq_stm ^ 56)) as u16;
            count += 1;
        }
        count
    }
}

struct SplitMix64(u64);

impl SplitMix64 {
    #[inline]
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[inline]
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

struct Params {
    ft_weights: Vec<f32>, // INPUT_FEATURES * HL
    ft_bias: [f32; HL],
    out_stm: [f32; HL],
    out_ntm: [f32; HL],
    out_bias: f32,
}

impl Params {
    fn new_kaiming(seed: u64) -> Self {
        let mut rng = SplitMix64(seed);
        let mut ft_weights = vec![0.0f32; INPUT_FEATURES * HL];
        let scale = (2.0 / (INPUT_FEATURES as f32)).sqrt() * 0.5;
        for w in &mut ft_weights {
            let u = ((rng.next() >> 11) as f32) * (1.0 / ((1u64 << 53) as f32));
            *w = (u * 2.0 - 1.0) * scale;
        }
        let mut out_stm = [0.0f32; HL];
        let mut out_ntm = [0.0f32; HL];
        let out_scale = 0.05f32;
        for i in 0..HL {
            let u1 = ((rng.next() >> 11) as f32) * (1.0 / ((1u64 << 53) as f32));
            let u2 = ((rng.next() >> 11) as f32) * (1.0 / ((1u64 << 53) as f32));
            out_stm[i] = (u1 * 2.0 - 1.0) * out_scale;
            out_ntm[i] = (u2 * 2.0 - 1.0) * out_scale;
        }
        Self {
            ft_weights,
            ft_bias: [0.0; HL],
            out_stm,
            out_ntm,
            out_bias: 0.0,
        }
    }

    fn export_shnn_v1(&self, net_name: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(EXPECTED_FILE_SIZE);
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
        let name_bytes = net_name.as_bytes();
        let copy_len = name_bytes.len().min(32);
        name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
        out.extend_from_slice(&name_buf);
        debug_assert_eq!(out.len(), HEADER_SIZE);

        let qa_f = QA as f32;
        let qb_f = QB as f32;

        for &w in &self.ft_weights {
            let q = (w * qa_f).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            out.extend_from_slice(&q.to_le_bytes());
        }
        for &b in &self.ft_bias {
            let q = (b * qa_f).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            out.extend_from_slice(&q.to_le_bytes());
        }
        for &w in &self.out_stm {
            let q = (w * qb_f)
                .round()
                .clamp(-OUT_WEIGHT_MAX as f32, OUT_WEIGHT_MAX as f32) as i16;
            out.extend_from_slice(&q.to_le_bytes());
        }
        for &w in &self.out_ntm {
            let q = (w * qb_f)
                .round()
                .clamp(-OUT_WEIGHT_MAX as f32, OUT_WEIGHT_MAX as f32) as i16;
            out.extend_from_slice(&q.to_le_bytes());
        }
        let ob_q = (self.out_bias * qa_f * qb_f)
            .round()
            .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        out.extend_from_slice(&ob_q.to_le_bytes());

        debug_assert_eq!(out.len(), EXPECTED_FILE_SIZE);
        out
    }
}

struct GradBuf {
    ft_weights: Vec<f32>,
    ft_bias: [f32; HL],
    out_stm: [f32; HL],
    out_ntm: [f32; HL],
    out_bias: f32,
    loss_sum: f64,
}

impl GradBuf {
    fn new() -> Self {
        Self {
            ft_weights: vec![0.0; INPUT_FEATURES * HL],
            ft_bias: [0.0; HL],
            out_stm: [0.0; HL],
            out_ntm: [0.0; HL],
            out_bias: 0.0,
            loss_sum: 0.0,
        }
    }

    fn zero(&mut self) {
        self.ft_weights.fill(0.0);
        self.ft_bias.fill(0.0);
        self.out_stm.fill(0.0);
        self.out_ntm.fill(0.0);
        self.out_bias = 0.0;
        self.loss_sum = 0.0;
    }

    fn accumulate_from(&mut self, other: &Self) {
        for (a, &b) in self.ft_weights.iter_mut().zip(other.ft_weights.iter()) {
            *a += b;
        }
        for i in 0..HL {
            self.ft_bias[i] += other.ft_bias[i];
            self.out_stm[i] += other.out_stm[i];
            self.out_ntm[i] += other.out_ntm[i];
        }
        self.out_bias += other.out_bias;
        self.loss_sum += other.loss_sum;
    }
}

struct AdamWState {
    m_ft_w: Vec<f32>,
    v_ft_w: Vec<f32>,
    m_ft_b: [f32; HL],
    v_ft_b: [f32; HL],
    m_out_s: [f32; HL],
    v_out_s: [f32; HL],
    m_out_n: [f32; HL],
    v_out_n: [f32; HL],
    m_out_b: f32,
    v_out_b: f32,
    step: i32,
}

impl AdamWState {
    fn new() -> Self {
        Self {
            m_ft_w: vec![0.0; INPUT_FEATURES * HL],
            v_ft_w: vec![0.0; INPUT_FEATURES * HL],
            m_ft_b: [0.0; HL],
            v_ft_b: [0.0; HL],
            m_out_s: [0.0; HL],
            v_out_s: [0.0; HL],
            m_out_n: [0.0; HL],
            v_out_n: [0.0; HL],
            m_out_b: 0.0,
            v_out_b: 0.0,
            step: 0,
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn adamw_update(
        p: &mut f32,
        g: f32,
        m: &mut f32,
        v: &mut f32,
        lr: f32,
        wd: f32,
        bc1: f32,
        bc2: f32,
    ) {
        const BETA1: f32 = 0.9;
        const BETA2: f32 = 0.999;
        const EPS: f32 = 1e-8;
        *m = BETA1 * (*m) + (1.0 - BETA1) * g;
        *v = BETA2 * (*v) + (1.0 - BETA2) * g * g;
        let m_hat = *m / bc1;
        let v_hat = *v / bc2;
        *p -= lr * (m_hat / (v_hat.sqrt() + EPS) + wd * (*p));
    }

    fn apply(&mut self, params: &mut Params, grad: &GradBuf, inv_batch: f32, lr: f32, wd: f32) {
        self.step += 1;
        let bc1 = 1.0 - 0.9f32.powi(self.step);
        let bc2 = 1.0 - 0.999f32.powi(self.step);

        for i in 0..params.ft_weights.len() {
            Self::adamw_update(
                &mut params.ft_weights[i],
                grad.ft_weights[i] * inv_batch,
                &mut self.m_ft_w[i],
                &mut self.v_ft_w[i],
                lr,
                wd,
                bc1,
                bc2,
            );
        }

        // Enforce AVX2 overflow-safe output weight bounds [-1.98, +1.98] (quantizes to [-127, 127])
        let out_clip = (OUT_WEIGHT_MAX as f32) / (QB as f32);
        for i in 0..HL {
            Self::adamw_update(
                &mut params.ft_bias[i],
                grad.ft_bias[i] * inv_batch,
                &mut self.m_ft_b[i],
                &mut self.v_ft_b[i],
                lr,
                0.0,
                bc1,
                bc2,
            );
            Self::adamw_update(
                &mut params.out_stm[i],
                grad.out_stm[i] * inv_batch,
                &mut self.m_out_s[i],
                &mut self.v_out_s[i],
                lr,
                wd,
                bc1,
                bc2,
            );
            params.out_stm[i] = params.out_stm[i].clamp(-out_clip, out_clip);

            Self::adamw_update(
                &mut params.out_ntm[i],
                grad.out_ntm[i] * inv_batch,
                &mut self.m_out_n[i],
                &mut self.v_out_n[i],
                lr,
                wd,
                bc1,
                bc2,
            );
            params.out_ntm[i] = params.out_ntm[i].clamp(-out_clip, out_clip);
        }

        Self::adamw_update(
            &mut params.out_bias,
            grad.out_bias * inv_batch,
            &mut self.m_out_b,
            &mut self.v_out_b,
            lr,
            0.0,
            bc1,
            bc2,
        );
    }
}

fn process_sample(sample: &Sample, params: &Params, grad: &mut GradBuf, wdl_lambda: f32) {
    let mut stm_feats = [0u16; 32];
    let mut ntm_feats = [0u16; 32];
    let n_feats = sample.extract_features(&mut stm_feats, &mut ntm_feats);

    let mut acc_stm = params.ft_bias;
    let mut acc_ntm = params.ft_bias;
    for &f in &stm_feats[..n_feats] {
        let base = (f as usize) * HL;
        let row = &params.ft_weights[base..base + HL];
        for i in 0..HL {
            acc_stm[i] += row[i];
        }
    }
    for &f in &ntm_feats[..n_feats] {
        let base = (f as usize) * HL;
        let row = &params.ft_weights[base..base + HL];
        for i in 0..HL {
            acc_ntm[i] += row[i];
        }
    }

    let mut raw_out = params.out_bias;
    let mut act_stm = [0.0f32; HL];
    let mut act_ntm = [0.0f32; HL];
    for i in 0..HL {
        let xs = acc_stm[i].clamp(0.0, 1.0);
        let xn = acc_ntm[i].clamp(0.0, 1.0);
        act_stm[i] = xs;
        act_ntm[i] = xn;
        raw_out += (xs * xs) * params.out_stm[i] + (xn * xn) * params.out_ntm[i];
    }

    let pred = sigmoid(raw_out);
    let score_wdl = sigmoid((sample.score_cp as f32) / (EVAL_SCALE as f32));
    let game_wdl = match sample.result {
        2 => 1.0f32,
        1 => 0.5f32,
        _ => 0.0f32,
    };
    let target = (1.0 - wdl_lambda) * score_wdl + wdl_lambda * game_wdl;
    let diff = pred - target;
    grad.loss_sum += (diff * diff) as f64;

    // dL/d(raw_out) for MSE on sigmoid output
    let d_out = 2.0 * diff * pred * (1.0 - pred);
    grad.out_bias += d_out;

    let mut d_acc_stm = [0.0f32; HL];
    let mut d_acc_ntm = [0.0f32; HL];
    for i in 0..HL {
        let xs = act_stm[i];
        let xn = act_ntm[i];
        grad.out_stm[i] += d_out * (xs * xs);
        grad.out_ntm[i] += d_out * (xn * xn);

        // d(clamp(x,0,1)^2)/dx = 2*x when 0 < x < 1, else 0
        let gs = if acc_stm[i] > 0.0 && acc_stm[i] < 1.0 {
            d_out * params.out_stm[i] * 2.0 * xs
        } else {
            0.0
        };
        let gn = if acc_ntm[i] > 0.0 && acc_ntm[i] < 1.0 {
            d_out * params.out_ntm[i] * 2.0 * xn
        } else {
            0.0
        };
        d_acc_stm[i] = gs;
        d_acc_ntm[i] = gn;
        grad.ft_bias[i] += gs + gn;
    }

    for &f in &stm_feats[..n_feats] {
        let base = (f as usize) * HL;
        let row = &mut grad.ft_weights[base..base + HL];
        for i in 0..HL {
            row[i] += d_acc_stm[i];
        }
    }
    for &f in &ntm_feats[..n_feats] {
        let base = (f as usize) * HL;
        let row = &mut grad.ft_weights[base..base + HL];
        for i in 0..HL {
            row[i] += d_acc_ntm[i];
        }
    }
}

fn load_samples(paths: &[PathBuf]) -> Result<Vec<Sample>, String> {
    let mut samples = Vec::new();
    for path in paths {
        let mut f =
            File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
        let mut raw = Vec::new();
        f.read_to_end(&mut raw)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        if !raw.len().is_multiple_of(32) {
            return Err(format!(
                "dataset {} size ({} B) is not a multiple of 32 bytes",
                path.display(),
                raw.len()
            ));
        }
        samples.extend(
            raw.as_chunks::<32>()
                .0
                .iter()
                .map(|b| Sample::from_bytes(b)),
        );
    }
    Ok(samples)
}

fn parse_args() -> Result<TrainConfig, String> {
    let mut data_paths: Vec<PathBuf> = Vec::new();
    let mut cfg = TrainConfig::default();
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--data" => {
                i += 1;
                data_paths.push(PathBuf::from(args.get(i).ok_or("--data requires a path")?));
            }
            "--out" => {
                i += 1;
                cfg.out_path = PathBuf::from(args.get(i).ok_or("--out requires a path")?);
            }
            "--name" => {
                i += 1;
                cfg.net_name = args.get(i).ok_or("--name requires a string")?.clone();
            }
            "--epochs" => {
                i += 1;
                cfg.epochs = args
                    .get(i)
                    .ok_or("--epochs requires a value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid --epochs")?
                    .max(1);
            }
            "--batch-size" => {
                i += 1;
                cfg.batch_size = args
                    .get(i)
                    .ok_or("--batch-size requires a value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid --batch-size")?
                    .max(1);
            }
            "--lr" => {
                i += 1;
                cfg.lr = args
                    .get(i)
                    .ok_or("--lr requires a value")?
                    .parse()
                    .map_err(|_| "invalid --lr")?;
            }
            "--wdl-lambda" => {
                i += 1;
                cfg.wdl_lambda = args
                    .get(i)
                    .ok_or("--wdl-lambda requires a value")?
                    .parse::<f32>()
                    .map_err(|_| "invalid --wdl-lambda")?
                    .clamp(0.0, 1.0);
            }
            "--weight-decay" => {
                i += 1;
                cfg.weight_decay = args
                    .get(i)
                    .ok_or("--weight-decay requires a value")?
                    .parse::<f32>()
                    .map_err(|_| "invalid --weight-decay")?
                    .max(0.0);
            }
            "--threads" => {
                i += 1;
                cfg.threads = args
                    .get(i)
                    .ok_or("--threads requires a value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid --threads")?
                    .max(1);
            }
            "--seed" => {
                i += 1;
                cfg.seed = args
                    .get(i)
                    .ok_or("--seed requires a value")?
                    .parse()
                    .map_err(|_| "invalid --seed")?;
            }
            "--help" | "-h" => {
                println!(
                    "Shamata NNUE Trainer (ARCH_ID = 1, (768 -> 512)x2 -> 1 SCReLU)\n\
                     Flags:\n\
                       --data <path>        Input 32B BulletRecord binary (default: data/train.bin)\n\
                       --out <path>         Output SHNN v1 .nnue path (default: nets/shnn-v1.nnue)\n\
                       --name <str>         Network metadata name (default: shamata-shnn-v1)\n\
                       --epochs <N>         Training epochs (default: 10)\n\
                       --batch-size <N>     Mini-batch size (default: 4096)\n\
                       --lr <F>             Initial AdamW learning rate (default: 0.003)\n\
                       --wdl-lambda <F>     Target mix 0=eval .. 1=WDL (default: 0.5)\n\
                       --threads <T>        Worker threads (default: cpu - 1)\n\
                       --seed <U64>         PRNG seed"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown flag '{other}' (use --help)")),
        }
        i += 1;
    }
    if !data_paths.is_empty() {
        cfg.data_paths = data_paths;
    }
    Ok(cfg)
}

fn main() {
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Argument error: {e}");
            std::process::exit(2);
        }
    };

    let mut samples = match load_samples(&cfg.data_paths) {
        Ok(s) if !s.is_empty() => s,
        Ok(_) => {
            eprintln!("Dataset(s) {:?} are empty", cfg.data_paths);
            std::process::exit(2);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    // Deterministic shuffle before splitting 5% validation so val_samples spans all input files
    let mut rng = SplitMix64(cfg.seed ^ 0xA5A5_5A5A_1234_5678);
    for i in (1..samples.len()).rev() {
        let j = (rng.next() as usize) % (i + 1);
        samples.swap(i, j);
    }

    let val_count = (samples.len() / 20).clamp(1, samples.len().saturating_sub(1).max(1));
    let train_count = samples.len() - val_count;
    let train_samples = &samples[..train_count];
    let val_samples = &samples[train_count..];

    println!(
        "Shamata NNUE Trainer: {} train / {} val samples | {} epochs | batch={} | threads={} | lr={} | wdl_lambda={}",
        train_samples.len(),
        val_samples.len(),
        cfg.epochs,
        cfg.batch_size,
        cfg.threads,
        cfg.lr,
        cfg.wdl_lambda
    );

    let mut params = Params::new_kaiming(cfg.seed);
    let mut best_params = Params::new_kaiming(cfg.seed);
    let mut best_val_loss = f64::INFINITY;
    let mut adam = AdamWState::new();
    let mut indices: Vec<usize> = (0..train_samples.len()).collect();

    let mut worker_grads: Vec<GradBuf> = (0..cfg.threads).map(|_| GradBuf::new()).collect();
    let mut total_grad = GradBuf::new();
    let train_start = Instant::now();

    for epoch in 0..cfg.epochs {
        let ep_start = Instant::now();
        // Fisher-Yates shuffle
        for i in (1..indices.len()).rev() {
            let j = (rng.next() as usize) % (i + 1);
            indices.swap(i, j);
        }

        // Cosine-style linear decay down to 10% of initial LR
        let progress = (epoch as f32) / (cfg.epochs.max(1) as f32);
        let lr = cfg.lr * (1.0 - 0.9 * progress);

        let mut epoch_loss = 0.0f64;
        for batch_indices in indices.chunks(cfg.batch_size) {
            let n_batch = batch_indices.len();
            let chunk_size = n_batch.div_ceil(cfg.threads).max(1);

            thread::scope(|s| {
                let params_ref = &params;
                let wdl_lambda = cfg.wdl_lambda;
                for (grad_buf, sub_idx) in worker_grads
                    .iter_mut()
                    .zip(batch_indices.chunks(chunk_size))
                {
                    s.spawn(move || {
                        grad_buf.zero();
                        for &idx in sub_idx {
                            process_sample(&train_samples[idx], params_ref, grad_buf, wdl_lambda);
                        }
                    });
                }
            });

            total_grad.zero();
            let active_workers = n_batch.div_ceil(chunk_size).min(cfg.threads);
            for g in &worker_grads[..active_workers] {
                total_grad.accumulate_from(g);
            }
            epoch_loss += total_grad.loss_sum;
            adam.apply(
                &mut params,
                &total_grad,
                1.0 / (n_batch as f32),
                lr,
                cfg.weight_decay,
            );
        }

        let mut val_loss_sum = 0.0f64;
        if !val_samples.is_empty() {
            let val_chunk = val_samples.len().div_ceil(cfg.threads).max(1);
            thread::scope(|s| {
                let params_ref = &params;
                let wdl_lambda = cfg.wdl_lambda;
                for (grad_buf, sub_val) in
                    worker_grads.iter_mut().zip(val_samples.chunks(val_chunk))
                {
                    s.spawn(move || {
                        grad_buf.zero();
                        for sample in sub_val {
                            process_sample(sample, params_ref, grad_buf, wdl_lambda);
                        }
                    });
                }
            });
            let active_val_workers = val_samples.len().div_ceil(val_chunk).min(cfg.threads);
            for g in &worker_grads[..active_val_workers] {
                val_loss_sum += g.loss_sum;
            }
        }

        let avg_loss = epoch_loss / (train_samples.len().max(1) as f64);
        let avg_val = val_loss_sum / (val_samples.len().max(1) as f64);
        let ep_secs = ep_start.elapsed().as_secs_f64().max(0.001);
        let sps = (train_samples.len() as f64 / ep_secs) as u64;
        let is_best = avg_val < best_val_loss;
        if is_best {
            best_val_loss = avg_val;
            best_params.ft_weights.copy_from_slice(&params.ft_weights);
            best_params.ft_bias = params.ft_bias;
            best_params.out_stm = params.out_stm;
            best_params.out_ntm = params.out_ntm;
            best_params.out_bias = params.out_bias;
        }
        println!(
            "epoch {:>2}/{} | train_loss: {:.6} | val_loss: {:.6}{} | lr: {:.6} | {:.2}s ({} pos/s)",
            epoch + 1,
            cfg.epochs,
            avg_loss,
            avg_val,
            if is_best { " *" } else { "" },
            lr,
            ep_secs,
            sps
        );
    }

    let bytes = best_params.export_shnn_v1(&cfg.net_name);
    let validated = NnueNetwork::from_bytes(&bytes).expect("exported SHNN v1 net must validate");

    if let Some(parent) = cfg.out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).expect("create output directory");
        }
    }
    fs::write(&cfg.out_path, &bytes).expect("write .nnue file");
    println!(
        "DONE in {:.2}s: saved validated '{}' ({} B) to {}",
        train_start.elapsed().as_secs_f64(),
        validated.name,
        bytes.len(),
        cfg.out_path.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_network_validates_as_shnn_v1_and_reduces_loss() {
        let mut params = Params::new_kaiming(42);
        let mut adam = AdamWState::new();
        let mut grad = GradBuf::new();

        // Synthetic 2-piece sample: white pawn vs empty (positive eval + win)
        let mut pcs = [0u8; 16];
        pcs[0] = 0x05 | (0x08 << 4); // white king + black pawn? Just a valid nibble pair
        let sample = Sample {
            occ: (1u64 << 4) | (1u64 << 60),
            pcs,
            score_cp: 350,
            result: 2,
        };

        grad.zero();
        process_sample(&sample, &params, &mut grad, 0.5);
        let loss_before = grad.loss_sum;

        for _ in 0..25 {
            grad.zero();
            process_sample(&sample, &params, &mut grad, 0.5);
            adam.apply(&mut params, &grad, 1.0, 0.02, 0.0);
        }

        grad.zero();
        process_sample(&sample, &params, &mut grad, 0.5);
        let loss_after = grad.loss_sum;
        assert!(
            loss_after < loss_before,
            "expected training step to reduce loss ({loss_before} -> {loss_after})"
        );

        let bytes = params.export_shnn_v1("unit-test-net");
        let net =
            NnueNetwork::from_bytes(&bytes).expect("exported net must pass SHNN v1 validation");
        assert_eq!(net.name, "unit-test-net");
    }
}
