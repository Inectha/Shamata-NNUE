# Shamata NNUE — Concept-, Architectuur- & Visiedocument (`v1.1.0`)

> **Doel van dit document:** Dit document legt het volledige concept, de architectuur, de trainingspijplijn, het `SHAMATA_JSON`-contract en de ontwerpprincipes van **Shamata NNUE** uitputtend vast. Het fungeert als **kompas en bewaker** naast het zustercharter van de GUI ([SHAMATA_CONCEPT.md](../../Shamata/SHAMATA_CONCEPT.md)) zodat engine, netwerktraining en Studio-werkbank één samenhangend geheel vormen.
>
> **Kernidentiteit (`v1.1.0`):** *Op het bord:* **Dynamic, positional fighting chess** · *Van binnen:* **From-scratch Rust, 100% original self-taught NNUE** *(eigen `0.20.0` HCE-bootstrap; 100% pure RL vanaf `gen11`, nul externe engines/gewichten)* · *Voor de speler:* **Human-aware & explainable**.

---

## 1. Missie, Herkomst & Kernidentiteit

**Shamata NNUE** (vanaf versie `0.1.0`) is een **100% originele UCI-schaakengine in Rust**, voortgekomen uit de klassieke Hand-Crafted Evaluation (HCE) engine **Shamata Chess Engine** (`..\Shamata Chess Engine\release\shamata-0.20.0.exe` als harde Elo-baseline).

Waar de klassieke Shamata-lijn liet zien hoe ver een zuivere HCE-engine kan reiken, liep HCE op een gegeven moment tegen het bekende complexiteits- en onderhoudsplafond aan: handmatige evaluatietermen worden steeds duurder om te berekenen en moeilijker om zonder regressies te balanceren. **Shamata NNUE** doorbreekt dat plafond door de klassieke HCE-evaluatie te vervangen door een eigen, cache-vriendelijk **NNUE-netwerk** (`SHNN` v1 `gen11_c768.nnue` in `0.2.0`: **`+95.3 ± 29.1 Elo`** boven `0.1.0` en **`+100.0 ± 45.1 Elo`** boven `shamata-0.20.0.exe`, `LOS 100.00%`, `2.101M NPS` AVX2 op `bench 9 1`), zónder het onderscheidende karakter van Shamata op te geven.

In het bredere ecosysteem kiest Shamata NNUE bewust positie naast **Stockfish** (maximale centipawns op één machinepad), **Lc0** (zwaar GPU-afhankelijk netwerk) en **Maia** (puur menselijk imitatiemodel onder topsterkte): Shamata combineert CCRL-waardige alpha-beta + NNUE-kracht met een praktische Super-GM-, sparring- en broadcastlaag op één snelle Rust-zoekkern.

De missie van Shamata NNUE is bewust **tweeledig**:

1. **CCRL-waardige objectieve speelsterkte:** Een zuivere, razendsnelle Rust-zoekkern gecombineerd met volledig zelf-gegenereerde en GPU-getrainde NNUE-netwerken (`datagen` + `train_gpu.py` / `train_nnue`), wetenschappelijk gevalideerd via `bench 9 1` en lock-vrije `fastchess` SPRT.
2. **Praktisch schaakbegrip, menselijk sparringsgedrag & transparantie:** Niet alleen de theoretisch beste machinezet vinden die op één smal koorddanserpad blijft staan, maar ook meten **hoe kwetsbaar een stelling is (`Fragility`)**, **hoeveel druk een zet op de tegenstander legt (`OppPressure`)**, en **waarom** een zet praktisch sterker, scherper of leerzamer is via `HumanMode` en `SHAMATA_JSON`.

> [!IMPORTANT]
> **Kernprincipe:** Shamata's `HumanMode` op volle Super-GM-sterkte maakt **géén** kunstmatige blunders. Het gebruikt exact dezelfde krachtige NNUE-zoekkern om binnen een strikte kwaliteitsband (`GM_MAX_DROP_CP = 12 cp`) tussen vrijwel gelijkwaardige topzetten de meest robuuste, menselijk lastige en profylactische zet te kiezen.

> [!NOTE]
> **Strategisch Kompas (`2027-01-01`, expliciet gebruikersbesluit):** *"De motor is nu beresterk genoeg — nu gaan we weer bouwen aan wat Shamata écht bijzonder maakt!"*
> **`v1.1.0` is lokaal afgerond** (PGO/SIMD `2.121M nps`, Search Wave 5 `+50.74 ± 34.65 Elo` vs `v1.0.0` `LOS 99.83%`, `gen15` `41.27M` gearchiveerd → `101.35M` totaal RL-corpus, `24/24 normal` `8.0/24` vs `Berserk 4.5.1` op `3'+3"`). Daarmee stopt de pure Elo-wedloop als hoofdprioriteit; de primaire focus schuift terug naar Shamata's onderscheidende kern: **Shamata GUI**, realistische menselijke sparring, uitlegbare analyse/commentaar (`SHAMATA_JSON`, NNUE-heatmap, keerpunten) en de community. `Search Wave 6 (Zero-Datagen)` en zwaardere architectuursprongen (`v1.2.0` `HL=1024` / `v2.0.0` `SHNN v3b`) blijven bewaard als **optionele reserve** op expliciet verzoek.

---

## 2. Eén NNUE-Zoekkern, Vier Gebruiksmodi

Shamata NNUE deelt één snelle NNUE-zoekkern (`src/search.rs` + `src/nnue/`) over vier duidelijk gescheiden gebruiksprofielen (`src/human.rs` + `src/uci.rs`):

| Modus | Configuratie | Doel & Gedrag |
| :--- | :--- | :--- |
| **1. Pure Tournament (`Objective`)** | `HumanMode = false`, `UCI_LimitStrength = false`, `Style = Balanced` | Maximale objectieve speelsterkte (`MultiPV = 1`), nul extra risk-probes, puur NNUE + PVS. Bedoeld voor CCRL/CEGT-toernooien, `fastchess` SPRT en bot-vs-bot partijen. |
| **2. Practical Super-GM (`HumanGM`)** | `HumanMode = true`, `UCI_LimitStrength = false` | Volle speelsterkte met praktische tie-break: zoekt `MultiPV` (`2–3`), wijkt nooit af van geforceerd mat of duidelijke winst (`>= +200 cp` zakt niet onder `+185 cp`), en kiest binnen `<= 12 cp` (`GM_MAX_DROP_CP`) de zet met het laagste eigen koorddanser-risico en de hoogste `OppPressure`. Automatische tijddruk (`auto_tp`) wordt afgekapt op `<= 35%`. |
| **3. Elo-Gekalibreerde Sparringpartner** | `UCI_LimitStrength = true`, `UCI_Elo = 800..3000` | Realistisch menselijk sparringsniveau over het hele Elo-spectrum: combineert Elo-gekapte zoekdieptes (`elo_depth`: `4` bij `<=1499`, `10` bij `1500..1899`, `15` bij `1900..2149`, `18` bij `2150..2399`, `21` bij `2400..2649`, `25` bij `2650..2849`, `60` bij `2850+`), bredere `MultiPV` (`2–6`), en vloeiende softmax-selectie (`elo_temperature`, `elo_max_drop_cp`) met mat-bescherming. |
| **4. Studio- & Broadcast-Analist** | `BroadcastJson = true` (met `HumanMode = false` óf `true`) | Emiteert tijdens het zoeken live tussen-updates én na afloop een compleet `SHAMATA_JSON`-pakket met `obj_wdl`, `human_wdl`, `sharpness`, `candidates[]` (tot 6 kandidaten met PV, risico en `computer_move`-flag) en een leesbare `headline` voor GUI-overlays of commentaar naast andere topengines. |

---

## 3. Systeemarchitectuur & Module-overzicht

Shamata NNUE is opgebouwd als een schone, netwerkvrije Rust-engine (`shamata.exe`) met een gespecialiseerde lokale datageneratie-, GPU-trainings- en SPRT-validatiepijplijn:

```mermaid
flowchart TB
    subgraph Core["Pure UCI & NNUE Core (shamata.exe)"]
        B["Board, Bitboards & Movegen (board.rs, bitboard.rs, attacks.rs, movegen.rs)"]
        N["NNUE Inference & Lazy AccumulatorStack (src/nnue/)"]
        S["PVS, MultiPV 2.0, Lazy SMP & TT (search.rs, tt.rs, see.rs)"]
        H["HumanGM & Studio Telemetry (human.rs)"]
        U["Non-blocking UCI, Clock, Book & Syzygy (uci.rs, book.rs, syzygy.rs)"]
        B --> N --> S --> H --> U
    end

    subgraph Pipeline["Training & Validation Pipeline"]
        DG["datagen.exe (Self-Play, TWIC PGN-Rescore, --teacher UCI-bridge)"]
        BIN["32-byte BulletRecord .bin streams (data/)"]
        GPU["tools/train_gpu.py & tools/train_gpu.ps1 (PyTorch CUDA)"]
        CPU["train_nnue.exe (Pure-Rust AdamW referentie)"]
        NET["SHNN v1 .nnue netwerken (nets/)"]
        FC["tools/dev.ps1 audit & fastchess.exe SPRT"]
        DG --> BIN
        BIN --> GPU --> NET
        BIN --> CPU --> NET
        NET -->|"include_bytes! / EvalFile"| N
        U <-->|"UCI / bench 9 1"| FC
    end

    subgraph Governance["Project Governance (shamata-pm)"]
        PM["shamata-pm & pm_status.ps1"]
        DOCS["Docs/CONCEPT.md, ROADMAP.md, NNUE_SPEC.md, BENCHMARKS.md, SPRT_LOG.md, PM_LESSONS.md"]
        PM --- DOCS
    end

    GUI["Chess GUI / Broadcast Studio / Lichess-laag"] <-->|"UCI + SHAMATA_JSON"| U
```

### Overzicht van Broncode & Tooling

| Component | Verantwoordelijkheid |
| :--- | :--- |
| `src/types.rs`, `src/bitboard.rs`, `src/attacks.rs`, `src/zobrist.rs` | Primitieven (`Color`, `Piece`, `Move` met `to_uci`), 64-bit bitboard-operaties, Plain Magic Bitboards en Zobrist-sleutels. |
| `src/board.rs`, `src/movegen.rs`, `src/see.rs` | 64-bit bitboards + mailbox, FEN-parsing/export, incrementele Zobrist-hash en spelfase (`phase`), stack-gealloceerde `MoveList`, getrapte `MovePicker`, `perft`-gevalideerde legale zetgeneratie en Static Exchange Evaluation (`see_ge`). |
| `src/nnue/mod.rs` | NNUE-contract (`ARCH_ID = 1`, `768 -> 512` dual-perspective, `QA = 255`, `QB = 64`, `OUT_WEIGHT_MAX = 127`, `EVAL_SCALE = 400`), `Chess768` feature-indexering, thread-veilige `Arc<NnueNetwork>` opslag (`ACTIVE_NETWORK`), en unit-test suites. |
| `src/nnue/network.rs` | 64-byte aligned `NnueWeights` (direct op de heap gealloceerd via `alloc_zeroed` -> `Box`), `"SHNN"` v1/v2 binaire parser & validator, embedded `nets/gen13_v2.nnue` (`"gen13-v2-58m"`, `14,181,968` B vanaf `0.3.0`), monotone `net_id` voor Finny-invalidatie, en deterministische bootstrap-generator. |
| `src/nnue/v2.rs`, `src/nnue/v3.rs` | `SHNN` v2 (`ARCH_ID = 2`, `HalfKAv2-hm` 9.216 features, `HL = 768`, `8` output-buckets, SoA lazy Finny-tables — embedded `gen13_v2.nnue` in `v1.0.0`) en `SHNN` v3 (`ARCH_ID = 3`, `L2(768→16→1)` + root-only `WDL(3)`/`Sharpness(1)` heads, getransponeerd `[8][192][64]` + `NNZ_LUT` + paired-`i16` AVX2 kernel, klaar voor `150M–250M+`). |
| `src/nnue/accumulator.rs` | 64-byte aligned dual-perspective `Accumulator`, compacte `DirtyPiece`-delta's (`None`, `Add1Sub1`, `Add1Sub2`, `Add2Sub2`) en zero-allocation `AccumulatorStack` (`ACC_STACK_SIZE = 128`). |
| `src/nnue/simd.rs` | Multi-arch overflow-veilige `(x * w) * x` `SCReLU` forward-pass (`Scalar`, `SSE4.1`, `AVX2`, `AVX-512BW` opt-in, `ARM64 NEON`) via gecachete `OnceLock<SimdTier>` runtime dispatch, plus gefuseerde `DirtyPiece` accumulator-kernels. |
| `src/eval.rs` | Standalone `eval::evaluate(&Board)` via `nnue::evaluate_board_full` voor `human.rs` en diagnostics, plus `TEMPO = 15`. |
| `src/tt.rs` | Lock-free 4-slot 64-byte cache-line Transposition Table met `AtomicU64` XOR-verificatie en `MATE_SCORE = 29_000` / `MATE_THRESHOLD = 28_000`. |
| `src/search.rs` | PVS-zoekkern, **MultiPV 2.0**, Lazy SMP `SearchPool` met warm `SearchMemory`, herbruikbare `Searcher` met `pin_nnue`, Dual Correction History (`CORR_SIZE = 16_384`), pruning/extensies/LMR en `check_limits`. |
| `src/human.rs` | `HumanGM`, `probe_move_risk`, `compute_ply_oscillation_cp`, `ObjWDL` / `HumanWDL`, `Style` / `SparringFocus`, Elo-kalibratie (`800..3000`) en `SHAMATA_JSON`-serialisatie. |
| `src/uci.rs`, `src/book.rs`, `src/syzygy.rs` | Non-blocking UCI-loop (17 UCI-opties), `Ponder`, `OwnBook` (Polyglot `books/gm2001.bin`), `SyzygyPath` (3–5-stukken WDL/DTZ), en klokmanagement (`compute_move_budget`). |
| `src/bin/datagen.rs` | Multi-threaded datagenerator: interne NNUE self-play, TWIC PGN-rescoring (`--pgn`, `--stride`) en externe UCI-teacher (`--teacher`) naar `32`-byte `BulletRecord` of tekst. |
| `src/bin/train_nnue.rs` | Pure-Rust multi-threaded `AdamW` referentietrainer (`--data`, `--wdl-lambda`, best `val_loss` export naar `"SHNN"` v1). |
| `src/bin/shamata_lichess.rs`, `src/bin/export_lichess.rs` | Native Lichess-bot (`--features lichess`) met reconnect-dedup & `429`-backoff, plus zero-dependency JSONL-exporter naar `data/hard_lichess.epd`. |
| `tools/train_gpu.py`, `tools/train_gpu.ps1` | PyTorch CUDA GPU-trainer (`GTX 1660 SUPER`, `F.embedding_bag`, gevectoriseerde GPU `BulletRecord`-decoding, `Power-2.6` / `MSE` / `BCE`, cosine/linear LR, `"SHNN"` v1/v2 export). |
| `tools/dev.ps1`, `tools/fastchess.exe` | Geautomatiseerde kwaliteitspoort (`audit`, `bench`, `match`, `sprt`) en parallelle SPRT-verificatie tegen `shamata-0.20.0.exe`. |

---

## 4. Bordrepresentatie & Zoekarchitectuur

### 4.1 Zero-Bloat Hot-Path Discipline
In alle tijdskritische modules (`board.rs`, `movegen.rs`, `search.rs`, `eval.rs` en `nnue/`) gelden drie harde architectuurregels:
- **Nul heap-allocaties per node:** Zetlijsten (`MoveList`), `AccumulatorStack`, `SearchMemory`, killer/history/correction-tabellen zijn vooraf of op de stack gealloceerd.
- **Nul locks per node:** `Searcher` haalt zijn `Arc<NnueNetwork>` eenmalig per zoekopdracht op (of pint deze permanent in `datagen` via `Searcher::pin_nnue`), en de TT gebruikt lock-free `AtomicU64` XOR-slots.
- **Nul disk-I/O tijdens het zoeken:** `TelemetryLog` staat standaard op `<empty>` zodat parallelle `fastchess`-matches in OneDrive volledig lock-vrij draaien.

### 4.2 Zoektechnieken (`src/search.rs`)
De zoekkern implementeert moderne CCRL-waardige Principal Variation Search (PVS):
- **Iterative Deepening & Aspiration Windows**, uitgebreid met **MultiPV 2.0** (gelijke dieptegarantie per kandidaat + per-lijn aspiration windows + dieptetrajectorieën in `SearchResult.depth_scores`).
- **Selectiviteit & Pruning:** Reverse Futility Pruning (RFP met koningszone-bewaking), Razoring, Null Move Pruning (NMP met verificatiezoektocht bij diepte `>= 12`), SEE-filtered ProbCut (`depth >= 6`), Late Move Pruning (LMP), Futility Pruning, Quiet History Pruning, en SEE-pruning op slechte captures (`depth <= 3`).
- **Tactische veiligheid & Extensies:** Direct Check Guard (beschermt stille schaakzetten op lage diepte), Singular Extensions (+ Double en Negative Extensions), en Passed Pawn Push Extension (7e rij).
- **Move Ordering & LMR:** Getrapte `MovePicker` (TT-zet → goede tactische zetten via SEE → killers/countermove/quiets → slechte slagen), **Fractional LMR** (`LMR_SCALE = 1024`, `+24.9 ± 14.4 Elo`) met correcties voor PV, `improving`, `cut_node`, TT-capture, killer/countermove, koningszone-dreiging, `is_calm_node` en `quiet_hist_total`, gevoed door Killer moves, Countermove heuristic, Butterfly History, `cap_hist` en **1/2/4-ply Continuation History** met gravity/malus.
- **Evaluatie-kalibratie & Tijdbeheer in Search:** **Multi-Table 16K `CorrectionHistory`** (`pawn_corr_hist` + gesplitste W/B `non_pawn_corr_hist`, `CORR_SIZE = 16_384`, `+9.3 ± 9.4 Elo`, `-12.1%` nodes) corrigeert systematische statische NNUE-afwijkingen; **Node-TM** (`compute_effective_soft_ms` + `pv1_root_nodes`) stuurt tijd naar complexe wortelposities.
- **Multi-Core Lazy SMP:** `SearchPool` hergebruikt `SearchMemory` per worker-thread zodat historie-, continuatie- en correctietabellen én `AccumulatorStack` warm blijven tussen zetten (`4T vs 1T = +214.9 ± 87.2 Elo`, `LOS 100.00%`).

---

## 5. NNUE-Evaluatiearchitectuur & Evolutiepad (`src/nnue/`)

Het bindende contract tussen trainer en Rust-inferentie is vastgelegd in [NNUE_SPEC.md](NNUE_SPEC.md):

### 5.1 Architectuur & Feature-Indexering (`ARCH_ID = 1`)
- **Topologie:** Dual-Perspective `Chess768` **`(768 -> 512)x2 -> 1`** met **`SCReLU`** activatie (`clamp(x, 0, QA)^2`).
- **Feature-indexering (`0..768`):** Voor elk stuk `(piece_color, piece_type, sq)` en perspectief `perspective ∈ {White (0), Black (1)}`:
  - `rel_color = piece_color ^ perspective`
  - `rel_sq = sq ^ (56 * perspective)`
  - `feature_idx = 384 * rel_color + 64 * piece_type + rel_sq`
- **Null-move invariant:** Accumulatoren staan op vaste kleurindex `[White (0), Black (1)]`; een null-move verandert nul features en wisselt alleen `[STM, NTM]` bij de output-laag.

### 5.2 Kwantisatie, AVX2 Overflow-Garantie & Lazy Accumulator
- **Constanten:** `HL = 512`, `QA = 255`, `QB = 64`, `OUT_WEIGHT_MAX = 127`, `EVAL_SCALE = 400`.
- **Overflow-bewijs:** Output-gewichten worden tijdens training én bij `.nnue`-load strikt begrensd op `[-127, 127]`. Door te rekenen in de gekoppelde **`(x * w) * x`**-volgorde (`_mm256_mullo_epi16(x, w)` → max `±32,385`, past in `i16`; gevolgd door `_mm256_madd_epi16(xw, x)` → max `1,057,046,400` per lane over 64 paren < `i32::MAX`, en horizontale reductie in `i64`) is `AVX2` **wiskundig immuun voor overflow** en **bit-identiek** aan `forward_scalar`.
- **Geheugen & Lazy Updates:**
  - `Board` bevat **nul** NNUE-velden (`Board::clone()` en `perft` raken geen NNUE-geheugen).
  - `NnueWeights` (~790 KB) wordt rechtstreeks op de heap gealloceerd (`alloc_zeroed` -> `Box`, 64-byte aligned) om stack-overflow op Windows debug/test-threads uit te sluiten (`[L01]`).
  - `AccumulatorStack` op `Searcher` (`ACC_STACK_SIZE = 128`) slaat per ply alleen een compacte `DirtyPiece` op en materialiseert pas bij daadwerkelijke `evaluate_nnue()`-aanroep via gefuseerde AVX2-kernels (`Add1Sub1`, `Add1Sub2`, `Add2Sub2`).
- **Binair `"SHNN"` v1 Formaat (`0.2.0–0.2.2` actief):** 64-byte header + `789,506` bytes payload = exact `789,570` bytes. Standaard ingebed via 64-byte aligned `include_bytes!("../../nets/gen11_c768.nnue")` (`20.28M` pure RL-posities, `+68.6 ± 39.3 Elo` vs `gen9_p26`), live wisselbaar via UCI `EvalFile` met volledige dimensie-, grootte- en range-validatie.

### 5.3 Toekomstvast Evolutiepad (`SHNN` v2 in `0.3.0`)
De 64-byte `"SHNN"`-header ondersteunt naast v1 ook **`SHNN` v2 (`ARCH_ID = 2`, `src/nnue/v2.rs`)**: `HalfKAv2-hm` (`12` horizontaal gespiegelde king-buckets → `9,216` features), `HL = 768`, `8` materiaal-output-buckets en perspective-split lazy Finny-tables (`24` slots per perspectief, `14,181,968` bytes). V1 en V2 zijn geïsoleerd via `enum NnueState` (`0` V1-regressie). **Belangrijke les (`[L13]`):** `gen12_v2` (`7.08M` params) overfitte op `20.28M` posities (`-115.2 ± 43.0 Elo` vs `gen11_c768`). Daarom blijft `SHNN` v1 actief in `0.2.0–0.2.2` en schakelt `SHNN` v2 pas in bij `0.3.0` op opgeschaalde `20k`-node pure RL-posities (met `--bucket-lr-scale` / `--bucket-wd` regularisatie), terwijl `AVX-512`/`VNNI` en `ARM64 NEON` gepland staan voor `v1.0`.

---

## 6. De Menselijke, Praktische & Broadcast-Laag (`src/human.rs`)

Dit vormt de unieke ziel van Shamata — ook in het NNUE-tijdperk blijft Shamata méér dan een anonieme centipawn-machine:

### 6.1 Profylaxe & Koorddanser-Analyse (`probe_move_risk`)
Voor topkandidaten uit `MultiPV` voert `decide_human_move` TT-warme ondiepe risicoprobes uit en analyseert het de diepte-trajectorie uit `SearchResult`:
- **`own_only_move_gap` & `fragility_score` (`0..100`):** Meet of een voortzetting de speler dwingt tot een smal koord waarop één onnauwkeurigheid direct verliest.
- **`opp_only_move_gap` (`OppPressure`):** Meet of de zet de tegenstander voor een moeilijk te vinden *only-move* plaatst.
- **`volatility_cp` (`compute_ply_oscillation_cp`) & `depth_jump_cp`:** Meet echte odd/even ply-oscillatie in `d8..=d_max` zonder diepe, monotoon stijgende tactische vondsten te bestraffen.
- **`tension_cp`:** Verschil tussen qsearch-resolutie en statische NNUE-evaluatie (hoe scherp/instabiel de stelling tactisch is).
- **`is_computer_move`:** Flagt extreem fragiele koorddanser-lijnen (`own_gap >= 175 && fragility_score >= 48` of `fragility_score >= 68`).
- **`practical_cp`:** Weegt `objective_cp` af tegen `fragility_penalty`, `tension_penalty`, `opp_pressure_bonus`, `conversion_bonus` en `style_cp`.

### 6.2 Strikte Beslisregels & Elo-Kalibratie (`select_move`)
- **Volle GM-sterkte (`!UCI_LimitStrength && TimePressure < 40`):** Wijkt nooit af bij geforceerd mat (`|obj_cp| > MATE_THRESHOLD`), beschermt gewonnen stellingen (`>= +200 cp` zakt nooit onder `+185 cp`), en kiest alleen een praktisch alternatief binnen **`GM_MAX_DROP_CP = 12 cp`** als `practical_cp >= obj_best.practical_cp + 8` én er aantoonbaar minder fragiliteit of hogere `OppPressure` is. **Blitz-herstel (`0.2.1` M6, `[L14]`):** op korte blitzklokken zonder `BroadcastJson` schaalt `adjust_limits` automatisch terug (`< 200 ms -> MultiPV = 1`, `< 750 ms -> MultiPV = 2`), blijven `Balanced`-GM zetten `< 8` ply ongemoeid en wordt `probe_move_risk` op snelle zetten (`< 250k` nodes) begrensd op `2.000` nodes, terwijl `BroadcastJson = true` altijd `MultiPV >= 3` waarborgt (`400g @ 5+0.05`: `+10.43 ± 23.73 Elo` vs `Objective`).
- **Sparring (`UCI_LimitStrength` of `TimePressure >= 40`):** Gebruikt vloeiende softmax-selectie via `elo_temperature` en `elo_max_drop_cp` over geschikte kandidaten binnen de Elo-marge, met mat-bescherming.

### 6.3 `ObjWDL`, `HumanWDL`, `Style`, `SparringFocus` & Klokmanagement
- **`compute_objective_wdl(cp)` vs. `compute_human_wdl(cp, sharpness, elo, time_pressure)`:** Vertaalt centipawns naar Win/Draw/Loss-promilles (`som = 1000`). In `0.2.1` (`M6`, `[L09]`) herijkt op `71.540` `depth >= 9` `gen11_c768`-posities uit `600` partijen (`58.089` `ply < 140` & `|cp| <= 1000`): `ObjWDL` (`a = 262.0`, `b = 199.0`, `Binned-RMSE = 0.0344` vs `0.1254` op `gen9_p26`) en `HumanWDL` (`(262.0, 210.0)`-anker, `.clamp(35.0, 265.0)` / `.clamp(185.0, 380.0)`).
- **`Style` & `SparringFocus` los van HCE:** In Shamata NNUE sturen `Style` (`Balanced`, `Attack`, `Defense`, `Practical`) en `SparringFocus` (`Normal`, `TestDefense`, `TestEndgame`, `TestTactics`) uitsluitend via zoek- en bordgeometrische signalen (schaakgeven, benadering van de vijandelijke koning, dameruil, rokade, tactische `tension_cp`), zonder enige afhankelijkheid van HCE-scalars.
- **Klok- & Tijdmanagement (`compute_move_budget` in `src/uci.rs`):** Dempt openingstijd (`<= 6` zetten: `65%`), schaalt op spelfase en relatieve klokbalans, beveiligt tijdnood (`< 5s`) en berekent `auto_tp` (`0..100`, met `+15%` bonus als de tegenstander `> 3x` meer tijd heeft).

---

## 7. App-, GUI- & Studio-Integratie (`SHAMATA_JSON` & UCI-Contract)

### 7.1 `SHAMATA_JSON`-Contract
Wanneer `BroadcastJson = true` actief is, zendt Shamata NNUE regels in het formaat `info string SHAMATA_JSON {...}` uit (100% backwards-compatible en strikt additief):
- **Top-level velden:** `live`, `depth`, `nodes`, `sharpness` (`0..100`), `sharpness_label` (`"Calm"`, `"Balanced"`, `"Sharp"`, `"Critical / Knife-Edge"`), `obj_wdl` (`[w, d, l]`), `human_wdl` (`[w, d, l]`), `engine_move`, `human_move`, `human_mode`, `style`, `time_pressure`, `limit_strength`, `elo`, `sparring_focus`, `eval_net`, `tb_hit`, `move_budget_ms`, `ponder_hit`, `headline`, `candidates[]`.
- **Per kandidaat in `candidates[]` (tot 6 kandidaten):** `move`, `depth`, `obj_cp`, `practical_cp`, `risk`, `fragility`, `volatility_cp`, `depth_jump`, `own_gap`, `opp_gap`, `root_nodes`, `trades_queen`, `computer_move`, `pv` (tot 8 UCI-zetten), `reason`.
- **Cross-Team Sync & Native Lichess Bot:** Vóór bundling in `..\Shamata` controleert het team SHA-256, `SHAMATA_JSON`-compatibiliteit met `electron/uciManager.ts` + `src/types/chess.ts` en of de versie op `Inectha/Shamata-NNUE` getagd is (`AGENTS.md` §6, anti-downgrade guard). De optionele `shamata_lichess.exe` (`--features lichess`, `src/bin/shamata_lichess.rs`) houdt `shamata.exe` 100% netwerkvrij en combineert `auto_mode_by_opponent` (`HumanGM` vs mensen, `Objective` vs `BOT`s) met Lichess Cloud 7-piece Syzygy. Richting `0.4.0` profileert ShamataBot zich uniek via **ToS-veilige Adaptive Casual Sparring** (`adapt_elo_to_human = "casual"`): volle sterkte in **Rated** partijen, maar bij inkomende **Casual** uitdagingen van mensen automatisch meegeschaald op de rating van de uitdager (`800..3000`).

> [!TIP]
> **Studio-compositiepatroon:** Een app of UI kan `HumanMode = false` combineren met `BroadcastJson = true`. Shamata NNUE speelt dan zelf zijn puur objectieve topzet (`result.best_move`), maar berekent en streamt op de achtergrond wél de volledige `HumanGM`-analyse, `HumanWDL` en `SHAMATA_JSON`.

### 7.2 Volledige UCI-Opties (`src/uci.rs`)

| Optie | Type / Bereik | Standaard | Functie |
| :--- | :--- | :--- | :--- |
| `Hash` | `spin 1..2048` | `64` | Grootte van de lock-free Transposition Table (MB). |
| `Threads` | `spin 1..64` | `1` | Aantal Lazy SMP zoekthreads. |
| `MultiPV` | `spin 1..10` | `1` | Aantal geanalyseerde hoofdlijnen. |
| `Ponder` | `check` | `true` | Staat nadenken in de tijd van de tegenstander (`go ponder` / `ponderhit`) toe. |
| `EvalFile` | `string` | `<embedded>` | Pad naar extern `"SHNN"` v1/v2 `.nnue`-netwerk (of `<embedded>`). |
| `OwnBook` | `check` | `false` | Schakelt Polyglot openingsboek in. |
| `BookFile` | `string` | `books/gm2001.bin` | Pad naar Polyglot openingsboek. |
| `SyzygyPath` | `string` | `syzygy` | Pad naar 3/4/5-stukken Syzygy WDL/DTZ tablebases. |
| `TelemetryLog` | `string` | `<empty>` | Optioneel pad voor UCI JSONL-telemetrie (`<empty>` voorkomt bestandslocks bij parallelle SPRT). |
| `UCI_ShowWDL` | `check` | `false` | Standaard UCI WDL-uitvoer in `info`-regels (ook bij Syzygy-hits). |
| `UCI_LimitStrength` | `check` | `false` | Schakelt Elo-gekalibreerd sparringsniveau in. |
| `UCI_Elo` | `spin 800..3000` | `2000` | Doel-Elo voor sparring bij `UCI_LimitStrength = true`. |
| `HumanMode` | `check` | `false` | Schakelt `HumanGM`-beslislaag in (`true`) of pure `Objective` (`false`). |
| `BroadcastJson` | `check` | `false` | Activeert `SHAMATA_JSON` Studio-pakketten en live-updates. |
| `Style` | `combo` | `Balanced` | `Balanced` / `Attack` / `Defense` / `Practical`. |
| `SparringFocus` | `combo` | `Normal` | `Normal` / `TestDefense` / `TestEndgame` / `TestTactics`. |
| `TimePressure` | `spin 0..100` | `0` | `0` = automatisch via klok (`auto_tp`), `1..100` = handmatige tijddruk-simulatie. |

---

## 8. Datageneratie, GPU-Training & Zelflerend Vliegwiel

De trainingspijplijn van Shamata NNUE is volledig zelfstandig en reproduceerbaar binnen de repository:

1. **Datageneratie (`src/bin/datagen.rs`):**
   - Schrijft `32`-byte `BulletRecord`-streams (`occ`, `pcs`, `score`, `result`, `ksq`, `opp_ksq`) — inclusief STM-relatieve koningsvelden zodat bestaande datasets direct herbruikbaar blijven bij latere `HalfKAv2`-uitbreidingen.
   - **Drie bronnen:** (a) interne NNUE self-play vanuit `tools/openings.epd` (`2.63M` UHO-openingen) + `--random-plies`, (b) GM PGN-rescoring (`--pgn`, `--stride`), en (c) externe UCI-teacher (`--teacher`, gebruikt om vanuit `shamata-0.20.0.exe` de initiële kwaliteitskloof te overbruggen).
   - **Datahygiëne:** Filtert in-check stellingen, tactische best-moves (captures/promotions), matscores en `<= 3`-stukken eindspelen eruit; gebruikt 4-ply win- en 8-ply draw-adjudicatie.
   - **Throughput- & Cache-discipline (`[L05]`):** `datagen` gebruikt standaard `--hash 2` MB per worker (zodat alle worker-TT's gezamenlijk in L3-cache passen), hergebruikt één `Searcher`, één gepinde `Arc<NnueNetwork>` en één `Arc<AtomicU64>` per worker zonder per-zet allocaties of lock-contention, en controleert elke `256` nodes op `max_nodes`.
2. **GPU- & CPU-Training (`tools/train_gpu.py` + `src/bin/train_nnue.rs`):**
   - `tools/train_gpu.py` (gedraaid via `tools/train_gpu.ps1` vanuit een buiten OneDrive geplaatste Python 3.12 + PyTorch CUDA environment) decodeert `32`-byte `BulletRecord`-streams volledig gevectoriseerd op de GPU en traint via `F.embedding_bag` + `SCReLU` + `AdamW` + cosine/linear LR-schedule + `[-127/64, 127/64]` output-clipping.
   - Ondersteunt **Power-2.6 loss** (`|pred - target|^2.6`, `bullet`-standaard), `MSE` en `BCEWithLogits`, plus configureerbare `--wdl-lambda` mix tussen zoekscore en partij-uitkomst.
3. **Methodologische lessen uit de praktijk:**
   - **Geen zwakkere self-play echo-chamber:** Zolang een NNUE-generatie zwakker is dan de referentie-teacher (`shamata-0.20.0.exe`), vervuilt ondiepe NNUE self-play de dataset; diepe (`10k+` nodes) NNUE self-play start pas zodra NNUE de baseline voorbij is.
   - **Bewaak gecorreleerde train/val-splits:** Posities uit dezelfde partij lijken op elkaar; te veel epochs op een kleine dataset doen `val_loss` kunstmatig dalen terwijl echte speelsterkte daalt. Valideer elk netwerk daarom altijd met een echte `fastchess`-match.

---

## 9. Kwaliteitsborging, Engineering Discipline & Project Governance

Shamata NNUE wordt geleid met top-engine discipline (`AGENTS.md` + `shamata-pm`):

- **Atomische Patches:** Combineer nooit een pure refactor/SIMD/speed-patch met een gedragsveranderende search- of eval-wijziging.
  - *Non-functional patch:* De canonieke 32-FEN `bench 9 1` node-signature moet **exact gelijk** blijven; alleen NPS stijgt.
  - *Functional patch:* Gevalideerd door unit tests + `bench` + `fastchess` SPRT (`elo0=0, elo1=10`, lock-vrij met `TelemetryLog = <empty>`), plus een `STC → LTC (60+0.6, Hash=64)` pentanomiale SPRT (`[0,5]`) vóór grote architectuur-/SPSA-releases.
- **Verplichte Kwaliteitspoort (`.\tools\dev.ps1 -Action audit`):** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (0 warnings), `cargo test` (alle unit/integratie-tests groen), geoptimaliseerde release-build (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`), UCI-handshake en 32-FEN `bench 9 1`.
- **Levende Documentatie:** `Docs/CONCEPT.md` (dit kompas), [ROADMAP.md](ROADMAP.md), [NNUE_SPEC.md](NNUE_SPEC.md), [BENCHMARKS.md](BENCHMARKS.md), [SPRT_LOG.md](SPRT_LOG.md), [DEV_LOG.md](DEV_LOG.md) en [PM_LESSONS.md](PM_LESSONS.md).
- **Zelflerende PM-Governance (`shamata-pm`):** Pre-batch throughput- en cache-audit vóór zware runs (`[L05]`), verplichte fase-overgang review (`[L06]`), en continue aanscherping van `PM_LESSONS.md` en `pm_status.ps1`.

---

## 10. Concept-Bewaking: De 10 Gouden Principes van Shamata NNUE

Gebruik deze checklist bij elke toekomstige wijziging aan engine, netwerk, trainer of Studio-integratie:

1. **Blijf 100% Origineel & Reproduceerbaar:** Alle Rust-code, `.bin`-datasets, trainingsscripts en `.nnue`-netwerken zijn eigen werk en volledig reproduceerbaar binnen de repo.
2. **Respecteer de Hot-Path Contracten:** Nul heap-allocaties, nul disk-I/O en nul locks per node in `board.rs`, `movegen.rs`, `search.rs`, `eval.rs` en `nnue/`.
3. **Accumulatoren Horen in `Searcher`, Niet in `Board`:** Houd `Board::clone()` en `perft` 100% NNUE-vrij via de ply-geïndexeerde `AccumulatorStack` + lazy `DirtyPiece`.
4. **Garandeer SIMD Bit-Identiteit & Overflow-Veiligheid:** Bewaar de `(x * w) * x` `AVX2`-volgorde met strikte `[-127, 127]` output-validatie zodat `avx2_eval == scalar_eval` altijd bit-identiek blijft.
5. **Scheid `Objective` en `HumanGM` Strikt:** In `Objective` (`HumanMode = false`) speelt de engine zonder extra probes op maximale diepte (`MultiPV = 1`). In `HumanMode` blijft volle GM-kracht begrensd binnen `GM_MAX_DROP_CP = 12 cp` zonder kunstmatige blunders.
6. **Houd `Style` & `HumanMode` Los van Evaluatie-Internals:** Menselijke voorkeuren sturen op zoek-, spannings- en bordgeometriesignalen, zodat elk nieuw NNUE-netwerk naadloos samenwerkt met `HumanMode`.
7. **Respecteer het `SHAMATA_JSON`-Contract:** Nieuwe Studio-telemetrie is uitsluitend additief; bestaande JSON-velden en UCI-opties breken nooit.
8. **Houd `TelemetryLog` Standaard `<empty>`:** Voorkom bestandslocks en OneDrive-sync-conflicten tijdens parallelle `fastchess` SPRT-runs en `datagen`.
9. **Voorkom Echo-Chamber & Overfitting in Training:** Train pas op zelf-gegenereerde NNUE-partijen wanneer het netwerk sterker is dan de baseline, en meet elke kandidaat via `fastchess` in plaats van blind te staren op `val_loss`.
10. **Één Atomische Patch + Volledige Audit per Stap:** Elke wijziging doorloopt `.\tools\dev.ps1 -Action audit` en wordt feitelijk vastgelegd in de levende documentatie en `Docs/PM_LESSONS.md`.

---

## 11. Noordster (`v0.2.0 → v0.2.2 → v0.3.0 → v0.4.0 → v0.5.0 → v1.0`)

- **`0.2.0` (Afgerond — GA Release):** Embedded `gen11_c768.nnue` (`+95.3 ± 29.1 Elo` vs `0.1.0`, `+100.0 ± 45.1 Elo` vs `0.20.0`), `P1/P2`-hardening (`syzygy.rs` 50-zetten/`cursed-win` contract dat 1-op-1 aansluit op GUI-invariant §4.3, V2-allocatie/header guard, `train_gpu.py` validatie) en `v0.2.0` GA-validatie.
- **`0.2.1` (Afgerond — M5/M6 Hardening & Kalibratie):** `datagen.rs` P2 retry-fix, `bug-hunter` `L2`-verdieping (`01`/`03`/`05`/`08`), `ObjWDL`/`HumanWDL`-herijking op `gen11_c768` (`[L09]`), `HumanGM` blitz-herstel (`[L14]`, `+10.43 ± 23.73 Elo` over `400g @ 5+0.05`) en `toml 1.2` (`native-tls = "=0.2.14"`).
- **`0.2.2` (Lokaal afgerond, gebundeld in `0.3.0`):** `10T` TT duplicate-write skip (`src/tt.rs`), `qsearch` draw/check-cap (`+6.95 ± 24.23 Elo`), `pvs` check-/double-singular-cap (`+5.21 ± 24.94 Elo`, `IODSb5R3 m61 10T d=7→12`), `shamata_lichess` volledige telemetrie & `429`-backoff, en `data/hard_lichess.epd` (`364` posities).
- **`0.3.0` (Architectuursprong):** `SHNN` v2 (`HalfKAv2-hm`, `HL = 768`, `8` output-buckets, lazy Finny-tables) hertrainen op een opgeschaalde `20k`-node pure RL-dataset (`--bucket-lr-scale` / `--bucket-wd`), `P1` Finny `net_id`-invalidatie bij `EvalFile`-wissel, Search Wave 4 (`tt_pv` v2, `cont_corr_hist` v2) via `fastchess` SPRT op het v2-netwerk, materiaal-afhankelijke WDL-herijking, embedded-first + GPLv3 §6 bundling-overleg met `..\Shamata`, en `SHAMATA_JSON 2.0` additieve uitbreiding.
- **`0.4.0` — Ring 1 (Natuurlijke Sparring, Explainable GM & GUI `v2.4`):** `6–7`-ply vloer + strikt **root-only `Eval-Jitter` in `human.rs`** & complexiteitsgestuurde `15–45 cp` foutcurve, **`DiscoveryDepth` blinde vlekken**, TT-warme *null-move threat probe* (aparte mini-TT / read-only TT) + GM-motieven, root-only **Counterfactual NNUE Piece-Attribution** (`<40 µs`, bevroren `output_bucket`) + vroege CLI `shamata eval <FEN>`, **Lichess Adaptive Casual Human Sparring** (`adapt_elo_to_human = "casual"`, negatieve Glicko-2 offset + unrated fallback), **single-owner** afbreekbare **`HumanPacing`** (engine standaard `false` tegen dubbele wachttijd met GUI `humanThinkTime`), open **`SHAMATA_JSON_SPEC.md`** (`schema_version`) + **Offline Human-Likeness Bench**, en cross-repo GUI-koppeling (**1-Klik Keerpunt-Herkansing**, **Tactiele E-Board Sparring**, Dual-WDL & *Tightrope*-badges).
- **`0.5.0` — Ring 2 (Schaakpsychologie, Repertoires, `UCI_Chess960` & GUI `v2.5`):** **`Swindle`-modus** (`-250..-60 cp` + remiseguard) geïntegreerd met **post-search WDL-`DynamicContempt` in `human.rs`** (`0` branches in `search.rs`), **Klok-Bewuste Druk ("Tijdnood-Haai")**, **`BookPersonality`** + stateless **Rematch-openingsgeheugen** (sessielaag), *Practical Conversion Gauntlet*, volledige **`UCI_Chess960`** incl. `10–15%` FRC-datamix (`gen14+`, `K×R` non-capture & Finny-pariteit), en **Sparring Mind-Replay** in GUI `Move Story`.
- **`v1.0` — Ring 3 (CCRL-Volwassenheid, Cross-Platform & GUI `v2.6+`):** `AVX-512`/`VNNI` (`u8×i8` `L2`-kwantisatie) & **`ARM64 NEON`** (Windows/Linux/macOS release-matrix), multi-layer NNUE (`SHNN v3` / `L2` + directe WDL-head + PSQT/sharpness-splitsing, SHA-256 download-at-build voor `>25 MB`), volledige SPSA search-tuning (`STC → LTC`), **feature-freeze** op Human-heuristieken + `SHAMATA_JSON 1.0`, **CCRL/CEGT-inzending** met Originality Lineage (`gen1 → gen13 → v1.0`), en opt-in Laag-2 **NNUE X-Ray Heatmap** in Shamata GUI.
