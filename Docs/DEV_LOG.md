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
