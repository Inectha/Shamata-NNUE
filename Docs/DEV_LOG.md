# Shamata NNUE — Development Log

## 0.1.0 — Fase 0: Clean Core Port & Placeholder Eval

### Goals
- Clean repository structure for Shamata NNUE (`0.1.0`), decoupled from legacy HCE (`eval.rs`, `eval_weights.rs`, `texel_tuner`, `shamata_trainer`, `shamata_arena`).
- Port clean core modules from `../Shamata Chess Engine`:
  - `attacks.rs`, `bitboard.rs`, `board.rs`, `book.rs`, `movegen.rs`, `polyglot_keys.rs`, `search.rs`, `see.rs`, `syzygy.rs`, `tt.rs`, `types.rs`, `uci.rs`, `zobrist.rs`, `human.rs`.
- Decouple `board.rs`, `human.rs`, `search.rs`, and `uci.rs` from `eval_weights.rs` and HCE-specific `StyleWeights` fields.
- Provide a minimal placeholder `eval.rs` (material + tempo) so `cargo test`, `bench`, and `fastchess` vs `../Shamata Chess Engine/release/shamata-0.20.0.exe` run end-to-end.

### Changes
- Initialized `Cargo.toml` (`0.1.0`, `shakmaty = "0.30"`, `shakmaty-syzygy = "0.28"`, fat LTO, `panic = "abort"`, `strip = "symbols"`).
- Created `Docs/DEV_LOG.md`, `Docs/SPRT_LOG.md`, `Docs/ROADMAP.md`, `Docs/NNUE_SPEC.md`, `Docs/BENCHMARKS.md`, and `tools/dev.ps1`.
- Removed `psqt_mg` and `psqt_eg` from `board.rs` (kept incremental `phase`).
- Completely removed legacy HCE plumbing (`StyleWeights`, `PawnTable`, `evaluate_lazy_with_table`, `evaluate_fast_with_table`) across `eval.rs`, `search.rs`, `human.rs`, and `uci.rs` (`0` clippy warnings with `-D warnings`).
- Hardened UCI defaults for lock-free SPRT: `id name Shamata NNUE 0.1.0`, added `EvalFile` option (`<embedded>`), and disabled disk `TelemetryLog` (`<empty>`) by default.
- Upgraded `bench` to a canonical 32-FEN suite (default depth 9, OpenBench node signature `8382627 nodes`, ~2.84M NPS) and added deterministic in-memory Polyglot book unit test (43/43 tests passing).
- Added `-Action audit` quality gate (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, UCI handshake check, and 32-FEN `bench`) to `tools/dev.ps1`.

## 0.1.0 — Fase 1: NNUE Inference & Incremental Accumulator (In Progress)

### Fase 1.1 — NNUE v1 Architecture & Binary Spec (`Docs/NNUE_SPEC.md`)
- Locked in `ARCH_ID = 1`: dual-perspective `(768 -> 512)x2 -> 1` `Chess768` network with `SCReLU` activation (`QA = 255`, `QB = 64`, `EVAL_SCALE = 400`), directly compatible with `bullet`.
- Specified mathematical SIMD overflow guarantee: output weights clamped to `[-127, 127]` so AVX2 `_mm256_mullo_epi16(x, w)` (`max 32385 <= 32767`) followed by `_mm256_madd_epi16(xw, x)` (`max 1.057e9` per `i32` lane across 64 pairs) + `i64` horizontal reduction is 100% immune to `i16`/`i32` overflow and bit-identical to scalar inference.
- Defined 64-byte aligned `"SHNN"` v1 binary header + exact `789,570`-byte payload and lazy `DirtyPiece` (`None`, `Add1Sub1`, `Add1Sub2`, `Add2Sub2`) `AccumulatorStack` contract on `Searcher`.

### Fase 1A — `src/nnue/` Inference Core, Embedded Bootstrap Net & UCI `EvalFile`
- Implemented `src/nnue/` (`mod.rs`, `network.rs`, `simd.rs`, `accumulator.rs`):
  - Heap-allocated 64-byte aligned `NnueWeights` (`[768][512]` feature weights, `[512]` feature biases, `[512]` STM/NTM output weights, `output_bias`) preventing Windows stack bloat while guaranteeing 64-byte SIMD alignment.
  - Scalar reference + 4x-unrolled `AVX2` `SCReLU` forward pass and fused `DirtyPiece` vector kernels (`Add1Sub1`, `Add1Sub2`, `Add2Sub2`, zero-feature `None` null-move).
  - Ply-indexed lazy `AccumulatorStack` (`ACC_STACK_SIZE = 128`) with multi-ply ancestor materialization.
- Generated deterministic material + centralization bootstrap network `nets/bootstrap.nnue` (`789,570` bytes, embedded via 64-byte aligned `include_bytes!`) and wired live `setoption name EvalFile` loading, TT-clear, and safe fallback in `src/uci.rs`.
- Added 5 unit test suites (48/48 total passing): embedded generator parity + 64-byte alignment, material/symmetry evaluation sanity, corrupt/overflow `.nnue` loader rejection, `AVX2 == Scalar` parity across extreme adversarial saturation (`255 * ±127`) + 500 random vectors, and lazy incremental `AccumulatorStack == full_recompute` across tactical FENs (castling, EP, underpromotions) and 250 random games with sibling backtracking and null-moves.
- Quality gate `tools/dev.ps1 -Action audit` passed cleanly (`0` warnings, `8382627` canonical nodes preserved, `3.06M NPS`).

### Fase 1B — Lazy `AccumulatorStack` Integration in `Searcher` (Fase 1 Complete)
- Embedded `AccumulatorStack` in `SearchMemory` (`src/search.rs`) so `SearchPool` and Lazy SMP workers reuse ply-indexed accumulators across searches with zero per-move allocation.
- Acquired `Arc<NnueNetwork>` once per search (`Searcher::search`) and initialized ply 0 via `reset_root`; recorded `DirtyPiece` deltas at all legal `make_move` / `make_null_move` sites (PVS, ProbCut, qsearch, null-move).
- Switched `src/eval.rs` (`eval::evaluate`) to `nnue::evaluate_board_full` so `human.rs` and diagnostics use the active NNUE network.
- Added `--features scalar-nnue` in `Cargo.toml` for deterministic Scalar vs. AVX2 benchmarking; both produce exact `4952705` nodes on 32-FEN `bench 9 1` (`1.97M NPS` scalar vs. `2.34M NPS` AVX2, `1.19x`).

## 0.1.0 — Fase 2: Datageneratie & Netwerktraining (In Progress)

### Fase 2.1 — Multi-Threaded Self-Play `datagen` Binary (`src/bin/datagen.rs`)
- Implemented `src/bin/datagen.rs` using per-worker `TranspositionTable` + `SearchMemory` (`AccumulatorStack`), random-seek UHO EPD sampling (`tools/openings.epd`, `2.63M` positions), and configurable `--random-plies`, `--nodes`/`--depth`, `--threads`, and `--format bullet|text`.
- Enforced training-data hygiene: filters out in-check positions, capture/promotion best moves, mate scores, and `<= 3`-piece endgames; supports 4-ply win adjudication (`|score| >= 2000`) and 8-ply draw adjudication (`ply >= 40`, `|score| <= 15`).
- Verified `32`-byte `BulletRecord` (`occ`, `pcs`, `score`, `result`, `ksq`, `opp_ksq`) STM-relative packing (`50/50` tests passing across lib + `datagen`, `0` clippy warnings).

### Fase 2.2 — Pure-Rust Multi-Threaded NNUE Trainer (`src/bin/train_nnue.rs`)
- Implemented `src/bin/train_nnue.rs` (`(768 -> 512)x2 -> 1` `SCReLU`) using parallel mini-batch **AdamW** (`std::thread::scope`), cosine-linear LR decay, sigmoid WDL + eval target mix (`--wdl-lambda`), and `[-1.98, +1.98]` output weight clamping for AVX2 overflow safety.
- Exports directly to validated `"SHNN"` v1 `.nnue` files (`51/51` tests passing across lib + `datagen` + `train_nnue`, `0` clippy warnings).

### Fase 2.2b / 2.3 — Self-Play Flywheel (`gen1_best` → `gen2`)
- Added `5%` validation split, `val_loss` tracking, `--weight-decay`, and best-validation checkpointing to `src/bin/train_nnue.rs` after catching overfitting on `gen1` (`-88.7` Elo → `+107.5` Elo vs `bootstrap.nnue`).
- Generated `data/gen2.bin` (`25,000` games, `1,642,846` positions @ `5,000` nodes/move using `gen1_best.nnue`) and trained `nets/gen2.nnue` (`~500k pos/s`, `38.87s` total).
- Validated `nets/gen2.nnue` via `fastchess`: **`+88.7 Elo`** (`25.0/40`, `LOS 94.5%`) over `gen1_best.nnue`, closing the gap to `shamata-0.20.0.exe` from `-511.5` to **`-301.3 Elo`** (`3/20`, +210 Elo total gain).

### Fase 2.3 — TWIC GM PGN Rescoring & `gen3` Training
- Extended `src/bin/datagen.rs` with `--pgn` / `--stride` streaming PGN rescoring via `shakmaty` (`twic1669..1674.pgn`, `25,000` GM games -> `692,279` filtered positions in `4m37s` @ `2,507 pos/s`) and `src/bin/train_nnue.rs` with multi-file `--data` loading.
- Trained `nets/gen3.nnue` on `2,335,125` combined positions (`twic_rescore.bin` + `gen2.bin`, `val_loss: 0.026597`).
- Validated `nets/gen3.nnue` in `fastchess`: **`+137.0 Elo`** (`27.5/40`, `LOS 99.96%`, Ptnml `[0, 2, 7, 5, 6]`) over `gen2.nnue`, narrowing the gap to `shamata-0.20.0.exe` to **`-254.7 Elo`** (`7.5/40`, +257 Elo total gain from `bootstrap`).

### Fase 2.3b — Full TWIC GM Rescore (`gen4` Training)
- Rescored all `48,340` games in `twic1669..1674.pgn` using `nets/gen3.nnue` (`3,500` nodes/move, `--stride 2`) -> `data/twic_gen3.bin` (`1,349,751` positions in `9m18s` @ `2,418 pos/s`).
- Trained `nets/gen4.nnue` on `2,992,597` positions (`twic_gen3.bin` + `gen2.bin`, `val_loss: 0.026521`).
- `fastchess`: `gen4` beat `gen3` by **`+137.0 Elo`** (`27.5/40`, `LOS 99.84%`), while plateauing around **`-269.4 Elo`** (`7.0/40`) vs `shamata-0.20.0.exe`.

### Fase 2.4 — GPU-versnelde NNUE Trainer (`tools/train_gpu.py`)
- Provisioned Python 3.12 + PyTorch `2.14.1+cu126` + NumPy in `C:\Users\arjan\.venvs\shamata-nnue` (buiten OneDrive) voor de NVIDIA GeForce GTX 1660 SUPER (6 GB VRAM).
- Implemented `tools/train_gpu.py` en wrapper `tools/train_gpu.ps1`: decodeert `32`-byte `BulletRecord`-streams volledig gevectoriseerd op de GPU (of via pinned RAM bij >46M posities), traint `(768 -> 512)x2 -> 1` `SCReLU` met `F.embedding_bag` + AdamW + `[-127/64, 127/64]` output-clipping, en exporteert gevalideerde `789,570`-byte `"SHNN"` v1 `.nnue`-netwerken.
- Smoke-test op `data/gen1.bin` (`332,899` posities, 5 epochs): **`0.74M pos/s`** (`0.43s/epoch`, `val_loss: 0.0494 -> 0.0196` in `2.53s`), gevalideerd in `target\release\shamata.exe` via UCI `EvalFile`.

### Native Lichess Bot (`shamata_lichess` achter `--features lichess`)
- Geporteerd uit de HCE-versie naar `src/bin/shamata_lichess.rs` (achter optionele feature `lichess` in `Cargo.toml`, zodat `shamata.exe` 100% zero-network blijft).
- Toegevoegd: `lichess.toml` met `eval_file = "nets/gen9_p26.nnue"` (en CLI `--eval-file <PATH>` override) plus `lichess.local.toml` in `.gitignore`.
- Behouden: `auto_mode_by_opponent = true` voor automatische omschakeling tussen `HumanGM` tegen menselijke spelers en zuiver `Objective` tegen Lichess `BOT`-accounts, inclusief Hybride Opening Book, lokale + Cloud 7-piece Syzygy, pondering, auto-matchmaker en JSONL-telemetrie.

### Fase 2.5 — `HalfKA-8` Evaluatie, Trainer-hardening, Rollback naar `Chess768` & Formele SPRT (`gen9_p26`)
- Geëvalueerd `ARCH_ID = 2` (`HalfKA-8`, 8 gespiegelde king-buckets): `gen10_hka8` (`5.36M` posities, `-63.2 Elo` in afgebroken SPRT) en `gen10_hka8_fact` met gedeelde `Chess768`-factorizer (`3.81M` HCE-posities, `-41.9 Elo` over 100 partijen).
- Hardening toegevoegd aan `tools/train_gpu.py`: aaneengesloten blokgewijze validatiesplit (`block_size = 2048`) tegen game-correlatie-lekkage en line-buffered stdout.
- Architectuur schoon teruggezet naar `ARCH_ID = 1` (`Chess768`, `(768 -> 512)x2 -> 1`, `nets/bootstrap.nnue` `789,570` B); `dev.ps1 -Action audit` groen (`0` warnings, `51/51` tests, `gen9_p26.nnue` `bench 9 1` = `3,165,408` nodes @ `2.15M NPS`).
- Formele `fastchess` SPRT (`elo0=0, elo1=10`, `2+0.02`) van `0.1.0-d1` + `nets/gen9_p26.nnue` tegen `shamata-0.20.0.exe` haalde **H1 Accepted**: **`+37.8 +/- 19.1 Elo`** (`914` partijen: `+396 =221 -297`, `LLR +2.95`, `LOS 100.00%`), waarmee Fase 2 formeel is afgerond.
- `.agents/skills/project-manager/scripts/pm_status.ps1` geoptimaliseerd voor `>5 MB` openingsboeken en les `[L07]` vastgelegd in `Docs/PM_LESSONS.md`.

### Fase 3 — Search-afstemming op NNUE (`0.1.0-fase3`, `2,910,193` nodes @ `2.156M NPS`)
- **Patch 3.1 (`NoQTempoDamp` + `qsearch_eval` root-fix):** herstelde ply-0 NNUE-initialisatie in `Searcher::qsearch_eval` (voorkomt panic in `probe_move_risk`) en verwijderde `calm_tempo_damp` uit `qsearch` (`4.000` partijen, `+1.74 +/- 7.96 Elo`, `LOS 66.57%`, `+0.9%` NPS); gepromoveerd naar `baselines/shamata-f3.1-base.exe`.
- **Patch 3.2 (`MultiTableCorrHist16K`):** uitgebreid van 2× `4K` `i32` naar 3× `16K` `i16` (`CorrHist` met Pawn + gesplitste White/Black Non-Pawn via `Box<CorrHist>`). Een 4-tabel variant met `minor_corr_hist` brak `multipv2` en kostte `-6.7%` NPS, dus de 3-tabel variant gekozen (`-12.1%` nodes `3.182M`, `+9.27 +/- 9.39 Elo`, `LOS 97.36%` over `3.000` partijen) → `baselines/shamata-f3.2-base.exe`.
- **Atomaire pruning-audits (`3.3a NMP` & `3.3b RFP`):** strengere NMP (`(d>=8?3:2)+d/4+(eval-beta)/180`: `2.500` partijen, `+0.28 Elo`, `LLR -0.96`) en krappere RFP (`65*d+15`, `d<=8`: `1.726` partijen, `-11.28 Elo`, `LLR -2.97` **SPRT H0**) zijn beide gerevert. De in Fase 2 D1 afgestemde grenzen (`RFP 80*d`, `Razoring 250*d`, `NMP 2+d/4`) bleken optimaal op `gen9_p26`.
- **Patch 3.4 (`FractionalLmr1024`):** LMR omgezet naar vaste-komma `LMR_SCALE = 1024` met continue `quiet_hist_total / 8` en afronding `(r + 256) >> 10` (`-8.5%` nodes → **`2,910,193`**, `-7.5%` zoektijd tot diepte 9, **`+24.90 +/- 14.39 Elo`**, `LOS 99.97%`, **`LLR +2.98` H1 Pass** in `1.300` partijen) → gepromoveerd naar `baselines/shamata-f3.4-base.exe` en vastgelegd als `baselines/shamata-fase3-base.exe`.
- **Cumulatieve validatie & empirische PGN-analyse (`3.000` partijen):** `+10.43 +/- 9.28 Elo` (`nElo +13.98`, `LOS 98.62%`, `LLR +2.22`) vs `shamata-fase2-base.exe` (`-8.1%` nodes bij `2.156M NPS`). Analyse van `101.125` stille zetten in de PGN's toont `2*TEMPO ≈ +10.30 cp` (`gen9_p26`) tegenover hardcoded `30 cp` in `is_calm_node` (`src/search.rs:1834`), geparkeerd voor Fase 5B (`[L08]`).

### Fase 4 — Human & Broadcast-laag op NNUE (`0.1.0-fase4`, `63/63` tests groen)
- **Hot-path geheugen- & lock-reductie:** `Searcher::qsearch_eval_and_static` toegevoegd in `src/search.rs` zodat `qsearch` en ply-0 static eval één `AccumulatorStack::reset_root` en eenmalig gepinde `Arc<NnueNetwork>` delen. `decide_human_move` in `src/human.rs` hergebruikt één luie `Box<SearchMemory>` met `Searcher::new_with_mem`, `pin_nnue` en `mem.age_for_new_search()` over alle `probe_move_risk`-calls (`0–1` allocaties per zet i.p.v. `9–18`).
- **Empirische NNUE WDL-kalibratie (`323.877` `depth >= 9`-posities uit `4.300` `gen9_p26`-PGN's):** `compute_objective_wdl` herijkt naar `(a = 200.0, b = 105.0)` (`0 cp -> 130/740/130`, `200 cp -> 500/478/22`, `300 cp -> 722/269/9`) en `compute_human_wdl` geschaald vanaf het `(200.0, 115.0)`-anker (`a` in `25..205`, `b` in `95..280`). `UCI_ShowWDL` (`search.rs`, `uci.rs`, `shamata_lichess.rs`) gebruikt deze uniforme curve; `"eval_net"` is strikt additief toegevoegd aan `format_shamata_json` / `SHAMATA_JSON`.
- **Tooling & `shamata_lichess`-sync:** `tools/dev.ps1` uitgebreid met optionele `-EvalFile`-parameter; `shamata_lichess.exe` herbouwd (`cargo test --features lichess` `11/11` groen, `0` warnings) met `lichess.toml` op `nets/gen9_p26.nnue`; `.agents/skills/project-manager/scripts/pm_status.ps1` gefixt voor `BENCHMARKS.md` + `Lichess Binary`-monitoring en les `[L09]` toegevoegd aan `Docs/PM_LESSONS.md`.
- **`HumanGM` Validatie-Match (`400` partijen @ `5+0.05`):** `HumanMode=true` (`Style=Balanced`, `MultiPV=3`) scoorde **`199.0/400` (`-1.74 +/- 23.75 Elo`)** vs `Objective`, met **minder** verloren `>= +200 cp`-stellingen (`4` tegenover `6`), vastgelegd als `baselines/shamata-fase4-base.exe` (en `200`-partijen Fase 3-referentie vs `shamata-0.20.0.exe` = **`+90.6 +/- 40.3 Elo`**).

## `0.1.0` — General Availability (GA Release)
- **`<embedded>` Promotie (`src/nnue/network.rs`, `src/nnue/mod.rs`, `src/eval.rs`):** `EMBEDDED_NETWORK` schakelde om van `nets/bootstrap.nnue` naar `nets/gen9_p26.nnue` (`shamata-gen9-p26`, exact `789,570` B, 64-byte aligned, **0 bytes** binary-groei). Tests in `src/nnue/mod.rs` en `src/eval.rs` ontkoppeld zodat `build_bootstrap_bytes()` het deterministische bootstrap-contract blijft testen terwijl `embedded_network_alignment_and_loader_contract` en `eval::tests` het echte embedded `gen9_p26`-net valideren.
- **Kwaliteitspoort & Standalone Verificatie:**
  - `R1` schone `bench 9 1` (`0.1.0-rc.2` + `gen9_p26`): **`2910193` nodes in `1300 ms` (`2238610 nps`)** — weerlegt de `1.728M` NPS-dip uit `rc.1-f5b` als achtergrondlast.
  - `R3a` `tools/dev.ps1 -Action audit`: `0` fmt/clippy warnings, **`55/55` tests groen** (`50` lib + `2` datagen + `2` export_lichess + `1` train_nnue), standalone `<embedded>` `bench 9 1` = **`2910193` nodes** (`1479 ms`, `1967676 nps`).
  - `R3b` `cargo test --features lichess`: **`66/66` tests groen** (`+11` `shamata_lichess`), release binary gebouwd.
  - `R3c` standalone `fastchess` match (`100` partijen `@ 2+0.02`, zonder `-EvalFile`) vs `shamata-0.20.0.exe`: **`+52.5 (+/-53.7) Elo`** (`+47 =21 -32`, `57.50%`, `LOS 97.51%`, `Ptnml [3,6,23,9,9]`).
  - `R3d` UCI sanity-check: ongeldige `EvalFile` valt veilig terug met foutmelding, `UCI_ShowWDL` en `SHAMATA_JSON` 2.0 (`"eval_net":"shamata-gen9-p26"`, `tb_hit`, `move_budget_ms`, `ponder_hit`) geverifieerd.
- **Doorgeschoven naar `0.2.0`:** `gen11` (`15M–25M` homogene RL-/SF-rescore dataset) en `SHNN` v2 runtime (`HalfKAv2-hm`, `HL=768`, `8` output-buckets, Finny-tables).

## `0.2.0` — De Schaalsprong & Architectuur-Doorbraak (`gen11` → `SHNN` v2 → Search Wave 3)

### M1.1 — Pre-Batch `[L05]` Audit & Opslag buiten OneDrive
- Opslag ingericht in `C:\ShamataData\gen11\` en `C:\ShamataData\nets\` (buiten OneDrive, `127.73 GB` vrij, `12` logical threads, `NVIDIA GeForce GTX 1660 SUPER` met PyTorch `2.14.1+cu126`).
- 200-game dryrun (`datagen.exe --nodes 10000 --hash 2 --threads 11 --random-plies 2`): **`13,150` posities in `14.02s` (`938 pos/s`, `65.8 pos/game`, `W/D/L 67/81/52`)**.
- `gen11_s1.bin` (`76,000` games, `~5M` posities, `--threads 10 --seed 539361553`) gestart op de achtergrond.

### M2 — `SHNN` v2 Runtime (`HalfKAv2-hm`, `HL=768`, `8` Output-Buckets, Lazy Finny-Tables) & GPU-Trainer v2
- `src/nnue/simd.rs`: compile-time generieke `const N: usize` AVX2/scalar kernels (`forward_n`, `add_feature_inplace_n`, `sub_feature_inplace_n`, `update_add1_sub1_n`, `update_add1_sub2_n`, `update_add2_sub2_n`), bit-identieke `(x * w) * x` `SCReLU` voor zowel `HL=512` als `HL=768` (`96 * 16_516_350 = 1_585_569_600 < i32::MAX`).
- `src/nnue/v2.rs`: `NnueWeightsV2` (`#[repr(C, align(64))]`, heap-gealloceerd), `KING_BUCKET_TABLE` (12 gespiegelde king-buckets), `8` materiaal output-buckets, **perspectief-gescheiden lazy Finny-tables** (`[FinnyEntry; 24]` per perspectief in `SearchMemory`, nooit in `Board`), en deterministische `build_bootstrap_v2_bytes()`.
- `src/nnue/network.rs` & `src/nnue/mod.rs`: dual-format `SHNN` v1/v2 loader (`14,181,968 B` + `[-127, 127]` validatie) en `enum NnueState { V1(Box<AccumulatorStack>), V2(Box<AccumulatorStackV2>) }` zonder `search.rs`-monomorfisatie.
- `tools/train_gpu.py`: `--arch {v1,v2}` met **dubbele gefuseerde factorizer** (virtuele `Chess768` input-factorizer + gedeelde output-laag factorizer `out_w_base + out_w_delta[b]`, geclampt op de gefuseerde som per `[L04]`) + pre-epoch-1 bucket-distributie audit (`b0: 3.6% .. b6: 15.5%`, `b7: 7.9%`).
- Verificatie: `10/10` NNUE unit tests groen (`finny == full`, `avx2_v2 == scalar_v2`), `cargo clippy --all-targets -- -D warnings` (`0` warnings), release `shamata.exe` gebouwd. `V1` (`<embedded>` `gen9_p26`) behoudt exact **`2,910,193` nodes**; `V2` (`dryrun_v2.nnue`) draait `2.010M NPS` idle (`91.4%` van `V1` `2.198M NPS`, **M2 speed-gate PASS**).

### M1, M3 & M4 — `20.28M` Pure RL (`gen11_c768`), `SHNN` v2 Evaluatie & Search Wave 3
- **M1 (`20,276,948` pure RL-posities in `C:\ShamataData\gen11\`):** 4 shards (`s1` `gen9_p26`, `s2` `gen11_s1_w000`, `s3`/`s4` `gen11_10m_c768`) op `10k` nodes (`~900–986 pos/s`). Hyperparameter-doorbraak (`[L12]`): `bs=16384, lr=0.001, wdl_lambda=0.00, Power-2.6`. `gen11_c768.nnue` (`789,570 B`, `val_loss=0.001550`) won **`+68.6 ± 39.3 Elo` (`LOS 99.98%`, `-16.9%` nodes)** vs `gen9_p26`.
- **M3 (`gen12_v2.nnue`, `14.18 MB`):** Met zware regularisatie (`lr=0.0005, wd=0.005, bucket-wd=0.15`) daalde `val_loss` naar `0.001638` maar overfitte de `18×` grotere `7.08M`-laag op `20M` (`-115.2 Elo` vs `gen11_c768`, `-6.8%` NPS). Runtime blijft klaarstaan voor `50M+` (`0.3.0`, `[L13]`).
- **M4 (`6,800` SPRT-partijen op `gen11_c768`):** `4a tt_pv` (`-3.3`), `4b cont_corr_hist` (`-5.7`), `4c deeper/shallower LMR` (`-4.3`), `4d rule50` (`-3.5`) allen eerlijk gerevert; `4e Node-TM` (`best_node_permille`) was al aanwezig.

### M5 — `0.2.0` Release & Validatie
- `nets/gen11_c768.nnue` (`"gen11-c768-20m"`) gepromoveerd naar `<embedded>` (`src/nnue/network.rs`) en `lichess.toml`; versie gebumpt naar `0.2.0` (`Cargo.toml`); `release/shamata-0.2.0.exe` & `release/shamata_lichess-0.2.0.exe` opgeleverd.
- Audit: `tools/dev.ps1 -Action audit` + `cargo test --features lichess` **`69/69` groen, `0` warnings**.
- Standalone GA-validaties (zonder `-EvalFile`):
  - vs `0.1.0` GA (`400g @ 2+0.02`): **`+95.3 ± 29.1 Elo` (`63.38%`, `LOS 100.00%`)**
  - vs `shamata-0.20.0.exe` (`200g @ 2+0.02`): **`+100.0 ± 45.1 Elo` (`64.00%`, `LOS 100.00%`)**
  - Lazy SMP `4T vs 1T` (`40g @ 3+0.03`, `Hash=64`): **`+214.9 ± 87.2 Elo` (`77.50%`, `LOS 100.00%`)**
  - Schone `bench 9 1`: **`2,418,143` nodes (`-16.9%`), `1,151 ms`, `2.101M NPS`**
  - `HumanGM` (`MultiPV=3`) vs `Objective` (`200g @ 5+0.05`): `-79.5 ± 42.2 Elo` (geregistreerd als `0.2.1`/`0.3.0` follow-up per `[L14]`).

## `0.2.1` — Post-`0.2.0` M5/M6 WDL Recalibration (`[L09]`), `HumanGM` Blitz Recovery (`[L14]`) & `0.3.0 → v1.0` Prep
- **M5 Reliability, Hygiene & `bug-hunter` L2 Deepening:**
  - Fixed `play_single_game` terminal-opening retry in `src/bin/datagen.rs`, updated `toml` (`0.8 -> 1.2`) while keeping `native-tls = "=0.2.14"` pinned, scrubbed stale `0.1.0`/`gen9_p26` refs, refreshed `release/SHA256SUMS.txt`, and deepened `bug-hunter` domains `01`, `03`, `08` to `L2`.
- **`[L09]` `gen11_c768` Empirical WDL Calibration (`src/human.rs`):**
  - Generated `500` distinct `depth=9` `gen11_c768` self-play games (`59,739` positions) + `100` `5+0.05` games (`11,801` `depth >= 9` positions) = **`71,540` `depth >= 9` samples across `600` games**.
  - On the `58,089` `ply < 140 & |cp| <= 1000` subset (filtering extreme >70-move endgame repetition grinds), logistic MLE improved `Binned-RMSE` from **`0.12537`** (`gen9_p26` `a=200.0, b=105.0`, `NLL=0.914964`) to **`0.03438`** (`a=261.60, b=199.10`, `NLL=0.823046`), rounded cleanly to **`(a = 262.0, b = 199.0)`** (`0 cp -> 211/578/211`, `262 cp -> 500/434/66`, `400 cp -> 667/298/35`).
  - Re-anchored `compute_human_wdl` to `(a_anchor = 262.0, b_anchor = 210.0)` with `.clamp(35.0, 265.0)` and `.clamp(185.0, 380.0)`.
- **`[L14]` `HumanGM` Blitz Recovery (`src/human.rs`):**
  - Tightened `adjust_limits` blitz thresholds when `!broadcast_json` (`scramble_clock < 200 ms -> MultiPV = 1`, `fast_clock < 750 ms -> MultiPV = 2`), added `< 8`-ply `Balanced` GM swap guard, tightened `volatility_cp` (`>= 26`, `depth >= 9`) and `opp_only_move_gap` (`+70`, `>= 105`) selectivity, and capped fast (`< 250k` nodes) blitz `probe_move_risk` budgets at `2,000` nodes.
  - Preserved `HumanMode = false && BroadcastJson = false` zero-extra-probe invariant (`bench 9 1` = exact **`2,418,143` nodes**) and `BroadcastJson = true` (`MultiPV >= 3`) `SHAMATA_JSON 2.0` telemetry.
  - Validated via `fastchess` (`5+0.05`, `openings.epd`, `TelemetryLog=<empty>`, `Hash=16`, `Threads=1`, `400` games): **`+10.43 ± 23.73 Elo`** (`+123 =166 -111`, `51.50%`, `LOS 80.60%`, `nElo +14.99`, `Ptnml [10,46,81,48,15]`), recovering from `-79.5 ± 42.2 Elo`.
- **`05-human-and-wdl` Tests, `0.3.0 → v1.0` Prep & Quality Gates:**
  - Added regression tests (`wdl_monotonicity_and_human_clamp_invariants`, `blitz_adjust_limits_and_objective_zero_extra_probe_invariant`, `UCI_Elo 800..3000`, `±MATE_THRESHOLD`) in `src/human.rs` and promoted `05-human-and-wdl` to `L2` in `hunt-memory.json`.
  - Updated `Docs/CONCEPT.md` & `Docs/ROADMAP.md` with concrete `0.3.0` (`SHNN` v2 `50M–100M+` RL + Search Wave 4) and `v1.0` (`AVX-512`/`VNNI`, `L2` NNUE, SPSA, GUI `v2.0`) exit criteria; verified `SHNN` v2 unit tests (`3/3` release) and `tools/train_gpu.py` (`py_compile` + `--help`).
  - Final M6 Gate: `tools/dev.ps1 -Action audit` (`69/69` tests, `bench 9 1` = `2,418,143` nodes), `cargo clippy --all-targets --features lichess -- -D warnings`, `cargo test --release --features lichess --bin shamata_lichess` (`12/12`), `cargo test --release --features scalar-nnue --lib` (`62/62`) all passed with `0` warnings.

## `0.2.2` — Lichess Grill Hardening, 10T TT-Perf & Telemetry
- **Lichess 40-game Telemetry Audit (`8`× `0.1.0` + `32`× `0.2.1`):**
  - Identified multi-queen `seldepth 63` collapse (`IODSb5R3 m60/m61`), transient `10T` endgame TT contention (`K1W80oFk m89`, `o6kygfg8 m83`), `gen11_c768` closed-pawn-chain optimism (`KGmXJESt m51`, deferred to `0.3.0`), and missing `eval_net`/`tc`/`nps`/`pv` telemetry fields.
- **Step 1 — Docs & EPD Refresh:** Clarified `0.2.1 (M6)` background-load row in `Docs/BENCHMARKS.md`, added clean idle baseline (`2418143` nodes in `1082 ms` / `2234882 nps`), re-exported `357` positions via `export_lichess.exe`, and appended `7` missed-win / collapse FENs (`364` total in `data/hard_lichess.epd`).
- **Step 2 — TT Duplicate-Write Skip (`src/tt.rs`):** Skip both atomic stores when `old_key == key && matched_old_data == new_data` + unit test. Exact `2,418,143` nodes on `bench 9 1`; idle `10T`: `bench 11 10` `9.93M -> 9.97M nps`, `K1W80oFk_m89` `+3.1%`, `o6kygfg8_m83` `+0.3%`.
- **Step 3 — `qsearch` Safety (`src/search.rs`):** Added `halfmove >= 100 || is_search_repetition(ply) || is_insufficient_material()` + `qply >= 8` check-evasion cap + regression test. `fastchess` `400g @ 2+0.02`: **`+6.95 ± 24.23 Elo`** (`LOS 71.34%`).
- **Step 4 — `pvs` Extension Cap (`src/search.rs`):** Guarded `in_check` extensions with `ply < (root_depth * 2).max(12)` and capped `double_ext < 6`. `IODSb5R3 m61 10T`: `d=7 -> d=12` (`seldepth 63 -> 50`), `m60 1T`: `d=8 -> d=11` (`seldepth 63 -> 38`). `fastchess` `400g @ 2+0.02`: **`+5.21 ± 24.94 Elo`** (`LOS 65.92%`).
- **Step 5 — Lichess Bot Telemetry, Filters & `HTTP 429` (`src/bin/shamata_lichess.rs`, `lichess.toml`):** Enriched `game_start` (with reconnect dedup, `eval_net`, `tc`, `speed`, `move_overhead_ms`, `ponder`, `book_file`), `move` (`nps`, `move_budget_ms`, `tb_hit`, `eval_delta_cp`, 8-move `pv`), and `game_end` (`our_color`, `plies`); set `min_initial_sec = 180`, `min_estimated_sec = 180`, `accept_casual_bots = false`; added `HTTP 429` backoff retries on `send_move` and `accept_challenge`.

## `0.3.0` — Architectuursprong (`SHNN` v2 op `50M–100M+`) & Search Wave 4

### Fase 0 — Baseline & PM-Intake (`0.3.0-start`)
- **Git-startstaat:** Lokale `0.2.2`-verbeteringen (ongecommit over `47deb33`) worden gebundeld in `v0.3.0` zonder losse tussentijdse push.
- **Omgeving & Opslag:** `C:\ShamataData\gen13\` en `C:\ShamataData\nets\` aangemaakt buiten OneDrive (`127.9 GB` vrij op `C:\`, `12` logical threads, `16 GB` RAM); `NVIDIA GeForce GTX 1660 SUPER` (6 GB VRAM) met PyTorch `2.14.1+cu126` CUDA gereed.
- **Start-baseline:** `tools/dev.ps1 -Action audit` groen (`0` warnings, `71/71` base tests, `84/84` incl. `lichess`); `bench 9 1` audit = **`2455541` nodes** (`1156 ms`, `2.124M NPS`), clean idle `bench 9 1` = **`2455541` nodes** (`1140 ms`, `2.154M NPS`), `bench 11 10` = **`27237765` nodes** (`2680 ms`, `10.163M NPS`).
- **Immutabele baseline snapshot:** `baselines/shamata-0.2.2-base.exe` (`SHA256: FFE2BCC737D201AA40ACF540D7035E840AEED0F7F5835650F86CD9CFE22153DD`).

### Fase 1 — `gen13` Dataset-Opschaling (Afgerond op `s1..s3`, `s4` fallback)
- **Step 1.1 Hardening (`src/bin/datagen.rs`, `tools/train_gpu.py`):**
  - `BulletRecord::extra[0]` slaat nu `board.halfmove.min(255)` op (exact `32 B` behouden); fortress-veilige adjudicatie (`halfmove >= 24` reset win-streaks), vertraagde draw-adjudicatie (`samples >= 64`, `|score| <= 12`, `10` plies, `fullmove >= 300`), `high_hm(>=24)`-teller + unit test.
  - `tools/train_gpu.py`: zero-duplicate pre-allocated `load_bullet_records`, byte-29 `halfmove`-audit in `log_bucket_distribution`, en streaming via een herbruikbare `512 KiB` pinned staging-buffer (`16 GB` RAM-veilig). AST check OK; `dev.ps1 -Action audit` groen (`72/72` base tests, `0` warnings, `bench 9 1` = exact `2455541` nodes).
- **Step 1.2 `[L05]` Pre-Batch Audit (`--nodes 20000 --hash 2 --random-plies 2`):**
  - `11T` (`400g`): `28,493` pos in `68.20s` (**`417 pos/s`**, `71.23 pos/game`, W/D/L `141/131/128`, `high_hm(>=24)=583 (2.05%)`).
  - `10T` (`200g`): `14,593` pos in `34.01s` (**`429 pos/s`**, `72.97 pos/game`, W/D/L `73/77/50`, `high_hm(>=24)=475 (3.25%)`) → **`10T` gekozen** (`+2.9%` throughput, 2 OS-threads vrij).
  - Output-buckets (`b0..b7`): `3.7% | 12.5% | 13.7% | 14.9% | 15.5% | 14.8% | 16.7% | 8.2%`.
  - King-buckets (`k0..k11`): `2800 | 8460 | 1773 | 3990 | 2065 | 2065 | 880 | 962 | 1947 | 1926 | 661 | 964`.
  - Halfmove (`byte 29`): `0..23: 97.95% | 24..49: 1.35% | 50+: 0.70%`; `audit_v2.nnue` export = `14,181,968 B` OK.
- **Shardplan:** `4` sequentiële shards (`s1..s4`), `10T`, `--nodes 20000`, `--hash 2`, met `25M` `SHNN` v2 diagnostische checkpoint tussen `s2` en `s3`:
  - `C:\ShamataData\gen13\gen13_s1.bin` (`--games 180000 --seed 2026030001`): **`12,610,421` posities** (`403,533,472 B`, `70.06 pos/game`) in `32,279.13s` (`8h58m`, **`390 pos/s`**), W/D/L `62,988/65,673/51,339`, `high_hm(>=24)=242,509 (1.92%)`.
  - `C:\ShamataData\gen13\gen13_s2.bin` (`--games 182000 --seed 2026030002`): **`12,768,573` posities** (`408,594,336 B`, `70.16 pos/game`) in `31,083.58s` (`8h38m`, **`410 pos/s`**), W/D/L `63,762/66,426/51,812`, `high_hm(>=24)=250,543 (1.96%)`.
  - Totaal `s1 + s2`: **`25,378,994` posities** (`812,127,808 B`).
- **Step 1.3b `25M` Diagnostiek & Factorizer `AdamW`-Fix (`tools/train_gpu.py`):**
  - Cross-eval op `gen13` (`s1+s2`, `20k` nodes) toonde een hogere intrinsieke `20k`-ruisvloer: `gen11_c768` scoort **`0.001877`** (vs `0.001552` op `10k`-node `gen11`), `gen12_v2` **`0.002122`**, en ongeschaalde `gen13_v2_25m_chk` (`lr=0.0008, bucket-wd=0.05`) **`0.001942`** (Ep 2 peak, `train=0.000659` vs `val=0.002093`).
  - Fix: `--bucket-lr-scale` toegevoegd aan `tools/train_gpu.py` (zodat sparse per-bucket residuals in `AdamW` niet dezelfde stapgrootte krijgen als de gedeelde `Chess768`-basis).
  - **Run A (`gen13_v1_25m_ref`, `Chess768`):** monotoon over 10 epochs (`0.002071 →` **`0.001775`**, `train=0.001471`, `0.77M pos/s`, `330s`).
  - **Run B (`gen13_v2_25m_reg`, `SHNN` v2, `--bucket-lr-scale 0.20 --bucket-wd 1.0`):** **`0.001800`** @ Ep 3 (stabiel `0.001830` @ Ep 10, `train=0.000988`) — **`-0.000142` winst** vs ongeschaald en **`-0.000077` beter** dan `gen11_c768`!
- **Step 1.3c Vervolgshards (`s3`, `s4`):**
  - `C:\ShamataData\gen13\gen13_s3.bin` (`--games 182000 --seed 2026030003`): **`12,711,966` posities** (`406,782,912 B`, `69.85 pos/game`) in `32,187.86s` (`8h56m`, **`394 pos/s`**), W/D/L `64,092/65,953/51,955`, `high_hm(>=24)=238,362 (1.88%)`, `50+=59,798 (0.47%)`.
  - **Totaal `s1..s3` (Fase 1 Afgesloten — `s4` geparkeerd als fallback per gebruikersbesluit):** **`38,090,960` posities** (`1,218,910,720 B` = `1.135 GiB`, past volledig in 6 GB VRAM).
  - **Output-buckets (`b0..b7`):** `b0:1,307,720 (3.4%) | b1:4,404,987 (11.6%) | b2:5,257,837 (13.8%) | b3:5,726,454 (15.0%) | b4:6,001,821 (15.8%) | b5:6,085,599 (16.0%) | b6:6,073,557 (15.9%) | b7:3,232,985 (8.5%)`.
  - **STM King-buckets (`k0..k11`):** `k0:3,964,513 | k1:11,260,871 | k2:2,606,964 | k3:5,124,105 | k4:2,942,089 | k5:2,626,030 | k6:1,398,605 | k7:1,341,341 | k8:2,216,930 | k9:2,451,695 | k10:886,083 | k11:1,271,734`.
  - **Halfmove (`byte 29`):** `0..23: 37,359,546 (98.08%) | 24..49: 544,708 (1.43%) | 50+: 186,706 (0.49%)` (`>=24`: **`731,414` = `1.92%`**).
  - **Resultaat (`byte 26`, `L/D/W`):** `11,900,047 (31.24%) / 14,324,306 (37.61%) / 11,866,607 (31.15%)`.

### Fase 2 — `SHNN` v2 Training, `P1` Finny Fix & Promotie (`nets/gen13_v2.nnue`, **Afgerond**)
- **Overfit- & L3-Cache-Diagnose:**
  - `task-728` (`gen13`-only `38.09M`, `out_delta` ten onrechte in `delta_params` met `wd=1.0`, `eps=1e-8`) piekte in Ep 3 (`0.001786` → bewaard als `gen13_v2_w000_ep3base.nnue`).
  - `tools/train_gpu.py` gehard met exacte basis/residu-decompositie in `load_shnn_into_model`, gescheiden `out_delta_params` (`wd=0.01, lr_scale=1.0`), `eps=2e-5` op sparse `ft_delta` (`9216 x 768`), `--base-lr-scale`, `skip_ft_delta`, `--eval-only`, `2.6 GB` VRAM-preload en compacte `int32` CPU-permutaties.
  - Python-vs-Rust exacte integer-pariteit geverifieerd (`0 cp` diff op stille zetten; max `1.003 cp` GPU-float32 vs `i16` over 128 `BulletRecord`s).
  - `-concurrency 8` op de 6C/12 MB L3 i5-11400F gaf een `-54 Elo` cache-thrash artefact op `14.18 MB` V2 (`gen13_v2_s1_base`: `-59.64 Elo` @ `8C` vs `-5.21 Elo` @ `10k nodes`, waar `gen13_v2_w000_ep3base` met 12 king-buckets `+1.74 Elo` scoorde). Vanaf Fase 2 draaien alle getimede `fastchess`-runs op **`-concurrency 4`**.
- **Doorbraak — Multi-Gen RL Replay (`gen11 + gen13` = `58,367,908` posities, `1.74 GiB` in VRAM) & Lage `wdl_lambda`-Sweep:**
  - Combineren van `gen11_s1..s4` (`20.28M`) + `gen13_s1..s3` (`38.09M`) elimineerde on-policy vergeten (`gen13`-only `v1_38m_ref`: `-5.2 Elo` @ `10k` nodes; `58.37M` `w010`: **`+54.29 ± 40.79 Elo`, `LOS 99.61%`** @ `10k` nodes!).
  - Alle 4 `8`-epoch runs daalden **100% monotoon zonder overfit**:
    - **`w000` (`wdl=0.00`):** blended/train `0.001504` / `0.001300` | clean OOS `58.37M` holdout (`wdl=0.00`): **`0.001508`** | `200g 4C`: **`+29.60 ± 37.10 Elo` (`54.25%`, `LOS 94.27%`)** — **Winnaar**
    - `w005` (`wdl=0.05`): `0.001551` / `0.001323` | OOS `0.001524` | `200g 4C`: `+22.62 ± 39.05 Elo` (`53.25%`, `LOS 87.35%`)
    - `w010` (`wdl=0.10`): `0.001711` / `0.001442` | OOS `0.001557` | `200g 4C`: `+13.90 ± 42.16 Elo` (`52.00%`, `LOS 74.22%`)
    - `w015` (`wdl=0.15`): `0.001997` / `0.001661` | OOS `0.001616` | `200g 4C`: `-24.36 ± 39.19 Elo` (`46.50%`, `LOS 10.98%`)
  - **`data/hard_lichess.epd` (`364` FENs @ `d=10`):** alle vier `58.37M`-netwerken vinden `bm f1f2` op `awy5DVyN_m48` (gemist door `gen11_c768` & `v1_38m`); `w000` vindt ook `f4f1` op `vjqnbEk1_m81`, `w010` vindt `d4f6` op `kqme5snb_m35`, en `w015` verlaagt `KGmXJESt_m51` licht (`+633 → +623 cp`; `w000` `+664 cp`). `mean |cp|` steeg van `968.8 cp` naar `1114.1 cp` (`w000`), wat materiaal-afhankelijke WDL-herijking in Fase 4 extra waardevol maakt.
- **Patch 4A — `P1` Finny `net_id`-Invalidatie (`src/nnue/{network,v2,mod}.rs`):**
  - Monotone `AtomicU64` `net_id` op `NnueNetwork` (`from_bytes` & `from_bytes_v2`) + `finny_net_id` invalidatie over alle `48` `FinnyEntry`-slots in `AccumulatorStackV2::reset_root` + hot-swap regressietest. `tools/dev.ps1 -Action audit` groen (`0` warnings, `73/73` tests, exact `2,455,541` nodes).
- **Patch 4B — `<embedded>` Promotie & Pariteit (`nets/gen13_v2.nnue`, `lichess.toml`):**
  - Winnaar `gen13_v2_58m_w000.nnue` gekopieerd naar `nets/gen13_v2.nnue` (`14,181,968 B`, naam `"gen13-v2-58m"`, `SHA-256: 5DFDA8608F87F3ABCB03822AACF39587C2D62D2FB700E2A583AE7679535331B3`).
  - `EMBEDDED_NETWORK` (`src/nnue/network.rs`) omgezet naar `V2_EXPECTED_FILE_SIZE`; `lichess.toml` op `eval_file = "<embedded>"`; `src/nnue/mod.rs` tests uitgebreid met 250 random games `Finny == Scalar == Full` op het echte embedded net (`V1`-test ontkoppeld naar `build_bootstrap_bytes()`).
  - Kwaliteitspoorten: `tools/dev.ps1 -Action audit` (`73/73`, `0` warnings), `lichess` clippy/release-tests (`13/13`, `0` warnings, **`86/86` totaal**), `scalar-nnue` release lib-tests (`65/65`).
  - Schone idle `bench 9 1`: **`1,966,376` nodes** (`-19.9%` vs `gen11_c768`!) bit-identiek tussen **`AVX2` (`1,242 ms`, `1,583,233 nps`, `1.22x`)** en **`scalar-nnue` (`1,517 ms`, `1,296,226 nps`)**; `bench 11 10` = `25,580,078` nodes / `3,810 ms` (`6,713,931 nps`).
- **Standalone Promotie-Gates (`target/release/shamata.exe` zonder `-EvalFile` vs `baselines/shamata-0.2.2-base.exe`):**
  - `400g` (`2+0.02`, `4C`): `+29.60 ± 27.83 Elo` (`+163 =108 -129`, `54.25%`, `LOS 98.21%`) → uitgebreid per statistical-power regel.
  - **`600g` (`2+0.02`, `4C`):** **`+36.03 ± 23.75 Elo`** (`+255 =152 -193`, **`55.17%`**, **`LOS 99.86%`**, `nElo +42.55`, `Ptnml [28,54,97,70,51]`) — **PASS!**
  - Immutabele baseline opgeslagen: `baselines/shamata-0.3.0-v2-base.exe` (`SHA-256: 71F4EBF525A50D8C410F3E8665AEA6859FA58EB660424ACB84B3926AA20001D3`).

### Fase 3 — Search Wave 4 (op `gen13_v2`, **Afgerond**, `5,000` SPRT-partijen)
- Alle 5 atomaire kandidaten getest via `fastchess` SPRT (`elo0=0, elo1=10`, `2+0.02`, `-concurrency 4`, `TelemetryLog=<empty>`) tegen `baselines/shamata-0.3.0-v2-base.exe`:
  - `W4.1a RfpScale92` (`92*d - 24*imp`): `-3.82 ± 16.84 Elo` (`+328 =333 -339`, `LOS 32.81%`, `LLR -0.82`, `+19.2%` bench nodes `2,343,572`) — **Reverted**.
  - `W4.5 QuietSeePruning` (`d<=5, legal>=2, -30*d*d`): `-4.17 ± 16.72 Elo` (`+333 =322 -345`, `LOS 31.23%`, `LLR -0.86`, `+7.8%` bench nodes `2,119,829`) — **Reverted**.
  - `W4.2 tt_pv v2` (bit `0x04` in `TT`, LMR/RFP/double_ext): `+1.39 ± 16.41 Elo` (`+349 =306 -345`, `LOS 56.60%`, `LLR -0.26`, `+5.2%` bench nodes `2,068,994`) — **Reverted**.
  - `W4.3 prev_move_corr` (`1.5 KB` L1, `pvs`-only): `+0.35 ± 16.76 Elo` (`+355 =291 -354`, `LOS 51.62%`, `LLR -0.38`, `+4.1%` bench nodes `2,047,140`) — **Reverted**.
  - **`W4.4 damp_rule50`** (`halfmove >= 24`, max `25%` bij `halfmove == 100`, `|eval| < 20_000`): **`+10.08 ± 16.44 Elo`** (`+360 =309 -331`, `51.45%`, **`LOS 88.55%`**, **`LLR +0.68`**, `nElo +13.21`, `Ptnml [43,97,199,110,51]`, exact **`1,966,376` nodes** `0%` bloat) — **Kept** + unit test `damp_rule50_preserves_early_halfmove_and_mate_scores`.
- `tools/dev.ps1 -Action audit`: `0` warnings, `74/74` base tests groen (`66` lib + `4` datagen + `3` export_lichess + `1` train_nnue), `bench 9 1` = `1,966,376` nodes (`1,880 ms`, `1,045,944 nps`).
- Immutabele baseline opgeslagen: `baselines/shamata-0.3.0-w4-final.exe` (`SHA-256: 5BD719391B3AFB2B1429A529277B17FFAA932619EA5FF098F3BDC26DAABEE3C5`).

### Fase 4 — Materiaal-Afhankelijke WDL, `HumanGM` Validatie & `SHAMATA_JSON 2.0` (**Afgerond**)
- **Fase 4.1 (`[L09]` Materiaal-afhankelijke `ObjWDL` & `HumanWDL`):**
  - `Board::wdl_material()` (`17..=78`) toegevoegd in `src/board.rs`.
  - `700` unieke `depth=9` `gen13_v2`-partijen verzameld (`0` fouten, `93,109` samples, `67,902` gefilterd `ply < 140, |cp| <= 1200`).
  - `poly3(m)`-fit in Python (`PyTorch L-BFGS`): **`PA = [194.614490, -129.460563, 6.922263, -7.479556]`**, **`PB = [190.119859, 7.723134, -2.307114, 1.691539]`** (`a ∈ [114.58, 387.58]`, `b ∈ [172.88, 194.46]`; `Val NLL: 0.861899 → 0.813110`, `Binned-RMSE: 0.0695 → 0.0561`, `-19.3%`).
  - Bedraad in `src/human.rs`, `src/search.rs`, `src/uci.rs` en `src/bin/shamata_lichess.rs` inclusief `17..=78` sweep unit tests (`87/87` groen, exact `1,966,376` nodes).
- **Fase 4.2 (`[L14]` `400g` `HumanGM` Blitz-Validatie):**
  - `HumanMode=true` (`Balanced`) vs `Objective` (`5+0.05`, `4C`, `Hash=16`): **`-13.03 ± 26.46 Elo`** (`+119 =147 -134`, `48.12%`, `LOS 16.64%`, `Ptnml [19,54,67,43,17]`) — nul regressie/collapse op `gen13_v2`.
- **Fase 4.3 (`SHAMATA_JSON 2.0` Additieve Uitbreiding):**
  - `seldepth: u8` en `time_ms: u64` toegevoegd aan `SearchResult` (`src/search.rs`); top-level `seldepth`, `nps`, `time_ms` en per-kandidaat `tension_cp` strikt additief toegevoegd aan `format_shamata_json_with_net` (`src/human.rs`, `87/87` tests groen, `0` warnings).

### Fase 5 — `0.3.0` GA Release-Prep, L3 Bug-Hunter Audit & Standalone Validaties (**Klaar voor goedkeuring**)
- **`shamata-bug-hunter` L3 Audit (CONDITIONAL GO → opgelost):**
  - **`P1` gefixt (`src/board.rs`):** `Board::from_fen` valideert nu `rank == 0` en exact 1 koning per kleur vóór `SHNN` v2 `KING_BUCKET_TABLE`-indexering (+ regressietest `from_fen_rejects_missing_or_duplicate_kings_and_bad_ranks`).
  - **`P2` quick-fixes:** `pool.clear()` op `EvalFile` hot-swap (`src/uci.rs`) en control-char escaping in `escape_json_str` (`src/human.rs`).
  - **Kritieke CI-fix:** `!nets/gen13_v2.nnue` toegevoegd aan `.gitignore`.
  - `.agents/skills/bug-hunter/hunt-memory.json` (`L3` op 6 domeinen) en `HUNT_PLAYBOOK.md` (Regel 12) bijgewerkt.
- **Versiebump & Kwaliteitspoorten (`0.3.0`):**
  - `Cargo.toml`, `CITATION.cff`, `tools/dev.ps1`, `README.md`, `CHANGELOG.md`, `Docs/CONCEPT.md`, `Docs/ROADMAP.md` en `Docs/PM_LESSONS.md` (`[L22]`) gesynct.
  - `tools/dev.ps1 -Action audit` + `--features lichess`: **`0` warnings, `88/88` tests** (`67` lib + `13` lichess + `4` datagen + `3` export + `1` train_nnue); `--features scalar-nnue`: **`67/67` groen**.
  - Schone idle `bench 9 1`: **`1,966,376` nodes** bit-identiek tussen **`AVX2` (`1,126 ms`, `1,746,337 nps`, `1.26×`)** en **`scalar-nnue` (`1,417 ms`, `1,387,703 nps`)**.
  - Release-binaries & `release/SHA256SUMS.txt`: `shamata-0.3.0.exe` (`38bf9244…`), `shamata_lichess-0.3.0.exe` (`2b3d745a…`).
- **Standalone GA-Matches (`TelemetryLog=<empty>`):**
  - **`0.3.0-4T vs 1T` (`40g @ 3+0.03`, `Hash=64`, `2C`):** **`+240.82 ± 111.15 Elo`** (`+27 =10 -3`, **`80.00%`, `LOS 100.00%`**).
  - **`0.3.0 vs shamata-0.20.0.exe` HCE (`200g @ 2+0.02`, `4C`):** **`+126.97 ± 41.89 Elo`** (`+115 =40 -45`, **`67.50%`, `LOS 100.00%`**).
  - **`0.3.0 vs 0.2.1` (`2C` isolatie & LTC blitz):** `4C` post-build OneDrive diag `-17.39 Elo` → schoon `2C` `2+0.02` **`+14.77 ± 25.32 Elo`** (`v2-base` identiek **`+14.77 ± 26.23 Elo`**, gepooled `800g` `LOS ≈ 94.4%`) → **`5+0.05` `Hash=32` `2C` (`200g`): `+27.85 ± 36.64 Elo` (`54.00%`, `LOS 93.35%`)**.

## 0.4.0 — Ring 1: Natuurlijke Sparring, Explainable GM, `SHAMATA_JSON` v2 & Lichess Adaptive Casual (branch `feat/v0.4.0`)
- **Patch 1 (`src/uci.rs`):** `SyzygyPath <empty>`/`""` wist runtime TB (`tb = None`); onderscheid tussen `abort_silent` (`quit`/`position`/`setoption`/`ucinewgame`) en expliciete `stop` (`resolve_post_search_move_fast` / `decide_human_move_fast_stop` zodat GUI `go infinite`/`stop` altijd een finale `live: false` `SHAMATA_JSON` met `< 40 µs` `piece_eval` krijgt).
- **Patch 2 (`src/human.rs`):** `6`-ply clubvloer + verfijnde `elo_depth`, root-only `Eval-Jitter` & `DiscoveryDepth` (`0` lekkage naar `Objective`/GM, mates & captures beschermd), `ultra_scramble`/`tight_scramble` `MultiPV`-throttling, `15%/28%` post-search probe-headroom (`[L23]`), `scramble_skip_probes`, en `2550` softmax anchor.
- **Patch 3 (`src/nnue/{mod,v2}.rs`, `src/main.rs`):** Root-only counterfactual `piece_attribution_v2` (bevroren `output_bucket`, top-8 `piece_eval`), CLI `shamata eval [FEN]`, en `active_simd_tier()`.
- **Patch 4 (`Docs/SHAMATA_JSON_SPEC.md`, `src/human.rs`, `src/uci.rs`, `tools/dev.ps1`, `.github/workflows/ci.yml`):** `schema_version = 2`, `sharpness_tier`/`risk_tier`, 12 `theme`-enums, geïsoleerde `1 MB` TT `probe_null_move_threat` (relatieve swing `res.score + root_score >= 80 || res.score > MATE_THRESHOLD`), `piece_eval`, en `uci` banner `info string Shamata Capabilities schema_version=2 eval_net=... simd=...`.
- **Patch 5 (`src/human.rs`, `src/uci.rs`, `src/bin/shamata_lichess.rs`, `src/bin/export_lichess.rs`, `lichess.toml`):** Single-owner interruptible `HumanPacing` (`default false`, niet in `is_active()`), `adapt_elo_to_human = "casual"` (`-250` offset + provisional fallback), **onvoorwaardelijke harde `Rated`-guard**, Casual GM (`>= 2450`) book/TB behoud, `ActiveGamesState` multi-slot casual (`1` excl. Rated, `1..=4` parallel casual met geïsoleerde TT/pool + race-vrije `(id, rated, Instant)` `pending_accepts`), Windows `share_mode(0)` `BotInstanceLock`, en `export_lichess` `include_casual = false`.
- **Patch 6 & `shamata-bug-hunter` L3 Audit:** `400g` `UCI_Elo` ladder (`71→0` timeouts, `0` crashes, `+294.6 / +230.2 / +130.9 / +34.9 Elo`), `64`-FEN ACPL tension-bucket audit (`1400`: `40.1`, `1800`: `18.0`, `2200`: `5.4`, `2600`: `4.1` ACPL; quiet `15–45 cp` piekt op `31.6%` @ `1800`), en `P0`/`P1`/`P2` fixes (`[L23]`, `[L24]`).

## 0.5.0 — Ring 2: Schaakpsychologie, Stijl-Repertoires & `UCI_Chess960` (branch `feat/v0.5.0`)
- **Patch 1 (`src/human.rs`, `src/uci.rs`, `src/search.rs`, `src/bin/shamata_lichess.rs`):** `DynamicContempt` (`-100..=100`, default `0`, `0` in `Objective`, auto `+15` voor `Attack`, gedeeld via `effective_dynamic_contempt()`), `compute_swindle_bonus_cp` (`-250..=-60 cp`, `22 cp` GM-band + harde remiseguard), Clock-Shark (*"Tijdnood-Haai"* `our >= 30s`, `opp < 20s`), en `ponder_budget` met `Ordering::Release`/`Acquire` + `HumanGM` headroom.
- **Patch 2 (`src/book.rs`):** Stijlgebonden Polyglot-boeken (`probe_book_move_styled` / `select_styled_book_move`, `u64`-safe math, auto-off in Chess960) + `200g` Practical Conversion Gauntlet (`+8.69 ± 33.62 Elo`, `LOS 69.44%`, `0` timeouts/crashes).
- **Patch 3 (`src/board.rs`, `src/movegen.rs`, `src/see.rs`, `src/syzygy.rs`, `src/nnue/{accumulator,v2}.rs`, `src/search.rs`, `src/human.rs`, `src/uci.rs`, `src/bin/shamata_lichess.rs`, `src/bin/datagen.rs`):** Volledige `UCI_Chess960`-ondersteuning (`scharnagl_fen`, Shredder/X-FEN met pre-detectie en dubbele-rechten reject, `apply_castle_pieces`, `DirtyPiece` FRC torenvelden, `K×R` wire format via `move_to_uci`, auto-disable Polyglot/cloud-TB in FRC), bevroren 32-byte `BulletRecord.extra = [halfmove, sharpness, frc_flag]` (`Docs/NNUE_SPEC.md` §8), `1,000` FRC-fuzzpartijen (`Finny==full==scalar`) en `100g` `fastchess -variant fischerandom` (`0` illegale zetten/crashes/timeouts).
- **`shamata-bug-hunter` L3 Audit (`[L25]`):** Alle `4× P1` + `4× P2` + `3× INFO` bevindingen opgelost met regressietests (exact `1,966,376` nodes `bench 9 1` behouden).

## 1.0.0 — Ring 3: CCRL-Volwassenheid, Multi-Arch SIMD, `SHNN v3`, SPSA & Cross-Platform Release Matrix (branch `feat/v1.0.0`)
- **Patch 1 — Multi-Arch SIMD & Hot-Paths (`src/nnue/{simd,v2,mod}.rs`, `src/tt.rs`, `src/attacks.rs`, `src/search.rs`, `src/uci.rs`, `Cargo.toml`):**
  - `SimdTier` (`Scalar`, `Sse41`, `Avx2`, `Avx512`, `Neon`) via `OnceLock`, `TT::prefetch`, `AccumulatorStackV2` SoA-splitsing, batched `FinnyEntry::refresh_xor`, flat `Box<MagicTables>` en `MoveOverhead` (`default 30 ms`, `0..=5000`, sudden-death `min_floor = usable.clamp(2, 15)`). Median-of-3 `bench 9 1` op `gen13_v2`: `1,808,993`–`1,878,105 nps` (`+6.9%` vs `0.5.0`, exact `1,966,376` nodes).
- **Patch 2 — `SHNN v3` Runtime, Transposed `NNZ_LUT` AVX2 Kernel & `60.08M` Pure-RL Streaming Trainer (`src/nnue/{v3,network,mod}.rs`, `tools/train_gpu.py`, `Docs/NNUE_SPEC.md` §9):**
  - `SHNN v3` (`14,282,128 B`, `L2(768→16→1)` + root-only `WDL(3)`/`Sharpness(1)` heads), load-time getransponeerd `AlignedL2WeightsT` (`[8][192][64]`) + branchless `NNZ_LUT` + paired-`i16` `4×` unrolled `forward_v3_avx2` (`1,431k → 1,603k nps` `smoke_v3`, `1,632k nps` `gen14_v3`).
  - `gen14_frc_s1.bin` (`25,000` games → `1,713,171` verse `0.5.0` pure-RL records, `28.1%` FRC, `772 pos/s`) → **`60,081,079` unieke pure-RL posities**. Two-stage training (`--freeze-base` `val_loss=0.001330, brier=0.58240`; Stage 2 `0.001369/0.001362` → Stage 1 behouden). `fastchess` promotie-gate: **`-61.43 ± 27.71 Elo` std (`400g`)** en **`-56.07 ± 57.08 Elo` FRC (`100g`)** → `nets/gen13_v2.nnue` blijft `<embedded>` (`[L26]`).
- **Patch 3 — Zero-Cost Opt-In `spsa` Feature, `tools/spsa_tune.py` & Human Feature-Freeze (`src/search.rs`, `src/uci.rs`):**
  - `30`-iter SPSA (`960g @ 1+0.01`, disjuncte `spsa_train.epd`) → `RFP 55/21, Razor 178, Futility 90, ProbCut 171, LMR 58/254/839` (`bench 9 1`: **`1,656,929` nodes**, `-15.7%`).
  - Out-of-sample triple sweep (`spsa_oos.epd`, `0%` overlap): **`200g` `2+0.02` `+31.35 ± 37.50 Elo` (`LOS 95.10%`)**, **`100g` `10+0.1` `+6.95 ± 50.39 Elo`**, **`16g` `60+0.6` `+65.92 ± 116.56 Elo` (`LOS 88.15%`)** → alle 8 constanten behouden (`[L27]`).
  - Human Feature-Freeze (`200g @ 5+0.05` `HumanGM` vs `Objective`): `-8.69 ± 36.97 Elo` (`LOS 32.19%`, `0` timeouts/crashes/illegal).
- **Patch 4 — Multi-OS Matrix, SBOM/Provenance, `40`-Zet Precheck & `shamata-bug-hunter` L3 Audit:**
  - `Cargo.toml` (`1.0.0`, `GPL-3.0-only`, repo/homepage/keywords/categories), `CITATION.cff`, `deny.toml` v2, `.gitattributes`, `nets/LICENSE-NNUE.md`, `nets/gen13_v2.nnue.{sha256,manifest.json}`, `tools/verify_or_fetch_net.{ps1,sh}`, `Docs/ORIGINALITY.md`, `docs/index.html`, 8-target `.github/workflows/{ci,release}.yml` (SPDX SBOM, provenance, bewaakte `repository_dispatch`).
  - Alle `13` L3-auditbevindingen + debug-test `i8` overflow gefixt (`[L28]`); `tools/dev.ps1 -Action audit` groen (`0` warnings, `95/95` debug tests).
  - Repeating `40`-zet precheck vs `0.5.0`: `40g` std `tc=40/15` **`+98.07 ± 79.77 Elo` (`LOS 99.53%`)**, `20g` FRC `tc=40/15` **`+126.97 ± 85.04 Elo` (`LOS 99.95%`)**, `0` forfeits/illegal/crashes.


## 2026-12-30 — `v1.1.0` Search Wave 5 Afgerond, Hardening & `gen15_v2` Datagen Gestart
- **Search Wave 5 (atomisch op bevroren `gen13_v2.nnue`, `2+0.02`, `4C`, `Hash=32`):**
  - `Wave 5a` (per-move `Box<pv_table>`, `MAX_PLY=128`): **`-18.55 ± 19.95 Elo`** (`LOS 3.38%`, `600g`) → **Reverted** (32 KB heap-alloc/zet).
  - **`Wave 5b` (4-stage `MovePicker`):** **`+15.06 ± 21.11 Elo`** (`LOS 91.96%`, `+3.1%` NPS, `600g`) → **Kept**.
  - **`Wave 5c` (`tt_pv` bit 56 in `TtSlot`):** **`+5.21 ± 19.38 Elo`** (`LOS 70.12%`, `600g`, `600/600 normal`) → **Kept**.
  - `Wave 5d` (`ContHist c6`): **`-9.27 ± 20.88 Elo`** (`LOS 19.18%`, `600g`) → **Reverted**.
  - **`Wave 5e` (zero-alloc `MAX_PLY=96, MAX_DEPTH=90, PV_WIDTH=64` in `SearchMemory`):** **`+6.08 ± 24.88 Elo`** (`LOS 68.44%`, **`+2.2%` NPS**, exact `1,565,385` nodes, `400g`, `400/400 normal`) → **Kept**.
- **Hardening:** Regressietest `nbnwom9j_m28_and_no_spurious_d1_0ms_mate` (`src/search.rs`), `allow_resign_vs_bots = true` (TB-safe) + `max_rating_diff = 300` (`src/bin/shamata_lichess.rs`, `lichess.toml`), en `--max-score` + `piece_count > 5` eindspel-adjudicatie (`src/bin/datagen.rs`). `dev.ps1 -Action audit`: `103/103` tests groen + `16/16` `shamata_lichess` groen (`0` warnings).
- **LLVM-PGO (`x86-64-v3`):** `baselines/shamata-1.1.0-w5-pgo.exe` = **`2,059,717 nps` mediaan** (piek `2,092,760 nps`, exact `1,565,385` nodes, `+18.7%` vs `1.0.0`). `C:\ShamataData\gen15\bin\datagen-1.1.0-w5-pgo.exe` rooktest geslaagd (`1,143` posities in `12.0s`, `36,576 B`).
- **Nachtelijke `gen15_v2` Datagen gestart:** `C:\ShamataData\gen15\run_gen15.ps1` (5 shards × `150,000` games, `12k` nodes, `5T`, `--hash 2`, `random_plies=4`, `10%` FRC, `max_score=1200`).

## 2027-01-01 — `v1.1.0` Afgerond: `gen15` Archief, `SPSA-v2`, E2/CEDR Validatie & Product Hub Viewer
- **`gen15` Datagen & Training Gate (Fase C):** `41,272,238` zuivere RL-posities (`1.230 GiB`, `mod32 == 0`, `|s|<1200`, `12.50%` FRC, `1.97%` `hm>=24`, `0` corrupt) afgerond in `29h17m33s`. GPU-training (`tools/train_gpu.py` uitgebreid met WSD LR, SWA en `wdl 0.00→0.05` annealing) op `81.08M` replay (`gen13 + gen14_frc + gen15`) gaf `gen15_v2_alt` (SWA 3ep) `+8.69` (`20k` nodes), **`+13.03 ± 25.32 Elo` (`400g` STC `2+0.02`, `LOS 84.41%`)**, maar **`-5.21 ± 30.33 Elo` (`200g` LTC `10+0.1`, `LOS 36.78%`)**. Poort terecht op `FAIL` gezet (`[L32]`) → **`nets/gen13_v2.nnue` (`58.37M`) blijft `<embedded>`**; `gen15` gearchiveerd voor optionele `v1.2.0` (`SHNN v2p HL=1024`).
- **`SPSA-v2`, `HumanGM` & `4T` SMP (Fase D):** Disjuncte boeken `spsa_train.epd` / `spsa_oos.epd` (`0` overlap). `--features spsa` uitgebreid naar 20 zero-cost params; `50`-iter `SPSA-v2` (`1,600g`) behaalde `-13.0%` nodes maar slechts `+2.61 ± 25.00 Elo` OOS (`LOS 58.11% < 65%`) → alle 20 defaults schoon gerevert naar `w5e`/`SPSA-v1`. `HumanGM` vs `Objective` (`200g @ 5+0.05`): `-22.62 ± 32.41 Elo` (`0` collapse); `4T vs 1T` (`40g @ 3+0.03`): **`+190.85 ± 65.54 Elo` (`75.00%`, `LOS 100.00%`)**.
- **Lokale `1.1.0` Release-Bundel & E2/CEDR Validatie (Fase E):**
  - Versie gebumpt naar `1.1.0` (`Cargo.toml`, `CITATION.cff`); `release/shamata-1.1.0.exe` (`5e77f547…`) en `release/shamata_lichess-1.1.0.exe` (`7f48b2ef…`) gebouwd + `SHA256SUMS.txt` bijgewerkt.
  - `bench 9 1`: exact **`1,565,385` nodes @ `2,121,117 nps` median** (`[1,981,500 / 2,121,117 / 2,147,304]`, **`+22.3%` vs `1.0.0-base`**, **`1.39×`** vs `scalar-nnue` `1,527,204 nps`); `bench 11 4`: **`7,283,973 nps` (`+84.6%`)**.
  - `E2` per-side PGN-audit (`ply_mismatches=0`): **`E2.1`** `200g 2+0.02` **`+50.74 ± 34.65 Elo` (`LOS 99.83%`, `200/200 normal`)**, **`E2.2`** `40g 40/15` **`+52.51 ± 71.14 Elo` (`40/40 normal`)**, **`E2.3`** `2g 40/240` `1-1` (`2/2 normal`); **`0` `d=1 +M(>=2)` uit `Shamata-1.1.0`** (alle `292` kwamen uit `v1.0.0`).
  - **24g CEDR-tempo vs `Berserk 4.5.1` (`3339` CCRL ref, `3'+3"`, `1T`, `Hash=256`, `Ponder=false`, `openings.epd`, no TB, `2h44m19s`):** **`8.0 / 24` (`33.33%`, `+5 =6 -13`, `-120.41 ± 70.21 Elo`, `24/24 normal`, `0` forfeits/illegal/crashes)**. Non-mate dieptegat **`-5.97 ply`** (`21.66 vs 27.63`) / zet `45+` **`-5.96 ply`** (`22.80 vs 28.76`).
- **`/vergadering` (`11/11` Engine-specialisten) & Product Hub Viewer:** Vastgelegd in `Docs/MEETINGS/2027-01-01_v110-profilering-highlights-viewer.md`, geborgd in `Docs/ROADMAP.md`, `Docs/CONCEPT.md` en `Docs/PM_LESSONS.md` (`[L33]`, `[L34]`), en uitgevoerd op `README.md`, `Docs/index.html`, `Docs/viewer.js`, `Docs/games/*.pgn` en `.github/workflows/pages.yml` (`NO` `git commit`/`tag`/`push`, `NO` GUI-edits).
