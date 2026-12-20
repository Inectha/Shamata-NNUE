# Changelog

All notable changes to **Shamata NNUE** are documented in this file.
This project follows [Semantic Versioning](https://semver.org/) and uses **Release Candidates** (`-rc.N`) before promoting stable releases.

## [0.2.1] - 2026-12-20

### WDL Calibration, `HumanGM` Blitz Recovery & Reliability
- **`gen11_c768` Empirical WDL Recalibration (`src/human.rs`):** Recalibrated `compute_objective_wdl` from `gen9_p26` `(a=200.0, b=105.0)` to `(a=262.0, b=199.0)` on `58,089` `ply < 140` (`71,540` total) `depth >= 9` self-play samples (binned RMSE `0.1254 -> 0.0344`) and re-anchored `compute_human_wdl` to `(262.0, 210.0)` with strict monotonicity and clamp invariants.
- **`HumanGM` Blitz Recovery (`src/human.rs`):** Tightened blitz `adjust_limits` thresholds (`<200 ms` -> `MultiPV=1`, `<750 ms` -> `MultiPV=2` when `!broadcast_json`), added `<8`-ply `Balanced` GM swap guard, tightened `volatility_cp`/`opp_only_move_gap` selectivity, and capped fast blitz `probe_move_risk` budgets at `2,000` nodes while keeping `HumanMode=false && BroadcastJson=false` zero-extra-probe parity (`bench 9 1` = `2,418,143` nodes).
  - Validated via `fastchess` (`5+0.05`, `openings.epd`, `400` games): **`+10.43 ± 23.73 Elo`** (`+123 =166 -111`, `51.50%`, `LOS 80.60%`) vs `Objective` (recovered from `-79.5 ± 42.2 Elo`).
- **`datagen.rs` & Bug-Hunter Hardening:** Fixed `play_single_game` terminal-opening retry in `src/bin/datagen.rs`, and added regression tests for en-passant pins, Zobrist/polyglot parity, 50-move/3-fold/underpromotion checks, Lazy SMP `4T` `stop`/`ucinewgame`/`Hash` resize stress, `HumanGM` bounds, and corrupt/empty JSONL exporter cases (`81/81` tests across default + `lichess`).
- **Dependencies & Docs Hygiene:** Updated `toml` (`0.8 -> 1.2`) while keeping `native-tls = "=0.2.14"` pinned for `windows-gnu` builds, scrubbed stale `0.1.0`/`gen9_p26` refs, updated `Docs/ROADMAP.md` & `Docs/CONCEPT.md` for `0.3.0 -> v1.0`, and refreshed `release/SHA256SUMS.txt` with verified `0.1.0`, `0.2.0`, and `0.2.1` binary hashes (`x86-64-v2` `shamata.exe` bundled into `Shamata`).

## [0.2.0] - 2026-12-19

### Stronger Embedded Net (`gen11_c768.nnue`) & `SHNN` v2 Runtime Readiness
- **Embedded `gen11_c768.nnue` Default Network:** Upgraded compile-time `<embedded>` network to `nets/gen11_c768.nnue` (`20.28M` pure self-play RL positions, `789,570` B, 64-byte aligned, `SHNN` v1).
- **Verified Strength & Search Efficiency:**
  - `bench 9 1`: **`2,418,143` nodes** in `1,151 ms` (**`2,100,906 nps`**, `-16.9%` nodes vs `0.1.0`).
  - `0.2.0` vs `0.1.0` (`400` games @ `2+0.02`): **`+95.3 ± 29.1 Elo`** (`63.38%`, `LOS 100.0%`).
  - `0.2.0` vs `shamata-0.20.0.exe` (`200` games @ `2+0.02`): **`+100.0 ± 45.1 Elo`** (`64.00%`, `LOS 100.0%`).
  - Lazy SMP `4T vs 1T` (`40` games @ `3+0.03`, `Hash=64`): **`+214.9 ± 87.2 Elo`** (`77.50%`, `LOS 100.0%`).
- **`SHNN` v2 Runtime Infrastructure (`src/nnue/v2.rs`):** Added `HalfKAv2-hm` (`12` mirrored king buckets, `HL=768`, `8` output buckets) inference & Finny-tables ready for `50M+` training runs in `0.3.0`.
- **Quality Gates:** `69/69` unit tests passing, `tools/dev.ps1 -Action audit` green, and bundled in [Inectha/Shamata-GUI](https://github.com/Inectha/Shamata-GUI).

## [0.1.0] - 2026-12-19

### First Stable Standalone NNUE Release
- **Embedded `gen9_p26.nnue` Default Network:** Promoted `nets/gen9_p26.nnue` (`shamata-gen9-p26`, `789,570` B, 64-byte aligned, `0` bytes extra binary size) to compile-time `<embedded>` default. `shamata.exe` now runs at full tournament strength out of the box with no external `.nnue` file required (`nets/bootstrap.nnue` and `build_bootstrap_bytes()` remain as deterministic test references).
- **Verified Standalone Performance & Strength:**
  - `release/shamata-0.1.0.exe` `bench 9 1`: **`2,910,193` nodes** in `1,320 ms` (**`2,204,691 nps`**).
  - Standalone `<embedded>` vs `shamata-0.20.0.exe` (`100` games @ `2+0.02`, no `EvalFile`): **`+52.5 ± 53.7 Elo`** (`+47 =21 -32`, `57.50%`, `LOS 97.51%`).
  - Node-identical `gen9_p26` + Phase 3 vs `shamata-0.20.0.exe` (`200` games @ `2+0.02`): **`+90.6 ± 40.3 Elo`** (`LOS 100.0%`).
  - Lazy SMP `4T vs 1T` (`40` games @ `3+0.03`, `Hash=64`): **`+202.6 ± 108.5 Elo`** (`LOS 100.0%`).
- **Quality Gates:** `tools/dev.ps1 -Action audit` green (`0` warnings, `55/55` tests), `cargo test --features lichess` green (`66/66` tests), CI (`main`) & multi-platform `Build & Publish Release` (`v0.1.0`) green.
- **GitHub & Shamata App Integration:** Tracked `nets/gen9_p26.nnue` in git (`.gitignore` allowlist) and added `.github/workflows/notify-shamata-app.yml` to dispatch `engine-updated` to `Inectha/Shamata` on `v*` tags.

### Deferred to `0.2.0`
- `gen11` (`15M–25M` homogeneous RL / Stockfish-rescore dataset) per `[L10]`.
- `SHNN` v2 runtime (`HalfKAv2-hm`, `12` king buckets, `HL=768`, `8` output buckets, Finny-tables) per `[L07]`.

## [0.1.0-rc.2] - 2026-12-19

### Added
- **Lichess Hard-Position Exporter (`src/bin/export_lichess.rs`):** Zero-dependency JSONL exporter filtering `BOT` games for high `volatility_cp`, `tension_cp`, and eval swings with FEN deduplication and unit tests (`2/2`). Exported `69` hard positions to `data/hard_lichess.epd`.
- **Additive `SHAMATA_JSON` 2.0 Telemetry:** Added `tb_hit`, `move_budget_ms`, and `ponder_hit` to `SearchResult` and `SHAMATA_JSON` output with backwards-compatibility unit tests.
- **`SHNN` v2 Architecture Contract (`Docs/NNUE_SPEC.md` Section 7):** Full specification for `HalfKAv2-hm` (`12` horizontally mirrored king buckets, `HL = 768`, `8` output buckets, `AVX2` `i16`/`i32` overflow proof, and `SearchMemory` Finny-tables).

### Validated & Changed
- **Lazy SMP Multi-Core Scaling Verified:** `Shamata-4T` vs `Shamata-1T` (`40` games @ `3+0.03`, `Hash=64`, `gen9_p26.nnue`): **`+202.6 ± 108.5 Elo`** (`+25 =11 -4`, `76.25%`, `LOS 100.00%`).
- **Bootstrap & Embedded Tests Split:** Split `src/nnue/mod.rs` test into `deterministic_bootstrap_generator_produces_valid_shnn_v1` and `embedded_network_alignment_and_loader_contract` (`55/55` tests passing).
- **Phase 5A/5B Honest Gates Logged:** `gen10` (`gen10_clean` `+1.2 Elo`, `gen10_hce_g9` `-3.0 Elo`) and `CalmTempo10` (`-4.1 Elo`, reverted) documented in `Docs/SPRT_LOG.md` and `Docs/PM_LESSONS.md` (`[L10]`). Search strength matches `v0.1.0-rc.1` (`bench 9 1`: `3694232` bootstrap / `2910193` `gen9_p26.nnue`).

## [0.1.0-rc.1] - 2026-12-19

### Added
- **Clean Rust Core (Phase 0):** Original UCI chess engine foundation separated from legacy HCE (`0.20.0` baseline).
- **NNUE Inference & Incremental Accumulator (Phase 1):**
  - `"SHNN"` v1 binary format (`Docs/NNUE_SPEC.md`) with `ARCH_ID = 1`: Dual-Perspective `(768 -> 512)x2 -> 1` `Chess768` `SCReLU`.
  - 64-byte aligned weights and ply-indexed lazy `AccumulatorStack` in `Searcher` (zero NNUE state in `Board`).
  - Overflow-proof `AVX2` SIMD inference (`1.19x` faster than scalar baseline, bit-identical output).
  - UCI option `EvalFile` with compile-time embedded `<embedded>` (`nets/bootstrap.nnue`).
- **Training Pipeline & Self-Play Datagen (Phase 2):**
  - Multi-threaded `datagen` and `train_nnue` Rust binaries plus GPU training script (`tools/train_gpu.py`).
  - Validated `gen9_p26.nnue` passing formal `fastchess` SPRT `[0, 10]` against classical `shamata-0.20.0.exe` (`+37.8 ± 19.1 Elo`, `LOS 100%`, `914` games).
- **NNUE Search Tuning (Phase 3):**
  - `MultiTableCorrHist16K`: 16K `i16` Pawn + split White/Black Non-Pawn correction history (`-12.1%` nodes, `+9.3 Elo` SPRT).
  - `FractionalLmr1024`: `LMR_SCALE = 1024` fractional LMR (`-8.5%` nodes, `+24.9 Elo` SPRT H1 Pass, `LOS 99.97%`).
  - Cumulative Phase 3 improvement: `+10.43 ± 9.28 Elo` vs Phase 2 (`3000` games), reaching **`+90.6 ± 40.3 Elo`** vs classical `shamata-0.20.0.exe` (`200` games).
- **HumanGM & Broadcast Studio Layer (Phase 4):**
  - Reusable `Box<SearchMemory>` + `pin_nnue` + `qsearch_eval_and_static` in `probe_move_risk`.
  - Recalibrated `ObjWDL` (`a = 200.0, b = 105.0`) and `HumanWDL` (`200.0 / 115.0` anchor) on `323,877` `depth >= 9` positions.
  - Additive `"eval_net"` field in `SHAMATA_JSON` broadcast telemetry.
  - Native Lichess Bot (`shamata_lichess`) synced and validated (`11/11` bot tests, `63/63` core tests).
- **GitHub Automation & Release Infrastructure:**
  - Custom Shamata NNUE emblem (`assets/shamata-nnue-logo.jpg`).
  - GitHub Actions CI (`fmt`, `clippy -D warnings`, `test`, `bench`, `lichess` feature check).
  - Automatic Release & Release Candidate builds on **both** `Cargo.toml` version bumps on `main` and `v*` tag pushes (**Windows x64 portable**, **Windows x64 AVX2/v3**, **Linux x64**, plus `SHA256SUMS.txt`).
  - `tools/bump_version.ps1` helper for safe SemVer / RC bumps and tagging.
