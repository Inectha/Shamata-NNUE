# Shamata NNUE Bug Hunter — Geleerde Faalpatronen & Jacht-Playbook

Dit playbook vertaalt bekende schaakengine- en `Shamata-NNUE`-bugs (`Docs/PM_LESSONS.md`) naar **herbruikbare jachtregels**. Voeg elke nieuw gevonden bug-klasse hier toe + een permanente `cargo test`-regressietest.

---

## 1. Windows Stack-Overflow & Grote NNUE-Structs (`[L01]`)
- **Faalpatroon:** Grote arrays (`NnueWeights`, `AccumulatorStack`, `AccumulatorStackV2`, `SearchMemory`) tijdelijk op de stack construeren veroorzaakt stack-overflows in debug/test-threads op Windows.
- **Jachtregel:** Controleer bij elke nieuwe struct > 32 KB dat die direct op de heap wordt gealloceerd (`alloc_zeroed` → `Box`) en nooit via `Default`/stack-literal wordt gekopieerd.

## 2. Incremental / Finny-Table Pariteit (`v1` & `HalfKAv2-hm`)
- **Faalpatroon:** Divergentie tussen incrementele/Finny-updates en full recompute bij zeldzame zetten (koning die `d/e`-lijn spiegeling kruist, rokade, en-passant, onderpromotie, null-move).
- **Jachtregel:** Test elke NNUE-architectuur of `DirtyPiece`-wijziging tegen full recompute op gerichte edge-case FENs én random games — in debug builds via 1-op-64 sampling (`[L02]`).

## 3. `AVX2` vs `scalar-nnue` & `i16`/`i32` Overflow (`[L04]`)
- **Faalpatroon:** Verschil of overflow tussen `AVX2` (`_mm256_mullo_epi16` / `_mm256_madd_epi16`) en scalar `SCReLU` bij extreme gewichten (`QA = 255` → `255^2 = 65025`) of gefuseerde factorizer-sommen (`v2`).
- **Jachtregel:** Vergelijk `cargo test --features scalar-nnue` met de standaard AVX2-build en test corrupte/grenswaarde `.nnue`-files op veilige loader-afwijzing (geen UB/panic).

## 4. Hete-Pad Bloat, Locks & `TelemetryLog` (`[L03]`, `[L05]`, `[L09]`)
- **Faalpatroon:** Per-node/per-move `Box`/`Vec`/`Arc`-allocaties, `RwLock`-contention of disk-I/O verlagen NPS dramatisch of laten parallelle `fastchess`-runs locken in OneDrive.
- **Jachtregel:** Audit alle gewijzigde paden in `search.rs`, `nnue/*`, `human.rs` en `datagen.rs` op nul allocaties en lock-vrijheid; controleer dat `TelemetryLog` standaard `<empty>` blijft.

## 5. Trainer ↔ Runtime Data- & Split-Integriteit (`[L07]`, `[L10]`, `[L12]`)
- **Faalpatroon:** Positiegewijze random train/val-split lekt zusternodes uit dezelfde partij (valse `val_loss`-daling), of `train_gpu.py` en Rust-loader wijken af in header/alignment/clamp.
- **Jachtregel:** Controleer dat validatie altijd blokgewijs (`block_size=2048`) splitst en dat `.nnue` exports rondtrip-compatibel en 64-byte aligned zijn.

## 6. GUI-Contract & Embedded Net Release-Veiligheid (`[L11]`)
- **Faalpatroon:** Oude bootstrap-`.nnue` blijft in `include_bytes!`, of een `SHAMATA_JSON`-wijziging breekt de **Shamata Chess App**.
- **Jachtregel:** Verifieer bij elke release-audit direct `include_bytes!` in `src/nnue/network.rs`, voeg nieuwe `SHAMATA_JSON`-velden alleen *additief* toe, en test `EvalFile`/`BookFile` pad-randgevallen (ontbrekend, corrupt, spaties in pad).

## 7. Adversarial UCI & Concurrency Stress
- **Faalpatroon:** Panics, lege `bestmove`, hangende Lazy SMP workers of vergeten `ponderhit`/`stop` reset.
- **Jachtregel:** Voer stress-sequenties uit met `MultiPV 5` op stellingen met 1 legale zet, `go nodes 1`, `go movetime 1`, snelle `stop`, `Hash` resize (`1` ↔ `256`) en `ucinewgame`.

## 8. Syzygy 50-Zetregel & Cursed-Win DTZ-Contract
- **Faalpatroon:** Root-DTZ (`probe_root_move`) retourneert `±TB_WIN` zonder `halfmove + |dtz| > 100`-check, waardoor een *cursed win* / *blessed loss* als winst i.p.v. remise (`0`) wordt gerapporteerd.
- **Jachtregel:** Controleer altijd dat `probe_root_move` dezelfde 50-zetregel-/remiselogica afdwingt als in-search `probe_wdl` (inclusief regressietest met `halfmove = 95`).

## 9. Publieke Loader-Subfuncties Zelfstandig Bounds-Checken
- **Faalpatroon:** Een `pub` helper zoals `from_bytes_v2` leunt stilzwijgend op header- en lengtechecks van `from_bytes` en panickt bij directe aanroep met korte/corrupte buffers.
- **Jachtregel:** Valideer `len >= HEADER_SIZE`, magic, versie en afmetingen altijd in elke `pub` parserfunctie zelf + negatieve unit test (`&[]`, foute magic).

## 10. `random_plies` Retry-Loop & Terminale Startposities (`datagen.rs`)
- **Faalpatroon:** Een eenmalige `break` op `legal.is_empty()` tijdens `random_plies` her-samplet een bord maar slaat de resterende random plies over (en kan zelfs op een terminale openingsstelling blijven hangen).
- **Jachtregel:** Gebruik een begrensde retry-loop (`sample_playable_start_board`) die zowel `legal.is_empty()` tijdens `random_plies` als terminale/remise eindposities na `random_plies` opnieuw probeert (met veilige `startpos`-fallback) + regressietest met mat/pat-FENs.

## 11. Lazy SMP `SearchPool` Concurrency (`stop` / `ucinewgame` / `Hash` Resize)
- **Faalpatroon:** Snelle asynchrone `stop`-signalen, `pool.clear()`/`tt.clear()` (`ucinewgame`) en `TranspositionTable`-resizes kunnen bij race-conditions worker-deadlocks, vervuilde history/TT-state of illegale root-zetten veroorzaken.
- **Jachtregel:** Draai periodiek een 4T `SearchPool`-stresstest die `stop`, `clear()` en `Hash`-resizes (`1 ↔ 64 MB`) afwisselt, gevolgd door een schone tactische search.

## 12. `Board::from_fen` Koning- & Rank-Validatie bij `HalfKAv2-hm` (`v2+`)
- **Faalpatroon:** Onder `SHNN` v2 roept `AccumulatorStackV2::reset_root` direct `KING_BUCKET_TABLE[king_sq ^ ...]` aan vóór `generate_legal_moves`; een ontbrekende koning geeft `0u64.trailing_zeros() == 64` en abort (`panic = "abort"`).
- **Jachtregel:** Controleer in `Board::from_fen` altijd dat `rank == 0` én `pieces[0][King].count_ones() == 1 && pieces[1][King].count_ones() == 1` + regressietest met koningloze en dubbele-koning FENs.
