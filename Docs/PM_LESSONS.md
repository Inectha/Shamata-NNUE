# Shamata NNUE — Project Manager Lessons & Self-Improvement Log

> Dit is het actieve geheugen van `shamata-pm`. Na elke fase, audit of opgelopen frictie legt de PM hier concrete, herbruikbare lessen vast en scherpt waar nodig `.agents/agents/shamata-pm.md`, `.agents/skills/project-manager/SKILL.md` of `pm_status.ps1` aan.

## Actieve Regels (Automatisch getoond in `pm_status.ps1`)
- **[L01] Stack-bloat vermijden op Windows:** Grote NNUE-structuren (`NnueWeights` ~790 KB, `AccumulatorStack`) altijd direct op de heap (`alloc_zeroed` -> `Box`) alloceren; nooit via tussenliggende stack-arrays in debug/test-threads.
- **[L02] Debug-pariteit samplen in search:** In `Searcher::evaluate_nnue` nooit per-node een full `768x512` recompute afdwingen in standaard `cargo test` (`multipv3_ocb_endgame_does_not_panic` loopt anders >60s uit); gebruik 1-op-64 node sampling (`local_nodes.is_multiple_of(64)`) + gerichte unit tests.
- **[L03] Lock-free SPRT in OneDrive:** `TelemetryLog` moet `<empty>` blijven bij parallelle `fastchess`-runs; gebruik `CARGO_TARGET_DIR` buiten OneDrive bij zware compile-sessies.
- **[L04] `AVX2` overflow-veiligheid:** Bij `SCReLU` (`QA = 255`) altijd output-gewichten bij load valideren op `[-127, 127]` en `(x * w) * x` gebruiken (`_mm256_mullo_epi16` + `_mm256_madd_epi16`).
- **[L05] Throughput- & cache-audit vóór zware datagen/batch-runs:** Vóór elke run `>10 min` of `>1M` posities eerst hot-path overhead auditen (worker-TT in L3-cache via `--hash 2`, nul per-move `Arc`/lock-allocaties, herbruikbare `Searcher`, en fijnmazige node-limit checks).
- **[L06] Verplichte fase-overgang review:** Bij elke fase-overgang een korte PM-review + `Docs/PM_LESSONS.md` update draaien voordat de volgende fase start.
- **[L07] Architectuur-bevriezing (`Chess768`) tot `>15M–20M` posities + blokgewijze validatie:** Verhoog `INPUT_FEATURES`/`HL`/`OUTPUT_BUCKETS` niet onder `15M–20M` schone posities (`HalfKA-8` verloor `-63.2 Elo` zonder en `-41.9 Elo` met factorizer bij `-11%` NPS op `3.8M–5.4M`), en split train/val altijd in aaneengesloten blokken (`block_size=2048`) om game-correlatie-lekkage te voorkomen.
- **[L08] Vaste-komma LMR (`1024`) + `16K` 3-tabel `CorrHist` schalen zonder NPS-verlies:** `LMR_SCALE = 1024` met continue history (`hist / 8`) en `16K` `i16` 3-tabel `CorrHist` (`Pawn` + gesplitste `W/B Non-Pawn`) leveren hoge Elo-ROI (`+24.9` resp. `+9.3 Elo`), terwijl een 4e `minor`-tabel (`-6.7%` NPS) en extra pruning bovenop een al NNUE-afgestemde D1-search direct via H0 afvallen.
- **[L09] Gedeelde `SearchMemory` & volledige WDL-ijking (`ObjWDL` + `HumanWDL`):** Kalibreer `compute_objective_wdl` én `compute_human_wdl` (inclusief `.clamp()`-plafonds) altijd samen op diepe (`depth >= 9`) eigen partijdata, en elimineer meervoudige `SearchMemory`-allocaties en `RwLock`-reads in post-search risicoanalyse via één herbruikbare `Box<SearchMemory>` + `pin_nnue` en `qsearch_eval_and_static`.
- **[L10] Label-consistentie bij RL-schaling (`gen10` les):** Het terugmixen van lage-nodes self-play (`gen9_sp_25k`, `10k` nodes) of oudere `twic_gen3`-data in `HCE`-teacher datasets breekt `gen9_p26` niet (`gen10_clean +1.2 Elo`, `gen10_hce_g9 -3.0 Elo`, fine-tune `wdl_lambda=0.30` divergeert direct). Voorbij `gen9_p26` doorbreken vereist een **externe sterkere teacher** (Stockfish rescore) of een **homogene pure RL-dataset** (`>=15M` vers gegenereerde posities op uniforme nodes/WDL).
- **[L11] Embedded-net release-audit:** Controleer vóór elke GA-release direct in `src/nnue/network.rs` welk `.nnue`-bestand in `include_bytes!` staat (en ontkoppel unit tests in `src/nnue/mod.rs` en `src/eval.rs` van bootstrap-constanten). Her-meet een plotselinge NPS-dip altijd eerst schoon voordat een regressie wordt aangenomen (`rc.1-f5b` `1.728M` → `rc.2` `2.239M NPS`).

---

## Retrospective Logboek

### 2026-12-17 — Fase 1A & 1B
- **Observatie:** Een onvoorwaardelijke `debug_assert_eq!(score, evaluate_board_full(...))` op elke zoeknode vertraagde unoptimized `cargo test` (`multipv3_ocb_endgame_does_not_panic`) tot >120s timeout.
- **Actie:** Omgezet naar `1-op-64` node sampling in debug builds; audit-tijd daalde terug naar ~55s met behoud van continue pariteitsbewaking.
- **PM-verbetering:** Zelflerende retrospective-loop (`Docs/PM_LESSONS.md` + `pm_status.ps1` integratie) toegevoegd aan `shamata-pm`.

### 2026-12-17 — Fase A/B Datagen & GPU-overfitting
- **Observatie 1:** `train_gpu.py` en `train_nnue.rs` bleken wiskundig identiek, maar 10–30 epochs op gecorreleerde posities uit dezelfde partijen leidde tot valse `val_loss`-daling en `-137` tot `-240` Elo regressie.
- **Observatie 2:** `datagen.exe` draaide op `~1.580 pos/s` door per-move `Searcher`-zero-init (~75 KB), dubbele `active_network()` `RwLock`-contention, `16 MB` TT per worker (buiten L3-cache) en grove `2048`-node limit checks.
- **Observatie 3 (Fase C):** `HL=768, OUTPUT_BUCKETS=8` op `3.86M` posities viel terug naar `-131.9 Elo` vs `0.20.0` (tegenover `-48.1 Elo` voor `gen6` `512x2->1`) door bucket-starvation en `-16%` NPS-verlies (`1.97M` vs `2.29M NPS`). Blijf op `512x2->1` totdat datavolume `>15M–20M` posities is.
- **PM-verbetering:** `[L05]` en `[L06]` vastgelegd in `PM_LESSONS.md` en `.agents/agents/shamata-pm.md` als vaste pre-batch throughput-audit en fase-overgang gate.

### 2026-12-17 — `HalfKA-8` Experiment, Validatie-Audit & Rollback naar `Chess768`
- **Observatie 1 (`gen10_hka8`):** `HalfKA-8` (`6144 -> 512x2 -> 1`, 8 king-buckets) daalde ondanks een schijnbaar sterke `val_loss=0.001116` naar `-63.2 Elo` (278 partijen, SPRT afgebroken) vs `shamata-0.20.0.exe`. De positiegewijze random train/val-split lekte zusternodes uit dezelfde partijen naar validatie waardoor overfitting gemaskeerd bleef.
- **Observatie 2 (`gen10_hka8_fact`):** Met een gedeelde `Chess768`-factorizer + blokgewijze validatiesplit (`block_size=2048`) in `tools/train_gpu.py` viel overfitting direct door de mand (`val_loss` piekte al in epoch 2 op `0.001984`) en bleef de 100-game match steken op `-41.9 Elo` (`-11%` NPS vs `Chess768`).
- **Actie & Resultaat:** Architectuur direct teruggerold naar `ARCH_ID = 1` (`Chess768`), terwijl de blokgewijze validatiesplit en line-buffering in `train_gpu.py` behouden bleven. Formele `fastchess` SPRT (`elo0=0, elo1=10`) van `gen9_p26.nnue` (`0.1.0-d1`) vs `shamata-0.20.0.exe` haalde direct **H1 Pass**: `+37.8 +/- 19.1 Elo` over `914` partijen (`+396 =221 -297`, `LLR +2.95`, `LOS 100.00%`).
- **PM-verbetering:** `[L07]` toegevoegd om architectuur-pingpong te stoppen en `pm_status.ps1` versneld door >5 MB `openings.epd` niet langer regel-voor-regel te lezen.

### 2026-12-18 — Fase 3 Search-afstemming op NNUE
- **Observatie 1 (Atomisch tunen loont):** `MultiTableCorrHist16K` (`+9.27 Elo`, `-12.1%` nodes) en `FractionalLmr1024` (`+24.90 Elo`, **`LLR +2.98` H1 Pass**, `-8.5%` nodes) brachten Fase 3 naar **`+10.43 +/- 9.28 Elo`** (`nElo +13.98`, `LOS 98.62%`, `LLR +2.22`) bij `2.910M` nodes (`2.156M NPS`). Daartegenover sneuvelden agressievere `NMP` (`+0.28 Elo`), krappere `RFP` (`-11.28 Elo`, `LLR -2.97` H0) en `minor_corr_hist` (`-6.7%` NPS en `multipv2`-drift).
- **Observatie 2 (PGN-telemetrie als dubbele goudmijn):** `3.000` `fastchess`-PGN's (`334.210` evaluaties, `101.125` quiet paren) toonden zowel `2*TEMPO ≈ +10.30 cp` (`gen9_p26`, geparkeerd als `CalmTempo10` voor Fase 5B) als een verschoven 50%-winstdrempel rond `200 cp` voor Fase 4 WDL-kalibratie.
- **PM-verbetering:** `[L08]` vastgelegd; vaste regel om bij elke nieuwe baseline eerst `NMP`/`RFP` tegen D1-optima te toetsen en micro-tweaks (`< +2.5 Elo`) niet eindeloos in `3k`-SPRT's te verbranden voordat Fase 4 klaar staat.

### 2026-12-18 — Fase 4 HumanGM, WDL-kalibratie & Lichess-sync
- **Observatie 1 (`probe_move_risk` allocatielek & `RwLock`):** Per `MultiPV`-kandidaat alloceerde `probe_move_risk` 3× verse `Searcher::new()` (`Box<SearchMemory>`) plus een extra `evaluate(board)`. Met `Searcher::qsearch_eval_and_static`, eenmalige `pin_nnue(active_network())` en één luie `Box<SearchMemory>` daalde dit van `9–18` allocaties/zet naar `0–1`, met behoud van exact `2,910,193` `Objective`-nodes.
- **Observatie 2 (NNUE vs HCE WDL-schaal & blunder-validatie):** Op `323.877` `depth >= 9`-evaluaties uit `4.300` `gen9_p26`-PGN's ligt de 50%-winstdrempel bij `+200 cp` (niet HCE's `+115 cp`). Herijking naar `(200.0, 105.0)` voor `ObjWDL` en `(200.0, 115.0)`-geschaalde `HumanWDL` plus een `400`-partijen `5+0.05` match tegen `Objective` bevestigde **`-1.74 +/- 23.75 Elo`** (`49.75%`) met **minder** verloren `+200 cp`-stellingen (`HumanGM 4` vs `Objective 6`).
- **PM-verbetering:** `[L09]` vastgelegd, `pm_status.ps1`-benchmarkparser gerepareerd (negeert `## SIMD-vergelijking`) + `shamata_lichess.exe`-check toegevoegd, en `dev.ps1` voorzien van `-EvalFile`.
