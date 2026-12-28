# `/vergadering` Notulen — Project-, Concept- & Roadmap-Audit (`2026-12-27`)

- **Type:** Formele 6-fasen Unified Team `/vergadering` (strict read-only tijdens audit; Fase 6 pure doc-borging).
- **Scope:** **Unified 26-Team (`Shamata-NNUE` 11 specialisten + `Shamata GUI` 15 specialisten)** — **100% respons ontvangen** vóór synthese.
  - **Fase 2 (Primaire Grills):** `shamata-pm`, `Shamata GUI Design Team` (`..\Shamata`), `shamata-uci-gui-bridge`, `shamata-community-manager`.
  - **Fase 3 (Verplichte Open Rondvraag):** `shamata-search-architect`, `shamata-nnue-scientist`, `shamata-bug-hunter`, `shamata-simd-perf`, `shamata-datagen-trainer`, `shamata-sprt-qa`, `shamata-github-release`, `shamata-lichess-bot`.
- **Achtergrondrun:** `gen13_s3.bin` (`task-162`, 10T `datagen.exe`) bleef gedurende alle 6 fasen 100% ongestoord.

---

## 1. Concept-Toets (`Fase 4`)

- **`Docs/CONCEPT.md` (Engine):** Kop/§1/§5 verwezen nog naar `0.2.0`; `0.2.2` ontbrak in §11; §3 noemde `CORR_SIZE = 4_096` i.p.v. `16_384`; `shamata_lichess`/`export_lichess` en `SHNN v2` in `train_gpu.py`/`EvalFile` ontbraken; §5.3 koppelde `AVX-512/VNNI` nog aan `0.3.0` (roadmap: `v1.0`); §9 miste de `STC → LTC (60+0.6)` gate.
- **`..\Shamata\SHAMATA_CONCEPT.md` & `ROADMAP.md` (GUI):** `SHAMATA_CONCEPT.md` stond stil op `v1.5.4 → v2.0`, terwijl de app al op `v2.3.1` draait (`FSRS-6`, *Eerst Jouw Plan* + 360° Decision Drill, `motifTagger`, Drama-Triage, A4 FAN-PDF, `SHDB v3`, APCA, Online Games Import, Move Badges, volledige E-Board 13-staten FSM + `Calm LEDs`). `ROADMAP.md` miste de Sneeuwvlok-koppeling (`0.4.0 → v2.4`, `0.5.0 → v2.5`, `v1.0 → v2.6+`), en `release.yml` hardcodet `0.2.1` en `Inectha/Shamata-GUI`.

---

## 2. Opgeloste Conflicten & Kritieke Vangsten

1. **`P1` Finny-corruptie bij `EvalFile`-wissel (`bug-hunter`):** `FinnyEntry` (`src/nnue/mod.rs:60`, `src/search.rs:370`, `src/uci.rs:315`) wordt niet geïnvalideerd bij een hot-swap tussen twee `SHNN v2/v3`-netwerken → verplichte `net_id`-invalidatie + hot-swap regressietest in **`0.3.0`**.
2. **Embedded-first & GPLv3 §6 (`uci-gui-bridge` + `github-release`):** `resolveBundledNnueEvalFile` overschrijft `<embedded>` op `mtimeMs` (28 MB dubbeling of stille downgrade bij `gen13_v2`), en `sync-engine.yml` mist GPLv3 `LICENSE`/broncodeverwijzing in `resources/engines/`.
3. **Single-Owner `HumanPacing` (`uci-gui-bridge`):** GUI `PlaySparPanel.tsx` heeft al `humanThinkTime` (default `true`); engine-`HumanPacing` moet standaard **`false`** zijn tegen dubbele wachttijd + `softBudgetMs`-stops.
4. **Zero-Bloat in `search.rs` (`search-architect` + `nnue-scientist`):** `Eval-Jitter` en `DynamicContempt` blijven strikt **root-only / post-search in `src/human.rs`**; live `0.4.0` threat-probe gebruikt eigen mini-TT of read-only TT.
5. **`VNNI`/WDL-head/`BulletRecord` (`simd-perf` + `datagen-trainer`):** `VNNI` (`vpdpbusd`) versnelt alleen `u8×i8` `L2` (niet `i16` `SCReLU`); `BulletRecord.extra[1..2]` (sharpness + FRC-vlag) vastleggen vóór `gen14`; aparte WDL-head loss/adjudicatie-poort tegen `[L12]`-UHO-ruis.

---

## 3. Formele Besluitenmatrix (`Fase 5`)

| Onderwerp | Besluit | Eigenaar | Mijlpaal | Verificatiepoort |
| :--- | :---: | :--- | :---: | :--- |
| **`P1` Finny `net_id`-invalidatie bij `EvalFile`-wissel** | `KEEP` | `bug-hunter` + `nnue-scientist` | `0.3.0` | Hot-swap v2↔v2 unit test + `finny == full` |
| **Embedded-first bundling + GPLv3 §6 notice in GUI** | `MODIFY` | `uci-gui-bridge` + `github-release` | `0.3.0` | `sync-engine.yml` + `parseShamataStudioJson` + `eval_net` + `LICENSE`-check |
| **Opschoning `Docs/CONCEPT.md` & `SHAMATA_CONCEPT.md`** | `MODIFY` | `shamata-pm` + `shamata-app-pm` | `0.3.0` | Gedeelde Engine×GUI Release- & Signaalmatrix |
| **Volgorde-fix: `train_gpu.py` mmap/resume + `shamata eval`** | `MODIFY` | `datagen-trainer` + `nnue-scientist` | `0.3.0` / `0.4.0` | `mmap`/resume vóór `gen14`; basis-CLI `shamata eval` in `0.4.0` |
| **Root-only `Eval-Jitter`, `SyzygyPath <empty>` & post-`stop` guard** | `MODIFY` | `uci-gui-bridge` + `bug-hunter` | `0.4.0` | `Objective` 0-lekkage, TB echt vrij bij `<empty>`, `stop` `<10ms` |
| **Counterfactual `piece_eval` met vaste `output_bucket`** | `MODIFY` | `nnue-scientist` | `0.4.0` | `NNUE_SPEC.md` bucket-freeze + baseline-correctie test |
| **Single-Owner `HumanPacing` + Lichess `-250` offset + lockfile** | `MODIFY` | `lichess-bot` + `uci-gui-bridge` | `0.4.0` | Engine default `false`; unrated fallback; casual-filter in `export_lichess` |
| **Post-search `DynamicContempt` + `Chess960` `K×R` & E-Board gate** | `MODIFY` | `search-architect` + `uci-gui-bridge` | `0.5.0` | `K×R` nooit in `qsearch`/`see_ge`; FRC V2 `DirtyPiece` + `chessops`/E-Board gate |
| **`SHAMATA_JSON` Schema CI-gate + `PersistentUciPlayWorker` capture** | `KEEP` | `uci-gui-bridge` + `github-release` | `0.4.0` / `0.5.0` | JSON Schema validatie in beide CI's |
| **`HelpManualModal` UX-fix (sectie-filter/highlight/scroll + `Ctrl+K`)** | `KEEP` | `GUI Design Team` | `v2.4` | Direct vinden van o.a. *360° Decision Drill* |
| **`10-sec Proefrit → 60-sec Install` + EN-first 1000–GM verhaal** | `MODIFY` | `community-manager` | `0.4.0 → v1.0` | Lichess-link + 15s GIF + SmartScreen/CPU-hulp |
| **`VNNI`/`L2`-spec, AVX-512 downclock-guard, `STC→LTC` & `ARM64` CI** | `MODIFY` | `simd-perf` + `sprt-qa` + `github-release` | `v1.0` | `NNUE_SPEC.md` `u8×i8`, `macos-14`/`ubuntu-24.04-arm` CI, `LTC 60+0.6` |

---

## 4. Oogst Open Rondvraag (8 Engine-Specialisten)

- **`shamata-bug-hunter`:** `P1` Finny-corruptie bij `EvalFile`-wissel (`mod.rs:60`/`search.rs:370`/`uci.rs:315`); `SyzygyPath <empty>` (`uci.rs:713`) laat oude TB actief; `resolve_post_search_move` (`uci.rs:460`) negeert `stop_flag`; V2-`DirtyPiece` (`v2.rs:401`) hardcodeert standaard torenvelden voor FRC; `ponder_budget: None` (`uci.rs:671`).
- **`shamata-nnue-scientist`:** `output_bucket`-sprong bij counterfactual `piece_eval` → originele bucket bevriezen; `Eval-Jitter` nooit in NNUE-leaf; `BulletRecord` mist `qsearch_eval` voor sharpness-head.
- **`shamata-search-architect`:** `DynamicContempt` post-search in `human.rs`; `0.4.0` threat-probe op aparte/read-only TT; `K×R` non-capture regressietest; pruning-schaal op `gen13_v2` vóór Wave 4 en `L2` bevriezen vóór SPSA.
- **`shamata-lichess-bot`:** Lichess Glicko-2 `~250` punten boven `UCI_Elo` (offset + unrated fallback); FRC Bot-API (`Shredder-FEN`, `K×R`, auto-disable Polyglot/`/standard` cloud-TB); lockfile + graceful shutdown tegen token-collision; casual-filter in `export_lichess.rs`.
- **`shamata-simd-perf`:** `VNNI` hoort bij `u8×i8` `L2`; AVX-512 downclocking guard; `refresh_xor`-fusie + `EntryV2` SoA-splitsing (`3.136 B` stride); `macos-arm64` `neon == scalar` CI.
- **`shamata-datagen-trainer`:** WDL-head vs `[L12]`-UHO-bias; CP-schaalbreuk bij stapelen `gen13`+`gen14`; `BulletRecord.extra[1..2]` freeze vóór `gen14`; `grad_accum` + `C:\ShamataData`-retentiepoort.
- **`shamata-sprt-qa`:** `STC → LTC (60+0.6, Hash=64)` `[0,5]` + out-of-sample SPSA; CCRL `40/4` precheck; `Ordo` (`±50 Elo` CI) + holdout PGN's; FRC-SPRT + Brier/RMSE-holdout + `[-3,1]` `Objective` non-regression.
- **`shamata-github-release`:** GPLv3 §6 `LICENSE`/source-offer bij MIT-GUI; 14 MB+ `.nnue` opslagkeuze; AVX-512 `SIGILL` op GitHub-runners (QEMU/SDE) + `macos-14`/`ubuntu-24.04-arm`; hardcoded `0.2.1`/`Inectha/Shamata-GUI` drift in GUI `release.yml`.

---

## 5. Scope-Guard

- Geen stateful *Plan-continuïteit* in de engine, geen Human-branches in `search.rs`, geen feedback-popups, geen 5e GUI-pijler, geen live *Human Telemetry*-zijbalk, geen live spoilers (`computeSpoilerLockState()` & `src/App.tsx < 2.000` regels blijven harde wet), en geen ruw ontwikkeljargon boven de vouw in publieke README's.

---

## 6. Gedelegeerde Definitieve Besluiten (Designteam + PM + Release, `3/3` consensus) & Fase 6 Borging

Op verzoek van de gebruiker zijn de 3 open goedkeuringskeuzes gedelegeerd aan het team:
1. **`Shamata-NNUE` Fase 6 borging:** **Direct uitvoeren** (puur docs, 0 CPU-impact naast `task-162`).
2. **`..\Shamata` cross-repo doc-sync:** **Direct uitvoeren** (uitsluitend `SHAMATA_CONCEPT.md` & `ROADMAP.md`; alle binaries en code wachten op het `0.3.0` release-overleg).
3. **`14 MB+` `.nnue` opslag vanaf `0.3.0`:** **`nets/gen13_v2.nnue` (`14,18 MB`) regulier in Git** met harde regel **max. 1 gepromoot net per minor release** (géén Git LFS wegens 1 GB bandbreedte-cap en kapotte source-tarballs); vanaf **`v1.0` / `SHNN v3` (`>25 MB`)** overstap op **SHA-256 download-at-build** (`nets/*.sha256` + lokale offline cache override).

**Geborgd in:**
- `Docs/CONCEPT.md`
- `Docs/ROADMAP.md`
- `Docs/PM_LESSONS.md` (`[L15]`–`[L17]`)
- `..\Shamata\SHAMATA_CONCEPT.md` (`v2.3 → v3.0`)
- `..\Shamata\ROADMAP.md` (Unified Engine × GUI Sneeuwvlok-matrix + `v2.4` Help-UX fix)
