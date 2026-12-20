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

## `0.3.0` — Architectuursprong (`SHNN` v2 op `50M–100M+`) & Search Wave 4
- [ ] **Dataset-opschaling (`>= 50M–100M+` posities):**
  - [ ] Genereer homogene pure RL-dataset (`>= 50M–100M+` posities, diepere nodes `--nodes 20000+` / sterke teacher rescore) in `C:\ShamataData\gen13\`.
  - [ ] Verifieer pre-training `datagen` + `train_gpu.py --arch v2` throughput en bucket-balans (`0..7` output-buckets, `0..11` king-buckets) per `[L05]`/`[L13]`.
- [ ] **Netwerktraining & Validatie (`gen13_v2`, `SHNN` v2 `HalfKAv2-hm`):**
  - [ ] Train `gen13_v2.nnue` (`HL=768`, `8` output-buckets, dubbele gefuseerde factorizer, block-val) zonder overfit (`val_loss < 0.00155`).
  - [ ] `fastchess` validatie-gate (`>= 400g`): `gen13_v2` verslaat `gen11_c768` met statistische significantie (`LOS >= 99%`).
- [ ] **Search Wave 4 (op `SHNN` v2 baseline):**
  - [ ] Her-evalueer `tt_pv` v2, `cont_corr_hist` v2 en diepe Search-heuristieken afzonderlijk via `fastchess` SPRT (`elo0=0, elo1=10`).
- [ ] **Lichess & Studio 2.0 Prep:**
  - [ ] Houd `SHAMATA_JSON 2.0` backwards-compatible en voeg evt. additieve Studio-telemetrie toe in overleg met `Shamata` GUI.

## `v1.0` — CCRL-Volwassenheid & Shamata GUI `v2.0` Integratie
- [ ] **SIMD & Inferentie (`AVX-512` / `VNNI`):**
  - [ ] Runtime CPU-feature detectie + `AVX-512` / `VNNI` `SCReLU`-kernels met strikte bit-identiteits- en overflow-tests (`avx512 == avx2 == scalar`).
- [ ] **Multi-layer NNUE (`L2`):**
  - [ ] Ontwerp en benchmark compacte `L2`-laag (`768x2 -> 16/32 -> 1/8`) zonder `>10%` NPS-verlies en met SPRT-winst op `100M+` dataset.
- [ ] **Volledige SPSA-Tuning:**
  - [ ] Geautomatiseerde SPSA-campagne op LMR, futility, singular margins, probcut en time-management (`compute_move_budget` / `Node-TM`).
- [ ] **Shamata GUI `v2.0` Product-Integratie:**
  - [ ] Naadloze bundling (`x86-64-v2` + `AVX2`/`AVX-512` dispatch), verklaarbare GM-analyse, live broadcast en Lichess-bot integratie met `Shamata` GUI `v2.0`.
