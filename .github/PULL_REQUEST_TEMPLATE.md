## Summary

<!-- Briefly describe what this PR changes and why. -->

## Patch Type
- [ ] Non-functional refactor / SIMD / tooling (32-FEN `bench 9 1` node signature unchanged)
- [ ] Functional search / eval / NNUE patch (validated with `bench` + `fastchess` SPRT)
- [ ] Documentation / CI / Release update

## Quality Gate
- [ ] `tools/dev.ps1 -Action audit` passed (`fmt`, `clippy -D warnings`, `test`, release build, UCI, `bench 9 1`)
- [ ] Zero heap allocations / I/O / locks introduced in hot search or NNUE paths
- [ ] Relevant living docs updated (`Docs/ROADMAP.md`, `Docs/BENCHMARKS.md`, `Docs/SPRT_LOG.md`, `Docs/DEV_LOG.md`)

## Benchmark / SPRT Evidence
<!-- Paste bench 9 1 nodes/NPS and fastchess SPRT results if applicable. -->
