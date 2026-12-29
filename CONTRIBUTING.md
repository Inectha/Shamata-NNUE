# Contributing to Shamata NNUE

Thank you for your interest in contributing to **Shamata NNUE**! This project follows strict top-engine engineering discipline to keep search, evaluation, and NNUE inference fast, deterministic, and provably stronger.

## Core Engineering Principles

1. **One Change at a Time (Atomic Patches)**
   - Never combine a pure refactor / SIMD optimization with a behavioral search or eval tweak in the same pull request.
   - **Non-functional / SIMD patch:** The canonical 32-FEN `bench 9 1` node signature **must remain identical**; only NPS may increase.
   - **Functional search / eval patch:** Must be validated with unit tests, `bench`, and a `fastchess` SPRT test (e.g. `elo0=0, elo1=10, alpha=0.05, beta=0.05`).

2. **Hot-Path Hygiene**
   - Zero heap allocations, zero disk I/O, and zero locks per node in `src/search.rs`, `src/movegen.rs`, `src/board.rs`, `src/eval.rs`, and `src/nnue/`.
   - NNUE accumulators live on the ply-indexed stack in `Searcher` with lazy `DirtyPiece` updates — never eagerly inside `Board`.
   - Keep `TelemetryLog` defaulting to `<empty>` so parallel `fastchess` runs remain lock-free.

3. **Never Commit Secrets or Large Training Artifacts**
   - Never commit `lichess.local.toml`, `.env`, API tokens, `*.pgn`, `tools/openings.epd`, or unapproved large `*.nnue` files (only tracked reference networks such as `nets/bootstrap.nnue`, `nets/gen9_p26.nnue`, `nets/gen11_c768.nnue`, and `nets/gen13_v2.nnue` are permitted).

## Local Quality Gate

Before opening a pull request, run the full audit:

```powershell
powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action audit
```

This checks:
- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- Release build (`cargo build --release`)
- UCI handshake verification (`id name Shamata NNUE ...`, `uciok`)
- Canonical 32-FEN `bench 9 1`

## Versioning & Release Candidates

- Version bumps follow **Semantic Versioning** (`MAJOR.MINOR.PATCH` and pre-releases like `1.0.1-rc.1`).
- Use the helper script to bump `Cargo.toml`, verify `Cargo.lock`, commit, and tag:
  ```powershell
  powershell -ExecutionPolicy Bypass -File .\tools\bump_version.ps1 -Version 1.0.1-rc.1
  ```
- Pushing a version bump to `main` automatically runs CI and uploads build artifacts.
- Pushing a tag matching `v*` (e.g. `v1.0.1-rc.1` or `v1.0.1`) automatically builds release binaries (**Windows x64 `v2`/`avx2`/`avx512`**, **Linux `x64`/`arm64-neon`**, **macOS `arm64-neon`**), generates SHA-256 checksums + SPDX SBOM, and publishes a **GitHub Pre-release** (for `-rc`, `-alpha`, `-beta`) or **GitHub Release**.

## Living Documentation

Update the relevant docs when completing a change or milestone:
- `Docs/CONCEPT.md` — Vision, architecture, and design compass
- `Docs/ROADMAP.md` — Phase progress and exit criteria
- `Docs/NNUE_SPEC.md` — Binary `.nnue` contract between trainer and Rust engine
- `Docs/BENCHMARKS.md` — Canonical 32-FEN `bench 9 1` history
- `Docs/SPRT_LOG.md` — All `fastchess` matches and SPRT results
- `Docs/DEV_LOG.md` — Chronological engineering log
