---
name: uci-gui-bridge
description: Verify UCI/SHAMATA_JSON compatibility and coordinate cross-repo release bundling between Shamata-NNUE and Shamata GUI (../Shamata).
---

# Shamata UCI & GUI Bridge Workflow (Cross-Repo Release Sync)
1. Compare SHA-256 hashes and versions of `target/release/shamata.exe` and the embedded `nets/*.nnue` against `..\Shamata\resources\engines\`.
2. Run live `uci` + `BroadcastJson=true` + `HumanMode=true/false` + `go infinite`/`stop` probes and verify compatibility with `..\Shamata\electron\uciManager.ts` (`parseShamataStudioJson`) and `src/types/chess.ts`.
3. Check `git status`/`git log` in `Shamata-NNUE` so `sync-engine.yml` in `Inectha/Shamata` can never accidentally downgrade the GUI to an older committed tag.
4. Deliver a crisp `BUNDLE REQUIRED` or `IN SYNC` verdict to both `shamata-pm` (engine) and `shamata-app-pm` (GUI).
