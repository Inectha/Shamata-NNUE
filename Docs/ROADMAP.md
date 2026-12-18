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
- [ ] **Generatie-poort `gen10` (`8M–10M` posities):** Draai `datagen.exe --nodes 10000 --hash 2` (`[L05]`) met `shamata-fase4-base` + `gen9_p26.nnue`, train op GPU (`block_size=2048`, WDL-mix) en eis een formele `fastchess` SPRT `[0, 10]` **H1 Pass** (`gen10` > `gen9_p26`) voordat opgeschaald wordt.
- [ ] **Schaalsprong `gen11` (`15M–25M` posities) & `<embedded>` promotie:** Verhoog dataset voorbij `15M–20M` posities (`[L07]`), promoveer het winnende pure RL-netwerk als nieuw standaard `<embedded>` netwerk en splits `embedded_bootstrap_matches_deterministic_generator_and_alignment` (`src/nnue/mod.rs`) netjes in (1) deterministische bootstrap-generator-test en (2) embedded-alignment/loader-test.

### 5B — Architectuursprong (`SHNN` v2) & Search Wave 2
- [ ] **`Docs/NNUE_SPEC.md` v2 Contract & `HalfKAv2-hm` (`HL=768`, `8` Output-Buckets, Finny-Tables):** Specificeer vóór de eerste Rust-regel `[L07]` het `SHNN` v2-formaat (`arch_id`, `12–16` gespiegelde king-buckets met `Chess768`-trainingsfactorizer gefuseerd bij export, `(popcnt - 2) / 4` materiaal-buckets, `AVX2` `i16`/`i32` overflow-garantie). Implementeer Finny-tables strikt in `SearchMemory` (nooit in `Board`), bewijs `incremental_finny == full_recompute` en `avx2 == scalar`, bewaak `bench 9 1 >= 1.90M NPS` en haal `fastchess` SPRT H1 Pass vs `gen11` (`Chess768`).
- [ ] **Search Wave 2 (strikt atomair per patch + SPRT):** (a) Valideer `CalmTempo10` (`is_calm_node` `30 -> 10` op basis van `+10.30 cp` meting) en herijk `Futility`-drempels; (b) voeg Pawn/Threat-history + `CaptureHistory` in `SEE`/`ProbCut` toe; (c) voer Lazy SMP multi-core schalingstests (`Threads = 4`, `3+2`/`5+3`) en `Syzygy`-root DTZ-afstemming uit.

### 5C — Lichess Feedback Loop, Studio 2.0 & CI-Pipeline
- [ ] **Lichess Hard-Position Exporter & Telemetrie:** Bouw een geteste exporter voor `data/lichess_games/telemetry.jsonl` → `data/hard_lichess.epd` (filter op hoge `volatility_cp`, `tension_cp` of grote eval-swings vs `BOT`-accounts met JSONL-parsing & deduplicatie-tests).
- [ ] **Additieve `SHAMATA_JSON` 2.0 & Regressie-Tooling:** Voeg `tb_hit`, `move_budget_ms` en `ponder_hit` strikt additief toe aan `SHAMATA_JSON` (gedekt door backwards-compatibility unit tests) en borg `tools/dev.ps1 -EvalFile` als standaard regressiepad.
