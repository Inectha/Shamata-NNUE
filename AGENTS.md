# Shamata NNUE — Engineering Charter & Workspace Rules

Dit project ontwikkelt **Shamata NNUE** (vanaf `0.1.0`), een UCI-schaakengine in Rust die CCRL-waardige search en NNUE-evaluatie combineert met de menselijke `HumanMode`- en `SHAMATA_JSON`-laag. Baseline voor Elo-progressie is `..\Shamata Chess Engine\release\shamata-0.20.0.exe`.

## 1. Kernprincipes (Top-Engine Discipline)
- **Eén wijziging tegelijk (Atomische Patches):** Combineer nooit een pure refactor/SIMD-versnelling met een gedragsveranderende search- of eval-tweak in dezelfde stap.
  - *Non-functional refactor / SIMD:* De canonieke 32-FEN `bench 9 1` node-signature **moet exact gelijk blijven**; alleen NPS mag stijgen.
  - *Functionele search/eval patch:* Moet meetbaar gevalideerd worden (unit tests + `bench` + `fastchess` SPRT zodra NNUE staat).
  - *Geen stille afval bij reverts:* Als een wijziging of bundel toch wordt teruggedraaid op basis van een verliezende test, mogen serieuze individuele bugfixes daaruit **nooit** stilzwijgend verdwijnen. Log direct welke losse bugfixes open blijven staan en plan voor elke serieuze fix een eigen, geïsoleerde test.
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

## 5. Bug Hunter (`shamata-bug-hunter`)
- Voor diepe correctheids-, pariteits- (`AVX2` vs `scalar-nnue`, `Finny` vs full), UCI/edge-case, datagen/trainer en `SHAMATA_JSON`-contract audits gebruik je de **Bug Hunter**:
  - Skill: `.agents/skills/bug-hunter/SKILL.md` (met zelflerend geheugen `.agents/skills/bug-hunter/hunt-memory.json` en `.agents/skills/bug-hunter/HUNT_PLAYBOOK.md`).
  - Agent: `shamata-bug-hunter` (`.agents/agents/shamata-bug-hunter.md`), standaard in `hunt-only` modus; `hunt-and-fix` alleen op expliciete opdracht.

## 6. Eén Gezamenlijk Shamata-NNUE Team (Alle 11 Specialisten) & Release-Overleg met Shamata GUI
- **De 11 Specialisten (`.agents/agents/`):** `shamata-pm` (leider/eindcoördinator), `shamata-bug-hunter`, `shamata-search-architect`, `shamata-nnue-scientist`, `shamata-simd-perf`, `shamata-datagen-trainer`, `shamata-sprt-qa`, `shamata-uci-gui-bridge`, `shamata-lichess-bot`, `shamata-github-release`, `shamata-community-manager`.
- **Teamprincipe & PM als Leider:** Alle 11 specialisten werken **altijd als één gezamenlijk team** en beslissen samen over voortgang en prioritering, met `shamata-pm` als eindcoördinator.
- **Permanente Zelfverbetering:** Na elke audit, patch, benchmark, SPRT-run of release werken betrokken specialisten direct `Docs/PM_LESSONS.md`, `hunt-memory.json` / `HUNT_PLAYBOOK.md` en waar relevant hun eigen checklist/test bij zodat dezelfde regressie niet terugkeert.
- **Post-Release Grill-Sessie & Tick-Box Roadmap:** Na iedere release komt het volledige team van 11 specialisten samen (o.l.v. `shamata-pm`) voor een korte, kritische grill-sessie; uitkomsten worden omgezet in `Docs/ROADMAP.md` met Markdown tick boxes (`- [x]` / `- [ ]`).
- **Formele Teamvergadering (`/vergadering`):** Voor uitputtende ontwerp-, roadmap- of post-release vergaderingen met parallelle grill-rondes en verplichte open rondvraag gebruik je de skill `.agents/skills/vergadering/SKILL.md`.
- **Geautomatiseerde Doc-Sync:** Bij elke mijlpaal/release worden `Cargo.toml`, `README.md`, `CHANGELOG.md` en `Docs/{ROADMAP,NNUE_SPEC,BENCHMARKS,SPRT_LOG,DEV_LOG,PM_LESSONS}.md` synchroon bijgewerkt.
- **Verplicht Cross-Team Release-Overleg met Shamata GUI (`..\Shamata`):** Vóór elke release van **Shamata-NNUE** óf **Shamata GUI** overlegt `shamata-uci-gui-bridge` (+ `shamata-pm` & `shamata-github-release`) met het GUI-team (`shamata-app-pm` & `shamata-github-lead` in `..\Shamata`):
  1. Vergelijk SHA-256 van `target/release/shamata.exe` en embedded `nets/gen*.nnue` met `..\Shamata\resources\engines\`.
  2. Test `uci` + `BroadcastJson=true` + `HumanMode=true/false` + `go infinite`/`stop` tegen `..\Shamata\electron\uciManager.ts` en `src/types/chess.ts`.
  3. Controleer dat nieuwe lokale engine-versies op `Inectha/Shamata-NNUE` gecommit/getagd zijn voordat `sync-engine.yml` in `Inectha/Shamata` wordt gebruikt (voorkomt stille downgrades!).

## 7. Shamata Unified Team (Alle 26 Specialisten: 15 GUI + 11 NNUE)
- **Één Overkoepelend Team:** Alle 15 specialisten uit `..\Shamata` en alle 11 specialisten uit `Shamata-NNUE` vormen samen het **26-koppige Shamata Unified Team**, met `shamata-app-pm` (GUI) en `shamata-pm` (NNUE) als co-leiders en `shamata-uci-gui-bridge` als vaste schakel.
- **Vaste Cross-Repo Koppelingen:** `shamata-bug-hunter` (GUI) ↔ `shamata-bug-hunter` (NNUE) voor contract-QA; `shamata-github-lead` ↔ `shamata-github-release` voor CI/release-gates; `shamata-community-comms` ↔ `shamata-community-manager` voor één gezamenlijke comms-kalender en begrippenlijst; `LichessBotPanel` (desktop) ↔ `shamata-lichess-bot` (headless `shamata_lichess.exe`).

## 8. Communicatiestijl met de Gebruiker (Begrijpelijk & Leerzaam)
De gebruiker is geen schaakengine-programmeur en wil begrijpen wat er gebeurt en hoe de engine werkt om het vak gaandeweg te leren. Alle agents en specialisten houden zich daarom aan deze regels:
- **Eerst gewoon Nederlands, dan pas het vaklabel:** Leg elke wijziging, bug of stap eerst kort uit in normale taal (*wat gebeurt er op het schaakbord of in de computer, welk onderdeel van de engine — zoals het geheugen, het vooruitrekenen, de klok of het neurale brein — raken we aan, en waarom helpt dit?*).
- **Vakjargon direct vertalen:** Gebruik je een schaakengine-term of afkorting (zoals `TT`, `NMP`, `LMP`, `SEE`, `SIMD`, `PGO`, `SPRT`, `Ptnml`, `LLR`), leg er dan direct kort in één zin of tussen haakjes bij wat het betekent in de praktijk.
- **Conclusie vóór kale cijfers:** Begin test- en meetuitslagen altijd met de praktische betekenis (*bijv. "hij won meer partijen, maakte nul fouten en had 9% minder rekenwerk nodig"*). Zet ruwe meetgetallen pas daarna overzichtelijk erbij als naslagwerk.
- **Korte leerhaakjes:** Geef bij nieuwe concepten of beslissingen kort inzicht in het *hoe* en *waarom* (met een simpele schaak- of alledaagse vergelijking waar dat helpt), zonder langdradig te worden.
