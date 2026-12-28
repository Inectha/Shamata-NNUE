# Shamata NNUE — Originality, Architecture & Training Lineage

This document records the verifiable provenance of **Shamata NNUE** for players, developers, **Chessprogramming Wiki**, **CCRL**, and **CEGT** testers.

## 1. Original Source Code

- **Language & License:** 100% original **Rust** (2021 edition), licensed under **GNU General Public License v3.0** (`LICENSE`).
- **Ancestry:** Successor to the author's own classical Hand-Crafted Evaluation (HCE) engine **Shamata Chess Engine** (`shamata-0.20.0.exe`, kept solely as a local Elo regression baseline).
- **Zero Derived Engines:** No search logic, evaluation terms, tables, or source files are copied from Stockfish, Lc0, Ethereal, Berserk, or any other third-party engine.
- **Zero External Neural Weights:** No third-party `.nnue`, `.pb.gz`, or Stockfish/Lc0-labeled datasets are embedded or bundled.

## 2. Verifiable Network Training Lineage

Every promoted network is generated and trained using the open scripts in this repository (`src/bin/datagen.rs`, `src/bin/train_nnue.rs`, `tools/train_gpu.py`) and measured via `fastchess` against prior baselines (`Docs/SPRT_LOG.md`, `Docs/BENCHMARKS.md`):

| Generation | Engine Release | Architecture (`Docs/NNUE_SPEC.md`) | Training Data | Key Validation |
| :--- | :---: | :--- | :--- | :--- |
| **`gen9_p26.nnue`** | `0.1.0` | `SHNN` v1 (`Chess768`, `(768 → 512)×2 → 1`, `SCReLU`) | Initial bootstrap from author's own HCE engine (`shamata-0.20.0.exe`) | `+52.5 ± 53.7 Elo` (`100g`) standalone vs `0.20.0` HCE |
| **`gen11_c768.nnue`** | `0.2.0` – `0.2.2` *(current embedded)* | `SHNN` v1 (`Chess768`, `(768 → 512)×2 → 1`, `SCReLU`) | `20.28M` homogeneous pure RL self-play positions (`10k` nodes) | **`+95.3 ± 29.1 Elo`** (`400g`, `LOS 100%`) vs `0.1.0`; **`+100.0 ± 45.1 Elo`** (`200g`, `LOS 100%`) vs `0.20.0` HCE |
| **`gen13_v2.nnue`** | `0.3.0` *(in progress)* | `SHNN` v2 (`HalfKAv2-hm`, `12` king buckets, `HL=768`, `8` output buckets, lazy Finny-tables) | Homogeneous pure RL self-play (`20k` nodes, fortress-safe adjudication) | Promotion gated on `>= 400g` `fastchess` (`LOS >= 99%`) vs `gen11_c768` |
| **`SHNN v3` (`L2`)** | `v1.0` *(planned)* | Compact `L2` + optional WDL-head (`Docs/NNUE_SPEC.md`) | Scaled pure RL dataset (`100M+`, incl. FRC mix from `gen14+`) | `STC → LTC (60+0.6)` SPRT + `0`-forfeit `40/4` precheck before CCRL/CEGT submission |

## 3. Reproducible Pipeline & Logs

- **Data Generation:** `src/bin/datagen.rs` (multi-threaded self-play using `tools/openings.epd` + `--random-plies`, writing 32-byte `BulletRecord` streams).
- **Training:** `tools/train_gpu.py` (PyTorch CUDA, vectorized decoding, block-wise validation split `block_size=2048`) and `src/bin/train_nnue.rs` (pure-Rust reference trainer).
- **Verification:** `tools/dev.ps1 -Action audit`, `Docs/NNUE_SPEC.md` (exact quantization & overflow-safe `(x * w) * x` `AVX2` proof), `Docs/BENCHMARKS.md` (32-FEN `bench 9 1`), and `Docs/SPRT_LOG.md`.

## 4. Companion Desktop Application

- **Shamata Chess Studio:** [`Inectha/Shamata-GUI`](https://github.com/Inectha/Shamata-GUI) (MIT License) bundles `shamata.exe` as an aggregate GPL-3.0 binary with source attribution and `SHAMATA_JSON` studio integration.
