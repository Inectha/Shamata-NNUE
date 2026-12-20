---
name: bug-hunter
description: >-
  Run autonomous correctness audits, exploratory UCI/NNUE/search/datagen/Lichess
  bug hunts, and parity/performance checks on Shamata NNUE, generating PM-ready
  reports and permanent Rust regression tests.
---

# Shamata NNUE — Bug Hunter Workflow

Volg deze stappen wanneer de gebruiker of `shamata-pm` een test-, audit- of bug-hunt missie start in **Shamata NNUE**.

## 1. Verplichte Pre-Hunt Loop (Zelflerend Startpunt)
1. Lees altijd eerst:
   - `.agents/skills/bug-hunter/hunt-memory.json` (dekking & diepte `L0`–`L3` per engine-domein)
   - `.agents/skills/bug-hunter/HUNT_PLAYBOOK.md` (geleerde faalpatronen)
   - `Docs/PM_LESSONS.md` (`[L01]`–`[L12]` actieve valkuilen)
   - `Docs/ROADMAP.md` (recente wijzigingen: o.a. `gen11`, `SHNN` v2 `Finny`-tables, Search Wave 3)
2. Kies het domein met de laagste diepte (`L0`/`L1`) of recentste wijziging en formuleer **minimaal 3 nieuwe, diepere jachthypotheses** uit `nextLeads` en `HUNT_PLAYBOOK.md`.
3. Haal live status op:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\.agents\skills\project-manager\scripts\pm_status.ps1
   ```

## 2. Laag 1 — Deterministische Regressie & Pariteit
- **Standaard auditpoort:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action audit
  ```
- **Gerichte checks naar domein:**
  - `nnue-v1-v2-simd`: `cargo test --features scalar-nnue` vs `AVX2`, plus controle op `src/nnue/network.rs` embedded `.nnue` (`[L11]`).
  - `lichess-bot`: `cargo test --features lichess` (alle `shamata_lichess` & exporter tests).
  - `bench 9 1`: vergelijk node-signature & NPS met `Docs/BENCHMARKS.md`.

## 3. Laag 2 — Exploratieve & Adversarial Hunt
Voer de geformuleerde hypotheses uit via unit-tests of UCI stdin/stdout stress-runs:
- **Edge-case stellingen:** en-passant met penning, promoties met schaak/mat, 50-zetregel/driemaal herhaling, OCB-eindspelen, stellingen met 1 legale zet of mat/pat, koning over `d/e`-lijn (`HalfKAv2-hm` spiegeling).
- **UCI & concurrency stress:** snelle `stop` / `ponderhit` / `ucinewgame`, `go nodes 1`, `go movetime 1`, `MultiPV 5` met `<5` legale zetten, ontbrekend/corrupt `EvalFile` of `BookFile`, `Hash` resize (`1` ↔ `256` MB).
- **NNUE & Trainer contract:** `train_gpu.py` vs Rust loader (`v1` & `v2` header/checksum/alignment), `i16`/`i32` overflow-marges (`[L04]`), en `L3`-cache/allocatie-check (`[L05]`, `[L09]`).

## 4. Verplichte Post-Hunt Loop & Rapportage voor `shamata-pm`
1. Werk `.agents/skills/bug-hunter/hunt-memory.json` bij met bereikte diepteniveaus (`L1`→`L2`→`L3`), nieuwe `nextLeads` en `lastSummary`.
2. Voeg bij elke nieuwe bug-klasse een herbruikbare jachtregel toe aan `.agents/skills/bug-hunter/HUNT_PLAYBOOK.md` + een permanente Rust regressietest.
3. Rapporteer bondig aan gebruiker / `shamata-pm`:
   - Geteste hypotheses & uitgevoerde commando's
   - Gevonden bugs (`P0`/`P1`/`P2`) met exacte FEN / UCI-commando's / bestand:regel
   - `bench 9 1` node-signature & NPS (indien gewijzigd)
   - Helder **Go/No-Go advies** (en eventueel nieuwe les `[Lxx]`-suggestie voor `Docs/PM_LESSONS.md`).
