# `/vergadering` — CEDR League `01/2027` HIARCS-Kwalificatie Masterplan

- **Datum:** `2026-12-30`
- **Scope:** `Shamata-NNUE Engine Team` (**11/11 specialisten** daadwerkelijk bevraagd, strict read-only — live `shamata_lichess.exe` ongestoord)
  - *Fase 2 (Parallelle Specialist-Grill, 6 kern-specialisten):* `shamata-pm`, `shamata-search-architect`, `shamata-nnue-scientist`, `shamata-datagen-trainer`, `shamata-simd-perf`, `shamata-sprt-qa`
  - *Fase 3 (Verplichte Open Rondvraag, 5 overige disciplines):* `shamata-bug-hunter`, `shamata-lichess-bot`, `shamata-uci-gui-bridge`, `shamata-github-release`, `shamata-community-manager`
- **Hoofddoel:** Vanuit **`Shamata NNUE v1.0.0`** (`<embedded>` `gen13_v2`, `58.37M` pure RL, `bench 9 1` = `1,656,929` nodes @ `1.39M–1.72M NPS` 1T / `3.95M NPS` 4T, Lichess `@ShamataBot` `~2535` blitz) via een **100% originele Rust + self-play RL-lijn** de geverifieerde **CEDR League `01/2027` HIARCS 15.5-kwalificatiedrempel** halen: **`>= 12.0 / 24` op `3'+3"`** tegen **HIARCS 15.5** (`CEDR = 3549`, `~3315–3340` CCRL 40/15 1CPU / `~3400–3420` 4CPU, Arena GUI, *Perfect opening book*, Ryzen 9 6900HX 32 GB RAM) — voor toegang tot verdere tests en de kwalificatiefase van de **Elite Chess Engine League**.
- **Fact-check correctie (`2026-12-30`, `/btw`):** Bronnen: [HIARCS 15.5 vs Legion 0.3 (`2026-12-11`)](https://chessengines.blogspot.com/2026/12/match-hiarcs-155-vs-legion03.html) & [CEDR 12/2026 (`2026-12-29`)](https://chessengines.blogspot.com/2026/12/the-122026-season-of-chess-engine.html). `HIARCS 15.5` vervangt `Critter 1.6a` als benchmark-engine; de eerdere `3100`-inschatting betrof het oude `HIARCS 14` (`2983` 1CPU / `3081` 4CPU). HIARCS 15 zit niet los voor `€40` maar in **HCE Pro** (`Single-Core €74,95` / sale `€59,96`, `Multi-Core €99,95` / sale `€79,96`). De eerdere ankers `Wasp` (closed-source, `3414–3480` CCRL), `Igel 3.5–3.9` (`3520–3607` CCRL, te sterk) en `Rodent IV` als eindpoort (`3028` CCRL, alleen tussenstap) zijn vervangen door de geverifieerde gratis open-source CCRL 40/15 1CPU-ladder hieronder.
- **Hardware-kader:** `6C / 12 MB L3` CPU + `GTX 1660 SUPER` (`6 GB` VRAM).
- **Bestaande datasets (`C:\ShamataData\`):** `gen11` (`20.28M` @ `10k` nodes), `gen13` (`38.09M` @ `20k` nodes), `gen14_frc_s1` (`1.71M`).

---

## 1. Agenda

- **A1:** Eerlijke lokale HIARCS-simulatie (`~2800–3300 Elo` open-source gauntlet) als hard Elo-kompas.
- **A2:** Data- & NNUE-schaalsprong (`gen15+` / `SHNN v2+` vs `v3` from-scratch op `100%` originele RL-data).
- **A3:** Search- & SIMD-doorbraak (move ordering, `tt_pv`, history/corrhist, pruning, extensions, time management, SMP, SPSA-v2, PGO, horizon-fouten zoals `NbnWom9J_m28` `29.Bf1!`).
- **A4:** Fasering `v1.1` (half jan `2027`) → `v1.2` (`Q1 2027`) → `v2.0` richting HIARCS-kwalificatie.

---

## 2. Formele Besluitenmatrix

| Onderwerp | Besluit | Eigenaar | Mijlpaal | Verificatiepoort |
| :--- | :--- | :--- | :--- | :--- |
| **A1 — Geverifieerde Open-Source HIARCS 15.5-Ladder** | **MODIFY** | `shamata-sprt-qa` | Dag 1 / `v1.1–v2.0` | `fastchess` (`1T`, `Hash=64`, `TelemetryLog=<empty>`, `-concurrency 2`, idle/geen `@ShamataBot`, `UHO_Lichess_4852_v1.epd`) op **exact CEDR-tempo `3'+3"`** (+ `40/15` voor CCRL-vergelijking). **Tussenstap (`~3030–3200`):** `Rodent IV 0.30` (`3028`), `Simbelmyne 1.10.0` (`3192`, Rust), `Arasan 22.2` (`3198`). **HIARCS 15.4/15.5 1CPU-band (`~3335–3358`):** `Stash 36.0` (`3336`), `Tucano 11.00` (`3339`), `Berserk 4.5.1` (`3339`), `Arasan 23.0.1` (`3344`), `Stockfish 8` (`3358`). **Deep HIARCS 15.5 4CPU-band (`~3410–3420`):** `Patricia 4.0` (`3412`), `Reckless 0.7.0` (`3418`, Rust), `RubiChess 2.2` (`3419`), `Heimdall 1.3.2` (`3419`). Minor: `10+0.1` (`100g`/anker). **GO (HIARCS 15.5-equiv.):** `>= 50%` (`>= 12/24` eq.) op **`3'+3"`** over voldoende steekproef (`>= 100g`/anker, `300–500g` totaal) tegen de **`3336–3358` 1CPU-band** + `0` forfeits *(en `4CPU`-buffer richting `3412–3419` indien CEDR `4CPU` draait)*. |
| **A3a — SIMD, PGO & Hot-Path Speed Multiplier** | **KEEP** | `shamata-simd-perf` + `shamata-github-release` | `v1.1` Sprint 1 | LLVM-PGO (`profile-generate` → `bench 10 1` → `profile-use` in `release.yml` voor `Windows/Linux-x64-{v2,avx2}`), statische `attacks`/`simd`-dispatch (zonder `OnceLock`/bounds-overhead), zero-copy null-move aliasing (`DirtyPerspV2::None`), `feature_weights`-prefetch + aligned register-blocked AVX2, paarsgewijze `i64`-reductie + `all-±127` tests (**`+20–34%` NPS**, exact `bench 9 1 == 1,656,929` nodes, bit-identiek `avx2 == scalar-nnue`). |
| **A3b — Search Wave 5 (Structureel, atomisch)** | **MODIFY** | `shamata-search-architect` | `v1.1` Sprint 2 | (1) 4-stage `MovePicker` (`TT→Tacticals→Quiets→BadCaptures`, vermijdt vroege quiet-generatie), (2) `tt_pv` in vrije `TtSlot`-bits `56..63`, (3) `MAX_PLY=128` + `NMP`/horizon-guard (beschermt stille reddingszetten zoals `NbnWom9J_m28` `29.Bf1`), (4) 6-ply ContHist/threat-LMR, (5) `MultiPV=1`-TM + Lazy-SMP worker-diversificatie. Poort: elke patch atomair `audit` + `bench 9 1` + STC (`2+0.02`/`10+0.1`) → LTC (`60+0.6`) SPRT `[0, 5]` + `NbnWom9J_m28`-regressietest. |
| **A2a — `gen15_v2` Pure RL + WSD/SWA op `SHNN v2` (`HL=768`)** | **MODIFY** | `shamata-datagen-trainer` + `shamata-nnue-scientist` | `v1.1` Sprint 2–3 | Nachtelijke `v1.0.0`/snelle-`v1.1` datagen (`12k` nodes, `5T`, `--hash 2`, `|score|<1200`, `random_plies=4`, `10%` FRC, `~380 pos/s` → `+60M` in `~45u`) → `~100M` sliding replay (`gen13 + gen15`, `gen11` uitfaseren), vaste holdout + WSD LR-schedule + SWA + `0.00→0.05` WDL-annealing op `SHNN v2` (`14.18 MB`, `0%` extra L3-groei). Poort: 2-traps gate (`400g` fixed `20k` nodes → `-concurrency 2` STC→LTC SPRT). |
| **A3c — Brede OOS `SPSA-v2` (`20–25` params) + WDL-herijking** | **KEEP** | `shamata-search-architect` + `shamata-uci-gui-bridge` | `v1.1` Sluitstuk | Pas **ná** `gen15_v2`-promotie; `20–25` params (LMR, NMP, SE/DoubleExt, history, TM) op disjuncte OOS (`≥400g` `10+0.1` + `≥100g` `60+0.6`, `1T`/`4T`) + `ObjWDL`/`HumanWDL` herijking + `HumanGM`-pariteitsgate. |
| **A2b — `SHNN v2p` (`HL=1024` Pairwise-CReLU)** | **MODIFY** | `shamata-nnue-scientist` + `shamata-datagen-trainer` | `v1.2` (`Q1 2027`) | `(9216→1024)×2` Pairwise-CReLU (`lo·hi → 512×2 → 8`, `18.9 MB` < `25 MB` GUI-gate, intrinsiek overflow-vrij) op `150M–250M` pure `v1.1` RL + `piece_attribution()` V2p-support + `SPSA-v3`. Poort: `all-±127` & `Finny==full`, 2-traps gate, **≥ `3200–3300` CCRL-eq** (voorbij `Simbelmyne`/`Arasan 22.2`, richting `3336`-band). |
| **A2c — From-Scratch `SHNN v3b` (`16` king-buckets, `L2=32`)** | **MODIFY** | `shamata-nnue-scientist` | `v2.0` | `(12288→1024)×2` + co-getrainde `L2(32)` + sparse `NNZ_LUT` `i8`-GEMV (`25.5 MB`) op `300M–500M+` streaming RL op `GTX 1660 SUPER`; enkel gepromoveerd bij bewezen `-concurrency 2` LTC-winst én **HIARCS 15.5 GO-drempel (`>= 50%` / `>= 12/24`-eq op `3'+3"` vs `Stash 36.0`/`Tucano 11.00`/`Berserk 4.5.1`/`Arasan 23.0.1`/`Stockfish 8`, `0` forfeits)**. |
| **CEDR Forfeit- & Correctness-Gate** | **KEEP** | `shamata-bug-hunter` | `v1.1` | Reproduceer `0ms d=1`-artefact (`NbnWom9J`) als unit test; adversarial `40/15` (`movestogo=1..40`) + `stop`/`ponderhit`/`MultiPV`-stresstest (**`0` forfeits/illegale zetten**); shard-corruptie/bloksplit-check. |
| **UCI/CEDR & GUI-Contract Hardening** | **KEEP** | `shamata-uci-gui-bridge` | `v1.1–v1.2` | `Hash` max `2048→16384`, `Clear Hash`-optie, `UCI_Elo` max `3000→3400`, fix `piece_attribution()` voor nieuwe net-architectures, embedded size-gate `<25 MB` (of externe `.nnue` via `sync-engine.yml`). |
| **Lichess Bot Operational Hygiene** | **KEEP** | `shamata-lichess-bot` | `v1.1` | Pauzeer `@ShamataBot` tijdens A1/SPRT/datagen (of licht `2T/256MB`-dev-profiel), splits `allow_resign_vs_bots = true` (`-900 cp ×3`, zet `≥25`, TB-safe), `max_rating_diff 200→300`, getagde `hard_lichess.epd`-oogst. |
| **CI/Release & Comms-Discipline** | **KEEP** | `shamata-github-release` + `shamata-community-manager` | `v1.1–v2.0` | Generiek `nets/manifest.json` + SHA-256 (ontkoppel hardcoded `gen13_v2.nnue`), `bench` + `eval_net` smoke-check in `release.yml`, fix ontbrekende `macOS-arm64-neon`-regel (r.400), controleer dispatch-doel `Inectha/Shamata-GUI` (r.439); géén release-spam richting CEDR/CCRL vóór bewezen gauntlet-sprong + schone `40/4`-test. |

---

## 3. Geconsolideerd Elo-Budget & Realistische Mijlpalen

| Release | Doel & Kernpijlers | Verwachte Elo-winst | Cumulatief | Hardware / Tijd-inschatting |
| :--- | :--- | :---: | :---: | :--- |
| **`A1` (Dag 1)** | Geverifieerde open-source HIARCS 15.5-ladder (`10+0.1` + exact CEDR **`3'+3"`** & `40/15` vs `Rodent IV 0.30` / `Simbelmyne 1.10.0` / `Arasan 22.2` → `Stash 36.0` / `Tucano 11.00` / `Berserk 4.5.1` / `Arasan 23.0.1` / `Stockfish 8`) | `0` (nulmeting) | *Basislinie* | ~2–4u idle op `6C`, `-concurrency 2` |
| **`v1.1.0`** *(half jan `2027`)* | PGO + SIMD/zero-copy (`+20–34%` NPS) + Search Wave 5 (`+35–65`) + `gen15_v2` `~100M` + WSD/SWA (`+60–95`) → `SPSA-v2` (`+30–55`) | **`+155–270 Elo`** | **`+155–270 Elo`** | Tussenstap-band (`3028–3198` CCRL), ~45u nachtelijk `datagen` + `~4u` GPU (`1660S`) |
| **`v1.2.0`** *(`Q1 2027`)* | `SHNN v2p` (`HL=1024` Pairwise-CReLU, `18.9 MB`) op `150M–250M` `v1.1` RL + `SPSA-v3` | **`+95–150 Elo`** | **`+250–420 Elo`** | Voorbij `Simbelmyne`/`Arasan 22.2`, richting `3336` 1CPU HIARCS 15.5-band |
| **`v2.0.0`** *(HIARCS 15.5-GO)* | From-scratch `SHNN v3b` (`16` king-buckets, `L2=32`, `25.5 MB`) op `300M–500M+` streaming RL + HIARCS 15.5-gauntlet-gate | **`+45–75 Elo`** | **`+295–495 Elo`** | **`>= 50%` (`>= 12/24`-eq) op `3'+3"` vs `3336–3358` 1CPU-band** (`0` forfeits); `4CPU`-stretch: `3412–3419` |

*Opmerking:* Het team erkent eerlijk dat de geverifieerde lat (**HIARCS 15.5**, `CEDR = 3549`, `~3315–3340` CCRL 1CPU / `~3400–3420` 4CPU) **~`150–250 Elo` zwaarder** is dan de oude `HIARCS 14`-aanname (`~3100`). Daarmee is `v1.1.0` een sterke tussenstap richting `3030–3200` (en `v1.2.0` → `v2.0.0` het realistische pad naar `>= 12/24` tegen HIARCS 15.5) — zonder valse beloftes vóórdat `A1` en de externe `3'+3"`-gauntlet dat bewijzen.

---

## 4. Conflictbeslechting (4 Doorgehakte Knopen)

1. **Direct naar `SHNN v3` (`150M+`) in `v1.1` vs eerst op `SHNN v2` blijven?**
   - *Conflict:* `shamata-search-architect` en `shamata-datagen-trainer` wilden vanaf `v1.2` / `150M+` direct naar from-scratch `SHNN v3`, terwijl `shamata-pm`, `shamata-simd-perf` en `shamata-nnue-scientist` waarschuwden voor `12 MB` L3-thrashing (`[L20]`/`[L22]`), `i32`-overflow bij `HL>=1024` (`[L28]`) en `SHNN v3` risico (`[L26]`).
   - *Besluit:* **`SHNN v2` (`HL=768`, `14.18 MB`) in `v1.1.0` (`~100M` sliding replay `gen13+gen15` + WSD/SWA)** → **`SHNN v2p` (`HL=1024` Pairwise-CReLU, `18.9 MB`) in `v1.2.0` (`150M–250M`)** → **from-scratch `SHNN v3b` (`16` buckets, `L2=32`, `25.5 MB`) pas in `v2.0.0` (`300M–500M+`)**.
2. **`v1.1`-volgorde: Search/SIMD eerst vs `gen15_v2` eerst?**
   - *Conflict:* `shamata-search-architect` eiste dat search-tweaks bevroren blijven tijdens net-vergelijkingen, terwijl `shamata-pm` een 2-sporen ritme vroeg om de `6C + 1660S` vol te benutten.
   - *Besluit:* **Gefaseerd 2-sporen ritme zonder kruisvervuiling:** (a) eerst `A1` + `A3a` (PGO/SIMD/zero-copy — *zero node-drift*, versnelt direct alle latere datagen en SPRT!), (b) daarna nachtelijke `v1.0.0`/snelle-`v1.1` datagen parallel aan atomische `A3b` (bevroren net `gen13_v2`), (c) dan `gen15_v2` 2-traps evalueren tegen de exact zelfde binary, en (d) **sluitstuk `A3c` (`SPSA-v2`) pas ná promotie van `gen15_v2`**.
3. **Live `@ShamataBot` aan laten staan vs pauzeren tijdens `A1`/SPRT/datagen?**
   - *Conflict:* Zichtbaarheid & 24/7 Elo-barometer (`shamata-community-manager`) vs keihard `CPU/L3`-conflict op `6C/12 MB L3` (`lichess.toml`: `threads=10`, `hash_mb=1024`, `ponder=true` — `shamata-lichess-bot` en `shamata-sprt-qa`).
   - *Besluit:* **Pauzeer `@ShamataBot` tijdens elke `A1`-, `SPRT`- en zware `datagen`-run**, of schakel over naar een licht dev-profiel (`threads=2`, `hash_mb=256`, `ponder=false`) alleen buiten meetruns. Kwaliteit van Elo-data gaat vóór 24/7 uptime op één machine.
4. **Embedded `.nnue` vs GUI-installer grootte (`..\Shamata`)?**
   - *Conflict:* Grotere `HL=1024+` nets voor speelsterkte vs bloat in `shamata.exe` en Electron-installers (`shamata-uci-gui-bridge` en `shamata-github-release`).
   - *Besluit:* **Harde embedded size-gate `< 25 MB`** (`gen13_v2` = `14.18 MB`, `SHNN v2p` = `18.9 MB` passen er nog ruim in); vanaf `v2.0` (`25.5 MB+`) overstappen op generiek `nets/manifest.json` + SHA-256-verificatie / externe `.nnue` via `sync-engine.yml` (zonder Git LFS).

---

## 5. Oogst uit de Open Rondvraag (Fase 3 — Alle 5 Overige Disciplines)

- **`shamata-bug-hunter`:** Reproduceer het `0ms d=1`-artefact uit `NbnWom9J` als unit test; bouw een adversarial `40/15` (`movestogo=1..40`) + `stop`/`ponderhit`/`MultiPV`-stresstest (**`0` forfeits/illegale zetten**); bewaar `NbnWom9J_m28` (`29.Bf1`) + `[L15]`-eindspelen als permanente pruning-regressietest; eis `scalar-nnue`, `Finny==full`, `all-±127` overflow-checks (incl. echte CI-check op AVX-512/NEON) en shard-corruptie/bloksplit-checks.
- **`shamata-lichess-bot`:** Los het `10T/1024MB/ponder` CPU/L3-conflict op door te pauzeren of licht profiel te draaien; splits `allow_resign_vs_bots = true` (`-900 cp ×3`, zet `≥25`, TB-safe) zodat games/uur en etiquette vs bots zoals `pangubot` verbeteren; verruim `max_rating_diff` (`200→300`) voor sterkere sparring; tag telemetry per release/NNUE-gen en blijf `>200 cp` swings automatisch oogsten naar `data/hard_lichess.epd`.
- **`shamata-uci-gui-bridge`:** Voorkom stille `SHAMATA_JSON`-regressie door `piece_attribution()` (nu alleen `as_v2()`) uit te breiden naar toekomstige net-architectures + verplichte contracttest; maak `WDL`-herkalibratie vaste gate per `gen15+`-promotie; verhoog `UCI_Elo` max `3000→3400`; voeg `Hash` max `16384` en `Clear Hash` toe voor CEDR/CuteChess/Arena; stel `<25 MB` embedded size-gate in voor `..\Shamata`.
- **`shamata-github-release`:** Voeg LLVM-PGO (`profile-generate` → `bench` → `profile-use`) toe in `.github/workflows/release.yml` voor `Windows/Linux-x64-{v2,avx2}`; vervang hardcoded `gen13_v2.nnue` (r.402) en `tools/verify_or_fetch_net.{ps1,sh}` door generiek `nets/manifest.json` + download-URL + SHA-256; breid smoke-test uit met `bench` node-signature + `eval_net`-check; fix ontbrekende `macOS-arm64-neon`-matrixregel (r.400) en verifieer dispatch-doel `Inectha/Shamata-GUI` (r.439); houd rekening met auto-release bij `Cargo.toml`-bump op `main`.
- **`shamata-community-manager`:** Géén release-spam richting CEDR/CCRL bij kleine tussenstappen — meld pas na een bewezen grote gauntlet-sprong (A1) + schone `40/4`-test; houd de TalkChess/Reddit-toon strikt nuchter (nooit zelf `"3100–3400 Elo"` claimen, alleen geverifieerde `SPRT_LOG`- en `ORIGINALITY.md`-feiten); houd de downloadmatrix (Windows/Linux `AVX2`/`v2`) en `GROWTH_KIT` synchroon zonder versie-drift; gebruik `@ShamataBot` als transparante *"Road to CEDR"*-update zodra A1 staat.

---

## 6. Concept-Toets & Harde Scope-Guard (`CUT`)

### Concept-Toets (`Docs/CONCEPT.md` — 10 Gouden Principes)
- Alle besluiten respecteren **Principe 1** (100% origineel Rust + pure eigen RL-lineage, géén externe teacher/gewichten), **Principe 2–3** (zero-bloat hot paths, accumulatoren in `Searcher`), **Principe 4** (`avx2 == scalar-nnue` bit-identiteit + `i64`/pairwise overflow-veiligheid), **Principe 5–7** (strikte scheiding `Objective` vs `HumanGM`, additieve `SHAMATA_JSON`), **Principe 8** (`TelemetryLog = <empty>` bij SPRT/gauntlets), **Principe 9** (2-traps `fastchess`-validatie + OOS-sets) en **Principe 10** (atomische patches + `dev.ps1 -Action audit`).

### Scope-Guard — Bewust Geschrapt (`CUT`)
- **`CUT` — Externe Stockfish-teacher of derde-partij NNUE-gewichten:** Schendt `Docs/ORIGINALITY.md` en onze kernidentiteit.
- **`CUT` — `HL=1536` in `SCReLU` `i32` (`28.3 MB`):** Stille AVX2 `i32`-overflow (`3.17B > 2.15B`) én zware `12 MB` L3-thrashing.
- **`CUT` — Frozen-base `L2` op `<150M` posities:** Reeds bewezen regressie (`-61.4 Elo`, `[L26]`).
- **`CUT` — `SPSA-v2` vóór `A3b` (structurele search) en `gen15_v2`:** Voorkomt dubbel werk en overfitte marges.
- **`CUT` — Release-spam naar CEDR/CCRL bij kleine micro-releases:** Verbrandt tester-goodwill.
- **`CUT` — GUI-feature-scope in `..\Shamata` tijdens `v1.1`:** Wacht op aparte expliciete gebruikerstoestemming en schuift door naar `v2.0`-integratie.
