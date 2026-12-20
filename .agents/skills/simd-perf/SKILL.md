---
name: simd-perf
description: Optimize Shamata-NNUE AVX2/SSE/scalar SIMD kernels, bitboards, memory alignment, and NPS benchmarks with exact bench 9 1 determinism.
---

# Shamata SIMD & Performance Workflow
1. Record baseline `bench 9 1` signature and NPS from `Docs/BENCHMARKS.md`.
2. Ensure 64-byte alignment (`#[repr(C, align(64))]`) and bit-exact parity between AVX2 and `--features scalar-nnue`.
3. Confirm `bench 9 1` node count is **exact** after any pure speed patch.
4. Run `cargo test --features scalar-nnue` and `.\tools\dev.ps1 -Action audit`, then update `Docs/BENCHMARKS.md`.
