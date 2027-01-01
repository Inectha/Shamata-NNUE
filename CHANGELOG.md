# Changelog

All notable changes to **Shamata NNUE** are documented in this file.
This project follows [Semantic Versioning](https://semver.org/) and uses **Release Candidates** (`-rc.N`) before promoting stable releases.

## [1.1.0] - 2027-01-01

### Search Wave 5, LLVM-PGO Speed Multiplier, Bug-Hunt Hardening, CEDR Validation & Interactive Product Hub
- **Bug-Hunt & Correctness Fixes (`+36.62 ± 37.32 Elo` cumulative in `v1.0.1-rc` vs `v1.0.0`, `LOS 97.41%`):**
  - `A1` (`proven_mate` `d=1` guard + `tt_mate_ok`, **`+15.65 ± 20.13 Elo`**, `LOS 93.66%`): eliminated spurious `d=1 +M(>=2)` search aborts (`0` across all `266` `v1.1.0` E2 + Berserk games vs `292` in `v1.0.0`).
  - `C1` (`plies_from_null`, `+2.32 Elo`) and `C2` (pre-move pruning: separated `quiet_moves_searched` LMP, `defends_danger_king`, `!cap_gives_direct_check`, multi-queen `opp_queens`, **`+5.65 Elo`**, `-8.93%` nodes).
  - `D` (`helper multi_pv=1`, `forced_single d=2..4`, NMP/SE state save, `qply>=8` mate check, `Hash` max **`16384`**, **`Clear Hash`** button, `UCI_Elo` max **`3400`**, `ponderhit movestogo`, negative clock clamp, `movetime` overhead, `+4.05 Elo`).
  - `B2` (smooth `2.5s–15s` budget ramp in `src/uci.rs`, **`+24.36 ± 33.99 Elo`**, `LOS 92.13%` @ `5+0.05`).
- **Sprint 1 — SIMD, Zero-Copy, LLVM-PGO & Release-Matrix Fixes (non-functional, exact `0` node drift):**
  - Static attacks/SIMD dispatch, zero-copy null-move aliasing (`DirtyPerspV2::None`), `feature_weights` prefetch + register-blocked AVX2, pairwise `i64` reduction + all-`±127` parity tests (`avx2 == scalar-nnue`).
  - Verified LLVM-PGO (`x86-64-v3`) locally and wired into `.github/workflows/release.yml` (incl. `macOS-arm64-neon` fix, `bench`/`eval_net` smoke-check, generic `nets/manifest.json` + SHA-256).
  - Final `release/shamata-1.1.0.exe` `bench 9 1`: **`1,565,385` nodes @ `2,121,117 nps` median** (`[1,981,500 / 2,121,117 / 2,147,304]`, **`+22.3%`** vs `1.0.0-base`, **`1.39×`** vs `scalar-nnue` `1,527,204 nps`); **`bench 11 4` (4T SMP): `7,283,973 nps` (`+84.6%` vs `1.0.0`)**.
- **Search Wave 5 (`src/search.rs`, `src/tt.rs` — atomic patches on embedded `gen13_v2.nnue`):**
  - **Kept:** `Wave 5b` 4-stage `MovePicker` (`+15.06 ± 21.11 Elo`, `LOS 91.96%`, `+3.1%` NPS), `Wave 5c` `tt_pv` in `TtSlot` bit 56 (`+5.21 ± 19.38 Elo`, `LOS 70.12%`), `Wave 5e` zero-alloc `MAX_PLY=96, MAX_DEPTH=90, PV_WIDTH=64` in `SearchMemory` (`+6.08 ± 24.88 Elo`, `LOS 68.44%`, `+2.2%` NPS).
  - **Reverted honestly:** `Wave 5a` per-move `Box<pv_table>` (`-18.55 Elo`), `Wave 5d` `ContHist c6` (`-9.27 Elo`).
- **Hardening & Opt-In Tooling:**
  - Added `nbnwom9j_m28_and_no_spurious_d1_0ms_mate` regression test (`src/search.rs`), `allow_resign_vs_bots = true` (TB-safe; humans stay `allow_resign = false`) + `max_rating_diff = 300` (`src/bin/shamata_lichess.rs`, `lichess.toml`), and `--max-score` + `piece_count > 5` win-streak guard (`src/bin/datagen.rs`).
  - Expanded `--features spsa` to 20 zero-cost params (`src/search.rs`, `src/uci.rs`, `tools/spsa_tune.py`); `SPSA-v2` (`1,600g` train, `+2.61 ± 25.00 Elo` OOS `LOS 58.11% < 65%` gate) cleanly reverted defaults to `w5e`/`SPSA-v1`.
- **`gen15` Pure-RL Corpus (`41.27M` Archived — `gen13_v2` Retained):**
  - Upgraded `tools/train_gpu.py` with `--lr-schedule wsd`, `--wdl-lambda-end`, `--val-wdl-lambda`, `--swa-epochs`.
  - Generated `41,272,238` spotless pure-RL positions (`12k` nodes, `--max-score 1200`, `12.50%` Chess960, `1.97%` `hm>=24`) bringing the total in-house corpus to **`101.35M`** positions.
  - `gen15_v2` (`81.08M` replay) scored `+13.03 ± 25.32 Elo` (`400g` STC `2+0.02`) but `-5.21 ± 30.33 Elo` (`200g` LTC `10+0.1`), confirming `HL=768` saturation on 1× GTX 1660 SUPER → **`nets/gen13_v2.nnue` (`58.37M`) cleanly retained `<embedded>`**; `gen15` archived on local disk for optional `v1.2.0` (`SHNN v2p HL=1024`).
- **Cumulative, Forfeit & CEDR-Tempo Validation:**
  - `v1.1.0` vs `v1.0.0` (`200g @ 2+0.02`, `spsa_oos.epd`): **`+50.74 ± 34.65 Elo`** (`+78 =73 -49`, `57.25%`, **`LOS 99.83%`**, `200/200 normal`, `0` `d=1 +M(>=2)`).
  - `40/15` (`40g`): **`+52.51 ± 71.14 Elo`** (`+13 =20 -7`, `LOS 93.20%`, `40/40 normal`); `40/240` (`2g`): `1-1` (`2/2 normal`); `4T vs 1T` (`40g @ 3+0.03`): **`+190.85 ± 65.54 Elo`** (`75.00%`, `LOS 100.00%`); `HumanGM` vs `Objective` (`200g @ 5+0.05`): `-22.62 ± 32.41 Elo` (`200/200 normal`, `0` collapse).
  - **24g CEDR-tempo vs `Berserk 4.5.1` (`3339` CCRL ref, `3'+3"`, `1T`, `Hash=256`, `Ponder=false`, `openings.epd`, no TB):** **`8.0 / 24` (`33.33%`, `+5 =6 -13`, `-120.41 ± 70.21 Elo`, `24/24 normal`, `0` forfeits/illegal/crashes)**. Non-mate technical depth gap `-5.97 ply` overall (`-5.96 ply` move `45+`).
- **Product Hub & Interactive PGN Viewer (`Docs/index.html`, `Docs/viewer.js`, `Docs/games/*.pgn`):**
  - Updated `README.md` and `Docs/index.html` with the 3-part identity slogan, Chess Engines Diary quote (29 Dec 2026), Two Pillars (*Mature Engine* vs *Active WIP Exploring Other Features*), honest 1-PC hardware/Elo story, and a zero-dependency GPL-3.0 interactive PGN viewer (`script-src 'self'`, `file://`-safe, clickable dual-line ±1000 cp eval graph, single-game `[%eval]` `.pgn` export for Shamata Desktop Studio).

## [1.0.0] - 2026-12-28

### CCRL Maturity, Multi-Arch SIMD, `SHNN v3` Runtime, Out-of-Sample SPSA & Multi-OS Release Matrix
- **Multi-Architecture SIMD & Hot-Path Performance (`src/nnue/simd.rs`, `src/nnue/v2.rs`, `src/tt.rs`, `src/attacks.rs`, `src/uci.rs`):**
  - Added cached `OnceLock<SimdTier>` runtime dispatch with bit-identical **`SSE4.1`**, **`AVX2`**, **`AVX-512BW`** (opt-in `--features avx512`), **`ARM64 NEON`**, and **`Scalar`** kernels.
  - Added `TranspositionTable::prefetch` (`_MM_HINT_T0`), `AccumulatorStackV2` SoA split (`vals` + compact `meta`), batched `FinnyEntry::refresh_xor` (`[0u16; 64]`), flat heap-allocated `MagicTables`, and `MoveOverhead` (`default 30 ms`, `0..=5000`, `"Move Overhead"` alias) with sudden-death `min_floor = usable.clamp(2, 15)`.
  - Median-of-3 `bench 9 1` on `gen13_v2`: **`1,808,993`–`1,878,105 nps`** (`+6.9%` vs `0.5.0` `1,692,234 nps`, exact `0` node drift).
- **`SHNN v3` Runtime, Transposed `NNZ_LUT` AVX2 Kernel & `100M+` Streaming Trainer (`src/nnue/v3.rs`, `src/nnue/network.rs`, `tools/train_gpu.py`, `Docs/NNUE_SPEC.md` §9):**
  - Added `SHNN v3` (`ARCH_ID = 3`, `14,282,128 B`): `HalfKAv2-hm` + residual `L2(768→16→1)` + root-only `WDL(3)` & `Sharpness(1)` auxiliary heads (strictly excluded from search hot paths).
  - Implemented cache-line aligned transposed `[8][192][64]` `AlignedL2WeightsT` + branchless `NNZ_LUT` + paired-`i16` `4×` unrolled `forward_v3_avx2` (`1,431k → 1,603k nps` on `smoke_v3`, **`1,632k nps`** on `gen14_v3`).
  - Upgraded `tools/train_gpu.py` with `--arch v3`, `--streaming` `np.memmap` superbatch loader + async prefetch (`96.46M` smoke-tested), `--freeze-base`, `--grad-accum`, `.pt` resume (incl. `best_val_brier`), `--eval-file` `hard_lichess.epd` probe, and `<out>.nnue.manifest.json`.
  - Generated `C:\ShamataData\gen14\gen14_frc_s1.bin` (`25,000` games, `1,713,171` fresh `0.5.0` pure-RL positions, `28.1%` Chess960) bringing the unique pure-RL corpus to **`60,081,079`** positions. Two-stage `gen14_v3.nnue` scored `-61.43 ± 27.71 Elo` std (`400g`) and `-56.07 ± 57.08 Elo` FRC (`100g`) → honestly **not promoted** per `[L12]`/`[L13]`; **`nets/gen13_v2.nnue` remains `<embedded>`** while full `SHNN v3` runtime + trainer ships ready for `150M–250M+` training.
- **Opt-In Zero-Cost SPSA Tuning & Human Feature-Freeze (`src/search.rs`, `src/uci.rs`, `tools/spsa_tune.py`):**
  - Added `--features spsa` exposing 8 atomic UCI tuning parameters (`const` zero-cost when disabled) and paired-opening `tools/spsa_tune.py`.
  - Ran `30`-iter SPSA (`960g @ 1+0.01`) on disjoint `spsa_train.epd` (`1.316M` openings), tightening NNUE pruning (`RFP 80→55, Imp 20→21, Razor 250→178, Futility 120→90, ProbCut 210→171, LMR 55/245/800 → 58/254/839`, **`-15.7%` nodes**: `1,966,376 → 1,656,929`).
  - Triple out-of-sample sweep on disjoint `spsa_oos.epd` (`0%` overlap): **`200g` `2+0.02` `+31.35 ± 37.50 Elo` (`LOS 95.10%`)**, **`100g` `10+0.1` `+6.95 ± 50.39 Elo`**, **`16g` `60+0.6` `+65.92 ± 116.56 Elo` (`LOS 88.15%`)** — all 8 constants kept!
  - Verified **Human Feature-Freeze** (`200g @ 5+0.05` `HumanGM` vs `Objective`: `-8.69 ± 36.97 Elo`, `0` crashes/timeouts/illegal).
- **Multi-OS Release Matrix, Supply-Chain Provenance & Product Hub:**
  - Updated `Cargo.toml` (`1.0.0`, `GPL-3.0-only`, repo/homepage/keywords/categories), `CITATION.cff` (`1.0.0`), `deny.toml` (`cargo-deny` v2), `.gitattributes`, `nets/LICENSE-NNUE.md`, `nets/gen13_v2.nnue.{sha256,manifest.json}`, `tools/verify_or_fetch_net.{ps1,sh}` (no Git LFS), `Docs/ORIGINALITY.md`, `docs/index.html`, and `shamata eval --eval-file <path> [FEN]`.
  - Upgraded `.github/workflows/ci.yml` & `.github/workflows/release.yml` to an **8-target matrix** (`Windows-x64-{v2,avx2,avx512}`, `Linux-x64-{v2,avx2,avx512}`, `Linux-arm64-neon`, `macOS-arm64-neon`) with AVX-512 host guard, SPDX `sbom.spdx.json`, `SHA256SUMS.txt`, provenance attestation, and guarded `repository_dispatch`.
- **CCRL/CEGT Repeating `40`-Move Precheck & `shamata-bug-hunter` L3 Audit:**
  - `40g` std `tc=40/15` vs `0.5.0`: **`+98.07 ± 79.77 Elo` (`+16 =19 -5`, `LOS 99.53%`, `0` forfeits/illegal/crashes)**.
  - `20g` FRC `tc=40/15` vs `0.5.0`: **`+126.97 ± 85.04 Elo` (`+7 =13 -0`, `LOS 99.95%`, `0` forfeits/illegal/crashes)**.
  - Fixed all L3 audit findings: `P0` signed `i32` overflow in `forward_sse41_n` / `forward_neon_n` (with all-`±127` tests), `P1` Windows `.sh` CRLF + `.gitattributes` & `shamata eval --eval-file`, `P2` `FinnyEntry::refresh_xor` `[0u16; 64]`, `l2_biases` `|b| <= 1e9`, `ponderhit` sudden-death clamp, `train_gpu.py` manifest/git/tiny-shard/resume fixes, `release.yml` `pwsh` AVX-512 guard, `deny.toml` v2, `CITATION.cff` URL, `evaluate_v3_heads` `p_loss` clamp, and debug-test `i8` overflow.

## [0.5.0] - 2026-12-28

### Chess Psychology, Styled Repertoires & Full `UCI_Chess960` (Freestyle Chess)
- **`DynamicContempt`, `Swindle` Resistance, Clock-Shark & `ponder_budget` (`src/human.rs`, `src/search.rs`, `src/uci.rs`, `src/bin/shamata_lichess.rs`):**
  - Added UCI `DynamicContempt` (`-100..=100`, default `0`, `0` in `Objective`, auto `+15` for `Style=Attack`, post-move `cand_mat` draw-probability scaling) via shared `HumanConfig::effective_dynamic_contempt()`.
  - Added `compute_swindle_bonus_cp` (`-250..=-60 cp`, keeping queens `+14`, tension/`OppPressure` bonuses, widened `22 cp` GM band inside swindle zone including live play) with a **hard draw-rescue guard** (`top_obj_cp >= -25 && cand_obj_cp <= -65 => -120` + skipped in `select_move_seeded`).
  - Added Clock-Shark (*"Tijdnood-Haai"*: active `HumanMode`, `our_clock_ms >= 30s`, `opp_clock_ms < 20s`) and transient `our_clock_ms`/`opp_clock_ms` propagation with `clock_shark_pressure` and `contempt_play` GM swap triggers strictly inside the GM band (`0` branches in `src/search.rs`).
  - Added `ponder_budget: Arc<(AtomicU64, AtomicU64)>` syncing `HumanGM` headroom + `85%` post-ponder soft factor with strict `Ordering::Release`/`Acquire` synchronization across `uci.rs`, `search.rs`, and `shamata_lichess.rs`.
- **Style-Weighted Polyglot Opening Repertoires (`src/book.rs`):**
  - Added `probe_book_move_styled` and deterministic `select_styled_book_move` (`Defense`, `Practical`, `Attack`, `Balanced`) using overflow-safe `u64` math and auto-disabling in Chess960.
  - Verified via `200g` Practical Conversion Gauntlet (`2+0.02`, `4C`, `TelemetryLog=<empty>`): **`+8.69 ± 33.62 Elo`** (`+62 =81 -57`, `51.25%`, `LOS 69.44%`, `DrawRatio 45.00%`, `0` timeouts, `0` crashes).
- **Full `UCI_Chess960` / Freestyle Chess (`src/board.rs`, `src/movegen.rs`, `src/see.rs`, `src/syzygy.rs`, `src/nnue/{accumulator,v2}.rs`, `src/search.rs`, `src/human.rs`, `src/uci.rs`, `src/bin/shamata_lichess.rs`, `src/bin/datagen.rs`):**
  - Implemented `Board::scharnagl_fen(0..960)`, Shredder-FEN & X-FEN parsing/writing (`Board::from_fen_ext`), pre-detected mixed Shredder/X-FEN handling, duplicate castling-right rejection, and standard-chess `e1`/`e8` guard.
  - Unified `apply_castle_pieces`, `can_castle`, `is_pseudo_legal`, `Move::is_castle()`, `see_ge`, `Syzygy` `CastlingMode::Chess960`, and `SHNN` v1/v2 `DirtyPiece` FRC rook squares (`king-stay`, `rook-stay`, `swap`, corner castling).
  - Emitted Chess960 `K×R` wire format via `Board::move_to_uci` consistently across UCI `bestmove`, `info pv`, TB early-exit, `SHAMATA_JSON` (incl. `headline`), commentator `info string`, telemetry, `datagen` `UciTeacher`, and `shamata_lichess` (auto-disabling Polyglot & `/standard` cloud TB in Chess960).
  - Verified `960/960` Scharnagl FEN roundtrips, `1,000` random Chess960 fuzz games (`Finny == full == scalar`, Zobrist/phase/unmake), and **`100g` `fastchess -variant fischerandom`** (`2+0.02`, `1t`, `16MB`, `UCI_Chess960=true`, `openings_frc960.epd`): **`100/100` legal finishes (`0` illegal moves, `0` crashes, `0` time forfeits)**.
- **Frozen 32-Byte `BulletRecord` Contract (`Docs/NNUE_SPEC.md` §8, `src/bin/datagen.rs`):**
  - Frozen `BulletRecord.extra = [halfmove_u8, sharpness_u8, frc_flag]`, added `--frc-ratio` (finite-guarded) + Chess960 `UciTeacher` support.
- **`shamata-bug-hunter` L3 Audit:** Caught and fixed `4× P1` (`Ordering::Acquire` on `ponder_flag`, `K×R` in `SHAMATA_JSON.headline`/commentator, swindle `22 cp` live probe band, `UciTeacher` Chess960) and `4× P2` (mixed Shredder/X-FEN pre-detection + duplicate castling check, post-move `cand_mat` contempt + swap triggers, Lichess `ponderhit` clock/headroom/`fast_stop`, `ucinewgame` preserving `chess960`) with regression tests.

## [0.4.0] - 2026-12-28

### Natural Sparring, Explainable GM, `SHAMATA_JSON` v2 & Lichess Adaptive Casual
- **Natural Error Curve, Root-Only `Eval-Jitter` & `DiscoveryDepth` (`src/human.rs`, `src/uci.rs`):**
  - Replaced blunt `elo_depth = 4` (`<1500`) with a **`6`-ply club floor** and refined `elo_depth` (`1350..2550+`) with `2550` softmax anchor.
  - Added root-only deterministic/seeded `eval_jitter_amplitude_cp` / `apply_root_eval_jitter` and `discovery_depth_penalty_cp` (strictly `0` leakage to `Objective`/GM, protects forced mates and captures).
  - Fixed `UCI_LimitStrength` blitz scramble timeouts (**`71 → 0` timeouts** across `400g @ 2+0.02`) via sub-second `ultra_scramble`/`tight_scramble` `MultiPV` throttling, `15%/28%` post-search probe headroom (`Objective` untouched), and `scramble_skip_probes`.
  - Verified monotonic `400g` `UCI_Elo` ladder (`2+0.02`, `4C`, `TelemetryLog=<empty>`, `0` crashes, `0` timeouts): `1400 vs 1000` **`+294.61 ± 83.66`** (`84.5%`), `1800 vs 1400` **`+230.16 ± 85.96`** (`79.0%`), `2200 vs 1800` **`+130.94 ± 63.60`** (`68.0%`), `2600 vs 2200` **`+34.86 ± 50.92`** (`55.0%`).
  - Added `SyzygyPath <empty>` runtime clearing and `stop`-vs-`quit` handling (`decide_human_move_fast_stop` emits final `live: false` `SHAMATA_JSON` with `< 40 us` `piece_eval` on explicit `stop` without heavy probes).
- **Threat-Awareness, GM Themes & Root NNUE Piece-Attribution (`src/human.rs`, `src/nnue/{mod,v2}.rs`, `src/main.rs`):**
  - Added isolated `1 MB` TT `probe_null_move_threat` (relative swing `res.score + root_score >= 80 || res.score > MATE_THRESHOLD`, read-only w.r.t. main TT), `classify_move_theme` (12 structural/tactical enums), and counterfactual `piece_attribution_v2` (frozen `output_bucket`, top-8 `piece_eval`, `0%` search-NPS).
  - Added CLI **`shamata eval [FEN]`** reporting static NNUE eval, `wdl_material()`, `ObjWDL`, and top piece attributions.
- **Open `SHAMATA_JSON` v2 Contract & Capability Handshake (`Docs/SHAMATA_JSON_SPEC.md`, `src/uci.rs`, `tools/dev.ps1`, `.github/workflows/ci.yml`):**
  - Added `schema_version: 2`, color-/emoji-free `sharpness_tier` and `risk_tier`, `theme`, `threat_move`, `piece_eval`, and `uci` banner `info string Shamata Capabilities schema_version=2 eval_net=<name> simd=<avx2|scalar>`, validated automatically in `tools/dev.ps1 -Action audit` and `ci.yml`.
- **Single-Owner `HumanPacing` & Lichess Adaptive Casual Sparring (`src/human.rs`, `src/uci.rs`, `src/bin/shamata_lichess.rs`, `src/bin/export_lichess.rs`, `lichess.toml`):**
  - Added interruptible `HumanPacing` (`default false`, not in `is_active()`, `0` on `Objective`/`<25s`/TB/mate/`1` legal move, `<= 2000 ms` cap).
  - Added `adapt_elo_to_human = "casual"`, `human_elo_offset = -250`, `unrated_human_elo = 1500`, **unconditional hard `Rated` guard** (never downgrades Rated games), `ActiveGamesState` multi-slot casual (`1` exclusive Rated slot, `1..=4` parallel casual with isolated TT/pool + race-free `pending_accepts`), Windows `share_mode(0)` `BotInstanceLock`, Casual GM (`>= 2450`) book/TB retention, and `export_lichess` `include_casual = false` filter.
- **`shamata-bug-hunter` L3 Audit:** Caught and fixed `P0` (`quit`/`stop` skipping final `SHAMATA_JSON` v2 in `dev.ps1`/`ci.yml` & GUI `go infinite`/`stop`), `P1` (`pending_accepts` race on multi-slot casual), and `P2` (relative null-move threat swing, first-max tiebreak, Casual GM book/TB runtime gate, `is_rated` logging).

## [0.3.0] - 2026-12-27

### `SHNN` v2 (`gen13_v2.nnue`), Wave 4 `damp_rule50`, Material-Dependent WDL & `SHAMATA_JSON 2.0`
- **Embedded `SHNN` v2 Default Network (`nets/gen13_v2.nnue`):** Upgraded compile-time `<embedded>` network to `"gen13-v2-58m"` (`HalfKAv2-hm`, `12` horizontally mirrored king-buckets, `HL = 768`, `8` output-buckets, lazy Finny-tables, `14,181,968` B, 64-byte aligned).
  - Trained on **`58,367,908` pure RL positions** (`gen11_s1..s4` `20.28M` @ `10k` + `gen13_s1..s3` `38.09M` @ `20k` with high-`halfmove` preservation) using decoupled `out_delta` (`wd=0.01`), sparse `ft_delta` (`wd=1.0, lr_scale=0.25, eps=2e-5`), and `wdl_lambda=0.00` (**`val_loss = 0.001508` < `0.00155`**, zero overfit over 8 cosine epochs).
  - Standalone `fastchess` promotion gate vs `0.2.2-base` (`gen11_c768`, `600` games @ `2+0.02`, `4C`, no `EvalFile`): **`+36.03 ± 23.75 Elo`** (`+255 =152 -193`, `55.17%`, **`LOS 99.86%`**).
  - Standalone GA verification matches: **`0.3.0` vs `0.20.0` (HCE)** `200g @ 2+0.02`: **`+126.97 ± 41.89 Elo`** (`67.50%`, `LOS 100.00%`); **Lazy SMP `4T vs 1T`** `40g @ 3+0.03`: **`+240.82 ± 111.15 Elo`** (`80.00%`, `LOS 100.00%`); **`0.3.0` vs `0.2.1`** clean `2C` `5+0.05` (`200g`, `Hash=32`): **`+27.85 ± 36.64 Elo`** (`54.00%`, `LOS 93.35%`) & `2+0.02` (`800g` pooled `2C`): **`+14.77 Elo`** (`LOS ~94.4%`).
  - `bench 9 1`: **`1,966,376` nodes** in `1,126 ms` (**`1,746,337 nps`**, `-19.9%` nodes vs `gen11_c768`), bit-identical between AVX2 (`1.26×`) and `scalar-nnue` (`1,387,703 nps`).
  - Tracked in Git allowlist (`!nets/gen13_v2.nnue` in `.gitignore`) so CI builds remain self-contained.
- **`P1` Finny `net_id`-Invalidation (`src/nnue/{network,v2,mod}.rs`):** Added monotonic `AtomicU64` `net_id` on `NnueNetwork` and 48-slot `finny_net_id` invalidation in `AccumulatorStackV2::reset_root` plus `pool.clear()` on `EvalFile` hot-swap (`src/uci.rs`).
- **`P1` FEN King- & Rank-Validation (`src/board.rs`):** Rejected missing/duplicate kings and malformed rank counts in `Board::from_fen` before `SHNN` v2 `KING_BUCKET_TABLE` indexing, with regression test.
- **Search Wave 4 (`src/search.rs`, `5,000` SPRT games vs `0.3.0-v2-base`):**
  - Kept **`W4.4 damp_rule50`** (`halfmove >= 24`, max `25%` damping at `halfmove == 100`, `|eval| < 20_000`): **`+10.08 ± 16.44 Elo`** (`+360 =309 -331`, `51.45%`, **`LOS 88.55%`**, `LLR +0.68`, exact `1,966,376` nodes `0%` bloat).
  - Reverted `W4.1a RfpScale92` (`-3.82`), `W4.5 QuietSeePruning` (`-4.17`), `W4.2 tt_pv v2` (`+1.39`), and `W4.3 prev_move_corr` (`+0.35`).
- **Material-Dependent `ObjWDL` & `HumanWDL` (`src/board.rs`, `src/human.rs`, `src/search.rs`, `src/uci.rs`, `src/bin/shamata_lichess.rs`):**
  - Added `Board::wdl_material()` (`17..=78`) and calibrated smooth `poly3(m)` parameters (`PA`, `PB`) on `67,902` `ply < 140, |cp| <= 1200` samples from `700` `depth=9` `gen13_v2` self-play games (`Val NLL: 0.861899 -> 0.813110`, `Binned-RMSE: 0.0695 -> 0.0561`, `-19.3%`).
  - `HumanGM` (`Balanced`) vs `Objective` blitz validation (`400` games @ `5+0.05`, `4C`): **`-13.03 ± 26.46 Elo`** (`+119 =147 -134`, `48.12%`, zero strength collapse).
- **Additive `SHAMATA_JSON 2.0` Expansion (`src/search.rs`, `src/human.rs`):** Added `seldepth`, `nps`, `time_ms` (top-level) and `tension_cp` (in `candidates[]`) strictly additively with hardened `escape_json_str` control-char escaping and full backwards-compatibility tests.
- **Bundled `0.2.2` Enhancements:** Includes the previously local-only `src/tt.rs` duplicate-write skip, `qsearch` draw/evasion cap, `pvs` `in_check`/`double_ext` cap, `shamata_lichess` telemetry/filters/`HTTP 429` backoff, and `364`-FEN `data/hard_lichess.epd`.

## [0.2.2] - 2026-12-26

### Lichess Grill Hardening, 10T TT-Perf & Rich Telemetry
- **Zero-Behavior-Change TT Duplicate-Write Skip (`src/tt.rs`):** Skip both atomic stores in `TranspositionTable::store()` when `old_key == key && matched_old_data == new_data` to eliminate redundant MESI RFO cache-line ping-pong across Lazy SMP threads (exact `2,418,143` nodes on `bench 9 1`; idle `10T` probes: `bench 11 10` `9.93M -> 9.97M nps`, `K1W80oFk_m89` `15.32M -> 15.80M nps`, `o6kygfg8_m83` `14.77M -> 14.81M nps`). Added `duplicate_store_preserves_exact_entry` unit test.
- **`qsearch` Draw-Check & Check-Evasion Cap (`src/search.rs`):** Added `halfmove >= 100 || is_search_repetition(ply) || is_insufficient_material()` draw checks inside `qsearch` and capped unbounded `in_check` evasions at `qply >= 8`. Added `qsearch_caps_check_evasions_on_multi_queen_endgame` regression test.
  - Validated via `fastchess` (`2+0.02`, `Hash=16`, `1T`, `openings.epd`, `400` games) vs `0.2.1`: **`+6.95 ± 24.23 Elo`** (`+134 =140 -126`, `51.00%`, `LOS 71.34%`).
- **`pvs` Check- & Double-Singular Extension Cap (`src/search.rs`):** Guarded `in_check` extensions with `ply < (root_depth * 2).max(12)` and capped double singular extensions per path at `double_ext < 6`. Eliminated multi-queen `seldepth 63` collapse (`IODSb5R3 m61 10T`: `d=7 -> d=12`, `seldepth 63 -> 50`; `m60 1T`: `d=8 -> d=11`, `seldepth 63 -> 38`).
  - Validated via `fastchess` (`2+0.02`, `Hash=16`, `1T`, `openings.epd`, `400` games) vs `0.2.2-qs`: **`+5.21 ± 24.94 Elo`** (`+129 =148 -123`, `50.75%`, `LOS 65.92%`).
- **Lichess Bot Telemetry, Filters & `HTTP 429` Hardening (`src/bin/shamata_lichess.rs`, `lichess.toml`):**
  - Deserialized `clock` (`initial`/`increment`) and `speed` from `gameFull`; passed `eval_net_name` into `run_game_session`; enriched `game_start` (with reconnect dedup), `move` (`nps`, `move_budget_ms`, `tb_hit`, `eval_delta_cp`, 8-move `pv`), and `game_end` (`our_color`, `plies`).
  - Added `accept_casual_bots` (`false` in `lichess.toml`) and raised `min_initial_sec` / `min_estimated_sec` to `180` to block `1+0` bullet and unrated BOT mismatches while keeping human casual sparring open.
  - Added short `HTTP 429` backoff retries on `send_move` (`250ms`/`500ms`) and `accept_challenge` (`1500ms`), plus unit test `game_full_deserializes_clock_and_speed_and_filters_casual_bots`.
- **Hard-Position Regression Suite (`data/hard_lichess.epd`):** Re-exported `357` hard positions from `40` live Lichess games (`0` parse errors) and appended `7` missed-win / multi-queen collapse positions (`364` total).

## [0.2.1] - 2026-12-20

### WDL Calibration, `HumanGM` Blitz Recovery & Reliability
- **`gen11_c768` Empirical WDL Recalibration (`src/human.rs`):** Recalibrated `compute_objective_wdl` from `gen9_p26` `(a=200.0, b=105.0)` to `(a=262.0, b=199.0)` on `58,089` `ply < 140` (`71,540` total) `depth >= 9` self-play samples (binned RMSE `0.1254 -> 0.0344`) and re-anchored `compute_human_wdl` to `(262.0, 210.0)` with strict monotonicity and clamp invariants.
- **`HumanGM` Blitz Recovery (`src/human.rs`):** Tightened blitz `adjust_limits` thresholds (`<200 ms` -> `MultiPV=1`, `<750 ms` -> `MultiPV=2` when `!broadcast_json`), added `<8`-ply `Balanced` GM swap guard, tightened `volatility_cp`/`opp_only_move_gap` selectivity, and capped fast blitz `probe_move_risk` budgets at `2,000` nodes while keeping `HumanMode=false && BroadcastJson=false` zero-extra-probe parity (`bench 9 1` = `2,418,143` nodes).
  - Validated via `fastchess` (`5+0.05`, `openings.epd`, `400` games): **`+10.43 ± 23.73 Elo`** (`+123 =166 -111`, `51.50%`, `LOS 80.60%`) vs `Objective` (recovered from `-79.5 ± 42.2 Elo`).
- **`datagen.rs` & Bug-Hunter Hardening:** Fixed `play_single_game` terminal-opening retry in `src/bin/datagen.rs`, and added regression tests for en-passant pins, Zobrist/polyglot parity, 50-move/3-fold/underpromotion checks, Lazy SMP `4T` `stop`/`ucinewgame`/`Hash` resize stress, `HumanGM` bounds, and corrupt/empty JSONL exporter cases (`81/81` tests across default + `lichess`).
- **Dependencies & Docs Hygiene:** Updated `toml` (`0.8 -> 1.2`) while keeping `native-tls = "=0.2.14"` pinned for `windows-gnu` builds, scrubbed stale `0.1.0`/`gen9_p26` refs, updated `Docs/ROADMAP.md` & `Docs/CONCEPT.md` for `0.3.0 -> v1.0`, and refreshed `release/SHA256SUMS.txt` with verified `0.1.0`, `0.2.0`, and `0.2.1` binary hashes (`x86-64-v2` `shamata.exe` bundled into `Shamata`).

## [0.2.0] - 2026-12-19

### Stronger Embedded Net (`gen11_c768.nnue`) & `SHNN` v2 Runtime Readiness
- **Embedded `gen11_c768.nnue` Default Network:** Upgraded compile-time `<embedded>` network to `nets/gen11_c768.nnue` (`20.28M` pure self-play RL positions, `789,570` B, 64-byte aligned, `SHNN` v1).
- **Verified Strength & Search Efficiency:**
  - `bench 9 1`: **`2,418,143` nodes** in `1,151 ms` (**`2,100,906 nps`**, `-16.9%` nodes vs `0.1.0`).
  - `0.2.0` vs `0.1.0` (`400` games @ `2+0.02`): **`+95.3 ± 29.1 Elo`** (`63.38%`, `LOS 100.0%`).
  - `0.2.0` vs `shamata-0.20.0.exe` (`200` games @ `2+0.02`): **`+100.0 ± 45.1 Elo`** (`64.00%`, `LOS 100.0%`).
  - Lazy SMP `4T vs 1T` (`40` games @ `3+0.03`, `Hash=64`): **`+214.9 ± 87.2 Elo`** (`77.50%`, `LOS 100.0%`).
- **`SHNN` v2 Runtime Infrastructure (`src/nnue/v2.rs`):** Added `HalfKAv2-hm` (`12` mirrored king buckets, `HL=768`, `8` output buckets) inference & Finny-tables ready for `50M+` training runs in `0.3.0`.
- **Quality Gates:** `69/69` unit tests passing, `tools/dev.ps1 -Action audit` green, and bundled in [Inectha/Shamata-GUI](https://github.com/Inectha/Shamata-GUI).

## [0.1.0] - 2026-12-19

### First Stable Standalone NNUE Release
- **Embedded `gen9_p26.nnue` Default Network:** Promoted `nets/gen9_p26.nnue` (`shamata-gen9-p26`, `789,570` B, 64-byte aligned, `0` bytes extra binary size) to compile-time `<embedded>` default. `shamata.exe` now runs at full tournament strength out of the box with no external `.nnue` file required (`nets/bootstrap.nnue` and `build_bootstrap_bytes()` remain as deterministic test references).
- **Verified Standalone Performance & Strength:**
  - `release/shamata-0.1.0.exe` `bench 9 1`: **`2,910,193` nodes** in `1,320 ms` (**`2,204,691 nps`**).
  - Standalone `<embedded>` vs `shamata-0.20.0.exe` (`100` games @ `2+0.02`, no `EvalFile`): **`+52.5 ± 53.7 Elo`** (`+47 =21 -32`, `57.50%`, `LOS 97.51%`).
  - Node-identical `gen9_p26` + Phase 3 vs `shamata-0.20.0.exe` (`200` games @ `2+0.02`): **`+90.6 ± 40.3 Elo`** (`LOS 100.0%`).
  - Lazy SMP `4T vs 1T` (`40` games @ `3+0.03`, `Hash=64`): **`+202.6 ± 108.5 Elo`** (`LOS 100.0%`).
- **Quality Gates:** `tools/dev.ps1 -Action audit` green (`0` warnings, `55/55` tests), `cargo test --features lichess` green (`66/66` tests), CI (`main`) & multi-platform `Build & Publish Release` (`v0.1.0`) green.
- **GitHub & Shamata App Integration:** Tracked `nets/gen9_p26.nnue` in git (`.gitignore` allowlist) and added `.github/workflows/notify-shamata-app.yml` to dispatch `engine-updated` to `Inectha/Shamata` on `v*` tags.

### Deferred to `0.2.0`
- `gen11` (`15M–25M` homogeneous RL / Stockfish-rescore dataset) per `[L10]`.
- `SHNN` v2 runtime (`HalfKAv2-hm`, `12` king buckets, `HL=768`, `8` output buckets, Finny-tables) per `[L07]`.

## [0.1.0-rc.2] - 2026-12-19

### Added
- **Lichess Hard-Position Exporter (`src/bin/export_lichess.rs`):** Zero-dependency JSONL exporter filtering `BOT` games for high `volatility_cp`, `tension_cp`, and eval swings with FEN deduplication and unit tests (`2/2`). Exported `69` hard positions to `data/hard_lichess.epd`.
- **Additive `SHAMATA_JSON` 2.0 Telemetry:** Added `tb_hit`, `move_budget_ms`, and `ponder_hit` to `SearchResult` and `SHAMATA_JSON` output with backwards-compatibility unit tests.
- **`SHNN` v2 Architecture Contract (`Docs/NNUE_SPEC.md` Section 7):** Full specification for `HalfKAv2-hm` (`12` horizontally mirrored king buckets, `HL = 768`, `8` output buckets, `AVX2` `i16`/`i32` overflow proof, and `SearchMemory` Finny-tables).

### Validated & Changed
- **Lazy SMP Multi-Core Scaling Verified:** `Shamata-4T` vs `Shamata-1T` (`40` games @ `3+0.03`, `Hash=64`, `gen9_p26.nnue`): **`+202.6 ± 108.5 Elo`** (`+25 =11 -4`, `76.25%`, `LOS 100.00%`).
- **Bootstrap & Embedded Tests Split:** Split `src/nnue/mod.rs` test into `deterministic_bootstrap_generator_produces_valid_shnn_v1` and `embedded_network_alignment_and_loader_contract` (`55/55` tests passing).
- **Phase 5A/5B Honest Gates Logged:** `gen10` (`gen10_clean` `+1.2 Elo`, `gen10_hce_g9` `-3.0 Elo`) and `CalmTempo10` (`-4.1 Elo`, reverted) documented in `Docs/SPRT_LOG.md` and `Docs/PM_LESSONS.md` (`[L10]`). Search strength matches `v0.1.0-rc.1` (`bench 9 1`: `3694232` bootstrap / `2910193` `gen9_p26.nnue`).

## [0.1.0-rc.1] - 2026-12-19

### Added
- **Clean Rust Core (Phase 0):** Original UCI chess engine foundation separated from legacy HCE (`0.20.0` baseline).
- **NNUE Inference & Incremental Accumulator (Phase 1):**
  - `"SHNN"` v1 binary format (`Docs/NNUE_SPEC.md`) with `ARCH_ID = 1`: Dual-Perspective `(768 -> 512)x2 -> 1` `Chess768` `SCReLU`.
  - 64-byte aligned weights and ply-indexed lazy `AccumulatorStack` in `Searcher` (zero NNUE state in `Board`).
  - Overflow-proof `AVX2` SIMD inference (`1.19x` faster than scalar baseline, bit-identical output).
  - UCI option `EvalFile` with compile-time embedded `<embedded>` (`nets/bootstrap.nnue`).
- **Training Pipeline & Self-Play Datagen (Phase 2):**
  - Multi-threaded `datagen` and `train_nnue` Rust binaries plus GPU training script (`tools/train_gpu.py`).
  - Validated `gen9_p26.nnue` passing formal `fastchess` SPRT `[0, 10]` against classical `shamata-0.20.0.exe` (`+37.8 ± 19.1 Elo`, `LOS 100%`, `914` games).
- **NNUE Search Tuning (Phase 3):**
  - `MultiTableCorrHist16K`: 16K `i16` Pawn + split White/Black Non-Pawn correction history (`-12.1%` nodes, `+9.3 Elo` SPRT).
  - `FractionalLmr1024`: `LMR_SCALE = 1024` fractional LMR (`-8.5%` nodes, `+24.9 Elo` SPRT H1 Pass, `LOS 99.97%`).
  - Cumulative Phase 3 improvement: `+10.43 ± 9.28 Elo` vs Phase 2 (`3000` games), reaching **`+90.6 ± 40.3 Elo`** vs classical `shamata-0.20.0.exe` (`200` games).
- **HumanGM & Broadcast Studio Layer (Phase 4):**
  - Reusable `Box<SearchMemory>` + `pin_nnue` + `qsearch_eval_and_static` in `probe_move_risk`.
  - Recalibrated `ObjWDL` (`a = 200.0, b = 105.0`) and `HumanWDL` (`200.0 / 115.0` anchor) on `323,877` `depth >= 9` positions.
  - Additive `"eval_net"` field in `SHAMATA_JSON` broadcast telemetry.
  - Native Lichess Bot (`shamata_lichess`) synced and validated (`11/11` bot tests, `63/63` core tests).
- **GitHub Automation & Release Infrastructure:**
  - Custom Shamata NNUE emblem (`assets/shamata-nnue-logo.jpg`).
  - GitHub Actions CI (`fmt`, `clippy -D warnings`, `test`, `bench`, `lichess` feature check).
  - Automatic Release & Release Candidate builds on **both** `Cargo.toml` version bumps on `main` and `v*` tag pushes (**Windows x64 portable**, **Windows x64 AVX2/v3**, **Linux x64**, plus `SHA256SUMS.txt`).
  - `tools/bump_version.ps1` helper for safe SemVer / RC bumps and tagging.
