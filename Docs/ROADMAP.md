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

## `0.2.2` — Lichess Grill-Hardening, 10T TT-Perf & Telemetrie — *Afgerond*
- [x] **Docs & EPD-regressieset:** `Docs/BENCHMARKS.md` `0.2.1 (M6)`-rij verduidelijkt + schone idle baseline (`1082 ms` / `2234882 nps`) en `data/hard_lichess.epd` ververst (`357` geëxporteerd + `7` gemiste winsten/collapses = `364` posities).
- [x] **Non-functional 10T TT-perf (`src/tt.rs`):** Sla dubbele atomaire stores over bij `old_key == key && old_data == new_data` (exact `2,418,143` nodes op `bench 9 1`, `bench 11 10` `9.93M → 9.97M nps`, `K1W80oFk_m89` `+3.1%`).
- [x] **`qsearch` safety patch (`src/search.rs`):** `halfmove >= 100 || is_search_repetition(ply) || is_insufficient_material()` in `qsearch` + `qply >= 8` check-evasion cap (`fastchess` `400g @ 2+0.02`: **`+6.95 ± 24.23 Elo`**, `LOS 71.34%`).
- [x] **`pvs` check- & double-singular extensie cap (`src/search.rs`):** `in_check` guarded door `ply < (root_depth * 2).max(12)` en `double_ext < 6` (`IODSb5R3 m61 10T`: `d=7 → d=12`, `seldepth 63 → 50`; `fastchess` `400g @ 2+0.02`: **`+5.21 ± 24.94 Elo`**, `LOS 65.92%`).
- [x] **`shamata_lichess` telemetrie, filters & `429`-backoff (`src/bin/shamata_lichess.rs`, `lichess.toml`):** `eval_net`, `eval_file`, `speed`, `tc`, `move_overhead_ms`, `ponder`, `book_file` in `game_start` (met reconnect-dedup); `nps`, `move_budget_ms`, `tb_hit`, `eval_delta_cp` en 8-zet `pv` in `move`; `our_color`/`plies` in `game_end`; `min_initial_sec = 180`, `accept_casual_bots = false`; `HTTP 429`-backoff. *(Live `HumanMode` rooktests afgedekt in `0.4.0`–`1.0.0`; `W/R/V`-afronding verplaatst naar de backlog ná `v1.1.0`.)*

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

## `0.4.0` — Ring 1: Natuurlijke Sparring, Explainable GM & Studio-Beleving — *Afgerond (Engine)*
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
- [x] **Open `SHAMATA_JSON`-Spec & Offline Human-Likeness Bench:**
  - [x] Voeg `schema_version` toe aan `SHAMATA_JSON`, leg het open contract vast in `Docs/SHAMATA_JSON_SPEC.md` (JSON Schema) inclusief **kleur-/emoji-vrije enum-tiers `sharpness_tier` en `risk_tier`** (lost `human.rs` `25/50/75` vs GUI `shamataStory.ts` `30/55/75` & `35/65` drempel-drift op) en de **`Shamata Capability Handshake`** (`schema_version` + `eval_net` + SIMD-banner zodat GUI automatisch actieve lagen toont en terugvalt op externe engines), valideer `SHAMATA_JSON` automatisch in **beide** CI's + `tools/dev.ps1` contract-sync check, en borg `PersistentUciPlayWorker` capture in GUI `v2.4`.
  - [x] Bouw een **Offline Human-Likeness Bench** (`400g` `UCI_Elo` ladder + `64`-FEN ACPL tension-bucket audit; externe CCRL/Ordo-pool optioneel bij `v1.0`).
  - [x] Fuzz `stop`/`ponderhit`/`quit` tijdens `HumanPacing`-sleep, `wtime=0`, `MultiPV 5` bij 1 legale zet en seedbare `Eval-Jitter` (0-lekkage naar `Objective`); draai een L3 mock-NDJSON reconnect- en `Rated`-guard stresstest voor `shamata_lichess` (`adapt_elo_to_human` mag Rated nooit downgraden).
  - *(Open GUI-co-evolutie voor `..\Shamata` gebundeld in sectie **"Volgende Hoofdfase ná `v1.1.0`"** hieronder.)*

## `0.5.0` — Ring 2: Schaakpsychologie, Stijl-Repertoires & `UCI_Chess960` — *Afgerond (Engine)*
- [x] **`Swindle`-Modus, WDL-`DynamicContempt` & Klok-Bewuste Druk ("Tijdnood-Haai") (`src/human.rs`):**
  - [x] Implementeer `swindle_bonus` bij achterstand (`-250..-60 cp`: stukken/dames op het bord houden, hoge `tension_cp` + `OppPressure`, mét harde remiseguard tegen weigeren van reddingsremise) geïntegreerd met **post-search WDL-`DynamicContempt` in `src/human.rs`** (`0` branches in `search.rs`; `0`-contempt blijft `Objective`-standaard), plus fix `ponder_budget` na `ponderhit` (`uci.rs` + `Ordering::Release`/`Acquire`).
  - [x] Voeg **Klok-Bewuste Druk ("Tijdnood-Haai")** toe via `wtime/btime`: zodra de menselijke tegenstander `<20s` op de klok heeft, vermijdt `HumanMode` steriele afruil en verhoogt subtiel `OppPressure` (uit bij eigen klok `<30s` en altijd uit in `Objective`).
- [x] **Stijlgebonden Openingsrepertoires (`BookPersonality`) & Practical Conversion Gauntlet:**
  - [x] Koppel `Style` (`Attack`, `Defense`, `Practical`, `Balanced`) aan stijlgebonden Polyglot-boekprofielen/-weging (uit onder GM-sparringsdrempel en in Chess960). *(Rematch-openingsgeheugen blijft strikt in de Lichess/GUI-sessielaag.)*
  - [x] Valideer via *Practical Conversion Gauntlet* (`200g @ 2+0.02`, `4C`: **`+8.69 ± 33.62 Elo`**, `LOS 69.44%`, `0` timeouts/crashes). *(Uitgebreide `60+0.6` LTC- & SMP-tuning afgedekt in de `v1.0`/`v1.1.0` SPSA-campagnes.)*
- [x] **`UCI_Chess960` (Freestyle Chess) & FRC-Gekalibreerde Datamix (`gen14+`):**
  - [x] Implementeer volledige Chess960-ondersteuning (rokade in `board.rs`, `movegen.rs`, `uci.rs`, FRC V1/V2 `DirtyPiece` torenvelden in `src/nnue/{accumulator,v2}.rs`, harde `K×R` non-capture regressietest in `qsearch`/`see_ge`, Shredder-FEN/`K×R` in `shamata_lichess` met auto-disable van Polyglot & `/standard` cloud-TB), `960/960` Scharnagl roundtrips, `1000` willekeurige FRC-fuzzpartijen (`Finny==full==scalar`, Zobrist/phase/unmake) en `100g` `fastchess -variant fischerandom` (`0` illegale zetten/crashes/timeouts).
  - [x] Bevries **`BulletRecord.extra[1..2]`** (`sharpness_u8` + `frc_flag`) in `Docs/NNUE_SPEC.md` §8 & `--frc-ratio` in `datagen.rs` (finite-guarded + Chess960 `UciTeacher`). *(De `12.50%` FRC-datamix is gerealiseerd in `gen15`.)*
  - *(Open GUI-integratie voor `..\Shamata` gebundeld in sectie **"Volgende Hoofdfase ná `v1.1.0`"** hieronder.)*

## `v1.0` — Ring 3: CCRL-Volwassenheid & Cross-Platform Distributie — *Afgerond (Engine)*
- [x] **SIMD (`SSE4.1`, `AVX-512` / `VNNI` & `ARM64 NEON`) & Cross-Platform Release-Matrix:**
  - [x] **`SSE4.1`**, **`AVX2`**, **`AVX-512BW`** (`--features avx512`) én **`ARM64 NEON`** `SCReLU`-kernels met gecachete `OnceLock<SimdTier>` runtime dispatch, `TT::prefetch`, `AccumulatorStackV2` SoA-splitsing, batched `FinnyEntry::refresh_xor` en flat `MagicTables` in `src/attacks.rs` (`+6.9%` NPS op `gen13_v2`, exact `0` node-drift, `P0` overflow-fix in `SSE4.1`/`NEON` + all-`±127` regressietests).
  - [x] Geautomatiseerde 8-target GitHub Release-matrix (`windows-x64-{v2,avx2,avx512}`, `linux-x64-{v2,avx2,avx512}`, `linux-arm64-neon`, `macos-arm64-neon`, AVX-512 `pwsh`/host guard, `.gitattributes` LF), `tools/verify_or_fetch_net.{ps1,sh}` + `nets/gen13_v2.nnue.{sha256,manifest.json}` (geen Git LFS), `Cargo.toml` license/repository/homepage, `deny.toml` v2, SPDX `sbom.spdx.json`, build provenance, `nets/LICENSE-NNUE.md` en bewaakte `repository_dispatch` (`engine-updated`, `schema_version=2`, `GPL-3.0-only`).
- [x] **Multi-Layer NNUE (`SHNN v3` / `L2`), Streaming Trainer & Directe WDL/Sharpness-Head:**
  - [x] `tools/train_gpu.py` opgeschaald naar `100M+` via `--streaming` `np.memmap`/superbatches/async prefetch, `--freeze-base`, `.pt`-resume (incl. `best_val_brier`), `--grad-accum`, `eval_hard_lichess_probe --eval-file` en reproduceerbaar `.nnue.manifest.json` (`gen14_frc_s1.bin` + `gen11` + `gen13` = **`60.08M`** unieke pure-RL posities).
  - [x] Compacte `SHNN v3` runtime (`L2(768→16→1)` + root-only `WDL(3)` & `Sharpness(1)` heads, `[8][192][64]` getransponeerd + `NNZ_LUT` + paired-`i16` `4×` unroll: `1,603k`–`1,632k nps`, `l2_biases`/`i8`/`i16` bounds-tests). `gen14_v3` eerlijk getest en **niet gepromoveerd** per `[L12]`/`[L13]` (`-61.4 Elo` std, `-56.1 Elo` FRC) — `nets/gen13_v2.nnue` blijft `<embedded>` tot een `150M–250M+` from-scratch `v3`-run.
- [x] **Volledige SPSA-Tuning, Human Feature-Freeze & CCRL/CEGT-Precheck:**
  - [x] Opt-in zero-cost `--features spsa` + `tools/spsa_tune.py` (`30`-iter, `960g @ 1+0.01`, disjuncte `spsa_train.epd`), out-of-sample **triple sweep** op `spsa_oos.epd`: **`200g` `2+0.02` `+31.35 ± 37.50 Elo` (`LOS 95.10%`)**, **`100g` `10+0.1` `+6.95 ± 50.39 Elo`**, **`16g` `60+0.6` `+65.92 ± 116.56 Elo` (`LOS 88.15%`)** (`bench 9 1`: `-15.7%` nodes `1,966,376 → 1,656,929`). **Human Feature-Freeze** geverifieerd (`200g @ 5+0.05`: `-8.69 ± 36.97 Elo`, `0` crashes/timeouts).
  - [x] `Docs/ORIGINALITY.md` (`gen1 → gen13_v2 → gen14_frc`, `100%` eigen Rust + RL-lineage), GitHub Pages producthub (`docs/index.html`), CLI `shamata eval --eval-file <path> [FEN]`, en herhalende `40`-zet CCRL/CEGT precheck (`40g` std `40/15`, `20g` FRC `40/15`, `4g` `40/240`).
  - *(Open GUI-integratie voor `..\Shamata` gebundeld in sectie **"Volgende Hoofdfase ná `v1.1.0`"** hieronder.)*

## Post-`v1.0` — CEDR League `01/2027` (HIARCS 15.5-kwalificatie Masterplan)
> **Besluit uit `/vergadering` (`2026-12-30`, 11/11 Engine-specialisten + `/btw` fact-check):** Zie volledige notulen, Elo-budget, conflictbeslechting en besluitenmatrix in [`Docs/MEETINGS/2026-12-30_cedr-2027-hiarcs-masterplan.md`](MEETINGS/2026-12-30_cedr-2027-hiarcs-masterplan.md).
> **Geverifieerd doel (`2026-12-11` / `2026-12-29`):** Via een **100% originele Rust + self-play RL-lijn** **`>= 12.0 / 24` op `3'+3"`** halen tegen **HIARCS 15.5** (`CEDR = 3549`, `~3315–3340` CCRL 40/15 1CPU / `~3400–3420` 4CPU, Arena GUI, *Perfect opening book*, Ryzen 9 6900HX) voor toegang tot verdere tests en de kwalificatiefase van de **Elite Chess Engine League**.

### Fase `A1` — Nulmeting & Operationele Hygiëne — *Afgerond*
- [x] **Opname in Chess Engines Diary-archief (`2026-12-29`):** `Shamata 1.0.0` opgenomen als #12 in *"A large pack of new chess engines (20 files)"* met eigen tag `Shamata`.
- [x] **Live Lichess-zichtbaarheid:** `@ShamataBot` gelinkt in `README.md` en `Docs/index.html` (commit `b99a8ef`), actief in `Objective` vs bots en `HumanGM` vs mensen.
- [x] **Eerste live Lichess-regressiepositie:** `NbnWom9J_m28` / `NbnWom9J_m29` (`29. Bf1!` horizon-swing) vastgelegd in `data/hard_lichess.epd`.
- [x] **`A1` Eerste schone externe nulmeting (`2026-12-30`, `fastchess`, `1T`, `Hash=64`, `-concurrency 2`, idle):** **`Shamata 1.0.0` vs `Berserk 4.5.1` (`3339` CCRL 40/15 1CPU)** (`60g @ 10+0.1`, `openings.epd`, `15m19s`): **`12W / 7D / 41L` (`25.83%`) → `-183.21 ± 91.01 Elo` (`~3156` CCRL-eq, `0` forfeits/illegal/crashes)**. *(Eerdere `Simbelmyne 1.10.0` run direct afgebroken & PGN verwijderd i.v.m. hoofdletter-promotiebug `a7a8Q`/`h7h8Q` in Simbelmyne.)*
- [x] **`A1` CEDR-tempo `3'+3"` HCE-anker (`2026-12-30`, `1T`, `Hash=64`, no TB, `-concurrency 2`, `2h43m47s`):** **`Shamata 1.0.0` vs `Shredder 13 x64` (`3244 ± 6` CCRL 1CPU)** (`24g @ 180+3`, `openings.epd`): **`10W / 7D / 7L` (`13.5/24` = `56.25%`) → `+43.66 ± 94.67 Elo` (`LOS 82.56%`, `Ptnml [0,3,4,4,1]`, `~3288` eq, `0` forfeits/illegal/crashes)**!
- [x] **`A1` CEDR-tempo `3'+3"` HIARCS 15.5-band nulmeting (`2026-12-30`, `1T`, `Hash=256`, `Ponder=false`, `-concurrency 2`, `2h45m15s`):** **`Shamata 1.0.0` vs `Berserk 4.5.1` (`3339` CCRL)** (`24g @ 180+3`, `openings.epd`): **`8W / 8D / 8L` (`12.0/24` = `50.00%`) → `0.00 ± 91.80 Elo` (`Ptnml [0,4,5,2,1]`, `0` forfeits/illegal/crashes door Shamata)**! *(Bewijst dat zelfs `v1.0.0` vóór Bug-Hunt/SIMD al op exact `12/24` in de HIARCS 15.5 1CPU-band zit!)*
- [x] **Compute-scheiding & Bot-hygiëne (`shamata-lichess-bot`):** `@ShamataBot` gepauzeerd tijdens `A1`/SPRT/datagen (`[L29]`), `allow_resign_vs_bots = true` (`-900 cp ×3`, zet `≥25`, TB-safe; mensen blijven `allow_resign = false`), `max_rating_diff = 300`, en `eval_net`-telemetrie actief (`16/16` tests groen).

### `v1.1.0` — Bug-Hunt, Speed Multiplier, Search Wave 5, `gen15_v2` & `SPSA-v2` — *Afgerond (Lokaal)*
- [x] **`v1.0.1` Bug-Hunt & UCI/CEDR Hardening Sprint (`+36.62 ± 37.32 Elo` cumulatief vs `v1.0.0`, `LOS 97.41%`):**
  - [x] `A1` `proven_mate` `d=1` guard + `tt_mate_ok` (`+15.65 Elo`), `C1` `plies_from_null` (`+2.32 Elo`), `C2` pre-move pruning (`+5.65 Elo`, `-8.9%` nodes), `D` `helper multi_pv=1` / `forced_single d=2..4` / NMP+SE state save / `Hash` max `16384` / `Clear Hash` / `UCI_Elo` max `3400` / `ponderhit movestogo` / `cedr_40_15_movestogo_and_uci_hardening_stress` (`+4.05 Elo`), en `B2` gladde `2.5s–15s` budget-ramp (`+24.36 Elo`, `5+0.05`).
- [x] **Sprint 1 — SIMD, PGO & CI/Release-fixes (`+22.3%` NPS met finale `v1.1.0` PGO, exact `0` node-drift):**
  - [x] Statische `attacks`/`simd`-dispatch (zonder `OnceLock`/bounds-overhead), zero-copy null-move aliasing (`DirtyPerspV2::None`), `feature_weights`-prefetch + aligned register-blocked AVX2, paarsgewijze `i64`-reductie + `all-±127` tests (`avx2 == scalar-nnue`).
  - [x] LLVM-PGO (`profile-generate` → `bench 10 1` → `profile-use`) lokaal geverifieerd (**`2.121M nps` mediaan / `2.147M` piek**, `1.39×` vs scalar; **`4T`: `7.284M nps`**) en in `.github/workflows/release.yml` (`Windows/Linux-x64-{v2,avx2}`), fix ontbrekende `macOS-arm64-neon`-regel, `bench` + `eval_net` smoke-check, en generiek `nets/manifest.json` + SHA-256.
- [x] **Sprint 2 — Search Wave 5 (atomisch op bevroren `gen13_v2`, `+26.4 Elo` cumulatief):**
  - [x] `Wave 5b` 4-stage `MovePicker` (`+15.06 Elo`, `LOS 91.96%`, `+3.1%` NPS), `Wave 5c` `tt_pv` bit 56 in `TtSlot` (`+5.21 Elo`, `LOS 70.12%`), `Wave 5e` zero-alloc `MAX_PLY=96 / MAX_DEPTH=90 / PV_WIDTH=64` in `SearchMemory` (`+6.08 Elo`, `LOS 68.44%`, `+2.2%` NPS). Gerevert: `Wave 5a` per-move `Box<pv_table>` (`-18.55 Elo`), `Wave 5d` `ContHist c6` (`-9.27 Elo`).
  - [x] `NbnWom9J_m28` (`29. Bf1`) + `d=1` spurious-mate regressietest (`nbnwom9j_m28_and_no_spurious_d1_0ms_mate`), bestaande Lazy-SMP depth-diversificatie geverifieerd, `allow_resign_vs_bots = true` (TB-safe) + `max_rating_diff = 300` in `shamata_lichess`/`lichess.toml` (`16/16` groen).
- [x] **Sprint 2–3 — `gen15_v2` Pure RL + WSD/SWA op `SHNN v2` (`HL=768`, `14.18 MB` — `gen13_v2` behouden):**
  - [x] `datagen.rs` gehard (`--max-score 1200` + `piece_count > 5` eindspel-adjudicatie) + 5-shard `gen15` datagen afgerond (**`41,272,238` posities** in `29h17m`, `0` corrupt, `0.000%` `|s|>=1200`, `12.50%` FRC, `1.97%` `hm>=24`) & integriteit/bucket-audit geslaagd (`C:\ShamataData\gen15\`).
  - [x] `tools/train_gpu.py` uitgebreid met WSD LR-schedule, SWA en WDL-annealing (`0.00→0.05`, vaste `val_wdl_lambda=0.00`) + GPU-training op **`81,076,369` posities** (`gen13 + gen14_frc + gen15`, `gen11` uitgefaseerd; `gen15_v2` `val=0.001629`, `SWA 3ep` `0.001641`, `wdl=0.00` polish `0.001622`) + Stage 1 fixed `20k`-nodes checks (`gen15_v2 +1.74`, `SWA +8.69`, `w000 -1.74`).
  - [x] Stage 2 echte-tijd validatie (`400g @ 2+0.02` STC = **`+13.03 ± 25.32 Elo`**, `LOS 84.41%`; `200g @ 10+0.1` LTC = **`-5.21 ± 30.33 Elo`**, `LOS 36.78%`) → **`nets/gen13_v2.nnue` (`58.37M`) schoon behouden `<embedded>`** (`[L32]`); `gen15` (`41.27M`) gearchiveerd voor optionele `v1.2.0` (`SHNN v2p HL=1024`).
- [x] **Sluitstuk `v1.1.0` — `SPSA-v2`, E2/CEDR Eind-Gauntlet & Lokale Release-Bundeling:**
  - [x] Disjuncte boeken `spsa_train.epd` / `spsa_oos.epd`, `20`-param zero-cost `--features spsa` (`SPSA-v2` `1,600g` → `+2.61 ± 25.00 Elo` OOS, `LOS 58.11% < 65%` → defaults schoon gerevert naar `w5e`/`SPSA-v1`), `HumanGM` vs `Objective` (`200g @ 5+0.05`: `-22.62 ± 32.41 Elo`, `0` collapse), en `4T vs 1T` (`40g @ 3+0.03`: **`+190.85 ± 65.54 Elo`**, `LOS 100.00%`).
  - [x] Finale LLVM-PGO `x86-64-v3` build + `scalar-nnue` pariteit (`1,565,385 == 1,565,385` nodes) + `E2.1` `200g 2+0.02` (**`+50.74 ± 34.65 Elo`**, `LOS 99.83%`, `200/200 normal`), `E2.2` `40g 40/15` (**`+52.51 ± 71.14 Elo`**, `40/40 normal`), `E2.3` `2g 40/240` (`1-1`, `2/2 normal`), **nul `d=1 +M(>=2)` uit `Shamata-1.1.0`**.
  - [x] Exacte CEDR eind-gauntlet tegen **Berserk 4.5.1** (`3339` CCRL ref, `24` partijen op `3'+3"`, `1T`, `Hash=256`, `Ponder=false`, `HumanMode=false`, `TelemetryLog=<empty>`, `-concurrency 2`, `openings.epd`, no TB): **`8.0 / 24` (`33.33%`, `+5 =6 -13`, `-120.41 ± 70.21 Elo`, `24/24 normal`, `0` forfeits/illegal/crashes)**. Non-mate dieptegat **`-5.97 ply` (`21.66 vs 27.63`) / zet `45+` `-5.96 ply` (`22.80 vs 28.76`)**.
  - [x] Lokale `v1.1.0` release-bundeling (`Cargo.toml`, `CITATION.cff`, `CHANGELOG.md`, `README.md`, `Docs/*`, `release/`, `SHA256SUMS.txt` — géén `git push`, publieke tag of CEDR/CCRL-aanmelding zonder expliciete goedkeuring).

### `v1.1.0` — Eerlijke Profilering, Highlight-Partijen & Interactieve Pages-Viewer *(`/vergadering` `2027-01-01`, 11/11)*
- [x] **Eerlijke profilering & biografie op `README.md` en `Docs/index.html`:** Volledige *Chess Engines Diary*-citaat (29 dec 2026) + bronlink, driedelige slogan (*Dynamic, positional fighting chess · From-scratch Rust, 100% original self-taught NNUE · Human-aware & explainable*), twee pijlers (*volwassen `v1.1.0` motor* vs *actief WIP Exploring Other Features*), eerlijk 1-thuis-pc verhaal (`6-core CPU + GTX 1660 SUPER`), `58.37M` embedded vs `101.35M` corpus fix (`Docs/ORIGINALITY.md` gesynct), `SHNN v2` non-hybride nuance, en geverifieerd `-5.97 ply` non-mate dieptegat (`-11.61 / -15.24` ruw incl. vroege mat-stops).
- [x] **4 Geschoonde Highlight-partijen (`"Highlights — not a statistical sample"`):** `R10` (`1-0`, 46z, `17. Ne5!!`), `R11` (`1-0`, 109z, `14. Nxf7!` dame-offer + toreneindspel), `R5` (`0-1`, 71z, zwarte tegenaanval), `R6` (`1/2-1/2`, 53z, reddingsremise uit `-9.18`) mét volledige `8.0/24` match-context + apart gelabelde `v1.0.0` Lichess-archiefpartij `@ShamataBot vs duchessAI` (`https://lichess.org/yee5ZvFv`, nooit uit lokale `telemetry.jsonl`).
- [x] **Interactieve zero-dependency PGN-viewer (`Docs/viewer.js`, `Docs/games/*.pgn`, `.github/workflows/pages.yml`):** Originele `GPL-3.0` geometrische SVG-stukken, classic `defer` script (100% `file://`-safe, nul `fetch`/`innerHTML`), dubbele `±1000 cp` geclampte eval-grafiek (wit-perspectief), CSP `script-src 'self'; object-src 'none'; base-uri 'none'`, single-game `[%eval]` `.pgn`-download + `Copy PGN` (*File → Open PGN File...*), en `pages.yml` met `node --check` + `_site/games/` kopie.

### Strategische Koers ná `v1.1.0` *(Vastgelegd gebruikersbesluit `2027-01-01`)*
> **"De motor is nu beresterk genoeg — nu gaan we weer bouwen aan wat Shamata écht bijzonder maakt!"**
> - **Hoofdprioriteit direct ná afronding van `v1.1.0`:** Terug naar Shamata's unieke kernwaarde — **Shamata GUI-integratie**, verdere verfijning van **menselijk sparren & uitlegbare analyse/commentaar** (`HumanMode` / `SHAMATA_JSON`), en transparante community-opbouw.
> - **Geen eindeloze Elo-wedloop:** Verdere zware NNUE-schaalsprongen (`v1.2.0` / `v2.0.0` hieronder) en het lichte search-spoor (`Search Wave 6`) worden bewust **geparkeerd als optionele reserve** — alleen activeren op expliciet nieuw besluit van de gebruiker.

### Volgende Hoofdfase ná `v1.1.0` — Shamata GUI & Menselijke Beleving (`..\Shamata`)
*(Geconsolideerd uit `0.2.2`, `0.4.0`, `0.5.0` en `v1.0` — wacht op expliciete gebruikerstoestemming voor wijzigingen in `..\Shamata`.)*
- [ ] **1-Klik Release-Trein & Installatie:** `engine-manifest.json` (SHA-256 + dynamische versie, geen binary-commits), `repository_dispatch` + OS-matrix smoke-tests, volledige UCI-profielsnapshot per partijstart (`PersistentUciPlayWorker` lekvrij), en absolute paden voor read-only Linux AppImage & macOS `.app`.
- [ ] **Menselijk Sparren & Explainable Studio:** Gedeelde spiegelende NL/EN stijl- & coach-copy in `SHAMATA_JSON`-zinnen, Dual-WDL & *Tightrope*-badges, **1-Klik Keerpunt-Herkansing** (*Analysis → Arena*), **Sparring Mind-Replay**, **Desktop-`UCI_Chess960`**, **Tactiele E-Board Sparring**, pionstructuur-groepering & stijl-presets.
- [ ] **Visualisatie, Onboarding & Sync:** Opt-in Laag-2 **NNUE X-Ray Heatmap** op het bord (Okabe-Ito, automatisch gedempt bij refutation-pijlen), CCRL/Originality-badge in `EngineManagerModal`, sync met `LichessBotPanel`, EN-first *10-sec Proefrit → 60-sec Install* en **`HelpManualModal` UX-fix**.
- [ ] **Kleine Engine Follow-Up (`shamata_lichess`):** `W/R/V`-percentage-afronding (`98%/99%` → `100%`) in `engine_output.log`.

### `Search Wave 6 (Zero-Datagen)` *(Optionele Lichte Search-Reserve — Geparkeerd ná `v1.1.0`)*
- [ ] **Gericht op het geverifieerde non-mate dieptegat (`-5.97 ply` overall / `-5.96 ply` zet `45+`; `-11.61 / -15.24` ruw incl. vroege mat-stops) tegen klassieke HCE-engines — zonder nieuwe datagen:**
  - [ ] Eindspel-LMR & `opp_ext_kz`-verfijning (selectief minder onnodig verbreden rond een actieve eindspelkoning) + scherpe pruning-/extensie-caps (`RFP`/`LMP`/`NMP`-verificatie; *multi-cut* deels al in SE).
  - [ ] `3'+3"`-tijdbeheer (minder tijd op simpele zetten, meer reserve voor het eindspel).
  - [ ] **Verplichte poort:** Atomisch per patch met **LTC (`10+0.1`+) + zugzwang-gate + interleaved 3× mediaan NPS-check & `SearchMemory` byte-budget** (alleen starten op expliciet nieuw verzoek).

### `v1.2.0` *(Optionele Elo-Reserve — Geparkeerd ná `v1.1.0`)* — `SHNN v2p` (`HL=1024` Pairwise-CReLU)
- [ ] **`SHNN v2p` (`(9216→1024)×2` Pairwise-CReLU, `lo·hi → 512×2 → 8`, `18.9 MB` < `25 MB` GUI-gate):** Train op `150M–250M` pure `v1.1` RL-data (streaming `memmap`, intrinsiek overflow-vrij, `all-±127` & `Finny==full`-pariteit).
- [ ] **`SHAMATA_JSON`-contract & `SPSA-v3`:** Voeg `piece_attribution()`-support voor `V2p` (en toekomstige V3/V4-nets) + contracttest toe, draai `WDL`-herijking en `SPSA-v3` op OOS; **doel: ≥ `3200–3300` CCRL-eq** (voorbij `Simbelmyne`/`Arasan 22.2`, richting `3336` 1CPU HIARCS 15.5-band).

### `v2.0.0` *(Optionele Elo-Reserve — Geparkeerd ná `v1.1.0`)* — From-Scratch `SHNN v3b` & HIARCS 15.5-Kwalificatie `GO`
- [ ] **From-Scratch `SHNN v3b` (`16` king-buckets, `(12288→1024)×2` + co-getrainde `L2(32)` + sparse `NNZ_LUT` `i8`-GEMV, `25.5 MB`):** Streaming training op `300M–500M+` pure RL-data (`GTX 1660 SUPER`); externe `.nnue` via `nets/manifest.json` / `sync-engine.yml` indien `>= 25 MB`.
- [ ] **HIARCS 15.5-Kwalificatie Eindpoort:** **`3'+3"`** (+ `40/15` check) tegen de geverifieerde `3336–3358` 1CPU-band (**Stash 36.0 / Tucano 11.00 / Berserk 4.5.1 / Arasan 23.0.1 / Stockfish 8**): **`>= 50%` (`>= 12/24`-eq), `0` forfeits**, + `40/4`-stabiliteitscheck *(en `4CPU`-stretch vs `Patricia 4.0`/`Reckless 0.7.0`/`RubiChess 2.2`/`Heimdall 1.3.2` `3412–3419`)*.

## Scope-Guard (Bewust Geschrapt — Unified Team Grill `2026-12-27` & CEDR Grill `2026-12-30`)
- **Geen stateful *Plan-continuïteit* in de engine:** Houdt UCI 100% stateless & deterministisch (GUI-scrubbing, undo, Lichess-reconnect).
- **Geen branches in `search.rs` voor Human-logica:** `Objective` (`bench 9 1`) blijft altijd 0-regressie en zero-bloat.
- **Geen feedback-popups, geen 5e GUI-pijler, geen live *Human Telemetry*-zijbalk en geen live spoilers:** `computeSpoilerLockState()` en `src/App.tsx < 2.000` regels blijven strikt beschermd.
- **Geen externe Stockfish-teacher of derde-partij NNUE-gewichten (`CUT` `2026-12-30`):** Schendt `Docs/ORIGINALITY.md` en onze 100% originele RL-lineage.
- **Geen `HL=1536` in `SCReLU` `i32` (`28.3 MB`, `CUT` `2026-12-30`):** Stille AVX2 `i32`-overflow (`3.17B > 2.15B`) én zware `12 MB` L3-thrashing.
- **Geen frozen-base `L2` op `<150M` posities (`CUT` `2026-12-30`):** Reeds bewezen regressie (`-61.4 Elo`, `[L26]`).
- **Geen `SPSA-v2` vóór `A3b` (structurele search) en `gen15_v2` (`CUT` `2026-12-30`):** Voorkomt dubbel werk en overfitte marges.
- **Geen release-spam naar CEDR/CCRL & geen GUI-feature-scope in `..\Shamata` tijdens `v1.1` (`CUT` `2026-12-30`):** Meld pas na bewezen grote gauntlet-sprong + schone `40/4`-test; GUI-werk blijft geparkeerd tot aparte expliciete toestemming.
- **Post-`v1.0`:** Gepersonaliseerde coach-profielen over langlopende spelerhistorie en `24 KB` stijl-output-heads op bevroren `L1`.
