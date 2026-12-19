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

## `0.2.0` — Geplande Vervolgfase (Na `0.1.0` GA)
- [ ] **Schaalsprong `gen11` (`15M–25M` posities):** Homogene diepe RL-dataset of externe Stockfish-rescore om voorbij het HCE-teacher plafond (`gen9_p26`) te breken (`[L10]`).
- [ ] **`SHNN` v2 Runtime (`HalfKAv2-hm`, `HL=768`, `8` output-buckets, Finny-tables):** Pas starten zodra `gen11` (`>15M–20M` posities) beschikbaar is (`[L07]`).
