---
name: sprt-qa
description: Execute fastchess SPRT validation, Elo/LOS tracking, and baseline regression gating for Shamata-NNUE patches.
---

# Shamata SPRT & QA Workflow
1. Confirm baseline binary and opening book (`books/`) with `shamata-pm`.
2. Verify `TelemetryLog` is `<empty>` and hardware settings are equal for both contenders.
3. Run STC/LTC `fastchess` SPRT and log exact `TC`, `games`, `W/D/L`, `Elo ± error`, `LOS %`, `LLR`, and result in `Docs/SPRT_LOG.md`.
4. Return `PASS/FAIL` to `shamata-pm`; on promotion, notify `shamata-uci-gui-bridge` and `shamata-github-release`.
