# `/vergadering` Notulen — E-Board Wereldniveau (`10/10` Specialisten, `2026-12-27`)

- **Type:** Formele 6-fasen `/vergadering` (strict read-only tijdens grill; automatische Fase 6 pure doc-borging conform `[L18]`).
- **Aanleiding:** Gebruikersopdracht om E-Board-spelers op wereldniveau te bedienen — **altijd eerst via `/vergadering`** (nooit eenzijdig door de coördinator op de roadmap gezet).
- **Deelnemers (`10/10` respons):**
  - **Fase 2:** `shamata-app-pm`, `shamata-chess-domain-expert`, `shamata-bug-hunter` (GUI), `shamata-product-designer`, `shamata-uci-gui-bridge`.
  - **Fase 3 Open Rondvraag:** `shamata-accessibility`, `shamata-github-lead`, `shamata-community-comms`, `shamata-design-lead`, `shamata-lichess-bot`.
- **Achtergrondrun:** `gen13_s3.bin` (`task-162`, 10T `datagen.exe`) bleef 100% ongestoord.

---

## 1. Belangrijkste Vangsten & Conflictbeslechting (`Fase 4`)

1. **Zonder `/vergadering` waren 4 grote fouten de roadmap op gegaan:** `Certabo`, `ChessUp 2`, vroege `BLE`-beloftes en `Chess960` op E-Board in `v2.5` bleken technisch/licentietechnisch onveilig of prematuur.
2. **Real-world `Chess960` E-Board blocker (`uci-gui-bridge`):** `CASTLE_ROOK_NORMALIZATION` en `getCastlingRookInfo` (`stateMachine.ts`) hardcoden `e1`/`h1`/`a1`. E-Board-Chess960 blijft uitgeschakeld totdat **4-velds rokade-metadata + `#0–959` overlaptests** passeren (`v3.0`).
3. **Engine-denktijd & `Tijdnood-Haai` op hout (`uci-gui-bridge`):** `DESYNC_CONFLICT` tijdens `HumanPacing` mist `stop` naar `PersistentUciPlayWorker`; menselijke klok moet pauzeren tijdens `AWAITING_OPPONENT_MOVE_EXECUTION` tot bord-sync, met `moveSpeech` direct bij `OPPONENT_MOVE_QUEUED`.
4. **E-Board Accessibility-bugs (`accessibility`):** `EBoardLiveAnnouncer.tsx:17-28` onderdrukt `sr-only` bij `spokenByTts === true` (totale stilte als Web Speech faalt!); `EBoardActionBar.tsx:116-158` mist `aria-label` + exacte velden.
5. **Lichess Board API anti-cheat (`lichess-bot` + `bug-hunter` + `app-pm`):** Volledig los van `useLichessBotController`; aparte `board:play` vs `bot:play` token + `/api/account`-check (`title != "BOT"`); fail-closed engine- & LED-killswitch in **alle** live partijen (Rated én Casual); Rapid/Classical/Correspondence-only; sensor-debounce vóór `POST /move`.

---

## 2. Formele Besluitenmatrix (`Fase 5`)

| Onderwerp | Besluit | Eigenaar | Doelversie | Verificatiepoort |
| :--- | :---: | :--- | :---: | :--- |
| **Trace-promotie (`Experimental → Community-Verified`)** | `KEEP` | `app-pm` + `community-comms` | `v2.4` | Min. 2 onafhankelijke hardware-traces via `eboard_trace.yml` (nooit *"Certified"*) |
| **30-sec 3-staps wizard + mismatch-gids (*"Zet terug op d4"*)** | `KEEP` | `product-designer` + `design-lead` | `v2.4` | `0px` disconnected topbar; `DeviceChooser` alleen bij `>1` bord |
| ***Post-Mortem op Hout* (2–3 keerpunten via `Calm LEDs` + spraak)** | `KEEP` | `chess-domain-expert` | `v2.4` | Speel keerpunten na uitslaggebaar + schone PGN/FAN-PDF |
| **Pacing/`Tijdnood-Haai` klok-pauze + `stop` bij `DESYNC_CONFLICT`** | `MODIFY` | `uci-gui-bridge` | `v2.4` | `moveSpeech` bij `OPPONENT_MOVE_QUEUED`; `stop`-race test |
| **A11y-fixes (`EBoardLiveAnnouncer`, `EBoardActionBar`, landings-toon)** | `KEEP` | `accessibility` | `v2.4` | Fallback bij falende TTS; `aria-label` + exacte velden; NL/EN `b/d/e`-spelling |
| **Millennium ChessLink & DGT Direct Serial via Electron WebSerial** | `MODIFY` | `app-pm` + `bug-hunter` + `github-lead` | `v2.5` | `0` native addons; `select-serial-port`; parity/chunk/unplug mocks; Linux udev |
| **Lichess Board API (*Online op hout*) — los van Bot API** | `MODIFY` | `app-pm` + `lichess-bot` + `bug-hunter` | `v2.5` | `0` UCI `go`, `0` hint-LED's, `0` token in trace; Rapid/Classical/Corr only |
| **`Web Bluetooth`-spike (`Pegasus` / `Chessnut BLE`)** | `MODIFY` | `app-pm` + `github-lead` | `v3.0` | Pas ná bekabelde `Community-Verified`; macOS TCC/`Info.plist` + BlueZ |
| **Chess960 op E-Board (uitgesteld achter 4-velds contract-gate)** | `MODIFY` | `uci-gui-bridge` + `chess-domain-expert` | `v3.0` | 4-velds rokade-metadata + `#0–959` overlap- & `K×R`-LED-tests |
| **Native addons, Rust BLE sidecars, vendor-SDK's & niche-borden** | `CUT` | `app-pm` + `bug-hunter` + `github-lead` | — | `Square Off`, `DGT Centaur`, `Evo/Move`, `ChessUp`, `Certabo` out-of-scope |

---

## 3. Scope-Guard & Automatische Fase 6-Borging (`[L18]`)

- **Harde `CUT`:** Geen native C++ addons (`serialport`/`noble`), geen externe Rust BLE sidecars, geen GPL-borden-SDK's/binaire SDK's in Git, geen *"Certified"*-labels, en `Square Off` / `DGT Centaur` / `Chessnut Evo/Move` / `ChessUp` / `Certabo` blijven out-of-scope.
- **Direct geborgd in:** `..\Shamata\ROADMAP.md`, `..\Shamata\SHAMATA_CONCEPT.md`, `Docs/ROADMAP.md`, `.agents/skills/vergadering/SKILL.md` (beide repo's) en `Docs/PM_LESSONS.md` (`[L18]`).
