# Shamata — Growth Kit & Launch Playbook (`273+ → World-Class Reach`)

> **Brand Promise:** **Shamata** — *"See the best move — and the human move."*  
> Created autonomously after the 10/10 Growth `/vergadering` (`2026-12-27`). Everything inside this repo is ready locally; external actions are grouped cleanly at the bottom so you can execute them in a few minutes at the right milestone.

---

## 1. Canonical Repo-Slug Matrix (SEO & Link Hygiene)

| Repository | Role | License | Status |
| :--- | :--- | :---: | :--- |
| **`Inectha/Shamata-GUI`** | Desktop app (**Shamata Chess Studio**) — main download page for players | MIT | **Primary (keep slug!)** |
| **`Inectha/Shamata-NNUE`** | Rust UCI engine (**Shamata NNUE**) — engine & training repo | GPL-3.0 | **Primary (keep slug!)** |
| `Inectha/Shamata-Chess-Engine` | Classical HCE engine (`0.20.0` baseline) | GPL-3.0 | **Archive + Redirect banner** |
| `Inectha/Shamata` *(if still public alias)* | Legacy name / local folder `..\Shamata` | — | Ensure docs/workflows use **`Inectha/Shamata-GUI`** |

### Copy-Paste Redirect Banner for `Inectha/Shamata-Chess-Engine/README.md`
```markdown
> **Moved! This classical HCE repository is archived as the `0.20.0` baseline.**  
> - **Want the desktop chess app?** Download **[Shamata Chess Studio](https://github.com/Inectha/Shamata-GUI/releases/latest)** (free, offline-first).  
> - **Want the active Rust NNUE chess engine?** Visit **[Inectha/Shamata-NNUE](https://github.com/Inectha/Shamata-NNUE)**.
```

---

## 2. Hard Launch Sequencing Gate (Protect Our First Impression!)

| Milestone | Unlock | Why Wait? |
| :--- | :--- | :--- |
| **After `0.3.0`** | **Chessprogramming Wiki** entry | Proves original `SHNN v2` + pure RL lineage (`Docs/ORIGINALITY.md`) with zero rating-risk |
| **After `v2.3.2` UX-GO + SignPath OSS + 15s GIF** | **`AlternativeTo`**, **YouTube 60s demo**, **`r/chess`**, **`Show HN`** | Visitors must NOT hit Windows SmartScreen or beginner jargon on first impression |
| **After `0.4.0` Adaptive Casual Sparring + hosting** | Prominent **"Play ShamataBot on Lichess"** README button | Prevents 1200-Elo players from getting crushed by 2700+ or rejected by a 1-slot offline PC (use 2–4 casual slots + online status badge) |
| **At `v1.0` (`+ v3.0`)** | **CCRL / CEGT** submission + **GitHub Pages product hub** | Multi-arch Win/Linux/macOS, `0`-forfeit `40/4` precheck, `UCI_Chess960`, peak strength debut |

---

## 3. 2-Minute GitHub.com Checklist (External — User Only)

### `Inectha/Shamata-GUI`
- **About:** `Free, offline-first chess studio: see the best move and the human move. Analysis, training, sparring, E-Boards & PDF dossiers.`
- **Topics:** `chess`, `chess-gui`, `chess-studio`, `electron`, `typescript`, `lichess`, `e-board`, `offline-first`, `open-source`
- **Enable Discussions** (Q&A + Show & Tell + E-Board Hardware Reports)
- **Social Preview (`1280×640`):** Upload once generated from Playwright capture script (left: logo + tagline; right: clean two-arrow board)

### `Inectha/Shamata-NNUE`
- **About:** `100% original Rust UCI chess engine with self-trained NNUE evaluation, practical HumanGM play & native Lichess bot.`
- **Topics:** `chess-engine`, `rust`, `nnue`, `uci`, `alpha-beta`, `simd`, `avx2`, `lichess-bot`, `human-like-chess`
- **Enable Discussions** + upload `1280×640` Social Preview

---

## 4. 3-Scene 15s Light/Dark GIF & 60s YouTube Demo Script

*(Static Focus layout, zero side-menus, zero HUD clutter, zero `C:\Users` paths — keep GIF `< 2 MB` or CDN-hosted)*

1. **0–5 s (`Dark`):** Sharp position on wooden board. Solid arrow (*Best move*) and open outlined arrow (*Human move*) appear side by side.
2. **5–10 s (`Light`):** Smooth cross-fade to warm parchment Light theme + one plain-language sentence explaining the practical trap. Zero eval clutter.
3. **10–15 s (Shareable):** One click produces the calm museum-print ***"What would you play?"* Share Card** + Shamata crown logo.
- **60-sec YouTube extension:** Same 3 scenes at a relaxed voice-over pace + one spoiler-free *First Your Plan* turning-point moment.
- **Social Preview (`1280×640`):** Left: Shamata logo + *"See the best move — and the human move"*; Right: the exact two-arrow position with generous breathing room.

---

## 5. Ready-to-Use External Drafts (Post Only After Matching Sequencing Gate!)

### A. Chessprogramming Wiki (`after 0.3.0`)
> **Shamata NNUE** is an open-source (GPL-3.0) UCI chess engine written from scratch in Rust by Inectha, succeeding the author's classical HCE engine Shamata (0.20.0). It combines a PVS alpha-beta core (Plain Magic Bitboards, Lazy SMP, Fractional LMR, 16K Multi-Table Correction History) with self-trained `SCReLU` NNUE networks (`SHNN` v1/v2) generated via its own Rust self-play pipeline (`datagen`) and GPU trainer. In addition to pure tournament play, Shamata NNUE provides a practical `HumanMode` layer (`HumanGM` tie-breaks, calibrated `ObjWDL`/`HumanWDL`, `UCI_LimitStrength` 800–3000) and additive `SHAMATA_JSON` telemetry consumed by **Shamata Chess Studio** (`Inectha/Shamata-GUI`). Full originality lineage and reproducible logs are published in `Docs/ORIGINALITY.md`.

### B. `AlternativeTo` (`after v2.3.2 + SignPath`)
- **Name:** Shamata Chess Studio
- **Alternatives to:** ChessBase, Arena Chess GUI, En Croissant, Scid vs. PC, Lucas Chess
- **Description:** Free, open-source, offline-first chess desktop studio that shows both the computer's best move and the practical human move. Includes multi-engine analysis, smart opening review, spoiler-free decision drills, Elo-matched sparring with a Blunder Coach, local PGN databases, physical E-Board support, and print-ready PDF dossiers — zero subscriptions and zero telemetry.

### C. `Show HN` / `r/chess` Launch Post (`after v2.3.2 + SignPath + 15s GIF`)
> **Title:** Shamata – Free offline chess studio that shows the best move and the human move
>
> Most chess engines show one cold centipawn line assuming flawless play. I built **Shamata** (open-source desktop studio + 100% original Rust NNUE engine) to bridge the gap between computer perfection and what actually happens at the board: practical risk, *"Why not X?"* refutations, spoiler-free turning-point drills, Elo-calibrated sparring, physical E-Board support, and clean PDF dossiers — all offline, free forever, and zero telemetry.
>
> Honest status: Windows installer is signed/verified [update after SignPath]; Linux AppImage/deb and macOS Apple Silicon are on our public roadmap. Feedback and E-Board hardware traces welcome!
