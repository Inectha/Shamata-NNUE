# `/vergadering` Notulen — Vormgeving, Knoppen, Thema's & Eigen Team-Inbreng (`14/14` Specialisten, `2026-12-27`)

- **Type:** Autonome gecombineerde designvergadering (strict read-only tijdens audit; directe Fase 6 documentatieborging + README-badge-eenheid conform `[L18]`).
- **Aanleiding & timing:** Gevraagd in de spraaksessie van `13:28 CET` (*vormgeving, knoppen, thema's en eigen inbreng per specialist*). Eerlijk rechtgezet en daadwerkelijk parallel gestart om **`13:45 CET` (`12:45 UTC`)**; alle **`14/14`** reacties ontvangen om **`13:46 CET`**. Achtergrondrun `gen13_s3.bin` (`task-162`) liep volledig ongestoord door.
- **Deelnemers (`14/14` respons):** `design-lead`, `visual-designer`, `design-systems`, `interaction-motion`, `accessibility`, `product-designer`, `data-viz`, `design-qa`, `ux-writer`, `chess-domain-expert`, `app-pm` (GUI), `shamata-pm`, `uci-gui-bridge`, `community-manager` (Engine).

---

## 1. Geverifieerde Bevindingen per Discipline

### A. Knoppen, Controls & CSS-Schuld (`design-systems`, `design-lead`, `product-designer`, `visual-designer`)
- **`<Button variant="primary">` negeert thema & custom accent (`src/index.css:82-97, 1565`):** `--sh-primary-bg/border` hardcoden brons (`201,154,91` / `154,108,43`) zonder overrides voor `cool`, `forest`, `burgundy`, `oled`, `sage` of `data-custom-accent="true"`.
- **Dubbele & conflicterende tokens (`index.css:89-99` vs `404-406`, `69-73`, `Button.tsx:68`):** `--sh-btn-shadow*` dubbel gedefinieerd; radius-drift (`3/4/5px` vs `2px` fallback in `Button.tsx`, checkbox en range); `--sh-accent-text: var(--shamata-accent)` op regel `1566` (APCA-risico vóór JS-clamp).
- **Controls & selector-frictie:** Dode `:checked` checkboxes (`index.css:210`), platte sliders zonder voortgangstrack of `::-moz-range-thumb` (`index.css:226-250`), unlayered `button.border` / `aria-pressed="true"` (`126, 162`), `!important` hex-pleisters voor `#C99A5B`/`#A67638` (`145, 456, 672`), en hardcoded light Dockview `#A67638`/`#FAF7F1` (`424-457`). Totale CSS: **`2.233` regels** (`index.css` + `lightTheme.css`).
- **`ThemeStudioModal.tsx` (`1.159` regels):** Gebruikt geen `<Button>`; *Opslaan* (r. 559) en *Gereed* (r. 1151) concurreren beide als primair goud; *Sync Accent* staat dubbel (r. 400, 1088); donkere hexes `#29231B`, `#1D1B19`, `#1C1B19` (r. 484–1131); plat `2×4`-themagrid → splitsen in **Donker (5)** / **Licht (3)** met *Collecties* als hoofdingang.
- **Vaste knopvorm (`visual-designer`):** Eén vaste `3px`-radius op `.sh-btn`, subtiele `1px` boven-bevel (`inset 0 1px 0`) en gedempte `active`-indruk.

### B. Contrast, Toegankelijkheid & Dataviz (`accessibility`, `data-viz`, `chess-domain-expert`, `design-qa`)
- **Knopranden onder WCAG 1.4.11 (`3:1`):** `--sh-border-strong` is ~`1.4:1` in Warm/OLED (`#3B352F`/`#303030`), ~`1.9:1` in Light (`#C2B7A6`) en ~`1.8:1` in Sage (`#AEBFB0`); `disabled:opacity-45` (`Button.tsx:68`) dimt tekst te sterk.
- **Inactieve tabs onder `4.5:1`:** OLED (`#706C67` ≈ `3.8:1`, L1340), Light (`#7A7064` ≈ `4.0:1`, L445) en Porcelain (`#6B7F94` ≈ `3.6:1`, L618).
- **Focus & clipping:** `index.css:470, 1623` binden `:focus-visible` aan rauw `--shamata-accent` i.p.v. `--sh-accent-text`; `.dv-groupview` (`overflow:hidden`, L355) clipt `outline-offset:2px`; `lightTheme.css:242` verbleekt via `/70`.
- **3-laags dataviz-harmonie:** Eval-balk (puur zwart/wit) en `Move Badges` (`CLASSIFICATION_META`) blijven **immuun** voor custom accent; `#E69F00`/`#0072B2` vervangen door `--sh-dv-obj`/`--sh-dv-human`; `#EBC288`/`#C99A5B`/`#D8D1C7`/`#F5F2EC` verwijderen uit `ShamataStudioPanel.tsx`; 3×2-heatmap (`StyleErrorReportPanel.tsx`) krijgt 4-traps contrastveilige schaal `--sh-heat-0..3`.
- **8-thema bordcontrastwet:** Sterker *stuk↔veld*-contrast dan *licht↔donker veld*, matte middentonen, spaarzame halo-pijlen en consistente `1...`-hernummering.
- **Hard CI-hek (`design-qa`):** Zero-Raw-Hex & `/opacity`-hex gate vóór de 8-thema × 3-stukkensets PNG-audit.

### C. Taal, Motion, Engine-GUI Brug & Merk (`ux-writer`, `interaction-motion`, `uci-gui-bridge`, `shamata-pm`, `community-manager`, `app-pm`)
- **Kalm, haakjesloos lexicon (`ux-writer`):** Schrap `"Studio (...)"` → *Perkament / Parchment*, *Porselein / Porcelain*, *Linnen / Linen*, *Leisteen / Slate*, *Nachtblauw / Midnight*, *Espresso*; max. 2 woorden op knoppen/menu's, toelichting in tooltip.
- **Motion-contract (`interaction-motion`):** `90 ms ease-out` hover (kleur/rand, nul schaal), `60 ms` `scale(0.985)`/`translateY(1px)` press, `140 ms` tab-/toggle-indicator, `160 ms` thema-fade (nooit `transition: all`; instant bij `prefers-reduced-motion`).
- **Drempel-drift (`uci-gui-bridge`):** `human.rs` snijdt `sharpness`/`risk` op `25/50/75`, terwijl GUI `shamataStory.ts` op `30/55/75` (sharpness) en `35/65` (risk) snijdt → voeg genormeerde, kleurvrije enum-tiers **`sharpness_tier`** en **`risk_tier`** toe in `SHAMATA_JSON_SPEC.md`.
- **Merk- & badge-eenheid (`community-manager`, `visual-designer`, `shamata-pm`):** Direct toegepast in `Shamata-NNUE/README.md` (`width="108"`, `style=flat-square`, Warm Studio palet `#C99A5B`/`#8B6F47`/`#4E7A5B`/`#2C2824`). Vervolg: gedeelde SVG-kroon (NNUE = GUI-silhouet + node-accent), `<picture>` Light/Dark + `1280×640` OpenGraph `BRAND_KIT`.

---

## 2. Overgenomen Zelf-Aangedragen Agendapunten (4 Kernpijlers)

1. **Tactiele Control-Parity Pass + Zero-Raw-Hex & Contrast-CI (`v2.3.2`):** `<Button>`, `ThemeStudioModal`, `--sh-primary-*` via `color-mix`, `3px` radius + 1px bevel, WCAG 1.4.11/4.5:1 fixes, Dockview `inset`-focus + `forced-colors`, kalm haakjesloos lexicon en 8-thema × 3-stukkensets PNG-baseline.
2. **Shamata Capability Handshake + Kleurvrije `sharpness_tier`/`risk_tier` (`0.4.0` / `v2.4`):** GUI toont op basis van `schema_version` + `eval_net` + SIMD-banner stil welke lagen actief zijn (*Dual-WDL, Threat, Mind-Replay, X-Ray*), schakelt netjes terug bij Stockfish/Lc0, en gebruikt één drempelcontract zonder kleur-/emoji-lekkage in `SHAMATA_JSON`.
3. **3-Laags Dataviz & 8-Thema Bordcontrastwet (`v2.4`):** Immuun eval-bar/`Move Badges`, `--sh-dv-obj`/`--sh-dv-human`, `--sh-heat-0..3` en *stuk↔veld > licht↔donker veld*.
4. **Centraal Motion-, Audio- & Lock-Contract + Gedeelde `BRAND_KIT` (`v2.4`):** Gecoördineerde `90/60/140/160 ms` timings gekoppeld aan `soundEffects.ts`/`canInteractMove`, gedeelde SVG-kroon, `<picture>` Light/Dark en OpenGraph banners.

---

## 3. Besluitenmatrix & Scope-Guard

| Onderwerp | Besluit | Mijlpaal |
| :--- | :---: | :---: |
| **`Shamata-NNUE/README.md` `108px` logo + Warm Studio `flat-square` badges** | `DO NOW` | Direct uitgevoerd (`2026-12-27`) |
| **Tactiele Knop-, Thema-, Lexicon- & Contrast-Sanering + CI-gates** | `KEEP` | `v2.3.2` |
| **Motion-/Audio-/Lock-contract, Dataviz-tokens, `BRAND_KIT` & Capability Handshake** | `KEEP` | `v2.4` / `0.4.0` |
| **`sharpness_tier` / `risk_tier` enum-tiers (drempel-drift fix)** | `KEEP` | `0.4.0` / `v2.4` |
| **Nieuwe thema's boven de bestaande 8** | `CUT` | Scope-Guard |
| **`!important` hex-pleisters & `transition: all`** | `CUT` | Scope-Guard |
| **Hex-kleuren, emoji's of UI-proza in `SHAMATA_JSON`** | `CUT` | Scope-Guard |

---

## 4. Direct Autonoom Geborgd (Fase 6 — Pure Docs)

- `README.md` (`Shamata-NNUE`: `width="108"` + Warm Studio `style=flat-square` badges)
- `Docs/MEETINGS/2026-12-27_vormgeving-knoppen-themas-audit.md` (deze notulen)
- `..\Shamata\ROADMAP.md` (`v2.3.2` Tactiele Knop-/Thema-/Contrast-Sanering + `v2.4` Motion-/Dataviz-Harmonie & Capability Handshake)
- `Docs/ROADMAP.md` (`0.4.0` `sharpness_tier`/`risk_tier` + Capability Handshake)
- `..\Shamata\SHAMATA_CONCEPT.md` (§3: 3 permanente vakmanschapswetten)
