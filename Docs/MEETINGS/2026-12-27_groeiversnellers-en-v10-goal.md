# `/vergadering` Notulen — Groeiversnellers (`273+ → Wereldbereik`) & `v1.0` `/goal` (`10/10` Specialisten, `2026-12-27`)

- **Type:** Formele 6-fasen `/vergadering` (strict read-only tijdens grill; automatische Fase 6 borging + autonome lokale oplevering conform `[L18]`).
- **`/goal`-upgrade:** Lopende `/goal` officieel doorgetrokken van `v0.3.0` naar **`v1.0`** (`v0.3.0 → v0.4.0 → v0.5.0 → v1.0`), met strikte CPU-isolatie (`gen13_s3.bin` / `task-162` ongestoord).
- **Deelnemers (`10/10` respons):** `community-manager`, `community-comms`, `github-release`, `github-lead`, `lichess-bot`, `app-pm`, `shamata-pm`, `visual-designer`, `product-designer`, `uci-gui-bridge`.

---

## 1. Belangrijkste Vangsten (`Fase 4`)

1. **Sequencing-valkuil vermeden (`app-pm` + `community-comms` + `github-lead`):** Nu `Show HN` / `r/chess` / `AlternativeTo` aftrappen vóór `v2.3.2` UX-opruiming en **SignPath OSS** verbrandt de enige eerste indruk. **Harde poort:** eerst `v2.3.2` UX-GO + SignPath + 15s GIF, dán pas publieke launch-pieken.
2. **Lichess *"Speel nu"*-knop valkuil (`lichess-bot`):** Nu (`1` slot, `limit_strength=false`, `min_initial_sec=180`) krijgt 49/50 bezoekers `decline` óf wordt een 1200-speler vermorzeld door 2700+. **Besluit:** prominente *"Speel Casual (past zich aan jouw Elo aan)"*-knop pas ná **`0.4.0`** Adaptive Casual Sparring + hosting + 2–4 casual slots.
3. **Canonieke Repo-Slug Matrix (`uci-gui-bridge`):** `notify-shamata-app.yml` en README's gebruiken **`Inectha/Shamata-GUI`**, maar `AGENTS.md`/docs noemden nog `Inectha/Shamata` en `package.json` mist `"repository"`; `sync-engine.yml` updatet de engine-badge nog niet mee.
4. **`CPW` vs `CCRL` timing (`shamata-pm`):** **Chessprogramming Wiki** direct ná **`0.3.0`** (eigen `SHNN v2` + RL-lineage, 0 rating-risico); **CCRL/CEGT** pas bij **`v1.0`** (`0`-forfeit `40/4`, multi-arch, `UCI_Chess960`, maximale debuutsterkte).
5. **Twee sterke nieuwe groei-ideeën:**
   - **1-klik *"Wat speel jij?"* Keuzemoment-Kaart (PNG)** (`product-designer` + `community-comms`) met subtiele, uitzetbare hoeksignatuur *"Shamata Studio · gratis"*.
   - **Één GitHub Pages producthub** (`community-manager`) voor gebundelde SEO, 15s GIF, 1-klik download en Lichess-proefrit.

---

## 2. Besluitenmatrix (`Fase 5`)

| Onderwerp | Besluit | Autonoom lokaal nu | Extern (gebruiker, 2 min) | Gate / Mijlpaal |
| :--- | :---: | :--- | :--- | :---: |
| **Repo-consolidatie & slug-matrix (`Shamata-GUI` + `Shamata-NNUE`)** | `MODIFY` | Bannertekst in `GROWTH_KIT.md`, fix `SHAMATA_CONCEPT.md`, templates | Archiveer `Shamata-Chess-Engine` + banner + About/Topics | Nu / `v2.3.2` |
| **Originality, Citation & GitHub templates** | `KEEP` | `Docs/ORIGINALITY.md`, `CITATION.cff`, `.github/ISSUE_TEMPLATE/`, `release.yml` | Activeer GitHub Discussions | Nu (klaar!) |
| **15s Light/Dark GIF + 60s demo + `1280×640` Social Preview** | `MODIFY` | 3-scenes script in `GROWTH_KIT.md`; Playwright capture in `ROADMAP` | Video opnemen/uploaden + Social Preview uploaden | **`v2.3.2`** |
| **Virale 1-klik *"Wat speel jij?"* Keuzemoment-Kaart (PNG)** | `KEEP` | Opgenomen in `..\Shamata\ROADMAP.md` (`v2.4`) | — | **`v2.4`** |
| **Prominente *"Speel ShamataBot op Lichess"*-knop** | `MODIFY` | Wacht op `0.4.0` + 2–4 casual slots + eerlijke online-status | 24/7 bot-hosting / token | **`0.4.0`** |
| **SignPath OSS + Linux AppImage/deb (+ macOS na certificaat)** | `KEEP` | SmartScreen-uitleg in README + roadmap `v2.4`/`v2.5` | SignPath-aanvraag | **`v2.4` / `v2.5`** |
| **`CPW`, `AlternativeTo`, `r/chess`, `Show HN`, `CCRL`, GitHub Pages** | `MODIFY` | Kant-en-klare launch-teksten in `Docs/GROWTH_KIT.md` | Zelf aanmelden/posten op juiste gate | `0.3.0` → `v1.0` |

---

## 3. Direct Autonoom Opgeleverd (Fase 6 — Pure Docs/Config)

- `Docs/ORIGINALITY.md`
- `CITATION.cff`
- `.github/release.yml` & `.github/ISSUE_TEMPLATE/{config,bug_report,feature_request}.yml`
- `Docs/GROWTH_KIT.md`
- `README.md` (link naar `Docs/ORIGINALITY.md`)
- `Docs/ROADMAP.md`, `..\Shamata\ROADMAP.md`, `..\Shamata\SHAMATA_CONCEPT.md`
