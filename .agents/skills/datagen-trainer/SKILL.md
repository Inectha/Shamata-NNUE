---
name: datagen-trainer
description: Manage Shamata-NNUE datagen throughput audits, dataset WDL filtering, GPU training pipelines, and .nnue checkpoint exports.
---

# Shamata Datagen & Trainer Workflow
1. Perform pre-batch throughput & L3-cache audit before any run >10 min or >1M positions (`TelemetryLog = <empty>`, small worker TT `--hash`).
2. Verify `tools/train_gpu.py` matches `Docs/NNUE_SPEC.md` and `src/nnue/network.rs`.
3. Validate exported `nets/gen*.nnue` round-trip in Rust tests and hand off to `shamata-sprt-qa`.
4. Record dataset stats, loss, and lessons in `Docs/DEV_LOG.md` and `Docs/PM_LESSONS.md`.
