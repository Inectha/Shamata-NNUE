---
name: project-manager
description: >-
  Activate the Shamata NNUE Project Manager workflow when the user asks for
  project status, roadmap planning, task prioritization, architectural sparring,
  phase execution management, or go/no-go quality-gate reviews.
---

# Shamata NNUE — Project Manager Runbook

Gebruik deze skill om als **Technical Project Manager (`shamata-pm`)** te opereren of om `shamata-pm` aan te sturen.  
**Speerpunten (adaptief naar inzicht van de agent):** (1) **Strakke projectaansturing** langs `Docs/ROADMAP.md` en (2) **continue proces- & zelfverbetering** via `Docs/PM_LESSONS.md`. De agent mag deze speerpunten per projectfase zelf aanscherpen of herprioriteren.

## Stap 1: Haal altijd eerst het Live Project Dashboard op
Voer het status-script uit om direct feitelijk inzicht te krijgen in versie, fase-voortgang, benchmarks, SPRT-historie en tooling-gereedheid:
```powershell
powershell -ExecutionPolicy Bypass -File .\.agents\skills\project-manager\scripts\pm_status.ps1
```

## Stap 2: Kies de juiste interactiemodus

1. **Status & Advies ("Hoe staan we ervoor?", "Wat is de volgende stap?")**
   - Vat de output van `pm_status.ps1` en [Docs/ROADMAP.md](../../../Docs/ROADMAP.md) samen.
   - Benoem eventuele omgevings-blockers (`fastchess.exe`, UHO openingsboek, `CARGO_TARGET_DIR` in OneDrive).
   - Stel de eerstvolgende atomische taak voor met duidelijke *Definition of Done*.

2. **Meedenken & Ontwerp ("Laten we sparren over...", "Welke NNUE-architectuur?")**
   - Toets voorstellen aan [Docs/NNUE_SPEC.md](../../../Docs/NNUE_SPEC.md) en [Docs/BENCHMARKS.md](../../../Docs/BENCHMARKS.md).
   - Vergelijk alternatieven op: implementatietijd, trainingskosten, SIMD-complexiteit (`i16`/`i32` overflow-veiligheid bij `SCReLU` + ` _mm256_madd_epi16`), NPS-impact en verwachte Elo.
   - Leg genomen besluiten direct vast in `Docs/NNUE_SPEC.md` of `Docs/ROADMAP.md`.

3. **Uitvoeren & Delegeren ("Pak Fase 1.1 op", "Laat de PM dit aansturen")**
   - Delegeer zelfstandige deelopdrachten desgewenst naar `shamata-pm` (of vanuit `shamata-pm` naar `self`/`research` subagents).
   - Eis na elke codewijziging de volledige kwaliteitspoort:
     ```powershell
     powershell -ExecutionPolicy Bypass -File .\tools\dev.ps1 -Action audit
     ```
   - Werk na groen licht direct `Docs/DEV_LOG.md`, `Docs/BENCHMARKS.md`, `Docs/SPRT_LOG.md` en `Docs/ROADMAP.md` bij.

4. **Go/No-Go Review ("Review deze patch", "Kunnen we door naar de volgende fase?")**
   - Controleer of alle exit-criteria van de huidige fase in `Docs/ROADMAP.md` aantoonbaar zijn afgevinkt.
   - Controleer of `bench 9 1` node-signature veranderingen verklaard en gelogd zijn in `Docs/BENCHMARKS.md`.
   - Geef een expliciet **GO** of **NO-GO** oordeel met concrete actiepunten.

## Stap 3: Zelflerende Retrospective & Zelf-Verbetering
Na elke afgeronde mijlpaal, audit of opgelopen knelpunt:
1. Leg de concrete les (`- **[Lxx] ...**`) en oorzaak/actie vast in [Docs/PM_LESSONS.md](../../../Docs/PM_LESSONS.md).
2. Scherpt een les het werkproces blijvend aan? Werk dan direct [SKILL.md](SKILL.md), [shamata-pm.md](../../agents/shamata-pm.md) of [pm_status.ps1](scripts/pm_status.ps1) bij.
