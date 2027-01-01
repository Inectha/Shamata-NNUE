<p align="center">
  <img src="assets/shamata-nnue-logo.png" alt="Shamata NNUE Logo" width="108" />
</p>

<h1 align="center">Shamata NNUE</h1>

<p align="center">
  <strong>Dynamic, positional fighting chess · From-scratch Rust, self-taught NNUE · Human-aware &amp; explainable.</strong><br />
  Standalone UCI &amp; Chess960 chess engine with practical HumanGM play &amp; native Lichess bot.
</p>

<p align="center">
  <a href="https://github.com/Inectha/Shamata-NNUE/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Inectha/Shamata-NNUE/ci.yml?branch=main&style=flat-square&label=CI&labelColor=2C2824&color=4E7A5B&logo=github" alt="CI Status" /></a>
  <a href="https://github.com/Inectha/Shamata-NNUE/releases"><img src="https://img.shields.io/github/v/release/Inectha/Shamata-NNUE?include_prereleases&style=flat-square&label=Release&labelColor=2C2824&color=C99A5B" alt="Latest Release" /></a>
  <a href="https://github.com/Inectha/Shamata-NNUE/releases"><img src="https://img.shields.io/github/downloads/Inectha/Shamata-NNUE/total?style=flat-square&label=Downloads&labelColor=2C2824&color=8B6F47" alt="Total Downloads" /></a>
  <img src="https://img.shields.io/badge/Rust-2021%20Edition-8B6F47?style=flat-square&labelColor=2C2824&logo=rust&logoColor=FAF7F1" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/NNUE-gen13__v2%20%7C%2058.37M%20RL-C99A5B?style=flat-square&labelColor=2C2824" alt="NNUE gen13_v2 SHNN v2" />
  <img src="https://img.shields.io/badge/Protocol-UCI-4E7A5B?style=flat-square&labelColor=2C2824" alt="UCI Protocol" />
  <a href="https://lichess.org/@/ShamataBot"><img src="https://img.shields.io/badge/Lichess-ShamataBot-4E7A5B?style=flat-square&labelColor=2C2824&logo=lichess&logoColor=FAF7F1" alt="ShamataBot on Lichess" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0-2C2824?style=flat-square&labelColor=2C2824&color=8B6F47" alt="License: GPL-3.0" /></a>
</p>

<p align="center">
  <a href="https://inectha.github.io/Shamata-NNUE/">
    <img src="https://img.shields.io/badge/Product_Hub_%26_Highlight_Games-Open_Landing_Page-C99A5B?style=for-the-badge&labelColor=2C2824&logo=chessdotcom&logoColor=FAF7F1" alt="Open Shamata NNUE Product Hub &amp; Highlight Games" />
  </a>
</p>

---

**Shamata NNUE** is written from scratch in **Rust** (bootstrapped from our own classical HCE `0.20.0`, then 100% pure self-play RL from `gen11` onward — zero external engines or third-party weights).

> **Shamata stands on two clear pillars:**
> 1. **The Engine (`v1.1.0` — Mature):** `+50.74 ± 34.65 Elo` over `v1.0.0` (`200g 2+0.02`, `LOS 99.83%`), `2.121M nps` (6-core AVX2 + LLVM-PGO, **`1.39×`** vs scalar), `0` crashes/forfeits/illegal moves.
> 2. **Exploring Other Features (Active Work in Progress):** The human sparring, commentary, and GUI analysis layer (`HumanMode` / `SHAMATA_JSON v2` / **[Shamata Desktop Studio](https://github.com/Inectha/Shamata-GUI)**) is our **top priority after `v1.1.0`**.

- **For Players:** Download **[Shamata Desktop Studio](https://github.com/Inectha/Shamata-GUI)**, explore the **[interactive highlight games (`v1.1.0` Product Hub)](https://inectha.github.io/Shamata-NNUE/#highlights)**, or challenge **[`@ShamataBot`](https://lichess.org/@/ShamataBot) on Lichess** *(runs locally, not 24/7)*.
- **For Testers & Rating Lists:** Run with `HumanMode = false` (default) for pure deterministic tournament play. See **Verify It Yourself** below.

> *"Shamata is an interesting chess engine project written in Rust. The original Shamata engine combines classical chess search techniques with additional features designed for practical chess analysis. Its development includes a special human-oriented mode intended to provide information about the practical difficulty of positions and moves. The project also explores tools for chess commentary and broadcast analysis, making it an unusual addition to the computer chess landscape."*
> — [Chess Engines Diary — "A large pack of new chess engines (20 files)"](https://chessengines.blogspot.com/2026/12/a-large-pack-of-new-chess-engines-20_0126738624.html) (29 Dec 2026)

### Hardware Honesty, Elo & Fighting-Chess Character

- **One Home PC:** Every shard and training run comes from a single **6-core CPU + NVIDIA GTX 1660 SUPER**. The embedded 14.18 MB `gen13_v2` network was trained on **58.37M** pure-RL positions (`101.35M` total in-house corpus including `41.27M` archived `gen15` positions for an optional future `HL=1024` run). On this single GPU, `gen15_v2` (`81.08M`) gained `+13.0 Elo` at STC but slipped `-5.2 Elo` at LTC — honest capacity + pure-RL saturation on `HL=768`.
- **Credibility Over Endless Elo Chasing:** An endless Elo arms race was never our goal; independent **CEDR or CCRL** testing is welcome as credible verification of an original engine, while our main energy moves back to human-aware chess tools after `v1.1.0`.
- **Style on the Board:** Shamata evaluates **all phases via pure-RL NNUE** (8 material buckets + `damp_rule50` + optional Syzygy — not a hybrid HCE endgame). In the 24-game `3'+3"` match vs `Berserk 4.5.1` (`3339` CCRL ref — opponent reference only, not an official Shamata rating), it showed sharp, intuitive attacking middlegames and gritty defense (`8.0/24 = 33.33%`, `+5 =6 -13`, `-120.41 ± 70.21 Elo`, `24/24 normal`, `0` forfeits), while trailing by **`-5.97 ply`** in non-mate technical search depth (`-5.96 ply` move `45+`; raw incl. early mate stops: `-11.61 / -15.24 ply`).
- **Separate Live Lichess Archive (`v1.0.0`):** [`@ShamataBot vs BOT duchessAI`](https://lichess.org/yee5ZvFv) *(played earlier on `v1.0.0`, `10T`, `1024 MB Hash`, Polyglot + Syzygy, `Objective` mode — kept separate from `v1.1.0` benchmarks)*.

It runs two complementary modes on top of a single high-speed search core:

1. **Pure NNUE Tournament Mode (`HumanMode = false`):** Maximum playing strength with Plain Magic Bitboards, Principal Variation Search (PVS), Lazy SMP, 4-bucket cache-line Transposition Table, Fractional LMR (`LMR_SCALE = 1024`), Multi-Table 16K Correction History, lazy ply-indexed NNUE accumulators with AVX2 `SCReLU` inference, Polyglot opening books, 3/4/5-piece Syzygy tablebases, and full **`UCI_Chess960` (Freestyle Chess)** support.
2. **Practical HumanGM & Broadcast Mode (`HumanMode = true`):** Full-strength practical move selection (`DynamicContempt`, Swindle resistance with draw-rescue guard, Clock-Shark pressure, style-weighted Polyglot repertoires) and human-calibrated `ObjWDL` / `HumanWDL` odds for sparring (`800–3000` Elo via `UCI_LimitStrength`), broadcast overlays (`SHAMATA_JSON`), and live Lichess bot play (`shamata_lichess`).

---

## Downloads & Quick Start

Pre-built binaries are published automatically on the **[Releases](https://github.com/Inectha/Shamata-NNUE/releases)** page for both **Release Candidates (`-rc.N`)** and **stable releases**:

| Package | Target CPU | Best For |
| :--- | :--- | :--- |
| **`Shamata-NNUE-<ver>-Windows-x64-avx2.zip`** | `x86-64-v3` (AVX2, BMI2, FMA, POPCNT) | Most modern Windows PCs (recommended default) |
| **`Shamata-NNUE-<ver>-Windows-x64-avx512.zip`** | `x86-64-v4` (AVX-512BW) | Zen 4 / Ice Lake+ high-end desktops |
| **`Shamata-NNUE-<ver>-Windows-x64-v2.zip`** | `x86-64-v2` (SSE4.1) | Older Windows laptops & compatibility |
| **`Shamata-NNUE-<ver>-Linux-x64-{v2,avx2,avx512}.tar.gz`** | `x86-64` Linux tiers | Linux GUIs, CCRL, OpenBench & Lichess bots |
| **`Shamata-NNUE-<ver>-Linux-arm64-neon.tar.gz`** | `ARM64 NEON` | ARM servers, SBCs & Raspberry Pi 4+ |
| **`Shamata-NNUE-<ver>-macOS-arm64-neon.tar.gz`** | `Apple Silicon NEON` | Apple M1 / M2 / M3 / M4 Macs |
| **`SHA256SUMS.txt` & `sbom.spdx.json`** | All packages | Checksum & SPDX supply-chain verification |

*Not sure which Windows package to pick? Choose **`avx2`** for almost any PC from the last 10 years, or the portable **`Windows-x64-v2`** build for older hardware.*

### Installing in a Chess GUI

1. Download and extract the archive matching your OS/CPU.
2. Open your UCI chess GUI (**[Shamata](https://github.com/Inectha/Shamata-GUI)**, **En Croissant**, **Arena**, **Lucas Chess**, **ChessBase**, or **Cute Chess**).
3. Add **`shamata.exe`** (or `./shamata` on Linux) as a UCI engine.
4. By default `EvalFile = <embedded>` uses the compile-time embedded **`gen13_v2.nnue`** (`58.37M` multi-gen RL dataset, `SHNN` v2 `HalfKAv2-hm`) network, so the engine plays at full strength immediately out of the box with no external files required. Point `EvalFile` to any compatible `SHNN` v1/v2 `.nnue` network to experiment with alternate nets.
5. *(Optional)* Enable `OwnBook = true` with `BookFile` pointing to a Polyglot `.bin` book, and point `SyzygyPath` to your 3/4/5-piece `.rtbw`/`.rtbz` tablebase directory.

> **New in [Shamata Desktop Studio v3.3.0](https://github.com/Inectha/Shamata-GUI/releases/latest) — Built-In Engine Testing & Tournament Studio:**
> Run **1v1 (Pentanomial SPRT)**, **Gauntlet**, or **Round-Robin** tournaments directly in the GUI with **CEDR (`3'+3"`, `3'+1"`)**, **CCRL (`40/4`, `40/15`, `40/40`)**, **FIDE multi-stage**, and **Custom** clocks, paired **Polyglot `.bin` books** (selectable in-tab) or **EPD/PGN suites**, equalized `Threads 1–32` & `Hash 32–8192 MB`, `Clear Hash` / `Ponder` / Draw & Resign adjudication, live **`N×N` CED-style crosstables with Bradley-Terry ΔElo**, and 1-click **Copy CED Markdown**, `.PGN`, and pure-white `.PDF` reports — all alongside live **Move Story** analysis.

---

## 100% Original &amp; Reproducible

Every line of Rust search code, self-play data generation (`gen1 → gen13_v2`), and NNUE training script in **Shamata NNUE** is 100% original work — zero copied engines and zero third-party neural-network weights. The full pipeline (`datagen`, `train_nnue`, `tools/train_gpu.py`) and benchmark/SPRT logs live in this repository for full transparency and future CCRL/CEGT verification (see [`Docs/ORIGINALITY.md`](Docs/ORIGINALITY.md)).

---

## NNUE Architecture (`SHNN` v2, with v1 Backwards-Compatibility)

Shamata NNUE implements a clean, documented binary contract between training and Rust inference (see [`Docs/NNUE_SPEC.md`](Docs/NNUE_SPEC.md)):

| Component | Specification |
| :--- | :--- |
| **Format** | `"SHNN"` v2 binary (`64`-byte header + `14,181,968` B total, `64`-byte aligned; `SHNN` v1 remains supported via `EvalFile`) |
| **Architecture (`ARCH_ID = 2`)** | `HalfKAv2-hm` (`12` horizontally mirrored king buckets, `9,216 → 768 × 2 → 8` output buckets, dual fused factorizers) |
| **Activation** | `SCReLU` (clipped squared ReLU) |
| **Quantization** | `QA = 255`, `QB = 64`, `OUT_WEIGHT_MAX = 127`, `EVAL_SCALE = 400` |
| **Incremental Updates** | Ply-indexed `AccumulatorStackV2` inside `Searcher` with lazy `DirtyPiece` updates & 48-slot `FinnyEntry` caches (zero NNUE state in `Board`) |
| **Inference Backends** | Overflow-proof **`SSE4.1`**, **`AVX2`**, **`AVX-512BW`** (opt-in), **`ARM64 NEON`** &amp; bit-identical **Scalar** fallback (`--features scalar-nnue`; **`1.39×`** with `v1.1.0` AVX2 + LLVM-PGO on 6-core) |
| **Training Pipeline** | Multi-threaded Rust `datagen` + GPU trainer (`tools/train_gpu.py --arch v2`) and pure-Rust `train_nnue` reference |

---

## Verified Strength & Benchmarks

### `fastchess` Match & SPRT Highlights

All matches are recorded in [`Docs/SPRT_LOG.md`](Docs/SPRT_LOG.md). Key milestones:

| Version / Patch | Opponent | TC | Games | Elo (±) | LLR / LOS | Result |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| `0.1.0-fase1b` (`bootstrap`) | `shamata-0.20.0.exe` (HCE) | `2+0.02` | 10 | `-511.5` | — | Smoke Pass (infra verified) |
| `gen9_p26` (`Chess768`) | `shamata-0.20.0.exe` (HCE) | `2+0.02` | 100 | **`+59.6`** | `LOS 96.4%` | **Gate B Pass** |
| `0.1.0-d1` (`gen9_p26` + D1) | `shamata-0.20.0.exe` (HCE) | `2+0.02` | 914 | **`+37.8 ± 19.1`** | `LLR +2.95` (`100%`) | **SPRT H1 Pass** |
| `0.1.0-f3.2` (`MultiTableCorrHist16K`) | `f3.1-base` (`gen9_p26`) | `2+0.02` | 3000 | **`+9.3 ± 9.4`** | `LLR +1.81` (`97.4%`) | **Accepted (`-12.1%` nodes)** |
| `0.1.0-f3.4` (`FractionalLmr1024`) | `f3.2-base` (`gen9_p26`) | `2+0.02` | 1300 | **`+24.9 ± 14.4`** | `LLR +2.98` (`99.97%`) | **SPRT H1 Pass (`-8.5%` nodes)** |
| **`0.1.0-fase3-base` (`gen9_p26`)** | **`shamata-0.20.0.exe` (HCE)** | **`2+0.02`** | **200** | **`+90.6 ± 40.3`** | **`LOS 100.0%`** | **`62.75%` score vs classical HCE** |
| `0.1.0-fase4` (`HumanGM` vs `Objective`) | `Objective` (`gen9_p26`) | `5+0.05` | 400 | `-1.7 ± 23.8` | — | **HumanGM parity** (`4` vs `6` `≥200 cp` blunders) |
| `0.1.0-rc.1-f5b` (`Shamata-4T`) | `Shamata-1T` (`gen9_p26`) | `3+0.03` | 40 | **`+202.6 ± 108.5`** | `LOS 100.0%` | **Lazy SMP scaling** (`76.25%`, `Hash=64`) |
| **`0.1.0` (`<embedded>` standalone)** | **`shamata-0.20.0.exe` (HCE)** | **`2+0.02`** | **100** | **`+52.5 ± 53.7`** | **`LOS 97.5%`** | **Standalone GA verified** (no `EvalFile`) |
| **`0.2.0` (`<embedded>` `gen11_c768`)** | **`0.1.0` (`gen9_p26`)** | **`2+0.02`** | **400** | **`+95.3 ± 29.1`** | **`LOS 100.0%`** | **`0.2.0` Gate 1 Pass (`63.38%`)** |
| **`0.2.0` (`<embedded>` `gen11_c768`)** | **`shamata-0.20.0.exe` (HCE)** | **`2+0.02`** | **200** | **`+100.0 ± 45.1`** | **`LOS 100.0%`** | **`0.2.0` Gate 2 Pass (`64.00%`)** |
| **`0.2.0-4T` (`<embedded>` `gen11_c768`)** | **`0.2.0-1T`** | **`3+0.03`** | **40** | **`+214.9 ± 87.2`** | **`LOS 100.0%`** | **Lazy SMP `77.50%` (`Hash=64`)** |
| **`0.2.2-qs` (`qsearch` draw + `qply>=8`)** | **`0.2.1`** | **`2+0.02`** | **400** | **`+6.95 ± 24.23`** | **`LOS 71.3%`** | **Patch 2 Pass (`51.00%`)** |
| **`0.2.2-ext` (`in_check` + `double_ext<6`)** | **`0.2.2-qs`** | **`2+0.02`** | **400** | **`+5.21 ± 24.94`** | **`LOS 65.9%`** | **Patch 3 Pass (`IODSb5R3 d=7→12`)** |
| **`0.3.0-fase2` (`<embedded>` `gen13_v2`)** | **`0.2.2-base` (`gen11_c768`)** | **`2+0.02`** | **600** | **`+36.03 ± 23.75`** | **`LOS 99.86%`** | **Fase 2 Pass (`55.17%`, `-19.9%` nodes)** |
| **`0.3.0-4T` (`<embedded>` `gen13_v2`)** | **`0.3.0-1T`** | **`3+0.03`** | **40** | **`+240.82 ± 111.15`** | **`LOS 100.0%`** | **Lazy SMP `80.00%` (`Hash=64`)** |
| **`0.3.0` (`<embedded>` `gen13_v2`)** | **`shamata-0.20.0.exe` (HCE)** | **`2+0.02`** | **200** | **`+126.97 ± 41.89`** | **`LOS 100.0%`** | **Standalone GA HCE (`67.50%`)** |
| **`0.3.0` (`2C`, `Hash=32`)** | **`0.2.1` (`gen11_c768`)** | **`5+0.05`** | **200** | **`+27.85 ± 36.64`** | **`LOS 93.4%`** | **LTC Blitz (`54.00%`, `2+0.02` `800g` `2C`: `+14.8`)** |
| **`0.3.0-w4.4` (`damp_rule50`)** | **`0.3.0-v2-base`** | **`2+0.02`** | **1000** | **`+10.08 ± 16.44`** | **`LLR +0.68` (`88.55%`)** | **Wave 4 Kept (`0%` node bloat)** |
| `0.3.0-HumanGM` (`Balanced`) | `0.3.0-Objective` | `5+0.05` | 400 | `-13.03 ± 26.46` | `LOS 16.6%` | **Fase 4.2 Pass** (zero collapse) |
| **`1.0.0-p3-spsa-v1`** (OOS STC) | `PreSPSA` (`1.0.0-p1`) | `2+0.02` | 200 | **`+31.35 ± 37.50`** | **`LOS 95.1%`** | **SPSA STC Pass (`-15.7%` nodes)** |
| **`1.0.0-p3-spsa-v1`** (OOS `60+0.6`) | `PreSPSA` (`1.0.0-p1`) | `60+0.6` | 16 | **`+65.92 ± 116.56`** | **`LOS 88.2%`** | **SPSA LTC Pass (`10+0.1`: `+6.95`)** |
| **`1.0.0`** (CCRL `40/15` std) | `0.5.0` | `40/15` | 40 | **`+98.07 ± 79.77`** | **`LOS 99.5%`** | **CCRL Precheck (`0` forfeits/illegal)** |
| **`1.0.0`** (CCRL `40/15` FRC) | `0.5.0` | `40/15` | 20 | **`+126.97 ± 85.04`** | **`LOS 100.0%`** | **Undefeated FRC (`+7 =13 -0`)** |
| **`1.0.0`** (CCRL `40/4` HCE) | `shamata-0.20.0.exe` | `40/240` | 2 | **`2.0 / 2.0`** | **`100%`** | **Authentic `40/4` (`0` forfeits)** |
| **`1.1.0` (`E2.1` PGO)** | **`1.0.0` GA** | `2+0.02` | 200 | **`+50.74 ± 34.65`** | **`LOS 99.83%`** | **H2H Pass (`200/200 normal`, `0` `d=1 +M>=2`)** |
| **`1.1.0` (`E2.2` `40/15`)** | `1.0.0` GA | `40/15` | 40 | **`+52.51 ± 71.14`** | **`LOS 93.20%`** | **TC Stability Pass (`40/40 normal`)** |
| **`1.1.0-4T`** (`Hash=64`) | `1.1.0-1T` | `3+0.03` | 40 | **`+190.85 ± 65.54`** | **`LOS 100.0%`** | **Lazy SMP `75.00%` (`+23 =14 -3`)** |
| **`1.1.0` (`3'+3"` CEDR)** | `Berserk 4.5.1` (`3339` CCRL ref) | `180+3` | 24 | **`-120.41 ± 70.21`** | `LOS 0.01%` | **`8.0/24` (`24/24 normal`, `0` forfeits; non-mate gap `-5.97 ply`)** |

### Verify It Yourself

```powershell
# Reproducible v1.1.0 node signature (exact 1,565,385 nodes on depth 9)
.\shamata.exe bench 9 1

# Verify UCI handshake, capabilities banner & Clear Hash
"uci`nisready`nquit" | .\shamata.exe
```

### Canonical 32-FEN Benchmark (`bench 9 1`, Release Build)

Full history in [`Docs/BENCHMARKS.md`](Docs/BENCHMARKS.md):

| Version / Patch | Eval | Nodes (Signature) | Time (ms) | NPS | Notes |
| :--- | :--- | :---: | :---: | :---: | :--- |
| `0.1.0-fase1b` | `bootstrap.nnue` (Scalar) | `4,952,705` | — | `1,970,049` | `1.00×` scalar baseline |
| `0.1.0-fase1b` | `bootstrap.nnue` (AVX2) | `4,952,705` | `2,120` | `2,336,181` | `1.19×` speedup, bit-identical |
| `0.1.0-d1-gen9` | `gen9_p26.nnue` (AVX2) | `3,165,408` | `1,470` | `2,153,338` | `ARCH_ID = 1` + D1 search tuning |
| `0.1.0-fase4` | `gen9_p26.nnue` (AVX2) | `2,910,193` | `1,383` | `2,104,261` | `corr16k` + `lmr1024` + NNUE WDL |
| **`0.1.0` (GA)** | **`<embedded>` `gen9_p26.nnue` (AVX2)** | **`2,910,193`** | **`1,320`** | **`2,204,691`** | **Standalone release binary (`release/shamata-0.1.0.exe`)** |
| **`0.2.0` (GA)** | **`<embedded>` `gen11_c768.nnue` (AVX2)** | **`2,418,143`** | **`1,151`** | **`2,100,906`** | **`-16.9%` nodes vs `0.1.0`, `69/69` tests** |
| **`0.2.1`** | **`<embedded>` `gen11_c768.nnue` (AVX2)** | **`2,418,143`** | **`1,082`** | **`2,234,882`** | **Zero `Objective` node regression, `81/81` tests (default + `lichess`)** |
| **`0.2.2`** | **`<embedded>` `gen11_c768.nnue` (AVX2)** | **`2,455,541`** | **`1,157`** | **`2,122,334`** | **TT duplicate-skip + `qsearch`/`pvs` ext caps, `84/84` tests (default + `lichess`)** |
| **`0.3.0`** | **`<embedded>` `gen13_v2.nnue` (AVX2)** | **`1,966,376`** | **`1,126`** | **`1,746,337`** | **`SHNN` v2 (`-19.9%` nodes), `damp_rule50`, Material-WDL, `SHAMATA_JSON 2.0`, `1.26×` vs scalar, `88/88` tests** |
| **`0.5.0`** | **`<embedded>` `gen13_v2.nnue` (AVX2)** | **`1,966,376`** | **`1,162`** | **`1,692,234`** | **`DynamicContempt`, `Swindle`, Clock-Shark, `BookPersonality`, `UCI_Chess960`, `107/107` tests** |
| **`1.0.0`** | **`<embedded>` `gen13_v2.nnue` (AVX2)** | **`1,656,929`** | **`1,189`** | **`1,393,548`** | **Multi-arch SIMD + SPSA (`-15.7%` nodes, idle `963 ms`/`1.72M`), `1.36×` vs scalar (`1,023k`), `bench 11 4` `3.95M nps`, `SHNN v3` runtime + streaming trainer** |
| **`1.1.0` (GA)** | **`<embedded>` `gen13_v2.nnue` (AVX2 + LLVM-PGO)** | **`1,565,385`** | **`738`** | **`2,121,117`** | **6-core median (`+22.3%` vs `1.0.0-base`), `1.39×` vs scalar (`1,527k`), `bench 11 4` `7.28M nps` (`+84.6%`)** |

---

## UCI Options

| Option | Type | Default | Range / Values | Description |
| :--- | :---: | :---: | :---: | :--- |
| `Hash` | `spin` | `64` | `1 – 16384` | Transposition table size in MB |
| `Clear Hash` | `button` | — | — | Clear the transposition table immediately |
| `Threads` | `spin` | `1` | `1 – 64` | Lazy SMP search threads |
| `MultiPV` | `spin` | `1` | `1 – 10` | Number of principal variations |
| `Ponder` | `check` | `true` | `true / false` | Enable pondering support |
| `EvalFile` | `string` | `<embedded>` | Path or `<embedded>` | External `.nnue` network file (`SHNN` v1/v2/v3) |
| `OwnBook` | `check` | `false` | `true / false` | Use Polyglot opening book |
| `BookFile` | `string` | `books/gm2001.bin` | File path | Path to Polyglot `.bin` book |
| `SyzygyPath` | `string` | `syzygy` | Directory path | Path to 3/4/5-piece Syzygy tablebases |
| `TelemetryLog` | `string` | `<empty>` | Path or `<empty>` | Optional log path (keep `<empty>` for lock-free SPRT) |
| `UCI_ShowWDL` | `check` | `false` | `true / false` | Emit NNUE-calibrated `wdl` in UCI `info` |
| `UCI_LimitStrength` | `check` | `false` | `true / false` | Enable Elo limiting (`UCI_Elo`) |
| `UCI_Elo` | `spin` | `2000` | `800 – 3400` | Target playing strength when limited |
| `HumanMode` | `check` | `false` | `true / false` | Enable practical GM tie-breaks & human odds |
| `BroadcastJson` | `check` | `false` | `true / false` | Emit structured `SHAMATA_JSON` telemetry packets |
| `Style` | `combo` | `Balanced` | `Balanced`, `Attack`, `Defense`, `Practical` | Playing style bias in `HumanMode` |
| `SparringFocus` | `combo` | `Normal` | `Normal`, `TestDefense`, `TestEndgame`, `TestTactics` | Targeted sparring mode |
| `TimePressure` | `spin` | `0` | `0 – 100` | `0` = automatic clock mapping from `wtime`/`btime` |
| `DynamicContempt` | `spin` | `0` | `-100 – 100` | Practical contempt bias in `HumanMode` (`0` in Objective mode) |
| `HumanPacing` | `check` | `false` | `true / false` | Natural human-like pacing delay during casual/sparring play |
| `MoveOverhead` | `spin` | `30` | `0 – 5000` | Safety time buffer in milliseconds (alias: `Move Overhead`) |
| `UCI_Chess960` | `check` | `false` | `true / false` | Enable Chess960 / Freestyle Chess castling (`K×R` wire format) |

---

## Native Lichess Bot (`shamata_lichess`)

**Play live & track ratings:** Challenge **[`@ShamataBot` on Lichess](https://lichess.org/@/ShamataBot)** when online, or browse its rated BOT games and rating curve anytime. *(The bot runs interactively from local hardware, so it isn't online 24/7.)*

Shamata NNUE includes an optional native Lichess Bot binary built with `--features lichess`. It supports automatic mode switching (`HumanGM` vs humans, `Objective` vs `BOT` accounts), local + cloud 7-piece Syzygy tablebases, and persistent JSONL telemetry.

```powershell
# 1. Set your Lichess API token (never commit it!)
$env:LICHESS_TOKEN = "<your-lichess-bot-token>"

# 2. Build & run using lichess.toml
cargo run --release --features lichess --bin shamata_lichess
```

For persistent local configuration, create an untracked `lichess.local.toml` next to [`lichess.toml`](lichess.toml) containing `token = "<your-token>"`.

---

## Building from Source

### Prerequisites
- Rust stable toolchain (`rustup` / `cargo`, 2021 edition)

### Common Builds

```powershell
# Optimized native build (uses .cargo/config.toml target-cpu=native)
cargo build --release

# Portable x86-64 build (runs on any x64 CPU)
$env:RUSTFLAGS = "-C target-cpu=x86-64"
cargo build --release

# Portable AVX2 / BMI2 build (x86-64-v3)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release

# Scalar reference NNUE build (no AVX2)
cargo build --release --features scalar-nnue

# Build with native Lichess Bot binary
cargo build --release --features lichess
```

### Quality Gate & Benchmarks

```powershell
# Full audit: fmt, clippy -D warnings, tests, release build, UCI handshake & 32-FEN bench
powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action audit

# Run a fastchess SPRT test (requires fastchess & openings book)
powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action sprt -Concurrency 4 -EvalFile nets\gen13_v2.nnue
```

---

## Releases & Release Candidates (Automatic CI/CD)

Every push, pull request, version bump, and release tag is automated with GitHub Actions:

- **Continuous Integration ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)):** Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `lichess` feature checks, release build, UCI handshake, and `bench 9 1` on every push & PR.
- **Automatic Build on Version Bump ([`.github/workflows/release.yml`](.github/workflows/release.yml)):**
  - Whenever `Cargo.toml`'s `version` changes on `main`, a full multi-platform release build runs automatically and uploads distributable artifacts (and creates/updates a matching pre-release or release for that version!).
  - Pushing a SemVer tag matching `v*` triggers the full release pipeline:
    - **`v1.0.1-rc.1`**, **`v1.1.0-beta.1`**, **`v1.1.0-alpha.1`** → published as a **GitHub Pre-release (Release Candidate)**
    - **`v1.0.0`**, **`v1.0.1`** → published as a **Latest Stable GitHub Release**
  - Builds **Windows x64 (`v2` / `avx2` / `avx512`)**, **Linux (`x64` / `arm64-neon`)**, and **macOS (`arm64-neon`)**, generates **`SHA256SUMS.txt`** + **`sbom.spdx.json`**, and writes automatic release notes.
- **Shamata App Auto-Sync ([`.github/workflows/notify-shamata-app.yml`](.github/workflows/notify-shamata-app.yml)):** Dispatches `repository_dispatch` (`engine-updated`) to [`Inectha/Shamata-GUI`](https://github.com/Inectha/Shamata-GUI) on every `v*` tag push (requires `SHAMATA_APP_DISPATCH_TOKEN` secret with `repo` scope).

### Bumping a Version Locally

Use the included helper script:

```powershell
# Create a Release Candidate bump (updates Cargo.toml, verifies Cargo.lock, commits & tags)
powershell -ExecutionPolicy Bypass -File .\tools\bump_version.ps1 -Version 1.0.1-rc.1

# Or promote to a stable release and push immediately
powershell -ExecutionPolicy Bypass -File .\tools\bump_version.ps1 -Version 1.0.1 -Push
```

---

## Repository Structure

```text
Shamata-NNUE/
├── assets/                 # Logo emblem & Windows application icon (.ico)
├── nets/
│   ├── gen13_v2.nnue       # Compile-time embedded default network (SHNN v2, 58.37M RL)
│   ├── gen11_c768.nnue     # Previous 0.2.x reference network
│   ├── gen9_p26.nnue       # Previous 0.1.0 reference network
│   └── bootstrap.nnue      # Deterministic reference bootstrap network
├── src/
│   ├── nnue/               # Accumulator stack, SHNN v1/v2/v3 loader, AVX2/AVX-512/NEON/scalar SIMD
│   ├── bin/                # datagen, train_nnue, export_lichess, shamata_lichess
│   ├── search.rs           # PVS, Lazy SMP, LMR, CorrHist, pruning
│   ├── movegen.rs          # Plain Magic Bitboards & legal move generation
│   ├── human.rs            # HumanGM risk evaluation, WDL & SHAMATA_JSON
│   └── uci.rs              # UCI protocol handler
├── tools/
│   ├── dev.ps1             # Local audit, test, bench & fastchess runner
│   ├── bump_version.ps1    # SemVer / RC version bump & tag automation
│   └── train_gpu.py        # GPU NNUE trainer
└── Docs/                   # Living source-of-truth documentation
```

### Living Documentation

- [`Docs/CONCEPT.md`](Docs/CONCEPT.md) — Concept, architecture, and vision compass
- [`Docs/ROADMAP.md`](Docs/ROADMAP.md) — Phase progress and exit criteria
- [`Docs/NNUE_SPEC.md`](Docs/NNUE_SPEC.md) — `SHNN` v1/v2/v3 binary format & quantization contract
- [`Docs/BENCHMARKS.md`](Docs/BENCHMARKS.md) — Canonical 32-FEN `bench 9 1` history
- [`Docs/SPRT_LOG.md`](Docs/SPRT_LOG.md) — Complete `fastchess` match & SPRT log
- [`Docs/DEV_LOG.md`](Docs/DEV_LOG.md) — Chronological engineering decisions
- [`Docs/ORIGINALITY.md`](Docs/ORIGINALITY.md) — `100%` originality & pure-RL training lineage dossier (CCRL/CEGT)
- [`Docs/index.html`](Docs/index.html) — GitHub Pages product hub (*10-sec Tryout → 60-sec Install*)
- [`CHANGELOG.md`](CHANGELOG.md) — Versioned release notes

---

## Contributing & License

Contributions following atomic-patch discipline are welcome! Please read [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`SECURITY.md`](SECURITY.md) before opening a pull request.

Licensed under the **GNU General Public License v3.0** — see [`LICENSE`](LICENSE) for details.
