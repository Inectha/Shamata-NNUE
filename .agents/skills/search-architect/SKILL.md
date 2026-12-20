---
name: search-architect
description: Design and audit Shamata-NNUE alpha-beta search, pruning, move ordering, time management, and bench 9 1 node-signature determinism.
---

# Shamata Search Architect Workflow
1. Check current baseline in `Docs/BENCHMARKS.md` and `Docs/ROADMAP.md`.
2. Verify zero heap allocations, locks, or disk I/O in `src/search.rs`, `src/movegen.rs`, `src/see.rs`.
3. Keep each patch atomic: non-functional refactors preserve exact `bench 9 1` nodes; functional patches require unit tests + handoff to `shamata-sprt-qa`.
4. Run `powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action audit`.
5. Log lessons in `Docs/PM_LESSONS.md` and `Docs/DEV_LOG.md`.
