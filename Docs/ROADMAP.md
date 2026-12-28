# Shamata NNUE — Roadmap

## Fase 0 — Schone kern & placeholder-eval (`0.1.0`) — *Afgerond*
- [x] Schone `Cargo.toml` (`0.1.0`), `Docs/DEV_LOG.md`, `Docs/SPRT_LOG.md`, `tools/dev.ps1`.
- [x] Kernmodules geporteerd zonder `eval_weights.rs`, `texel_tuner`, `shamata_trainer`, `shamata_arena`.
- [x] `board.rs` en `human.rs` ontkoppeld van HCE.
- [x] Minimale materiaal + tempo placeholder-eval (`cargo test` 42/42 groen, `bench` draait).
- [x] Eerste `fastchess` smoke-match tegen `shamata-0.20.0.exe` (`fastchess v1.8.3` + `UHO_Lichess_4852_v1.epd`).

## Fase 1 — NNUE-inferentie & incrementele accumulator — *Afgerond*
- [x] `Docs/NNUE_SPEC.md` vastleggen (featureset, kwantisatie, `.nnue`-formaat).
- [x] Incrementele accumulator (`[i16; HL]` per perspectief) koppelen aan `make_move` / `unmake_move` / null-move in `Searcher`.
- [x] Scalar referentie-inferentie + SIMD-versnelling (`AVX2` + scalar fallback).
- [x] UCI-optie `EvalFile` + ingebed standaardnetwerk (`include_bytes!`).
- [x] Unit tests: incrementele accumulator == full-recompute over perft/random games.

## Fase 2 — Datageneratie & Netwerktraining — *Afgerond*
- [x] Self-play / rescoring pipeline (depth/nodes, filtering van checks/captures/extreme scores).
- [x] Trainingsloop (`src/bin/train_nnue.rs` multi-threaded AdamW `SCReLU`) met WDL + eval target mix.
- [x] Eerste eigen `.nnue` netwerk valideren met `fastchess` SPRT tegen `shamata-0.20.0.exe`.

## Fase 3 — Search-afstemming op NNUE — *Afgerond*
- [x] Evaluatie-afhankelijke search-parameters herijken voor NNUE-schaal: `FractionalLmr1024` (`LMR_SCALE=1024`, `hist/8`, `(r+256)>>10` → SPRT H1 Pass `+24.9 Elo`, `-8.5%` nodes); D1-waarden voor `RFP` (`80*d`), `Razoring` (`250*d`) en `NMP` (`2+d/4`) gevalideerd (agressievere varianten via H0/neutrale SPRT gerevert).
- [x] `CorrectionHistory` en `TEMPO` afstemmen via `fastchess` SPRT (`elo0=0, elo1=10`): `MultiTableCorrHist16K` (`16K` `i16` Pawn + gesplitste White/Black Non-Pawn → `+9.3 Elo`, `LOS 97.36%`, `-12.1%` nodes); cumulatieve Fase 3 eind-SPRT `+10.43 +/- 9.28 Elo` (`nElo +13.98`, `LOS 98.62%`, `LLR +2.22`) vs `shamata-fase2-base`. `TEMPO` in `is_calm_node` (`101.125` quiet PGN-paren → `+10.30 cp` vs `30 cp`) gedocumenteerd en doorgeschoven naar Fase 5B (`[L08]`).

## Fase 4 — Human & Broadcast-laag op NNUE — *Afgerond*
- [x] Stijl- en `HumanMode`-gedrag afstemmen zonder HCE-scalars: één herbruikbare `Box<SearchMemory>` + `pin_nnue` + `Searcher::qsearch_eval_and_static` in `probe_move_risk` (`0–1` allocaties/zet), `HumanGM` vs `Objective` gevalideerd (`400`p `@ 5+0.05`: `-1.74 +/- 23.75 Elo`, `4` vs `6` verloren `+200 cp`-stellingen) en `shamata_lichess.exe` gesynct (`11/11` tests groen).
- [x] `UCI_ShowWDL` en `SHAMATA_JSON` opnieuw kalibreren op NNUE-centipawns: `ObjWDL` (`a = 200.0, b = 105.0`) + `HumanWDL` (`200.0 / 115.0`-anker) geijkt op `323.877` `depth >= 9`-posities uit `gen9_p26`-PGN's, additief `"eval_net"` in `SHAMATA_JSON` + alle tests/contracten groen.

## Fase 5 — Zelf-Versterkende RL-Schaalsprong, Architectuurevolutie (`SHNN` v2) & Autonomous Readiness
### 5A — Deep Self-Play RL Flywheel (doorbreken HCE-plafond op `Chess768`)
- [x] **Generatie-poort `gen10` getest (`5.36M–8.16M` posities):** GPU-runs `gen10_clean` (`8.16M`, `val_loss=0.002350`, SPRT `+1.2 ± 34.9 Elo`), `gen10_hce_g9` (`5.36M`, `val_loss=0.001909`, SPRT `-3.0 ± 23.7 Elo`), `gen10_hce_g9_g5` (`6.81M`, `val_loss=0.002039`) en `gen10_ft_g9` (fine-tune afgewezen). `gen9_p26` blijft sterkste net; les `[L10]` vastgelegd (vereist homogene diepe RL-data of externe SF-rescore).
- [x] **Promotie `<embedded>` naar `gen9_p26.nnue` (`0.1.0` GA):** `src/nnue/network.rs` embedt nu `nets/gen9_p26.nnue` (`shamata-gen9-p26`, `789,570` B, 64-byte aligned); tests in `src/nnue/mod.rs` en `src/eval.rs` opgesplitst tussen bootstrap-generator en embedded `gen9_p26`. Standalone `fastchess` verificatie vs `shamata-0.20.0.exe` (`100g @ 2+0.02`, geen `EvalFile`): **`+52.5 ± 53.7 Elo` (`LOS 97.51%`, `57.50%`)**.

### 5B — Architectuursprong (`SHNN` v2) & Search Wave 2
- [x] **`Docs/NNUE_SPEC.md` v2 Contract (`HalfKAv2-hm`, `12` king-buckets, `HL=768`, `8` output-buckets, Finny-tables):** Volledig gespecificeerd inclusief `AVX2` `i16`/`i32` overflow-bewijs (`96 * 16_516_350 = 1_585_569_600 < i32::MAX`) en exact binair formaat (`14_181_968 B`). *Rust runtime-implementatie bewust doorgeschoven naar `0.2.0` tot `gen11` (`>15M–20M` posities) per `[L07]`.*
- [x] **Search Wave 2 (atomair getest + Lazy SMP):** (a) `CalmTempo10` getest & gerevert (`-4.1 ± 25.8 Elo`, `338g`, `LLR -0.31`); (b) `cap_hist` (`[[[i16; 6]; 64]; 12]`) geverifieerd in `SearchMemory`/`MovePicker`; (c) Lazy SMP `4T vs 1T` (`40g @ 3+0.03`, `Hash=64`): **`+202.6 ± 108.5 Elo` (`+25 =11 -4`, `76.25%`, `LOS 100.00%`)**.

### 5C — Lichess Feedback Loop, Studio 2.0 & CI-Pipeline — *Afgerond*
- [x] **Lichess Hard-Position Exporter & Telemetrie:** Zero-dependency `src/bin/export_lichess.rs` met JSONL-parsing, `BOT`-filter, `volatility`/`tension`/`swing`-selectie, FEN-deduplicatie & unit tests (`2/2`); `69` harde posities geëxporteerd naar `data/hard_lichess.epd` (`0` parse errors).
- [x] **Additieve `SHAMATA_JSON` 2.0 & Regressie-Tooling:** `tb_hit`, `move_budget_ms` en `ponder_hit` additief toegevoegd aan `SearchResult` en `SHAMATA_JSON` (backwards-compatibility unit tests groen) + `tools/dev.ps1 -EvalFile` geverifieerd.

## `0.2.0` — Bewezen `gen11_c768` Release, Kwaliteitshardening & WDL-Herijking
*Herzien door `shamata-pm` + `shamata-bug-hunter` (2026-12-19): `gen11_c768.nnue` is de `0.2.0`-kern; `SHNN` v2 (`gen12_v2`) blijft schoon in de codebase maar geparkeerd voor `0.3.0` per `[L13]`.*

- [x] **M1 — `gen11` Pure Eigen RL (`20.28M` posities, `C:\ShamataData\gen11\`, `--nodes 10000 --hash 2 --random-plies 2`):**
  - [x] `M1.1`: `C:\ShamataData\` inrichten, `60s` `[L05]` throughput-audit (`938 pos/s`, `200g`) + `train_gpu.py` CUDA smoke-check.
  - [x] `5M` (`s1`: `5,105,268` pos, `976 pos/s`) checkpoint gate: **`+88.7 ± 59.0 Elo` (`LOS 99.91%`)** met `bs=16384, lr=0.001, wdl=0.00` (**GO**).
  - [x] `10M` (`s1+s2`: `10,172,436` pos) checkpoint gate: **`+49.0 ± 35.6 Elo` (`LOS 99.70%`)** vs `gen9_p26` (**ADAPT → `s3`**).
  - [x] `20M` (`s1..s4`: `20.28M` pos) eindpoort: **`gen11_c768.nnue` = `+68.6 ± 39.3 Elo` (`LOS 99.98%`, `200g`, `-16.9%` nodes)** vs `gen9_p26` (**M1 FINAL PASS**).
- [x] **M2 — `SHNN` v2 Runtime (`HalfKAv2-hm`, `HL=768`, `8` Output-Buckets, Lazy Finny-Tables) & GPU-Trainer v2:**
  - [x] `enum NnueState { V1(Box<AccumulatorStack>), V2(Box<AccumulatorStackV2>) }` (zero `V1`-regressie: exact `2,910,193` nodes @ `2.198M NPS`).
  - [x] `tools/train_gpu.py --arch v2` met dubbele gefuseerde factorizer.
  - [x] Unit tests (`finny == full`, `avx2_v2 == scalar_v2`) + v2 `bench 9 1` = **`2.010M NPS`** (`>= 1.90M NPS` PASS).
- [x] **M3 — `gen12_v2` Validatie-Gate (Afgesloten / Geparkeerd naar `0.3.0` per `[L13]`):**
  - [x] `gen12_v2` (`20.28M` posities, `7.08M` params) verloor `-115.2 ± 43.0 Elo` vs `gen11_c768` (`val_loss 0.001638` vs `0.001550`, `-6.8%` NPS). Runtime blijft behouden; opschaling pas bij `50M–100M+` posities.
- [x] **M4 — Search Wave 3 (afgerond op `gen11_c768.nnue`, `6,800` SPRT-partijen):**
  - [x] `4a` — `tt_pv` tracking → **Rejected & Reverted** (`-3.3 ± 12.0 Elo`, `2000g`, `LLR -1.52`).
  - [x] `4b` — `cont_corr_hist` → **Rejected & Reverted** (`-5.7 ± 13.1 Elo`, `1600g`, `LLR -1.63`).
  - [x] `4c` — Post-LMR `do_deeper_search` / `do_shallower_search` → **Rejected & Reverted** (`-4.3 ± 12.9 Elo`, `1600g`, `LLR -1.42`).
  - [x] `4d` — `rule50` eval-scaling → **Rejected & Reverted** (`-3.5 ± 12.8 Elo`, `1600g`, `LLR -1.28`).
  - [x] `4e` — `Node-TM` reeds geïmplementeerd via `compute_effective_soft_ms` + `pv1_root_nodes` in `src/search.rs`.
- [x] **M5 — `bug-hunter` Hardening, Embedded Promotie & `0.2.0` GA:**
  - [x] `bug-hunter` fixes (uit statische audit 2026-12-19):
    - [x] **`P1`:** `src/syzygy.rs:78-86` — `probe_root_move` `halfmove + |dtz| > 100` / cursed-win check naar `0` + regressietest.
    - [x] **`P1`:** `src/nnue/network.rs:382-387` — schrap onnodige `~790 KB` V1-allocatie bij `from_bytes_v2` via `NnueWeightsKind`.
    - [x] **`P2`:** `src/nnue/network.rs:290-322` — defensieve header/bounds/magic/version guard in `pub fn from_bytes_v2`.
    - [x] **`P2`:** `src/uci.rs:259-269,324-354` — log `SyzygyPath` error + expliciet `broadcast_json` root-TB besluit.
    - [x] **`P2`:** `src/book.rs:162,190` — `weight == 0` filter + corrupt/lege `.bin` tests.
    - [x] **`P2`:** `tools/train_gpu.py:313-322` — volledige 64B header-validatie in `load_shnn_into_model`.
  - [x] `bug-hunter` `0.2.0` campagne: `06-book-and-syzygy` (`L2`), `07-datagen-and-trainer` (`L2`), `02-nnue-v1-v2-simd` (`L3`, `scalar-nnue` vs `AVX2` `61/61` tests + exact `2,418,143` nodes `bench 9 1` pariteit) & `04-uci-and-shamata-json` (`L2`, live `SHAMATA_JSON` 2.0) geverifieerd; `0` open `P0/P1`-bugs.
  - [x] Embedded promotie in `src/nnue/network.rs`: `include_bytes!("../../nets/gen11_c768.nnue")` (`"gen11-c768-20m"`, tests groen per `[L11]`), versie `0.2.0`, `lichess.toml`, `shamata_lichess.exe` rebuild, `release/shamata-0.2.0.exe` + `release/shamata_lichess-0.2.0.exe`.
  - [x] **Standalone `0.2.0` GA-validaties:**
    1. **`+95.3 ± 29.1 Elo`** (`400g @ 2+0.02`, **`LOS 100.00%`**) vs `0.1.0` GA (`gen9_p26`) — **PASS!**
    2. **`+100.0 ± 45.1 Elo`** (`200g @ 2+0.02`, **`LOS 100.00%`**) vs `shamata-0.20.0.exe` (HCE) — **PASS!**
    3. `bench 9 1` idle (`0.2.0` GA): **`2.101M NPS`** (`2,418,143` nodes, `-16.9%` vs `0.1.0`) — **PASS!**
    4. Lazy SMP `4T vs 1T`: **`+214.9 ± 87.2 Elo`** (`40g @ 3+0.03`, `Hash=64`, **`LOS 100.00%`**) — **PASS!**
    5. `HumanGM` (`0.2.0` `MultiPV=3`) vs `Objective`: `-79.5 ± 42.2 Elo` (`200g @ 5+0.05`) — **opgepakt in `0.2.1` M6 (`[L14]`)**.
    6. `tools/dev.ps1 -Action audit` + `cargo test --features lichess`: **`69/69` groen, `0` warnings** — **PASS!**

## `0.2.1` — Post-`0.2.0` M5/M6 Hardening, WDL-Herijking (`[L09]`) & `HumanGM` Blitz-Herstel (`[L14]`)
- [x] **`P2` `datagen.rs:459-462` & `bug-hunter` L2-campagne (`2026-12-20`):**
  - [x] Begrensde `sample_playable_start_board` retry/reset-loop bij terminale openingsposities + regressietest (`src/bin/datagen.rs`).
  - [x] `01-movegen-and-board` (`L2`), `03-search-and-tt` (`L2`, Lazy SMP `4T` `stop`/`ucinewgame`/`Hash` stress), `05-human-and-wdl` (`L2`, WDL-invariants, `±MATE_THRESHOLD`, `UCI_Elo 800..3000`, `Objective` zero-extra-probe) & `08-lichess-bot-and-exporter` (`L2`) geverifieerd; `0` open `P0/P1/P2`-bugs.
- [x] **Gezamenlijke `ObjWDL` + `HumanWDL` herijking (`[L09]`):** op `71.540` `depth >= 9` `gen11_c768`-posities uit `600` partijen (`58.089` `ply < 140` & `|cp| <= 1000` fit: `a = 262.0, b = 199.0`, `Binned-RMSE = 0.0344` vs `0.1254` op `gen9_p26`; `HumanWDL` `(262.0, 210.0)`-anker, `.clamp(35.0, 265.0)` / `.clamp(185.0, 380.0)`).
- [x] **`HumanGM` blitz-herstel (`[L14]`):** `adjust_limits` (`<200ms MultiPV=1`, `<750ms MultiPV=2`), `<8`-ply `Balanced` guard, `2_000`-node blitz risk probe; `400`-partijen `5+0.05` `fastchess` validatie vs `Objective`: **`+10.43 ± 23.73 Elo` (`LOS 80.60%`, `51.50%`)**.
- [x] **`0.2.1` Kwaliteitspoort & Hygiene:** `tools/dev.ps1 -Action audit` (`69` base tests, `bench 9 1` = exact `2,418,143` nodes) + `--features lichess` (`12/12`) + `--features scalar-nnue` (`62/62`) + `SHNN` v2 runtime tests (`3/3`) groen (`0` warnings), `toml 1.2` (`native-tls = "=0.2.14"` gepind), docs & `SHA256SUMS.txt` gesynct.

## `0.2.2` — Lichess Grill-Hardening, 10T TT-Perf & Telemetrie
- [x] **Docs & EPD-regressieset:** `Docs/BENCHMARKS.md` `0.2.1 (M6)`-rij verduidelijkt + schone idle baseline (`1082 ms` / `2234882 nps`) en `data/hard_lichess.epd` ververst (`357` geëxporteerd + `7` gemiste winsten/collapses = `364` posities).
- [x] **Non-functional 10T TT-perf (`src/tt.rs`):** Sla dubbele atomaire stores over bij `old_key == key && old_data == new_data` (exact `2,418,143` nodes op `bench 9 1`, `bench 11 10` `9.93M → 9.97M nps`, `K1W80oFk_m89` `+3.1%`).
- [x] **`qsearch` safety patch (`src/search.rs`):** `halfmove >= 100 || is_search_repetition(ply) || is_insufficient_material()` in `qsearch` + `qply >= 8` check-evasion cap (`fastchess` `400g @ 2+0.02`: **`+6.95 ± 24.23 Elo`**, `LOS 71.34%`).
- [x] **`pvs` check- & double-singular extensie cap (`src/search.rs`):** `in_check` guarded door `ply < (root_depth * 2).max(12)` en `double_ext < 6` (`IODSb5R3 m61 10T`: `d=7 → d=12`, `seldepth 63 → 50`; `fastchess` `400g @ 2+0.02`: **`+5.21 ± 24.94 Elo`**, `LOS 65.92%`).
- [x] **`shamata_lichess` telemetrie, filters & `429`-backoff (`src/bin/shamata_lichess.rs`, `lichess.toml`):** `eval_net`, `eval_file`, `speed`, `tc`, `move_overhead_ms`, `ponder`, `book_file` in `game_start` (met reconnect-dedup); `nps`, `move_budget_ms`, `tb_hit`, `eval_delta_cp` en 8-zet `pv` in `move`; `our_color`/`plies` in `game_end`; `min_initial_sec = 180`, `accept_casual_bots = false`; `HTTP 429`-backoff.
- [ ] **W/R/V-percentage-afronding** (`98%/99%` → `100%`) in `engine_output.log` (follow-up).
- [ ] **Live `HumanMode` rooktest & Release-gate:** Draai 10–20 casual `HumanMode`-partijen op Lichess na vrijgave van `0.2.2` en sync met `..\Shamata` zodra lokaal geverifieerd.

## `0.3.0` — Architectuursprong (`SHNN` v2 op `50M–100M+`) & Search Wave 4
- [x] **Dataset-opschaling (`gen13` `s1..s3`: `38.09M` posities, `s4` fallback):**
  - [x] Homogene pure RL-dataset (`38,090,960` posities, `--nodes 20000 --hash 2 --random-plies 2`, `1.135 GiB`) in `C:\ShamataData\gen13\gen13_s{1,2,3}.bin` (*gebruikersbesluit: sla `s4` over en toets eerst `s1..s3`; `s4` blijft fallback als `400g` `LOS >= 99%` wordt gemist*).
  - [x] Expliciet behoud van gesloten/hoge-`halfmove` eindspelen (`BulletRecord::extra[0] = halfmove.min(255)`, fortress-veilige adjudicatie, `731,414` / `1.92%` posities met `halfmove >= 24`, `186,706` / `0.49%` met `50+`).
  - [x] Pre-training `datagen` + `train_gpu.py --arch v2` throughput en bucket-balans geverifieerd (`b0..b7`: `3.4% | 11.6% | 13.8% | 15.0% | 15.8% | 16.0% | 15.9% | 8.5%`, `k0..k11` allemaal `>= 886K`, `L/D/W = 31.24% / 37.61% / 31.15%`, `--bucket-lr-scale 0.20` per `[L05]`/`[L13]`/`[L19]`).
- [x] **Netwerktraining & Validatie (`gen13_v2`, `SHNN` v2 `HalfKAv2-hm` — `58.37M` `gen11+gen13` RL replay):**
  - [x] Train `gen13_v2.nnue` (`HL=768`, `8` output-buckets, dubbele gefuseerde factorizer, `out_delta wd=0.01`, `ft_delta eps=2e-5 wd=1.0`, block-val) 100% monotoon zonder overfit (**`val_loss = 0.001508` < `0.00155`**, `nets/gen13_v2.nnue`, `14,181,968 B`, `"gen13-v2-58m"`).
  - [x] Sweep lage `wdl_lambda` (`{0.00: +29.6, 0.05: +22.6, 0.10: +13.9, 0.15: -24.4 Elo}` op `200g 4C`) + `364`-FEN `data/hard_lichess.epd` CP-audit (alle 4 nets vinden `awy5DVyN_m48` `f1f2`; `mean |cp| = 1114.1` op `w000`).
  - [x] `fastchess` validatie-gate (`>= 400g`, `4C`, standalone zonder `-EvalFile`): `400g` `+29.60 ± 27.83 Elo` (`LOS 98.21%`) → **`600g` `+36.03 ± 23.75 Elo` (`+255 =152 -193`, `55.17%`, `LOS 99.86%` >= `99%` PASS)**; `bench 9 1` = **`1,966,376` nodes (`-19.9%`)**, bit-identiek `AVX2 == scalar-nnue` (`1.22x`).
  - [x] **`P1` Finny `net_id`-invalidatie bij `EvalFile`-wissel (`src/nnue/{network,v2,mod}.rs`):** Monotone `AtomicU64` `net_id` + `finny_net_id` reset over alle `48` `FinnyEntry`-slots + hot-swap regressietest (`2,455,541` nodes exact behouden vóór promotie).
- [x] **Search Wave 4 (op `SHNN` v2 baseline, `5,000` SPRT-partijen vs `0.3.0-v2-base`):**
  - [x] Pruning-schaal, `tt_pv` v2, `cont_corr_hist` v2 en milde hoge-drempel `rule50`-demping atomair getest (`elo0=0, elo1=10`, `2+0.02`, `4C`): `W4.1a RfpScale92` (`-3.82`, reverted), `W4.5 QuietSeePruning` (`-4.17`, reverted), `W4.2 tt_pv v2` (`+1.39`, reverted), `W4.3 prev_move_corr` (`+0.35`, reverted), **`W4.4 damp_rule50` (`halfmove >= 24`, max `25%`: `+10.08 ± 16.44 Elo`, `LOS 88.55%`, `LLR +0.68`, exact `1,966,376` nodes → KEPT!)**.
- [x] **WDL-herijking (`gen13_v2`):**
  - [x] Fit materiaal-afhankelijke `ObjWDL` / `HumanWDL` (`a(material), b(material)`) in `src/human.rs` op `67,902` `ply < 140, |cp| <= 1200` samples (`700` `depth=9` `gen13_v2`-partijen, `Val NLL 0.8619 → 0.8131`, `Binned-RMSE 0.0695 → 0.0561`) + `400g` `HumanGM` blitz-validatie (`-13.03 ± 26.46 Elo`, `0` collapse).
- [x] **Lichess & Studio 2.0 Prep:**
  - [x] Houd `SHAMATA_JSON 2.0` backwards-compatible en voeg additieve `SHAMATA_JSON`-velden (`seldepth`, `nps`, `time_ms` op top-level en `tension_cp` in `candidates[]`) toe (geverifieerd tegen `..\Shamata\electron\uciManager.ts` `parseShamataStudioJson` en `src/types/chess.ts`).
  - [x] **Cross-Repo Embedded-First, GPLv3 §6 & `.nnue`-opslagbeleid:** Consultatie met `shamata-uci-gui-bridge` afgerond (**`BUNDLE REQUIRED`** ná `v0.3.0` tag/push): `..\Shamata\resources\engines\nets\gen11_c768.nnue` gedetecteerd als silent-downgrade risico via `resolveBundledNnueEvalFile`, GPLv3 §6-gat in `resources/engines/` genoteerd, en max. 1 gepromoot `.nnue` regulier in Git (`!nets/gen13_v2.nnue`, géén Git LFS).

## `0.4.0` — Ring 1: Natuurlijke Sparring, Explainable GM & Studio-Beleving *(GUI `v2.4`)*
> **Noordster:** *Shamata als wereldwijde referentie voor menselijk schaak op club-, Super-GM- én analistniveau — plug-and-play te downloaden voor iedereen.*

- [x] **Natuurlijke Foutcurve, `Eval-Jitter` & `DiscoveryDepth` Blinde Vlekken (`src/human.rs`):**
  - [x] Vervang de botte `elo_depth = 4` (`<1500`) door een `6–7`-ply vloer + **`Eval-Jitter`** (strikt **root-only in `src/human.rs`**, nooit in `search.rs` / NNUE-leaf) en complexiteitsgestuurde positionele onnauwkeurigheden (`15–45 cp` in rustige stellingen via `see_ge` + `|obj_cp - static_eval|`, grotere fouten alleen bij hoge `tension_cp`/druk), empirisch geijkt tegen vaste rating-ankers (`800..3000`); plus fix `SyzygyPath <empty>` (`uci.rs:713`) en post-`stop` `stop_flag`-guard in `resolve_post_search_move` (`uci.rs:460`). *(400g `UCI_Elo` ladder @ `2+0.02`: `0` timeouts, `0` crashes, `+294.6 / +230.2 / +130.9 / +34.9 Elo`.)*
  - [x] Gebruik reeds berekende **`DiscoveryDepth`** (`depth_scores` / `depth_jump_cp` + `root_nodes`) voor realistische blinde vlekken op lager Elo (diepe stille zetten / *Zwischenzugs* lager wegen, simpele 1-zet tactiek en heroveringen beschermen — `0%` search-kosten, strikt alleen onder `UCI_LimitStrength`).
- [x] **Threat-Awareness, GM-Motieven & Root NNUE Piece-Attribution (`src/human.rs`, `src/nnue/`):**
  - [x] Voeg een TT-warme *null-move threat probe* (eigen mini-TT of read-only hoofd-TT zodat `Objective` schoon blijft) en lichte patroonherkenning (profylaxe, vrijpion-creatie, blokkade/vesting, open lijn/7e rij, voorpost) toe ter vervanging van generieke `"Solid positional move"`-teksten (`threat_move`, `theme`).
  - [x] Voeg root-only **Counterfactual NNUE Piece-Attribution** (`acc - W[feat]`, `<40 µs`, `0%` search-NPS, **vaste `output_bucket`-bevriezing** + stuktype-baseline in `NNUE_SPEC.md`) en de basis-CLI **`shamata eval <FEN>`** toe voor optionele `SHAMATA_JSON` stuk-bijdragen (`piece_eval`).
- [x] **Realistische `HumanPacing` & Lichess Adaptive Casual Sparring (`src/bin/shamata_lichess.rs`, `lichess.toml`):**
  - [x] Voeg `adapt_elo_to_human = "casual"` (`"off" | "casual" | "always"`), negatieve Glicko-2 **`human_elo_offset`** (`~ -250`) en unrated/provisional fallback toe aan `lichess.toml` en `BotConfig::resolve_for_opponent` (**Rated** altijd volle sterkte; **Casual** op rating van de uitdager `800..3000`), **2–4 parallelle casual slots + eerlijke online-status** (pas daarna gaat de prominente *"Speel ShamataBot"*-README-knop live), lockfile + graceful shutdown tegen token-collision met GUI `LichessBotPanel`, en casual-filter in `export_lichess.rs`, 100% Lichess ToS- & Glicko-2-veilig.
  - [x] Schakel bij actieve `limit_strength` onder de GM-drempel automatisch Polyglot-boek (`own_book`) en lokale/Cloud 7-man Syzygy uit, en koppel **Single-Owner** afbreekbare **`HumanPacing`** (engine standaard **`false`** tegen dubbele wachttijd met GUI `humanThinkTime`; `sharpness` / `tension_cp` / `root_gap`, cap `<=2s`, uit bij `<25s`/mat/forced move en strikt uit in `Objective`/Rated).
- [~] **Open `SHAMATA_JSON`-Spec, Offline Human-Likeness Bench & GUI `v2.4` Co-Evolutie:**
  - [x] Voeg `schema_version` toe aan `SHAMATA_JSON`, leg het open contract vast in `Docs/SHAMATA_JSON_SPEC.md` (JSON Schema) inclusief **kleur-/emoji-vrije enum-tiers `sharpness_tier` en `risk_tier`** (lost `human.rs` `25/50/75` vs GUI `shamataStory.ts` `30/55/75` & `35/65` drempel-drift op) en de **`Shamata Capability Handshake`** (`schema_version` + `eval_net` + SIMD-banner zodat GUI automatisch actieve lagen toont en terugvalt op externe engines), valideer `SHAMATA_JSON` automatisch in **beide** CI's + `tools/dev.ps1` contract-sync check, en borg `PersistentUciPlayWorker` capture in GUI `v2.4`.
  - [x] Bouw een **Offline Human-Likeness Bench** (`400g` `UCI_Elo` ladder + `64`-FEN ACPL tension-bucket audit; externe CCRL/Ordo-pool optioneel bij `v1.0`).
  - [x] Fuzz `stop`/`ponderhit`/`quit` tijdens `HumanPacing`-sleep, `wtime=0`, `MultiPV 5` bij 1 legale zet en seedbare `Eval-Jitter` (0-lekkage naar `Objective`); draai een L3 mock-NDJSON reconnect- en `Rated`-guard stresstest voor `shamata_lichess` (`adapt_elo_to_human` mag Rated nooit downgraden).
  - [ ] Stem cross-repo met Shamata GUI (`..\Shamata`, **`v2.3.2` UX-quickwins → `0.4.0 + v2.4` flagship**) af: **`engine-manifest.json`** (SHA-256 + dynamische versie, geen binary-commits), volledige UCI-profielsnapshot per partijstart (geen `PersistentUciPlayWorker`-lekkage), absolute paden voor read-only Linux AppImage, gedeelde spiegelende NL/EN stijl- & coach-copy in `SHAMATA_JSON`-zinnen, Dual-WDL & *Tightrope*-badges, **1-Klik Keerpunt-Herkansing** (*Analysis → Arena*), **Tactiele E-Board Sparring**, sync met `LichessBotPanel` en **`HelpManualModal` UX-fix**. *(Wacht op expliciete gebruikerstoestemming voor wijzigingen in `..\Shamata`.)*

## `0.5.0` — Ring 2: Schaakpsychologie, Stijl-Repertoires & `UCI_Chess960` *(GUI `v2.5`)*
- [ ] **`Swindle`-Modus, WDL-`DynamicContempt` & Klok-Bewuste Druk ("Tijdnood-Haai") (`src/human.rs`):**
  - [ ] Implementeer `swindle_bonus` bij achterstand (`-250..-60 cp`: stukken/dames op het bord houden, hoge `tension_cp` + `OppPressure`, mét harde remiseguard tegen weigeren van reddingsremise) geïntegreerd met **post-search WDL-`DynamicContempt` in `src/human.rs`** (`0` branches in `search.rs`; `0`-contempt blijft `Objective`-standaard), plus fix `ponder_budget` na `ponderhit` (`uci.rs:671`).
  - [ ] Voeg **Klok-Bewuste Druk ("Tijdnood-Haai")** toe via `wtime/btime`: zodra de menselijke tegenstander `<20s` op de klok heeft, vermijdt `HumanMode` steriele afruil en verhoogt subtiel `OppPressure` (uit bij eigen klok `<30s` en altijd uit in `Objective`).
- [ ] **Stijlgebonden Openingsrepertoires (`BookPersonality`) & Practical Conversion Gauntlet:**
  - [ ] Koppel `Style` (`Attack`, `Defense`, `Practical`, `Balanced`) aan stijlgebonden Polyglot-boekprofielen/-weging (uit onder GM-sparringsdrempel) + **Rematch-openingsgeheugen** strikt in de Lichess/GUI-sessielaag (zodat de UCI-engine 100% stateless blijft).
  - [ ] Valideer via een herhaalbare *Practical Conversion Gauntlet* (vast klokdruk-protocol met pentanomiale `LOS`, `Objective` non-regression `[-5,0]`), verplichte **`STC → LTC (60+0.6, Hash=64)`** pentanomiale SPRT + `>=400g` SMP-validatie, en stille lokale sparrings-JSONL (géén opdringerige pop-ups).
- [ ] **`UCI_Chess960` (Freestyle Chess) & FRC-Gekalibreerde Datamix (`gen14+`):**
  - [ ] Implementeer volledige Chess960-ondersteuning (rokade in `board.rs`, `movegen.rs`, `uci.rs`, FRC V2 `DirtyPiece` torenvelden in `src/nnue/v2.rs:401`, harde `K×R` non-capture regressietest in `qsearch`/`see_ge`/`cap_hist`/`MovePicker`, Shredder-FEN/`K×R` in `shamata_lichess` met auto-disable van Polyglot & `/standard` cloud-TB), een gepaard `Chess960`-openingsboek (`books/`) + aparte FRC-SPRT, en `1000+` willekeurige FRC-fuzzpartijen (X-FEN `perft`, `Finny==full`, Zobrist/unmake).
  - [ ] Bevries **`BulletRecord.extra[1..2]`** (sharpness + FRC-vlag) *vóór* `gen14`, normaliseer CP-schalen bij combineren met `gen13`, draai `10–15%` `--frc-ratio` datamix tegen Rank-1 king-bucket starvation (incl. min-ply, `|score|`-cap en opening-blunderfilter) en valideer via standaard-schaak non-regression gate.
  - [ ] Stem cross-repo met Shamata GUI (`..\Shamata`, **`0.5.0 + v2.5` flagship**) af: **Sparring Mind-Replay** (stille `SHAMATA_JSON`-opslag tijdens sparring → verrijkte `Move Story` na afloop met 0 live spoilers), Desktop-`UCI_Chess960` (`chessops` K×R — **E-Board Chess960** pas in `v3.0` na 4-velds rokade-contractgate in `stateMachine.ts`), absolute paden voor read-only macOS `.app`-bundel, pionstructuur-groepering & spoilervrije coach-opgave, en stijl-presets.

## `v1.0` — Ring 3: CCRL-Volwassenheid, Cross-Platform Distributie & Shamata GUI `v2.6+`
- [ ] **SIMD (`SSE4.1`, `AVX-512` / `VNNI` & `ARM64 NEON`) & Cross-Platform Release-Matrix:**
  - [ ] Voeg een **`SSE4.1`** (`x86-64-v2`, géén `PEXT` in `v3` wegens Zen 1/2) tier + gecachete fn-ptr runtime dispatch (incl. `uci` SIMD-banner en `TT`-prefetch), `AVX-512`/`VNNI` (`vpdpbusd` uitsluitend voor `u8×i8` `L2` met `NNUE_SPEC.md` saturatiebewijs; aparte `x86-64-v4`/`avx512vnni`-gate tegen Intel downclocking), `refresh_xor`-fusie + `EntryV2` SoA-splitsing (`3.136 B` stride) én eigen `ARM64 NEON` `SCReLU`-kernels toe met strikte CI bit-identiteit (`avx512 == avx2 == sse == neon == scalar`, QEMU/SDE voor AVX-512, idle mediaan-van-3 `bench 9 1` + `1T/4T` SMP-bench en statische aanvalstabellen in `src/attacks.rs`).
  - [ ] Geautomatiseerde tag-only/draft-gated GitHub Release-matrix voor Windows (`x86-64-v2`, `AVX2`, `AVX-512`), Linux (`x64-avx2`/`avx512`, `ubuntu-24.04-arm`, CCRL/OpenBench) en macOS Apple Silicon (`macos-14` `NEON`), met **SHA-256 download-at-build** (`nets/*.sha256` + lokale offline cache override, géén Git LFS) voor `>25 MB` `SHNN v3`-netwerken, `Cargo.toml` license/repository, `cargo-deny` + SBOM, `.nnue`-licentie, SLSA/Cosign-provenance, `SHAMATA_JSON_SPEC.md` en multi-platform `repository_dispatch` (`engine-updated`, `SHA256` + `schema_version` + GPLv3 §6 check) naar `Inectha/Shamata`.
- [ ] **Multi-Layer NNUE (`SHNN v3` / `L2`), Streaming Trainer & Directe WDL/Sharpness-Head:**
  - [ ] Schaal `tools/train_gpu.py` naar `100M+` via `mmap`/shard-interleaving, superbatches, async prefetch, `.pt`-checkpoint-resume, `grad_accum` en `C:\ShamataData`-retentiepoort (GTX 1660 SUPER 6 GB / 16 GB RAM); benut `BulletRecord.extra[1..3]` voor sharpness- (`|search-static|`) en `FRC`-vlaggen; en genereer per shard/`.nnue` een reproduceerbare `manifest.json` (git-hash, SHA-256, seed, bucket-stats, `hard_lichess.epd`-eval).
  - [ ] Ontwerp en benchmark compacte `L2`-laag (`768x2 -> 16/32 -> 1/8`, `<10%` NPS-kosten, `i8`/`i16`/`i32` overflow- & corrupt-`.nnue` fuzz-tests, SPRT-winst op `100M+`), directe stelling-specifieke **WDL-head** (aparte loss/adjudicatie-poort tegen `[L12]`-UHO-ruis, Brier/RMSE-holdout), plus optionele PSQT-vs-Positioneel splitsing & auxiliary sharpness-neuron (`stop-gradient` / `λ <= 0.05`, `[-3,1]` `Objective` non-regression SPRT vóór SPSA-bevriezing).
- [ ] **Volledige SPSA-Tuning, Human Feature-Freeze & CCRL/CEGT-Inzending:**
  - [ ] Geautomatiseerde SPSA-campagne op LMR, futility, singular margins, probcut en `Node-TM` met **`STC → LTC (60+0.6)` `[0,5]` out-of-sample verificatie** op een apart boek; **feature-freeze** op Human-heuristieken (uitsluitend finale herijking op `v1.0`-net + `SHAMATA_JSON 1.0`-freeze).
  - [ ] Publiceer `v1.0` Originality & Training Lineage (`Docs/ORIGINALITY.md`: `gen1 → gen13 → v1.0`, `100%` eigen Rust-kern + eigen RL-data; **Chessprogramming Wiki** aanmelding direct ná `0.3.0`), `10-sec Proefrit → 60-sec Install` EN-first adoptie-trechter + **GitHub Pages producthub** (1000–GM, SmartScreen/CPU-keuzehulp, canonieke slug-matrix check `Inectha/Shamata-GUI` / `Inectha/Shamata-NNUE`), volledige CLI `shamata eval <FEN>`, en draai een `0`-forfeit/timeout `40/4`-precheck vóór formele **CCRL / CEGT**-inzending bij `v1.0` (standaard & FRC).
- [ ] **Shamata GUI Product-Integratie (`v1.0 + v3.0` flagship / `v2.6+`):**
  - [ ] 1-klik getagde cross-repo release-trein (`repository_dispatch` + `engine-manifest.json` + OS-matrix smoke-tests), opt-in Laag-2 **NNUE X-Ray Heatmap** op het bord (Okabe-Ito, automatisch gedempt bij refutation-pijlen), CCRL/Originality-badge in `EngineManagerModal` en EN-first 1000–GM *10-sec Proefrit → 60-sec Install*.

## Scope-Guard (Bewust Geschrapt — Unified Team Grill `2026-12-27`)
- **Geen stateful *Plan-continuïteit* in de engine:** Houdt UCI 100% stateless & deterministisch (GUI-scrubbing, undo, Lichess-reconnect).
- **Geen branches in `search.rs` voor Human-logica:** `Objective` (`bench 9 1`) blijft altijd 0-regressie en zero-bloat.
- **Geen feedback-popups, geen 5e GUI-pijler, geen live *Human Telemetry*-zijbalk en geen live spoilers:** `computeSpoilerLockState()` en `src/App.tsx < 2.000` regels blijven strikt beschermd.
- **Post-`v1.0`:** Gepersonaliseerde coach-profielen over langlopende spelerhistorie en `24 KB` stijl-output-heads op bevroren `L1`.
