# Shamata NNUE — Architectuur & Binair Formaat (v1 Specificatie)

> **Status:** Actief voor `0.3.0` (`ARCH_ID = 2` `SHNN` v2, `<embedded>` = `nets/gen13_v2.nnue`, `"gen13-v2-58m"`, `14,181,968` B; `SHNN` v1 `ARCH_ID = 1` blijft volledig backwards-compatible via `EvalFile`).  
> Dit document vormt het bindende contract tussen de netwerktrainer (`bullet` / export-tooling) en de Rust-inferentie in `src/nnue/`. Gewichten, feature-indexering, kwantisatie en SIMD-afronding moeten bit-identiek overeenkomen.

---

## 1. Netwerkarchitectuur (`ARCH_ID = 1`)

Voor Fase 1 en de eerste volledige datagen/trainings-cyclus in Fase 2 kiezen we bewust voor een bewezen, cache-vriendelijke **Dual-Perspective Chess768 SCReLU** architectuur:

```text
Input (768 sparse binary features per perspectief: White & Black)
   │
   ▼  Feature Transformer (gedeelde gewichten 768 × 512 + bias 512, i16)
Accumulatoren: White [i16; 512] & Black [i16; 512]   (64-byte aligned op Searcher ply-stack)
   │
   ▼  Perspectief-selectie op evaluatiemoment: [STM (512), NTM (512)] → 1024
   ▼  SCReLU activatie: clamp(x, 0, QA)²
   │
   ▼  Output Layer (1024 × 1 gewichten in [-127, 127] + 1 bias, i16)
Scalar output → centipawns vanuit Side-To-Move (STM)
```

### Waarom `(768 -> 512)x2 -> 1` met `SCReLU` als v1?
- **Maximale Elo-ROI & trainingssnelheid:** Traint 5–8× sneller en stabieler op vroege self-play data dan `HalfKAv2` king-buckets (geen bucket-starvation), vereist nog geen Finny-tables en past met ~771 KB volledig in L2-cache.
- **Direct `bullet`-compatibel:** Komt 1-op-1 overeen met `Chess768` + `SCReLU` in `bullet`.
- **Toekomstvast:** De 64-byte header bevat `arch_id`, `input_features`, `hl_size` en `output_buckets`, zodat king-buckets (`HalfKAv2`, `arch_id = 2`) en materiaal-output-buckets later zonder breuk toegevoegd kunnen worden.

---

## 2. Feature-indexering (`Chess768`)

Stuk- en veldnummering volgen exact `src/types.rs` en `src/board.rs`:
- **Veld (`sq`):** `0..64` met `A1 = 0, B1 = 1, ..., H1 = 7, ..., A8 = 56, ..., H8 = 63` (`rank * 8 + file`).
- **Stuktype (`piece`):** `Pawn = 0, Knight = 1, Bishop = 2, Rook = 3, Queen = 4, King = 5`.
- **Kleur (`color`):** `White = 0, Black = 1`.

Voor een stuk `(piece_color, piece_type, sq)` en perspectief `perspective ∈ {White (0), Black (1)}`:
- `rel_color = piece_color ^ perspective` (`0` = eigen stuk, `1` = vijandelijk stuk)
- `rel_sq = sq ^ (56 * perspective)` (White: `sq`, Black: verticaal gespiegeld `sq ^ 56`)
- **`feature_idx = 384 * rel_color + 64 * piece_type + rel_sq`** (`0..768`)

> **Null-move invariant:** De twee accumulatoren worden altijd opgeslagen op vaste kleur-index `[Color::White (0), Color::Black (1)]`. Een null-move verandert daardoor **nul** features in beide accumulatoren; alleen de volgorde `(stm, ntm)` bij de output-laag draait om.

---

## 3. Kwantisatie, Overflow-garantie & Schaling

| Constante | Waarde | Type | Betekenis |
|-----------|--------|------|-----------|
| `HL` | `512` | `usize` | Aantal neuronen per perspectief (`2 * HL = 1024` totaal) |
| `QA` | `255` | `i16` | Feature-transformer schaal & clamp-bovengrens `[0, 255]` |
| `QB` | `64` | `i16` | Output-laag gewichtsschaal |
| `OUT_WEIGHT_MAX` | `127` | `i16` | Harde trainings-clip op gekwantiseerde output-gewichten `[-127, 127]` (float clip `[-1.98, +1.98]`) |
| `EVAL_SCALE` | `400` | `i32` | Omrekenfactor van netwerk-logit naar centipawns |

### Kwantisatie vanuit float-gewichten (Trainer → `.nnue`)
1. `ft_weight_q = round(ft_weight_f * 255.0)` → `i16`
2. `ft_bias_q   = round(ft_bias_f   * 255.0)` → `i16`
3. `out_weight_q = clamp(round(out_weight_f * 64.0), -127, 127)` → `i16`
4. `out_bias_q   = round(out_bias_f * (255.0 * 64.0))` → `i16` (schaal `QA * QB = 16320`)

### Bit-identieke Inferentie & AVX2 `madd` Overflow-bewijs
Omdat `255² = 65025` niet in signed `i16` (`max 32767`) past, gebruiken we de **gekoppelde `(x * w) * x` volgorde**:
1. Clamp accumulator: `x = clamp(acc[i], 0, 255)` (`0 <= x <= 255`).
2. Vermenigvuldig eerst met gekwantiseerd output-gewicht `w ∈ [-127, 127]` in `i16`:
   - `xw = x * w` (`_mm256_mullo_epi16(x, w)`).
   - Omdat `255 * 127 = 32385 <= 32767` en `255 * (-127) = -32385 >= -32768`, treedt **nooit** `i16`-overflow op.
3. Widening multiply-add naar `i32`:
   - `_mm256_madd_epi16(xw, x)` berekent paarsgewijs `xw[2k]*x[2k] + xw[2k+1]*x[2k+1]` in `i32`.
   - Maximale waarde per paar: `2 * 32385 * 255 = 16_516_350`.
   - Over alle `1024` neuronen telt elk van de 8 `i32`-lanes in een AVX2 `ymm`-accumulator exact `1024 / 16 = 64` paren op: `64 * 16_516_350 = 1_057_046_400 < i32::MAX (2_147_483_647)`. Zelfs bij een synthetisch extreem netwerk kan geen enkele SIMD-lane overflowen.
4. Horizontale reductie van de 8 `i32`-lanes gebeurt in `i64` (`dot_sum: i64`), identiek aan de scalaire referentie.
5. Eindschaling naar centipawns (integer deling richting nul, standaard Rust `/`):
   ```rust
   let unsquared: i64 = (dot_sum / (QA as i64)) + (output_bias as i64);
   let eval_cp: i32 = ((unsquared * (EVAL_SCALE as i64)) / ((QA as i64) * (QB as i64))) as i32;
   ```
   *(Noot: eventuele clamp naar `[-MATE_IN_MAX_PLY + 1, MATE_IN_MAX_PLY - 1]` gebeurt op de grens met `search.rs` zodat NNUE-scores nooit met matscores botsen.)*

---

## 4. Incrementele Accumulator (`Searcher` Ply-Stack + Lazy `DirtyPiece`)

### Harde Architectuurregels
1. **Geen NNUE-state in `Board`:** `Board::clone()`, `perft` en illegale pseudo-legale zetten raken nooit NNUE-geheugen aan.
2. **64-byte alignment:** Zowel `Accumulator` als `FeatureWeights` gebruiken `#[repr(C, align(64))]` voor optimale AVX2 (`32B`) en AVX-512 (`64B`) vector-loads/stores.
3. **Lazy evaluatie via `DirtyPiece`:**
   - Bij `push_move(ply)` in `Searcher` wordt alleen een compacte `DirtyPiece` op `stack[ply + 1]` gezet en `computed = false` gemarkeerd (0 SIMD-werk bij TT-cutoffs of zetten die falen op `make_move`).
   - Pas wanneer `evaluate()` op `curr_ply` wordt aangeroepen, zoekt `AccumulatorStack` achterwaarts naar de dichtstbijzijnde voorouder `anc_ply <= curr_ply` met `computed == true`, en werkt `anc_ply -> ... -> curr_ply` stap voor stap bij met gefuseerde kernels:
     - `DirtyPiece::None` (null-move): kopieer `vals` (of hergebruik direct).
     - `DirtyPiece::Add1Sub1` (quiet move, dubbele pionzet, quiet promotie): `child = parent + W[add1] - W[sub1]`.
     - `DirtyPiece::Add1Sub2` (slagzet, EP-slag, slag-promotie): `child = parent + W[add1] - W[sub1] - W[sub2]`.
     - `DirtyPiece::Add2Sub2` (korte en lange rokade): `child = parent + W[add1] + W[add2] - W[sub1] - W[sub2]`.

---

## 5. Binair `.nnue` Bestandsformaat (`SHNN` v1)

De header is exact **64 bytes** groot zodat de daaropvolgende weight-payload in een 64-byte aligned `include_bytes!`-buffer direct op een 64-byte grens start. Alle numerieke velden zijn **Little-Endian (LE)**.

### Header (64 bytes)
| Offset | Grootte | Type | Verplichte v1-waarde | Beschrijving |
|--------|---------|------|----------------------|--------------|
| `0` | `4 B` | `[u8; 4]` | `*b"SHNN"` | Magic bytes |
| `4` | `4 B` | `u32` | `1` | Formaatversie |
| `8` | `4 B` | `u32` | `1` | `arch_id` (`1` = `(768 -> HL)x2 -> 1` SCReLU) |
| `12` | `4 B` | `u32` | `768` | `input_features` |
| `16` | `4 B` | `u32` | `512` | `hl_size` (`HL`) |
| `20` | `4 B` | `u32` | `1` | `output_buckets` |
| `24` | `2 B` | `u16` | `255` | `QA` |
| `26` | `2 B` | `u16` | `64` | `QB` |
| `28` | `4 B` | `u32` | `400` | `EVAL_SCALE` |
| `32` | `32 B` | `[u8; 32]` | UTF-8 / `0`-padded | Netwerknaam / hash-metadata (bijv. `"shamata-bootstrap-v1"`) |

### Payload (vanaf offset `64`, exact `789_506` bytes voor `HL = 512`)
Volgorde komt exact overeen met `bullet` gekwantiseerde `i16`-dumps:
1. **`feature_weights`:** `[i16; 768 * 512]` (`786_432 B`) — row-major per feature `f ∈ 0..768`, rij `[i16; 512]`.
2. **`feature_biases`:** `[i16; 512]` (`1_024 B`).
3. **`output_weights`:** `[i16; 1024]` (`2_048 B`) — `[0..512]` voor STM, `[512..1024]` voor NTM; elke waarde verplicht in `[-127, 127]`.
4. **`output_bias`:** `i16` (`2 B`).

**Totale bestandsgrootte (`ARCH_ID = 1, HL = 512`):** `64 + 789_506 = 789_570` bytes.  
De loader valideert bij inladen van `EvalFile` (en bij startup voor het embedded net) magic, versie, parameters, exacte bestandsgrootte én dat alle `output_weights` binnen `[-127, 127]` liggen.

---

## 6. Verificatie-eisen (Exit-criteria Fase 1)
1. **Incrementele exactheid:** `incremental_eval == full_recompute_eval` bit-identiek over `startpos`, `kiwipete`, alle 32 `bench`-FENs en >= 200 random/perft-partijen inclusief korte/lange rokade, en-passant, onderpromoties, slagpromoties en null-moves.
2. **SIMD-exactheid:** `avx2_eval == scalar_eval` bit-identiek over zowel realistische posities als synthetische randgevallen (alle neuronen `0`, alle neuronen `255`, maximale `±127` output-gewichten).
3. **Loader-veiligheid:** Corrupte headers, verkeerde lengtes of out-of-range `output_weights` (`< -127` of `> 127`) geven een nette `Err` zonder panic of UB, met veilige fallback op het embedded netwerk.
4. **Zero-bloat benchmark:** Volledige `./tools/dev.ps1 -Action audit` groen (0 warnings) en zowel scalar als AVX2 `bench 9 1` NPS vastgelegd in `Docs/BENCHMARKS.md`.

---

## 7. `SHNN` v2 Contract (`ARCH_ID = 2`: `HalfKAv2-hm`, `HL = 768`, `8` Output-Buckets)

> **Status:** Vastgelegd voor Fase 5B (`[L07]`). Compatibel naast `SHNN` v1 (`ARCH_ID = 1`), zodat bestaande v1-netwerken en `nets/bootstrap.nnue` ongewijzigd blijven werken.

### 7.1 Architectuuroverzicht
- **Formaatversie:** `2` (`u32`, LE) met `arch_id = 2`
- **King-buckets (`KING_BUCKETS = 12`, horizontaal gespiegeld):**
  - Als de eigen koning op lijnen `E..H` (`file >= 4`) staat, worden alle velden horizontaal gespiegeld (`sq ^= 7`).
  - Gespiegelde `32`-velds bucket-tabel (eigen koning op lijnen `A..D`):
    ```text
    Rank 1: [ 0,  1,  2,  3]
    Rank 2: [ 4,  5,  6,  7]
    Rank 3: [ 8,  8,  9,  9]
    Rank 4: [ 8,  8,  9,  9]
    Rank 5: [10, 10, 11, 11]
    Rank 6: [10, 10, 11, 11]
    Rank 7: [10, 10, 11, 11]
    Rank 8: [10, 10, 11, 11]
    ```
  - **Totaal features per perspectief:** `12 * 768 = 9_216`.
  - **Feature-index:** `bucket * 768 + 384 * rel_color + 64 * piece_type + rel_sq`, waarbij `rel_sq = (sq ^ (56 * perspective)) ^ (if mirror { 7 } else { 0 })`.
  - **Trainingsfactorizer:** Tijdens GPU-training wordt een gedeelde virtuele `Chess768`-laag meegetraind en bij export **direct gefuseerd** in de `12 * 768` bucket-gewichten (nul runtime-kosten).
- **Hidden Layer:** `HL = 768` per perspectief (`2 * HL = 1_536` totaal na `[STM, NTM]`-concatenatie).
- **Output-Buckets (`OUTPUT_BUCKETS = 8`):**
  - Geselecteerd op totaal aantal stukken (`popcnt = board.occupied().count_ones()`):
    ```rust
    let bucket = ((popcnt.saturating_sub(2)) / 4).min(OUTPUT_BUCKETS - 1);
    ```
  - `2..=5 → 0`, `6..=9 → 1`, `10..=13 → 2`, `14..=17 → 3`, `18..=21 → 4`, `22..=25 → 5`, `26..=29 → 6`, `30..=32 → 7`.

### 7.2 `AVX2` Overflow-bewijs voor `HL = 768` (`2 * HL = 1_536`)
Met `QA = 255`, `QB = 64` en `OUT_WEIGHT_MAX = 127`:
1. `_mm256_mullo_epi16(x, w)`: max `255 * 127 = 32_385 <= 32_767` (geen `i16`-overflow).
2. `_mm256_madd_epi16(xw, x)`: max per paar `2 * 32_385 * 255 = 16_516_350`.
3. Over `1_536` neuronen telt elke `i32`-lane in een `ymm`-accumulator exact `1_536 / 16 = 96` paren op:
   - `96 * 16_516_350 = 1_585_569_600 < i32::MAX (2_147_483_647)`.
   - **Bewezen overflow-vrij** onder alle mogelijke `x ∈ [0, 255]` en `w ∈ [-127, 127]`.

### 7.3 Finny-Tables (Strikt in `SearchMemory`)
- **Nooit in `Board`.** Elke `SearchMemory` bezit een per-perspectief cache `[FinnyEntry; KING_BUCKETS * 2]` geïndexeerd door `(bucket, mirror)`.
- Elke `FinnyEntry` bevat:
  - `vals: [i16; HL]` (64-byte aligned laatst-berekende accumulator)
  - `by_color: [u64; 2]` en `by_piece: [u64; 6]` (snapshot van de bordstand bij laatste update)
- Bij een koning-bucket- of spiegelwissel wordt via `XOR` op de bitboards alleen het **verschil** tussen snapshot en huidig bord toegevoegd/afgetrokken (gemiddeld 2–6 stukken i.p.v. 28–32).
- **Verificatie-invarianten:** `incremental_finny == full_recompute` en `avx2 == scalar` bit-identiek over speciale FENs en random games.

### 7.4 Binair Formaat (`SHNN` v2, exact `14_181_968` bytes)
| Offset | Grootte | Type | Verplichte v2-waarde | Beschrijving |
|--------|---------|------|----------------------|--------------|
| `0` | `4 B` | `[u8; 4]` | `*b"SHNN"` | Magic bytes |
| `4` | `4 B` | `u32` | `2` | Formaatversie |
| `8` | `4 B` | `u32` | `2` | `arch_id` (`2` = `HalfKAv2-hm`) |
| `12` | `4 B` | `u32` | `9216` | `input_features` (`12 * 768`) |
| `16` | `4 B` | `u32` | `768` | `hl_size` |
| `20` | `4 B` | `u32` | `8` | `output_buckets` |
| `24` | `2 B` | `u16` | `255` | `QA` |
| `26` | `2 B` | `u16` | `64` | `QB` |
| `28` | `4 B` | `u32` | `400` | `EVAL_SCALE` |
| `32` | `32 B` | `[u8; 32]` | UTF-8 / `0`-padded | Netwerknaam |

Payload (LE `i16`, vanaf offset `64`):
1. `feature_weights`: `[i16; 9216 * 768]` (`14_155_776 B`)
2. `feature_biases`: `[i16; 768]` (`1_536 B`)
3. `output_weights`: `[i16; 8 * 1536]` (`24_576 B`) — per bucket `[stm (768), ntm (768)]`, elke waarde in `[-127, 127]`
4. `output_biases`: `[i16; 8]` (`16 B`)

**Exit-criteria Fase 5B:** `bench 9 1 >= 1.90M NPS` op `x86_64 AVX2` én `fastchess` SPRT **H1 Pass** vs `gen11` (`Chess768`).

### 7.5 Root-Only Counterfactual Piece Attribution (`piece_eval`, vanaf `0.4.0`)
- Strikt **root-only** (`0%` search-NPS impact; nooit in `search.rs`).
- Bevriest `output_bucket = output_bucket(board.all_occupied.count_ones())` op de actuele stelling.
- Voor elk niet-koningstuk op het bord wordt de feature-bijdrage vanuit beide perspectieven uit de root-accumulator afgetrokken (`acc - W[feat_w/feat_b]`), gescoord met de bevroren `output_bucket`, en gerapporteerd als `delta_cp = base_cp - without_piece_cp` (STM-perspectief), gesorteerd op `|delta_cp|` aflopend.
- Beschikbaar via CLI `shamata eval [FEN]` en als top-8 `piece_eval`-array in niet-live `SHAMATA_JSON` (`schema_version = 2`).

---

## 8. Bevroren 32-Byte `BulletRecord` Datagen-Contract (vanaf `0.5.0`)
Alle binary training-shards geproduceerd door `datagen` (`src/bin/datagen.rs`) gebruiken een vast 32-byte `#[repr(C)]` `BulletRecord`-formaat dat compatibel is met `bulletformat` / `tools/train_gpu.py`:

| Offset | Grootte | Type | Veld | Betekenis |
|--------|---------|------|------|-----------|
| `0` | `8 B` | `u64` | `occ` | STM-relatieve bezettingsbitboard (`sq ^ flip`) |
| `8` | `16 B` | `[u8; 16]` | `pcs` | 4-bit piece-nibbles `(rel_color << 3) \| piece_type` in oplopende bitvolgorde van `occ` |
| `24` | `2 B` | `i16` | `score` | Zoekscore in centipawns (STM-perspectief) |
| `26` | `1 B` | `u8` | `result` | Spelresultaat voor STM (`0` = verlies, `1` = remise, `2` = winst) |
| `27` | `1 B` | `u8` | `ksq` | STM koningveld (`^ flip`) |
| `28` | `1 B` | `u8` | `opp_ksq` | Tegenstander koningveld (`^ flip`) |
| `29` | `1 B` | `u8` | `extra[0]` | `halfmove` klok (geclampt `0..=255`) |
| `30` | `1 B` | `u8` | `extra[1]` | `sharpness_u8 = (\|score_stm - static_stm\| / 4).clamp(0, 255)` |
| `31` | `1 B` | `u8` | `extra[2]` | `frc_flag` (`0` = standaard schaak, `1` = Chess960 / Fischer Random) |

- **Invariante:** `std::mem::size_of::<BulletRecord>() == 32`. Bestaande v1/v2 `SHNN`-trainers blijven volledig achterwaarts compatibel omdat `extra[0..3]` geen invloed heeft op de 29-byte kernvelden.

---

## 9. `SHNN` v3 (`ARCH_ID = 3`: Residual `L2` + Root-Only `WDL` & `Sharpness` Heads, `v1.0`)
- **Bestandsgrootte:** exact `64 + 14_282_064 = 14_282_128` bytes (`version = 3`, `arch_id = 3`, `input_features = 9216`, `hl_size = 768`, `output_buckets = 8`, `QA = 255`, `QB = 64`, `EVAL_SCALE = 400`).
- **Payload na `SHNN` v2 kern (`14,181,904 B`):**
  1. `l2_weights`: `[i8; 8 * 16 * 768]` (`98,304 B`, elke waarde gevalideerd in `[-64, 64]`).
  2. `l2_biases`: `[i32; 8 * 16]` (`512 B`).
  3. `l2_eval_weights`: `[i16; 8 * 16]` (`256 B`, elke waarde gevalideerd in `[-127, 127]`).
  4. `wdl_weights`: `[i16; 8 * 3 * 16]` (`768 B`) + `wdl_biases`: `[i16; 8 * 3]` (`48 B`).
  5. `sharpness_weights`: `[i16; 8 * 16]` (`256 B`) + `sharpness_biases`: `[i16; 8]` (`16 B`).
- **Search-invariante:** Pairwise-activatie `p[i] = ((clamp(lo, 0, 255) * clamp(hi, 0, 255)) >> 9) as u8` (`0..=127`) geeft bij `maddubs_epi16` maximaal `127 * 64 * 2 = 16,256 <= 32,767` (geen `i16`-saturatie mogelijk). AVX2 gebruikt `_mm256_permute4x64_epi64(..., 0xD8)` zodat `p[0..768]` bit-identiek in volgorde is met `Scalar`/`SSE4.1`/`NEON`.
- **Root-only auxiliary heads:** `wdl_weights` en `sharpness_weights` worden met `stop-gradient` (`act.detach()`) getraind en **nooit** in `search.rs` geëvalueerd.


