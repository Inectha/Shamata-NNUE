# Shamata NNUE — Engineering Charter & Workspace Rules

Dit project ontwikkelt **Shamata NNUE** (vanaf `0.1.0`), een UCI-schaakengine in Rust die CCRL-waardige search en NNUE-evaluatie combineert met de menselijke `HumanMode`- en `SHAMATA_JSON`-laag. Baseline voor Elo-progressie is `..\Shamata Chess Engine\release\shamata-0.20.0.exe`.

## 1. Kernprincipes (Top-Engine Discipline)
- **Eén wijziging tegelijk (Atomische Patches):** Combineer nooit een pure refactor/SIMD-versnelling met een gedragsveranderende search- of eval-tweak in dezelfde stap.
  - *Non-functional refactor / SIMD:* De canonieke 32-FEN `bench 9 1` node-signature **moet exact gelijk blijven**; alleen NPS mag stijgen.
  - *Functionele search/eval patch:* Moet meetbaar gevalideerd worden (unit tests + `bench` + `fastchess` SPRT zodra NNUE staat).
- **Hete Paden (Zero Bloat in Search & Eval):**
  - Geen heap-allocaties, geen disk-I/O en geen locks per node in `search.rs`, `movegen.rs`, `board.rs` of `eval.rs` / `nnue`.
  - NNUE-accumulatoren horen op een **ply-geïndexeerde stack in `Searcher`** met lazy `DirtyPiece`-updates — nooit eager in `Board`.
  - `TelemetryLog` blijft standaard `<empty>` zodat parallelle `fastchess`-runs in OneDrive volledig lock-vrij draaien.

## 2. Verplichte Kwaliteitspoort
Voer na elke codewijziging de kwaliteitspoort uit via `tools/dev.ps1`:
```powershell
powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action audit
```
(`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, release-build, UCI-handshake en 32-FEN `bench 9 1` — 0 warnings en 0 falende tests vereist).

## 3. Levende Documentatie (Source of Truth)
Houd bij elke afgeronde stap of mijlpaal de relevante logboeken actueel:
- `Docs/CONCEPT.md` — Het uitputtende concept-, architectuur- en visiedocument (kompas en bewaker van kernidentiteit en ontwerpprincipes).
- `Docs/ROADMAP.md` — Fase-voortgang en openstaande exit-criteria.
- `Docs/NNUE_SPEC.md` — Contract tussen trainer en Rust-inferentie (architectuur, kwantisatie, `.nnue` binair formaat).
- `Docs/BENCHMARKS.md` — Canonieke 32-FEN `bench 9 1` historie (node-signature + NPS + SIMD-vergelijking).
- `Docs/SPRT_LOG.md` — Alle `fastchess` matches en SPRT-runs (TC, openingsboek, games, Elo, LLR, resultaat).
- `Docs/DEV_LOG.md` — Chronologisch overzicht van architectuurkeuzes en opgeleverde wijzigingen.

## 4. Project Manager (`shamata-pm`)
- Voor planning, prioritering, architectuur-sparring, voortgangsbewaking, go/no-go reviews of het gecoördineerd laten uitvoeren van fases gebruik je de **Project Manager**:
  - Skill: `.agents/skills/project-manager/SKILL.md` (met live status-script `.agents/skills/project-manager/scripts/pm_status.ps1`).
  - Agent: `shamata-pm` (`.agents/agents/shamata-pm.md`), direct aanspreekbaar én inzetbaar als subagent.
