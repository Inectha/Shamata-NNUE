# `/vergadering` Notulen — GUI UX-Audit (`15/15`) & GUI Wereldniveau / Engine-Synergie (`17/17`) (`2026-12-27`)

- **Type:** Twee opeenvolgende formele 6-fasen `/vergadering`-rondes (strict read-only tijdens audit; Fase 6 pure doc-borging).
- **Scope & Aanwezigheid (100% respons vóór synthese):**
  - **Ronde A — GUI UX, `360° Beslischeck` & Help (`15/15` GUI-specialisten):** Fase 2 (`app-pm`, `ux-researcher`, `ux-writer`, `product-designer`, `design-lead`); Fase 3 open rondvraag (`accessibility`, `bug-hunter`, `chess-domain-expert`, `community-comms`, `data-viz`, `design-qa`, `design-systems`, `github-lead`, `interaction-motion`, `visual-designer`).
  - **Ronde B — GUI naar Wereldniveau & Volledige Engine-Synergie (`17/17`):** Alle 15 GUI-specialisten + Engine Co-Leider `shamata-pm` + Cross-Repo Brug `shamata-uci-gui-bridge`.
- **Achtergrondrun:** `gen13_s3.bin` (`task-162`, 10T `datagen.exe`) bleef gedurende beide vergaderingen en deze doc-borging 100% ongestoord.

---

## 1. Kernbevindingen (`Fase 4`)

- **Eerlijke Synergie-score (`shamata-pm`):** `8/10` op gedeelde visie, `6.5/10` op tempo-, instap- en contractbalans.
- **Waarom de GUI overweldigend aanvoelde (`Ronde A`):**
  - `WelcomeModal.tsx:71-115,228` opent met jargon (`21-parameter FSRS-6`, `SHDB v3`, `ObjWDL`, `SPRT`, `WebHID`), hardcoded `0.2.1`, 5-velden clubformulier en raw hex `text-[#EBC288]`; `X`/backdrop slaat `completedOnboarding: true` niet op.
  - `HelpManualModal.tsx:133-151` heeft een zoekbug (`hasAudienceMatch` & `matchesQuery` ontkoppeld → 0 zichtbare hits), mist `<mark>`/auto-scroll/`aria-controls`, en `chaptersCore.ts`/`chaptersTraining.ts` lekken code-specs (`[data-eval-bar]`, `data-spoiler-locked`, `motifTagger.ts`, `ΔWin% <= 2.5pp`) in `audience: 'beginner'`.
  - `TrainingCards.tsx:369-510` (`360° Decision Drill`) mist intro-kaart, eindrapport, tekstlabel op `Stop`, `✓`/`×` bij A/B-keuzes en herstel bij `!item` (`return null`).
  - `useStudioKeyboardShortcuts.ts:190-195,599-602` kaapt `Space` op gefocuste knoppen/tabs (WCAG 2.1.1-blocker); `PlayerRatingModal.tsx:154` mist `role="dialog"`; `StudioTopBar.tsx:1151` lekt `#8B4B46`/`#9E4640`; `src/App.tsx` zit op **`1.983 / 2.000`** regels.
- **Conflictbeslechting:**
  - *Naam `360°`:* vaste EN/NL-naam **`360° Beslischeck` / `360° Decision Drill`** met vaste subtitel *"Herken valkuilen én rustige stellingen"*.
  - *Merkbelofte:* één wereldwijde lijn **Shamata** — *"See the best move and the human move"* / *"Zie de beste zet én de menselijke zet"*.

---

## 2. Gebundelde Besluitenmatrix (`v2.3.2 → v3.0`)

| Onderwerp | Besluit | Eigenaar | Doelversie | Verificatiepoort |
| :--- | :---: | :--- | :---: | :--- |
| **`360°` 3-fase kaart (`Intro → Oefen → Rapport`) + `3:1`-balk + `✓/×` + `A`/`B`-toetsen + `canMove`-unlock** | `MODIFY` | `product-designer` + `accessibility` + `chess-domain` | `v2.3.2` | Fresh-profile E2E + `!item` recovery |
| **Help-herschrijving (`Wat/Wanneer/Stappen/Technisch`) + zoekbug-fix + `<mark>` + scroll + `aria` + `Ctrl+K`** | `MODIFY` | `ux-writer` + `bug-hunter` + `interaction-motion` | `v2.3.2` | `audience+query` test op 5 kernqueries |
| **`WelcomeModal` (3 startdoelen + inklapbaar profiel + dyn. versie + `X`-save) + `Space` WCAG-fix + hex-opruiming** | `MODIFY` | `design-lead` + `accessibility` + `design-systems` | `v2.3.2` | `0` raw hexes; keyboard/VoiceOver test |
| **CI Plain-Language Banlist + Versie-sync + `First-Launch Control Budget ≤12`** | `KEEP` | `github-lead` + `design-qa` | `v2.3.2` | Vitest-guard + `1280×720` E2E |
| **Gedeelde primitieven (`<DisclosureAdvanced>`, `<InfoPopover>`, `<FeatureIntroCard>`) + `Standaard ↔ Pro` + menusanering** | `KEEP` | `design-systems` + `app-pm` + `product-designer` | `v2.4` | `App.tsx < 2.000`; `Standaard ↔ Pro` + herstart E2E |
| **Iconische *Best vs. Human*-pijltaal + `EvalGraph` diamant-markers + 1-klik Museumdruk-Partijkaart + contactschaduwen** | `KEEP` | `data-viz` + `visual-designer` | `v2.4` | 8-thema PNG-audit + `aria-live`/alt-tekst |
| **1-klik Leerlus (trendbewijs) + Eén Tegenspeler-kiezer (volledige UCI-snapshot) + `130 ms` glij-animatie / bordrand-lijn** | `KEEP` | `product-designer` + `ux-researcher` + `uci-gui-bridge` | `v2.4` | Zero `PersistentUciPlayWorker`-lekkage |
| **SignPath OSS + `engine-manifest.json` + Linux AppImage/deb + OS-aware chrome + Font/DPI QA** | `KEEP` | `github-lead` + `bug-hunter` + `design-qa` | `v2.4` | `uciok`/`SHAMATA_JSON` smoke + `1.5×`/`2×` DPI |
| **macOS ARM64 + notarization + `hiddenInset` + `e.code`/`⌘⇧F` + POSIX-updater + `SIGILL` `v2`-fallback** | `KEEP` | `github-lead` + `accessibility` + `bug-hunter` | `v2.5` | `latest-mac.yml` + read-only `.app` + `SIGILL`-test |
| **Pionstructuur-groepering (*IQP/Carlsbad/Maróczy*) + foutoorzaak + spoilervrije coach-opgave** | `KEEP` | `chess-domain-expert` | `v2.5` | 1-klik export met los antwoordenblad |
| **1-klik Cross-Repo Release-Trein (`0.4.0+v2.4`, `0.5.0+v2.5`, `v1.0+v3.0`)** | `KEEP` | `shamata-pm` + `shamata-app-pm` + `github-lead` | `v2.4 → v3.0` | Golden `SHAMATA_JSON`-fixtures + `engine-manifest.json` |

---

## 3. Scope-Guard (`CUT`)

- Geen enkele nieuwe zichtbare knop, teller-badge of feature-kaart op het startscherm (kracht landt na één bewuste klik).
- Geen nieuwe losse expertpanelen vóórdat `Standaard`/`Pro`, taakgerichte onboarding en NL/EN-copy live staan met `Design GO`.
- Geen acroniemen (`FSRS-6`, `SHDB v3`, `SHNN`, `SPRT`) in hero-koppen of release-highlights.
- Geen release zonder getagde `Shamata-NNUE` + geverifieerde `engine-manifest.json` (`SHA-256`/versie/GPLv3 §6).

---

## 4. Geborgd in (`Fase 6` — pure docs)

- `..\Shamata\ROADMAP.md` (`v2.3.2 → v2.4 → v2.5 → v2.6+ / v3.0` + Scope-Guard)
- `..\Shamata\SHAMATA_CONCEPT.md` (merkbelofte, vormsignatuur, `Standaard ↔ Pro`, Multi-OS, 3 synchronisatie-ankers)
- `Docs/ROADMAP.md` (`Shamata-NNUE` cross-repo synchronisatie-ankers bij `0.4.0`, `0.5.0`, `v1.0`)
