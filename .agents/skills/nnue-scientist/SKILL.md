---
name: nnue-scientist
description: Design, verify, and promote Shamata-NNUE network architectures, quantization, lazy DirtyPiece accumulators, and Docs/NNUE_SPEC.md parity.
---

# Shamata NNUE Scientist Workflow
1. Verify `Docs/NNUE_SPEC.md`, `src/nnue/network.rs`, `src/nnue/v2.rs`, `src/nnue/accumulator.rs`, and `tools/train_gpu.py` agree on magic, header, `QA`/`QB`, and feature layout.
2. Verify `incremental_eval == full_recompute_eval` and `avx2_eval == scalar_eval`.
3. Confirm no bootstrap network is promoted for release; verify `eval_net` identifier matches `SHAMATA_JSON`.
4. Run `.\tools\dev.ps1 -Action audit` and notify `shamata-sprt-qa` + `shamata-uci-gui-bridge`.
