# Shamata NNUE — Formele Teamvergadering (`/vergadering`, 11/11 Engine-Specialisten)

- **Datum:** `2027-01-01`
- **Doel:** Definitief vaststellen van het `v1.1.0` profilerings-, highlight- en interactieve Pages-viewer-plan ná afronding van de `24g @ 3'+3"` Berserk 4.5.1 match, én borgen van het optionele lichte spoor **Search Wave 6 (Zero-Datagen)** onder de geparkeerde Elo-reserve.
- **Scope:** `Engine` (alle **11/11** Engine-specialisten daadwerkelijk bevraagd, strict read-only; geen GUI-wijzigingen in `..\Shamata`).
- **Deelnemers:**
  - *Fase 2 (Primaire Grill, 5/5):* `shamata-pm`, `shamata-community-manager`, `shamata-sprt-qa`, `shamata-uci-gui-bridge`, `shamata-github-release`.
  - *Fase 3 (Verplichte Open Rondvraag, 6/6):* `shamata-search-architect`, `shamata-nnue-scientist`, `shamata-simd-perf`, `shamata-datagen-trainer`, `shamata-bug-hunter`, `shamata-lichess-bot`.

---

## 1. Geverifieerd Canoniek Feitenblok (Nul-Drift)

| Feit | Waarde |
| :--- | :--- |
| **Versie & Snelheid (`v1.1.0` GA, 6-core AVX2 + LLVM-PGO)** | `bench 9 1`: **`1,565,385` nodes**, **`2,121,117 nps` median** (`[1,981,500 / 2,121,117 / 2,147,304]`, `+22.3%` vs `1.0.0-base`, **`1.39×`** vs `scalar-nnue` `1,527,204 nps`); `bench 11 4`: **`7,283,973 nps`** (`+84.6%`) |
| **H2H `v1.1.0` vs `v1.0.0` (`E2.1`, `200g 2+0.02`, `spsa_oos.epd`)** | **`+50.74 ± 34.65 Elo`** (`+78 =73 -49`, `57.25%`, **`LOS 99.83%`**, `200/200 normal`, **`0` `d=1 +M(>=2)`** vs `217` in `v1.0.0`) |
| **TC-Stabiliteit (`E2.2` `40/15`, `E2.3` `40/240`)** | `E2.2`: `+52.51 ± 71.14 Elo` (`40/40 normal`, `0` anomalies) · `E2.3`: `1-1` (`2/2 normal`, `0` anomalies) |
| **24g CEDR-tempo vs `Berserk 4.5.1` (`3339` CCRL ref)** | **`8.0 / 24` (`33.33%`, `+5 =6 -13`, `-120.41 ± 70.21 Elo`, `nElo -262.64 ± 139.00`, `LOS 0.01%`, `DrawRatio 41.67%`, `Ptnml [1,6,5,0,0]`, `24/24 normal`, `0` forfeits/illegal/crashes, `0` `d=1 +M(>=2)`)** |
| **Dieptegat (`v110_berserk451_180p3.pgn`)** | **Non-mate technisch:** **`-5.97 ply`** (`21.66 vs 27.63`) · zet `45+` **`-5.96 ply`** (`22.80 vs 28.76`). *Ruw incl. vroege `proven_mate`-stops:* `-11.61` / `-15.24 (40+)` / `-15.97 (45+) ply` |
| **NNUE-Data (`SHNN v2`, `HL=768`, `14.18 MB`)** | Embedded `gen13_v2`: **`58.37M`** pure RL (`gen11 + gen13`, `wdl=0.00`). Totaal eigen pure-RL corpus: **`101.35M`** (`+1.71M gen14_frc + 41.27M gen15` gearchiveerd voor optionele `v1.2.0` `HL=1024`) |
| **4 Definitieve Highlights (`v110_berserk451_180p3.pgn`)** | **R10** (`1-0`, 46z, `17. Ne5!!`), **R11** (`1-0`, 109z, `14. Nxf7!` dame-offer + toreneindspel), **R5** (`0-1`, 71z, zwarte tegenaanval), **R6** (`1/2-1/2`, 53z, reddingsremise uit `-9.18`). *(Partijen 22–24 waren verliezen.)* |

---

## 2. Besluitenmatrix

| Onderwerp | Besluit | Eigenaar | Mijlpaal | Verificatiepoort |
| :--- | :---: | :--- | :--- | :--- |
| **Eerlijke profilering, CED-citaat (29 dec 2026) & twee pijlers** | `MODIFY` | `shamata-community-manager` + `shamata-pm` | `v1.1.0` Pages/README | `100%` origineel nuanceren (*from-scratch Rust, eigen `0.20.0` HCE-bootstrap, pure RL vanaf `gen11`*); `58.37M` vs `101.35M` exact scheiden |
| **Dieptegat-rapportage (`-5.97` vs verouderde `-13.7`)** | `MODIFY` | `shamata-sprt-qa` + `shamata-search-architect` | `v1.1.0` Docs | Primair **non-mate `-5.97 ply` (`45+: -5.96`)** noemen; ruw incl. mat (`-11.61 / -15.24 / -15.97`) alleen als toelichting |
| **NNUE-karakterschets (geen hybride engine)** | `MODIFY` | `shamata-nnue-scientist` | `v1.1.0` Pages/README | Expliciet dat `SHNN v2` **alle fasen** evalueert (8 output-buckets + `damp_rule50` + optioneel Syzygy) vs klassieke HCE-engine |
| **4 Highlight-partijen + volledige `8.0/24`-context** | `KEEP` | `shamata-pm` + `shamata-sprt-qa` | `v1.1.0` Pages | Banner *"Highlights — not a statistical sample"* met `±70.2 Elo`, `Ptnml`, exacte matchspecs; `duchessAI` (`yee5ZvFv`) **apart** als `v1.0.0` Lichess-link (nooit uit `telemetry.jsonl` reconstrueren!) |
| **Zero-dependency `Docs/viewer.js` + `Docs/games/*.pgn`** | `MODIFY` | `shamata-github-release` + `shamata-bug-hunter` + `shamata-uci-gui-bridge` | `v1.1.0` Pages | Classic `defer` script (géén `type="module"` / `fetch()` voor `file://`), `textContent`/`createElementNS` (nul `innerHTML`), GPL-3.0 originele SVG-stukken (géén CC-BY-SA-3.0), CSP `script-src 'self'; object-src 'none'; base-uri 'none'`, single-game `[%eval]` `.pgn` export + **`Copy PGN`** + exact menupad **`File → Open PGN File...`** |
| **`.github/workflows/pages.yml` update** | `MODIFY` | `shamata-github-release` | `v1.1.0` CI | Triggers voor `Docs/viewer.js` + `Docs/games/**`, `node --check Docs/viewer.js` + non-empty guard + `_site/games/` kopie |
| **README UCI-options & benchmarks sync** | `MODIFY` | `shamata-uci-gui-bridge` + `shamata-simd-perf` | `v1.1.0` Docs | `Hash 1–16384`, `Clear Hash`, `UCI_Elo 800–3400`, `SSE4.1/AVX2/AVX-512BW/NEON`, `2.121M nps` (`1.39×` PGO 6-core), `7.284M nps` (`4T`) |
| **Lichtgewicht spoor `Search Wave 6 (Zero-Datagen)`** | `KEEP` *(geparkeerd)* | `shamata-search-architect` + `shamata-simd-perf` | Optionele reserve | Alleen op expliciet nieuw verzoek; gericht op `-5.97 ply` non-mate gat (`opp_ext_kz`, caps, `3'+3"` TM), met verplichte **LTC (`10+0.1`+) + zugzwang-gate + interleaved 3× NPS / `SearchMemory` byte-budget** |
| **Geen `git push`/tag/release/CEDR-aanmelding/GUI-edits** | `CUT` | Alle 11 | Harde grens | Alles blijft 100% lokaal tot expliciete gebruikerstoestemming |

---

## 3. Oogst uit de Open Rondvraag (6/6 Niet-Bevraagde Disciplines)

- **`shamata-search-architect`:** Wees op *mate-stop bias* (`proven_mate` stopt bij `d=4..12` en RFP/NMP/SE slaan matscores over); benoemde echte eindspel-remmers (`opp_ext_kz`, `RFP<=7`, `LMP/Futility<=4`, `NMP R=2+d/4`, verificatie `d>=12`) en wees erop dat *multi-cut* deels al in SE zit (`singular_beta>=beta`). Eist LTC (`10+0.1`+) + zugzwang-gate voor Wave 6.
- **`shamata-nnue-scientist`:** Voorkwam misverstand over "hybride HCE-eindspel"; `SHNN v2` evalueert alle fasen via pure RL. Nuanceerde `gen15_v2`-verzadiging als *capaciteits- + pure-RL-verzadiging op `HL=768` met 1× GTX 1660 SUPER*.
- **`shamata-simd-perf`:** Ving doc-drift in `Docs/BENCHMARKS.md` en `README.md` (`1.22×` zonder `SSE4.1`/`AVX-512BW`/`NEON`); wees op `use_pgo: false` voor `avx512`/`arm64-neon` in `release.yml` (toekomstige `+10–15%` kans). Eist interleaved 3× NPS-check + `SearchMemory` byte-budget voor Wave 6.
- **`shamata-datagen-trainer`:** Ving `Docs/ORIGINALITY.md`-drift op (`60.08M` → `101.35M` incl. gearchiveerde `gen15`); eiste duidelijke herkomst (*eigen HCE `0.20.0`-bootstrap, pure RL vanaf `gen11`, 6C + GTX 1660 SUPER*).
- **`shamata-bug-hunter`:** Waarschuwde voor `file://` CORS-breuk bij `fetch()`, *side-to-move* eval-omkering bij zwart-start-FEN's (`R10`, `R5`), SAN-disambiguatie/check-filtering/EP/rokaderecht-verlies, `innerHTML`-XSS en eiste een geautomatiseerde replay- & eval-teken-test.
- **`shamata-lichess-bot`:** Verbood reconstructie van `duchessAI` (`yee5ZvFv`) uit lokale `telemetry.jsonl` (bevat alleen wit-zetten); verplichte scheiding als `v1.0.0` Lichess-link met exacte condities (`10T`, `1024 MB`, Polyglot + Syzygy, `Objective`).

---

## 4. Conflictbeslechting, Concept-Toets & Scope-Guard

- **Concept-Toets:** 100% in lijn met `Docs/CONCEPT.md` en het strategische besluit van `2027-01-01` (`[L32]`): eerst GUI & `HumanMode`; `Search Wave 6` blijft strikt een **geparkeerde** reserve zodat de koers niet stil heropend wordt.
- **Conflictbeslechting:**
  - *`-13.7 ply` (gebruikerstekst) vs `-5.97 ply` (PGN-meting):* Gemeten waarheid wint — `-5.97 ply` non-mate (`-5.96 ply` zet `45+`) is de leidende technische maat, met `-11.61 / -15.24 / -15.97 ply` (incl. vroege mat-stops) als context.
  - *SVG-licentie (`CC-BY-SA 3.0` vs `GPL-3.0-only`):* `shamata-github-release` wees terecht op incompatibiliteit; we leveren daarom **100% eigen geometrische Staunton-SVG-stukken onder `GPL-3.0-only`**.
  - *`duchessAI` in highlights:* Door `shamata-lichess-bot`, `shamata-pm` en `shamata-community-manager` unaniem **uit** de `v1.1.0`-showcase gehouden en apart gelinkt als `v1.0.0` live Lichess-partij.
- **Scope-Guard (`CUT`):** Géén interactieve speelfuncties in `viewer.js` (`<= 300–400` LOC compacte statische replay), géén `shamata://` deep-link, géén `fetch()`/`type="module"`, géén `innerHTML`, géén externe CDN's, géén wijzigingen in `..\Shamata`, géén `git push`/tag/CEDR-aanmelding.
