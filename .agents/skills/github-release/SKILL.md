---
name: github-release
description: Manage Shamata-NNUE GitHub releases, CI workflows, tracked .nnue assets, doc-sync, and cross-repo dispatch to Inectha/Shamata.
---

# Shamata-NNUE GitHub & Release Workflow
1. Verify `Cargo.toml`, `README.md`, `CHANGELOG.md`, `Docs/ROADMAP.md` (tick boxes), and tracked embedded `nets/gen*.nnue`.
2. Confirm `.\tools\dev.ps1 -Action audit` passed and consult `shamata-uci-gui-bridge` + `shamata-app-pm` (`../Shamata`) about bundling.
3. Never push or tag without explicit user confirmation.
4. Run a post-release grill session with all 11 specialists after each release and update `Docs/ROADMAP.md` (`- [x]` / `- [ ]`) and `Docs/PM_LESSONS.md`.
