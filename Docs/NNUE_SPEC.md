# Shamata NNUE — Architectuur & Binair Formaat (v1 Specificatie)

> **Status:** Vastgelegd voor Fase 1 (`ARCH_ID = 1`).  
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
