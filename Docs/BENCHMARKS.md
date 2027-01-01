# Shamata NNUE — Benchmarks & Snelheidslog

Vaste referentiemetingen voor de canonieke **32-FEN benchmark-suite** (`shamata.exe bench <depth> <threads>`, release build met `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `target-cpu=native`).

## Standaard `bench` (`depth 9`, `1 thread`, 32 FENs)

| Datum | Versie / Patch | Eval-type | Nodes (Signature) | Tijd (ms) | NPS | Opmerking |
|-------|----------------|-----------|-------------------|-----------|-----|-----------|
| 2026-12-17 | `0.1.0-fase0` | Placeholder (materiaal + tempo) | `8382627` | 2951 | 2840605 | Schone kern zonder `PawnTable`/`StyleWeights`, 32-FEN suite |
| 2026-12-17 | `0.1.0-fase1a` | Placeholder (`src/nnue/` + `bootstrap.nnue` geladen, nog niet in `Searcher`) | `8382627` | 2735 | 3064945 | Non-functional voor search: exact gelijke node-signature, 48/48 tests groen |
| 2026-12-17 | `0.1.0-fase1b` | NNUE `bootstrap.nnue` (`(768->512)x2->1` SCReLU, lazy `AccumulatorStack`) | `4952705` | 2120 | 2336181 | Eerste volledige NNUE-search in `Searcher` (`AVX2`), bit-identiek aan scalar (`4952705` nodes) |
| 2026-12-17 | `0.1.0-hka8-bootstrap` | NNUE `HalfKA-8` `bootstrap.nnue` (`(6144->512)x2->1` `SCReLU`) | `4930159` | 2280 | 2162350 | `ARCH_ID = 2` (8 gespiegelde king-buckets), audit 51/51 groen |
| 2026-12-17 | `0.1.0-gen10-hka8` | NNUE `HalfKA-8` `gen10_hka8.nnue` | `3338603` | 1584 | 2107703 | Eerste `HalfKA-8` GPU-net (5.36M posities, zonder factorizer) |
| 2026-12-17 | `0.1.0-gen10-hka8-fact` | NNUE `HalfKA-8` `gen10_hka8_fact.nnue` | `3571789` | 1712 | 2086325 | `HalfKA-8` met gedeelde `Chess768`-factorizer (`3.81M` HCE-data, best epoch 2) |
| 2026-12-17 | `0.1.0-d1-bootstrap` | NNUE `Chess768` `bootstrap.nnue` (`(768->512)x2->1` `SCReLU`) | `4930159` | 2183 | 2258432 | Rollback naar `ARCH_ID = 1` (`Chess768`) + D1 search-tuning, audit 51/51 groen |
| 2026-12-17 | `0.1.0-d1-gen9` | NNUE `Chess768` `gen9_p26.nnue` | `3165408` | 1470 | 2153338 | Bewezen `Chess768`-net na `ARCH_ID = 1` herstel (SPRT H1 Pass vs `0.20.0`) |
| 2026-12-17 | `0.1.0-f3.1-no-qtempo` | NNUE `Chess768` `gen9_p26.nnue` | `3618211` | 1665 | 2173099 | Patch 3.1 (`calm_tempo_damp` verwijderd in `qsearch` + `qsearch_eval` fix, audit `52/52`) |
| 2026-12-18 | `0.1.0-f3.2-corr16k` | NNUE `Chess768` `gen9_p26.nnue` | `3182073` | 1501 | 2119968 | Patch 3.2 (`MultiTableCorrHist16K`: 16K pawn + W/B non-pawn `i16`, `-12.1%` nodes, `-10.9%` ms, SPRT `+9.3 Elo` `LOS 97.4%`) |
| 2026-12-18 | `0.1.0-f3.4-lmr1024` | NNUE `Chess768` `gen9_p26.nnue` | `2910193` | 1389 | 2095171 | Patch 3.4 (`FractionalLmr1024`: `-8.5%` nodes, `-7.5%` ms, SPRT H1 Pass `+24.9 Elo`, `LOS 99.97%`; bootstrap `3694232` nodes @ `2.303M` NPS) |
| 2026-12-18 | `0.1.0-fase4` | NNUE `Chess768` `gen9_p26.nnue` | `2910193` | 1383 | 2104261 | Fase 4 (`SearchMemory`-hergebruik, NNUE WDL-kalibratie, `"eval_net"` in `SHAMATA_JSON`): exact gelijke `Objective` node-signature (`bootstrap` `3694232`), `63/63` tests groen |
| 2026-12-19 | `0.1.0-rc.1-f5c` | NNUE `Chess768` `bootstrap.nnue` | `3694232` | 1779 | 2076577 | Fase 5C (`export_lichess.rs` + additieve `SHAMATA_JSON` 2.0 `tb_hit`/`move_budget_ms`/`ponder_hit`): exact gelijke `bootstrap` node-signature, `54/54` tests groen |
| 2026-12-19 | `0.1.0-rc.1-f5b` | NNUE `Chess768` `gen9_p26.nnue` | `2910193` | 1684 | 1728143 | Lazy SMP check (`bench 11 1`: `9123484` nodes in `5396 ms`, `1690786 nps`); `CalmTempo10` (`2760480`) gerevert na `-4.1 Elo` |
| 2026-12-19 | `0.1.0-rc.2` (R1) | NNUE `Chess768` `gen9_p26.nnue` (`EvalFile`) | `2910193` | 1300 | 2238610 | Schone rustige hertest bevestigt dat `1.728M` NPS in `rc.1-f5b` achtergrondlast was |
| 2026-12-19 | `0.1.0` (R3a) | NNUE `Chess768` **`<embedded>` (`gen9_p26`)** | `2910193` | 1479 | 1967676 | Standalone audit na `<embedded>`-promotie (`55/55` tests + `66/66` lichess, `0` warnings) |
| 2026-12-19 | `0.2.0-m2-v1` | NNUE `SHNN` v1 `<embedded>` (`gen9_p26`) | `2910193` | 1324 | 2198030 | Schone idle meting na `M2` (`enum NnueState`): exacte zero-regressie node-signature |
| 2026-12-19 | `0.2.0-m2-v2` | NNUE `SHNN` v2 `dryrun_v2.nnue` (`HalfKAv2-hm`, `HL=768`, `8` out, lazy Finny) | `7552684` | 3758 | 2009761 | **M2 speed-gate PASS (`>= 1.90M NPS`!)**, `91.4%` van `V1`-NPS (`-8.6%` overhead) |
| 2026-12-19 | `0.2.0-m1-gen11` | NNUE `SHNN` v1 `gen11_c768.nnue` (`20.28M` pure RL) | `2418143` | 1171 | 2065023 | **`-16.9%` nodes** vs `gen9_p26` (`2,910,193`), `+68.6 Elo` (`LOS 99.98%`) |
| 2026-12-19 | `0.2.0-m3-gen12` | NNUE `SHNN` v2 `gen12_v2.nnue` (`20.28M` pure RL) | `2247195` | 1268 | 1772235 | `-22.8%` nodes vs `gen9_p26`, maar overfit (`-115.2 Elo` vs `gen11_c768` → parked per `[L13]`) |
| 2026-12-19 | **`0.2.0` GA** | NNUE `Chess768` **`<embedded>` (`gen11_c768`)** | **`2418143`** | **1151** | **`2100906`** | Standalone GA audit (`69/69` tests incl. `lichess`, `0` warnings, `-16.9%` nodes vs `0.1.0`) |
| 2026-12-20 | **`0.2.1` (M6)** | NNUE `Chess768` **`<embedded>` (`gen11_c768`)** | **`2418143`** | 2102 | 1150401 | M6 audit (`[L09]` WDL + `[L14]` `HumanGM` blitz recovery): exact zero-regressie `Objective` node-signature (meting onder achtergrondlast; `69` base + `12` `lichess` + `62` `scalar-nnue` groen, `0` warnings) |
| 2026-12-26 | **`0.2.1` (idle baseline)** | NNUE `Chess768` **`<embedded>` (`gen11_c768`)** | **`2418143`** | **1082** | **2234882** | Schone idle referentiemeting van `release/shamata-0.2.1.exe` vóór `0.2.2`-patches |
| 2026-12-26 | **`0.2.2` (TT-skip only)** | NNUE `Chess768` **`<embedded>` (`gen11_c768`)** | **`2418143`** | 1144 | 2113761 | Non-functional duplicate-write skip (`src/tt.rs`): exact zero drift; `10T` `bench 11 10` `9.93M → 9.97M nps`, `K1W80oFk_m89` `+3.1%` |
| 2026-12-26 | **`0.2.2` (GA)** | NNUE `Chess768` **`<embedded>` (`gen11_c768`)** | **`2455541`** | **1157** | **2122334** | TT-skip + `qsearch` safety (`+6.95 Elo`) + `pvs` ext cap (`+5.21 Elo`, `IODSb5R3 m61 10T d=7→12`, `seldepth 63→50`); `84/84` tests (`64` lib + `13` lichess + `3` datagen + `3` export + `1` train) groen, `0` warnings |
| 2026-12-27 | `0.3.0-f2-p1-finny` | NNUE `Chess768` `<embedded>` (`gen11_c768`) | `2455541` | 1349 | 1820267 | Patch 4A (`P1` Finny `net_id`-invalidatie): non-functional voor single-net `bench 9 1`, exact `2455541` nodes, `73/73` base tests groen (`0` warnings) |
| 2026-12-27 | **`0.3.0-fase2`** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1966376`** | **1242** | **1583233** | Schone idle meting (`HalfKAv2-hm`, `12` king-buckets, `HL=768`, `8` out-buckets, lazy Finny): **`-19.9%` nodes** vs `gen11_c768` (`2455541`); `bench 11 10` = `25580078` nodes / `3810 ms` (`6713931 nps`); `86/86` tests incl. `lichess` + `65/65` `scalar-nnue` groen (`0` warnings) |
| 2026-12-27 | **`0.3.0-w4-final`** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`) + `damp_rule50`** | **`1966376`** | 1880 | 1045944 | Wave 4 final (`damp_rule50` `halfmove>=24`, max `25%`: **`+10.08 ± 16.44 Elo`**, `LOS 88.55%`, `1000g`): exact `0%` node-bloat op `bench 9 1`; `74/74` base tests groen (`0` warnings; audit-timing na compile) |
| 2026-12-27 | **`0.3.0` (GA)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1966376`** | **1126** | **1746337** | Schone idle GA-meting (`release/shamata-0.3.0.exe`): `damp_rule50` + materiaal-WDL + `SHAMATA_JSON 2.0` + `P1` `Board::from_fen`; **`88/88` tests incl. `lichess` + `67/67` `scalar-nnue` groen (`0` warnings)** |
| 2026-12-28 | **`0.4.0` (GA)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1966376`** | **1138** | **1727922** | `SHAMATA_JSON` v2 + `piece_eval` + `HumanPacing` + `Eval-Jitter`/`DiscoveryDepth` + Lichess Adaptive Casual: bit-identiek aan `scalar-nnue` (`1,462 ms`, `1,344,990 nps`, `1.28×`), **`97/97` tests + `74/74` `scalar-nnue` groen (`0` warnings)** |
| 2026-12-28 | **`0.5.0` (GA)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1966376`** | **1162** | **1692234** | `DynamicContempt` + `Swindle` + Clock-Shark + `BookPersonality` + **`UCI_Chess960`** + `BulletRecord.extra` + L3 audit (`4× P1`, `4× P2`): bit-identiek aan `scalar-nnue` (`1,430 ms`, `1,375,088 nps`, `1.23×`), **`107/107` tests + `82/82` `scalar-nnue` groen (`0` warnings)** |
| 2026-12-28 | **`1.0.0-p1-simd`** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1966376`** | **1087** | **1808993** | Multi-arch SIMD (`SSE4.1`/`AVX2`/`AVX-512BW`/`ARM64 NEON`) + `TT::prefetch` + `AccumulatorStackV2` SoA + batched `Finny::refresh_xor` + flat `MagicTables`: mediaan-van-3 **`+6.9%` NPS**, exact `0` node-drift, `83/83` lib tests groen |
| 2026-12-28 | **`1.0.0-p2-v3-lut`** | NNUE `SHNN` v3 `smoke_v3.nnue` (zero-`L2` test) | **`1966376`** | **1227** | **1602588** | `SHNN v3` (`[8][192][64]` getransponeerd + `NNZ_LUT` + paired-`i16` `4×` unroll): `+12.0%` t.o.v. naïef (`1431k` → `1434k` → `1548k` → **`1603k nps`**; v2 op zelfde run `1878k nps`, `gen14_v3` `1632k nps`), `84/84` lib tests groen |
| 2026-12-28 | **`1.0.0` (GA)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1656929`** | **1189** | **1393548** | SPSA-v1 (`-15.7%` nodes, **`+31.35` STC / `+65.92` `60+0.6` / `+98.07` `40/15` / `+126.97` FRC `40/15`**), mediaan-van-3 `1209 ms` (`1370k`), eerder schoon idle `963 ms` (`1721k nps`); **`bench 11 4` (4T SMP)**: `11077419` nodes / `2807 ms` (`3946355 nps`); **`95/95` tests + `lichess` + `spsa` + `scalar-nnue` groen (`0` warnings)** |
| 2026-12-30 | `1.0.0-base` (idle A/B) | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | `1656929` | 955 | 1735004 | Schone 3× mediaan baseline vóór `v1.0.1`-sprint (`[1038, 931, 955] ms`) |
| 2026-12-30 | `1.0.1-b2` (Bug-Hunt) | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | **`1510837`** | 863 | 1750680 | **`-8.82%` nodes** (`A1+C1+C2+D+B2`, `0` warnings, `100/100` tests) |
| 2026-12-30 | `1.0.1-s1-default` | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | **`1510837`** | 865 | 1746632 | Sprint 1 non-functional (`attacks`/`simd`/`v2` zero-copy, `101/101` tests, exact `0` node-drift) |
| 2026-12-30 | `1.0.1-s1-avx2` (`x86-64-v3`) | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | **`1510837`** | 870 | 1736594 | Compile-time AVX2 fast-path, `[870, 837, 964] ms`, exact `0` node-drift |
| 2026-12-30 | **`1.0.1-rc` (`x86-64-v3` + PGO)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1510837`** | **`765`** | **`1974950`** | **LLVM-PGO (`bench 10 1 + bench 9 1`):** **`+13.7%` NPS** vs `s1-avx2` (`peak 1,998,461 nps`!), **`-19.9%` totale rekentijd** vs `1.0.0-base` (`955→765 ms`), exact `0` node-drift |
| 2026-12-30 | **`1.1.0-w5b-movepicker`** | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | `1525430` | 806 | 1892593 | 4-stage `MovePicker` (`+3.1%` NPS non-PGO, SPRT `+15.06 Elo`, `LOS 91.96%`) |
| 2026-12-30 | **`1.1.0-w5c-ttpv`** | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | `1565385` | 848 | 1845972 | `tt_pv` bit 56 in `TtSlot` (3× interleaved mediaan, SPRT `+5.21 Elo`, `LOS 70.12%`) |
| 2026-12-30 | **`1.1.0-w5e-maxply96`** | NNUE `SHNN` v2 `<embedded>` (`gen13_v2`, `58.37M`) | **`1565385`** | 830 | **1886006** | Zero-alloc `MAX_PLY=96, MAX_DEPTH=90, PV_WIDTH=64` in `SearchMemory` (`+2.2%` NPS vs `w5c`, exact `0` node-drift, SPRT `+6.08 Elo`, `LOS 68.44%`) |
| 2026-12-30 | **`1.1.0-w5-pgo` (`x86-64-v3` + PGO)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1565385`** | **`760`** | **`2059717`** | **LLVM-PGO (`bench 10 1 + bench 9 1 + datagen 20g`):** 3× idle `[1,906,680 / 2,059,717 / 2,092,760 nps]` (**+18.7% NPS vs `1.0.0-base`!**), exact `0` node-drift |
| 2027-01-01 | **`1.1.0` (GA, `x86-64-v3` + PGO)** | NNUE `SHNN` v2 **`<embedded>` (`gen13_v2`, `58.37M`)** | **`1565385`** | **`738`** | **`2121117`** | **Finale GA-binary (`release/shamata-1.1.0.exe`, 6-core):** 3× idle `[1,981,500 / 2,121,117 / 2,147,304 nps]` (**`+22.3%` vs `1.0.0-base` `1,735,004 nps`**); **`bench 11 4` (4T SMP)**: `11,479,543` nodes @ **`7,283,973 nps`** (`+84.6%` vs `1.0.0` `3,946,355 nps`); **`103` base + `16` `lichess` tests groen (`0` warnings)**, exact `0` node-drift |

*(Historische 6-FEN `bench 7 1` vóór audit-opschoning: `156565` nodes in `90 ms`, `1739611 nps`.)*

## SIMD-vergelijking *(vanaf Fase 1)*

| Datum | Versie | Backend | `bench 9 1` NPS | Relatief t.o.v. scalar |
|-------|--------|---------|-----------------|------------------------|
| 2026-12-17 | `0.1.0-fase1b` | Scalar (`--features scalar-nnue`) | 1970049 | 1.00x |
| 2026-12-17 | `0.1.0-fase1b` | AVX2 (standaard) | 2336181 | 1.19x |
| 2026-12-27 | `0.3.0-fase2` (`SHNN` v2 `gen13_v2`) | Scalar (`--features scalar-nnue`) | 1296226 | 1.00x (exact `1966376` nodes) |
| 2026-12-27 | `0.3.0-fase2` (`SHNN` v2 `gen13_v2`) | AVX2 (standaard) | 1583233 | 1.22x (exact `1966376` nodes) |
| 2026-12-27 | `0.3.0` GA (`SHNN` v2 `gen13_v2`) | Scalar (`--features scalar-nnue`) | 1387703 | 1.00x (exact `1966376` nodes) |
| 2026-12-27 | `0.3.0` GA (`SHNN` v2 `gen13_v2`) | AVX2 (standaard) | 1746337 | 1.26x (exact `1966376` nodes) |
| 2026-12-28 | `0.5.0` GA (`SHNN` v2 `gen13_v2`) | Scalar (`--features scalar-nnue`) | 1375088 | 1.00x (exact `1966376` nodes) |
| 2026-12-28 | `0.5.0` GA (`SHNN` v2 `gen13_v2`) | AVX2 (standaard) | 1692234 | 1.23x (exact `1966376` nodes) |
| 2026-12-28 | `1.0.0` GA (`SHNN` v2 `gen13_v2` + SPSA) | Scalar (`--features scalar-nnue`) | 1022795 | 1.00x (exact `1656929` nodes) |
| 2026-12-28 | `1.0.0` GA (`SHNN` v2 `gen13_v2` + SPSA) | AVX2 (standaard) | 1393548 | 1.36x (exact `1656929` nodes; idle pre-pkg `1720590`) |
| 2026-12-30 | `1.0.1-rc` (`SHNN` v2 `gen13_v2`, Sprint 1) | Scalar (`--features scalar-nnue`) | 1445777 | 1.00x (exact `1510837` nodes) |
| 2026-12-30 | `1.0.1-rc` (`SHNN` v2 `gen13_v2`, Sprint 1) | AVX2 + LLVM-PGO (`x86-64-v3`) | **`1974950`** | **`1.37x`** (exact `1510837` nodes; peak `1998461`) |
| 2027-01-01 | `1.1.0` GA (`SHNN` v2 `gen13_v2`, Wave 5) | Scalar (`--features scalar-nnue`) | 1527204 | 1.00x (exact `1565385` nodes) |
| 2027-01-01 | `1.1.0` GA (`SHNN` v2 `gen13_v2`, Wave 5) | AVX2 + LLVM-PGO (`x86-64-v3`) | **`2121117`** | **`1.39x`** (exact `1565385` nodes; 3× `[1981500 / 2121117 / 2147304]`) |
