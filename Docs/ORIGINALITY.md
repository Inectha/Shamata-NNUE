# Shamata NNUE — Originality, Architecture & Training Lineage (`v1.1.0`)

This document serves as the formal **originality and provenance dossier** for CCRL, CEGT, Chessprogramming Wiki, and independent reviewers verifying **Shamata NNUE `v1.1.0`**.

## 1. Engine Originality Statement

- **Author & Maintainer:** Shamata Project (`Inectha`)
- **Language:** 100% original Rust (`edition = "2021"`, `lto = "fat"`, `panic = "abort"`)
- **License:** GNU General Public License v3.0 only (`GPL-3.0-only`)
- **Original Components:**
  - `src/bitboard.rs`, `src/attacks.rs`: Flat cache-resident magic bitboard attack tables (`Box<MagicTables>`).
  - `src/board.rs`, `src/movegen.rs`: Full standard chess and `UCI_Chess960` / Freestyle Chess (`960/960` Scharnagl roundtrip, Shredder/X-FEN, `K×R` castling encoding, incremental Zobrist & game phase).
  - `src/search.rs`, `src/tt.rs`, `src/see.rs`: Lock-free atomic transposition table with `T0` prefetch, PVS with fractional LMR (`1024`-scale), `MultiTableCorrHist16K`, `damp_rule50` (`halfmove >= 24`, max `25%`), singular/double extensions, SEE-filtered ProbCut, Lazy SMP persistent worker pool, and zero-cost opt-in SPSA tuning (`--features spsa`).
  - `src/nnue/*`: Original `SHNN` v1 (`Chess768`), v2 (`HalfKAv2-hm`), and v3 (`HalfKAv2-hm` + residual `L2(768→16→1)` + root-only `WDL(3)` & `Sharpness(1)` heads) inference with bit-identical `Scalar`, `SSE4.1`, `AVX2`, `AVX-512BW`, and `ARM64 NEON` kernels (`OnceLock` runtime dispatch, SoA lazy `Finny` accumulator stack with `net_id` invalidation).
  - `src/human.rs`, `src/book.rs`: Stateless post-search practical/sparring layer (`HumanMode`, calibrated material-dependent `ObjWDL`/`HumanWDL`, `DynamicContempt`, `Swindle`, Clock-Shark, `BookPersonality`, `Eval-Jitter`, `DiscoveryDepth`, `HumanPacing`, counterfactual `piece_eval`, and open `SHAMATA_JSON v2` stream).
  - `src/bin/datagen.rs`, `tools/train_gpu.py`, `tools/spsa_tune.py`: Complete self-contained self-play data generator, PyTorch GPU streaming trainer (`np.memmap`, block-wise validation split, `.manifest.json`), and paired-opening SPSA tuner.
- **External Dependencies (standard libraries only):**
  - `shakmaty` (`0.30`) & `shakmaty-syzygy` (`0.28`) for Syzygy endgame tablebase probing.
  - Optional `--features lichess`: `ureq`, `native-tls`, `serde`, `serde_json`, `toml` for the headless Lichess bot binary (`shamata_lichess`).
  - **Zero** code derived from Stockfish, Lc0, Komodo, Ethereal, or any other chess engine.

## 2. Pure Reinforcement-Learning Training Lineage

Shamata NNUE follows a transparent, self-contained progression from its original handcrafted evaluation (`shamata-0.20.0.exe`, HCE) to pure self-play RL NNUE:

| Generation | Architecture | Data Source & Scale | Labels | Key Validation |
|------------|--------------|---------------------|--------|----------------|
| `0.20.0` (baseline) | Classical HCE | Hand-tuned heuristics | — | Baseline reference (`0 Elo`) |
| `gen1–gen4` (`0.1.0-alpha`) | `SHNN v1` (`Chess768`) | Early self-play (`0.3M → 2.99M`) | Self-play | Infra & pipeline bring-up |
| `gen9_p26` (`0.1.0` GA) | `SHNN v1` (`768→512×2→1`) | `3.81M` Shamata HCE-teacher (`0.20.0`) | Shamata HCE | **`+90.6 ± 40.3 Elo`** vs `0.20.0` (`200g`) |
| `gen11_c768` (`0.2.0` GA) | `SHNN v1` (`768→512×2→1`) | `20.28M` pure RL (`gen11_s1..s4`) | 100% Shamata RL | **`+68.6 ± 39.3 Elo`** vs `gen9_p26`, **`+100.0 Elo`** vs `0.20.0` |
| **`gen13_v2` (`0.3.0 → 1.1.0` embedded)** | **`SHNN v2` (`HalfKAv2-hm`, `12` kb, `HL=768`, `8` ob)** | **`58.37M` pure RL (`gen11` `20.28M` + `gen13` `38.09M`, `--nodes 20000`)** | **100% Shamata RL (`wdl=0.00`)** | **`+36.0 ± 23.8 Elo`** (`600g`, `LOS 99.86%`) vs `gen11_c768`, **`+127.0 ± 41.9 Elo`** vs `0.20.0` |
| `gen14_frc` + `gen14_v3` (tested, not promoted) | `SHNN v3` (`HalfKAv2-hm` + `L2(16)` + aux heads) | `60.08M` pure RL (`+1.71M` `0.5.0` w/ `28.1%` Chess960) | 100% Shamata RL | Honest rejection (`-61.4 Elo` std, `-56.1 Elo` FRC); `SHNN v3` runtime + trainer ready for `150M–250M+` |
| `gen15` + `gen15_v2` (archived, not active in `v1.1.0`) | `SHNN v2` (`HalfKAv2-hm`, `HL=768`) | **`101.35M` total pure RL (`+41.27M` `gen15` @ `12k` nodes, `--max-score 1200`, `12.50%` Chess960, `1.97%` `hm>=24`)** | 100% Shamata RL (`WSD/SWA`, `wdl 0.00→0.05`) | Trained on `81.08M` (`gen13 + gen14_frc + gen15`); STC `+13.03 Elo` (`400g`), LTC `-5.21 Elo` (`200g`) → `gen13_v2` (`58.37M`) retained `<embedded>`; `gen15` archived locally on `C:\ShamataData\gen15\` for optional `v1.2.0` (`SHNN v2p HL=1024`) |

- **Hardware Context:** Every dataset shard and GPU training run (`gen1 → gen15`) was executed on a **single home PC** (`6-core CPU + NVIDIA GTX 1660 SUPER`).
- **No External Teachers:** After the internal bootstrap from Shamata's own classical HCE engine (`0.20.0`), all generations from `gen11` onward (`101.35M` total positions) are **100% Shamata pure self-play RL**. At no point in the `gen1 → gen15` lineage were Stockfish, Lc0, Komodo, or any external engine evaluations or games used to label training positions.
- **No External Networks:** Every weight in `nets/gen13_v2.nnue` (`14,181,968` bytes) was initialized and trained inside this repository using `tools/train_gpu.py`.
- **No Git LFS Dependency:** `nets/gen13_v2.nnue` is tracked with its SHA-256 sidecar (`nets/gen13_v2.nnue.sha256`) and provenance manifest (`nets/gen13_v2.nnue.manifest.json`), verified by `tools/verify_or_fetch_net.{ps1,sh}`.

## 3. Reproducibility & Verification Commands

```bash
# Verify embedded network SHA-256 integrity
./tools/verify_or_fetch_net.sh nets/gen13_v2.nnue nets/gen13_v2.nnue.sha256

# Verify deterministic 32-FEN node signature across SIMD and scalar backends
./shamata bench 9 1
cargo test --release --features scalar-nnue --lib

# Verify UCI handshake, capabilities banner, and Chess960 mode
printf "uci\nisready\nquit\n" | ./shamata
```
