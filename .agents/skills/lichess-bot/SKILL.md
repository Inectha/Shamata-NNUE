---
name: lichess-bot
description: Audit and harden Shamata-NNUE's online Lichess bot binary (shamata_lichess) for reconnect stability, time-trouble safety, and token hygiene.
---

# Shamata Lichess Bot Workflow
1. Verify `lichess.local.toml` and secrets are git-ignored.
2. Check timeouts, HTTP `429` exponential backoff, `Move Overhead`, and clean shutdown in `src/bin/shamata_lichess.rs`.
3. Run `cargo check --features lichess` and `cargo clippy --features lichess -- -D warnings`.
4. Hand off any engine-side time/UCI findings to `shamata-search-architect` or `shamata-uci-gui-bridge`.
