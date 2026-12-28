# Shamata NNUE — `SHAMATA_JSON` Open Specification (`schema_version = 2`)

> **Status:** Actief vanaf `v0.4.0` (100% backwards-compatible met `v0.1.0`–`v0.3.0`).
> Deze open specificatie beschrijft het gestandaardiseerde UCI `info string SHAMATA_JSON {…}` contract tussen **Shamata NNUE** en elke compatibele GUI, broadcast-overlay of tool (waaronder **Shamata Chess Studio**).

---

## 1. Transport & Capability Handshake
Elke regel met prefix `info string SHAMATA_JSON ` bevat één volledig, geldig UTF-8 JSON-object (zonder ongeëscapete control chars).

- **`UCI` Capability Handshake:** Bij `uci` (direct vóór `uciok`) emitteert Shamata automatisch:
  - `info string Shamata Capabilities schema_version=2 eval_net=<name> simd=<avx2|scalar>`
  - Elke `SHAMATA_JSON`-payload herhaalt `schema_version` (`integer`, huidig `2`) en `eval_net` (`string`, bijv. `"gen13-v2-58m"`).
  - Externe engines zonder deze banner vallen schoon terug op standaard UCI `info pv`/`score`/`wdl`.

---

## 2. Top-Level Velden

| Veld | Type | Sinds | Beschrijving |
| :--- | :--- | :---: | :--- |
| `schema_version` | `integer` | `0.4.0` | Contractversie (`2` = huidig; oudere parsers negeren onbekende velden) |
| `live` | `boolean` | `0.1.0` | `true` tijdens tussentijdse `go infinite`/`BroadcastJson` updates |
| `depth` | `integer` | `0.1.0` | Voltooide zoekdiepte (`ply`) |
| `seldepth` | `integer` | `0.3.0` | Maximale selectieve zoekdiepte (`ply`) |
| `nodes` | `integer` | `0.1.0` | Totaal aantal bezochte nodes |
| `nps` | `integer` | `0.3.0` | Nodes per seconde (`nodes * 1000 / max(time_ms, 1)`) |
| `time_ms` | `integer` | `0.3.0` | Verstreken zoektijd in ms |
| `sharpness` | `integer (0..100)` | `0.1.0` | Stellingsscherpte |
| `sharpness_label` | `string` | `0.1.0` | Leesbaar label (`"Calm"`, `"Balanced"`, `"Sharp"`, `"Critical / Knife-Edge"`) |
| `sharpness_tier` | `enum` | `0.4.0` | Kleur-/emoji-vrije enum: `"calm" \| "balanced" \| "sharp" \| "critical"` |
| `obj_wdl` | `[int, int, int]` | `0.1.0` | Materiaal-afhankelijke objectieve W/D/L in promille (som = `1000`) |
| `human_wdl` | `[int, int, int]` | `0.1.0` | Praktische menselijke W/D/L in promille (som = `1000`) |
| `engine_move` | `string` (UCI) | `0.1.0` | Objectieve `#1`-zet van de engine |
| `human_move` | `string` (UCI) | `0.1.0` | Praktische `HumanGM`- of sparringskeuze |
| `human_mode` | `boolean` | `0.1.0` | Of `HumanMode` actief is |
| `style` | `string` | `0.1.0` | `"Balanced" \| "Attack" \| "Defense" \| "Practical"` |
| `time_pressure` | `integer (0..100)` | `0.1.0` | Effectieve tijddruk-percentage |
| `limit_strength` | `boolean` | `0.1.0` | Of `UCI_LimitStrength` actief is |
| `elo` | `integer (800..3000)` | `0.1.0` | Doelrating bij `limit_strength = true` |
| `sparring_focus` | `string` | `0.1.0` | `"Normal" \| "TestDefense" \| "TestEndgame" \| "TestTactics"` |
| `eval_net` | `string` | `0.1.0` | Actieve netwerknaam uit `SHNN`-header |
| `tb_hit` | `boolean` | `0.1.0-rc.2` | `true` bij Syzygy TB-treffer |
| `move_budget_ms` | `integer` | `0.1.0-rc.2` | Soft-time budget (`0` bij `depth`/`nodes`/`infinite`) |
| `ponder_hit` | `boolean` | `0.1.0-rc.2` | `true` indien `ponderhit` ontvangen |
| `headline` | `string` | `0.1.0-rc.2` | Eén-regels samenvatting voor overlays / GUI |
| `threat_move` | `string \| null` | `0.4.0` | Sterkste directe dreiging indien null-move probe draaide |
| `piece_eval` | `PieceEvalEntry[]` | `0.4.0` | Top `8` niet-koningstukken met counterfactuele NNUE-bijdrage (`frozen output_bucket`; leeg bij `live: true`) |
| `candidates` | `Candidate[]` | `0.1.0` | Tot `6` geanalyseerde kandidaatzetten |

### `PieceEvalEntry` (`piece_eval[]`)
| Veld | Type | Sinds | Beschrijving |
| :--- | :--- | :---: | :--- |
| `sq` | `string` | `0.4.0` | Veld in UCI-notatie (`"a1".."h8"`) |
| `color` | `enum` | `0.4.0` | `"w"` of `"b"` |
| `piece` | `enum` | `0.4.0` | `"p" \| "n" \| "b" \| "r" \| "q"` |
| `delta_cp` | `integer` | `0.4.0` | `base_cp - without_piece_cp` vanuit STM-perspectief |

---

## 3. `Candidate`-Object (`candidates[]`)

| Veld | Type | Sinds | Beschrijving |
| :--- | :--- | :---: | :--- |
| `move` | `string` (UCI) | `0.1.0` | Kandidaatzet in UCI-notatie |
| `depth` | `integer` | `0.1.0-rc.2` | Zoekdiepte van deze lijn |
| `obj_cp` | `integer` | `0.1.0` | Objectieve evaluatie (centipawns, STM-perspectief) |
| `practical_cp` | `integer` | `0.1.0` | Praktische `HumanGM`-evaluatie |
| `risk` | `integer (0..100)` | `0.1.0` | Samengesteld risico |
| `risk_tier` | `enum` | `0.4.0` | Kleur-/emoji-vrije enum: `"solid" \| "manageable" \| "risky" \| "tightrope"` |
| `fragility` | `integer (0..100)` | `0.1.0` | Eigen koorddanser-kwetsbaarheid |
| `volatility_cp` | `integer` | `0.1.0` | Ply-oscillatie over `d8..=d_max` |
| `depth_jump` | `integer` | `0.1.0` | Diepe score-sprong t.o.v. ondiepe search |
| `own_gap` | `integer` | `0.1.0` | Enige-zet-kloof voor eigen vervolg (`0..600` cp) |
| `opp_gap` | `integer` | `0.1.0` | Enige-zet-druk op tegenstander (`0..600` cp) |
| `tension_cp` | `integer` | `0.3.0` | Tactische spanning `\|qsearch - static_eval\|` (`0..500` cp) |
| `root_nodes` | `integer` | `0.1.0` | Subtree-nodes aan de root voor deze zet |
| `trades_queen` | `boolean` | `0.1.0-rc.2` | Of deze zet dames ruilt |
| `computer_move` | `boolean` | `0.1.0` | `true` bij extreem smal koorddanserpad |
| `theme` | `string` | `0.4.0` | Structureel/tactisch motief (`"king_attack"`, `"queen_trade"`, `"castling"`, `"passed_pawn"`, `"open_file_7th"`, `"outpost"`, `"central_control"`, `"tactical_complication"`, `"material_exchange"`, `"tightrope"`, `"prophylaxis"`, `"positional"`) |
| `pv` | `string[]` | `0.1.0-rc.2` | Tot `8` UCI-zetten van de hoofdvariant |
| `reason` | `string` | `0.1.0` | Korte leesbare uitleg |

---

## 4. Tier-Drempels (Single Source of Truth)
- **`sharpness_tier`:** `0..=24` `"calm"`, `25..=49` `"balanced"`, `50..=74` `"sharp"`, `75..=100` `"critical"`.
- **`risk_tier`:** `0..=24` `"solid"`, `25..=49` `"manageable"`, `50..=74` `"risky"`, `75..=100` `"tightrope"`.

---

## 5. Stabiliteits- & Backwards-Compatibility-Regel
- Nieuwe velden worden **uitsluitend additief** toegevoegd; bestaande velden worden nooit hernoemd of verwijderd binnen dezelfde `schema_version`.
- Verplichte CI-validatie: elke push valideert `SHAMATA_JSON` tegen dit contract in `cargo test` en `ci.yml`.
