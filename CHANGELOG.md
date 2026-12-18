# Changelog

All notable changes to **Shamata NNUE** are documented in this file.
This project follows [Semantic Versioning](https://semver.org/) and uses **Release Candidates** (`-rc.N`) before promoting stable releases.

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
