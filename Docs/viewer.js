/*!
 * Shamata NNUE v1.1.0 — Zero-Dependency Interactive PGN Highlight Viewer
 * License: GPL-3.0-only (original geometric Staunton SVG piece set authored in-repo)
 * Security: classic defer script, zero innerHTML, zero inline handlers, zero fetch()
 *           (works identically on GitHub Pages under CSP script-src 'self' and offline file://).
 */
(function () {
  "use strict";

  /*__HIGHLIGHT_GAMES_START__*/
  const HIGHLIGHT_GAMES = [{"id":"r10-ne5","tab":"R10 · 17. Ne5!!","title":"Round 10 — Pawns Storm & 17. Ne5!! Sacrifice","blurb":"Shamata launches b4–b5–bxa6 and sacrifices the knight with 17. Ne5!! (+7.81 at depth 16), crashing through to promotion on b8 and mate on move 46.","file":"./games/v110-berserk-r10-ne5.pgn","white":"Shamata-1.1.0","black":"Berserk-4.5.1","result":"1-0","round":"10","duration":"00:07:49","shamataSide":"w","startTurn":"b","startMove":8,"states":["r3kb1r/pppbqppp/2np1n2/1B2p3/P3PP2/3P1N2/1PP3PP/RNBQ1RK1","r3kb1r/1ppbqppp/p1np1n2/1B2p3/P3PP2/3P1N2/1PP3PP/RNBQ1RK1","r3kb1r/1ppbqppp/p1np1n2/4p3/P1B1PP2/3P1N2/1PP3PP/RNBQ1RK1","2kr1b1r/1ppbqppp/p1np1n2/4p3/P1B1PP2/3P1N2/1PP3PP/RNBQ1RK1","2kr1b1r/1ppbqppp/p1np1n2/4p3/P1B1PP2/2NP1N2/1PP3PP/R1BQ1RK1","2kr1b1r/1ppbqppp/p2p1n2/4p3/PnB1PP2/2NP1N2/1PP3PP/R1BQ1RK1","2kr1b1r/1ppbqppp/p2p1n2/3Np3/PnB1PP2/3P1N2/1PP3PP/R1BQ1RK1","2kr1b1r/1ppbqppp/p2p1n2/3np3/P1B1PP2/3P1N2/1PP3PP/R1BQ1RK1","2kr1b1r/1ppbqppp/p2p1n2/3Pp3/P1B2P2/3P1N2/1PP3PP/R1BQ1RK1","2kr1b1r/1ppbqp1p/p2p1np1/3Pp3/P1B2P2/3P1N2/1PP3PP/R1BQ1RK1","2kr1b1r/1ppbqp1p/p2p1np1/3Pp3/PPB2P2/3P1N2/2P3PP/R1BQ1RK1","2kr3r/1ppbqpbp/p2p1np1/3Pp3/PPB2P2/3P1N2/2P3PP/R1BQ1RK1","2kr3r/1ppbqpbp/p2p1np1/1P1Pp3/P1B2P2/3P1N2/2P3PP/R1BQ1RK1","2kr3r/1ppbqpbp/p2p1np1/1P1P4/P1B1pP2/3P1N2/2P3PP/R1BQ1RK1","2kr3r/1ppbqpbp/P2p1np1/3P4/P1B1pP2/3P1N2/2P3PP/R1BQ1RK1","2kr3r/2pbqpbp/P2p1np1/1p1P4/P1B1pP2/3P1N2/2P3PP/R1BQ1RK1","2kr3r/2pbqpbp/P2p1np1/1p1P4/P1B1pP2/3P1N2/2P3PP/R1B1QRK1","2krq2r/2pb1pbp/P2p1np1/1p1P4/P1B1pP2/3P1N2/2P3PP/R1B1QRK1","2krq2r/2pb1pbp/P2p1np1/1p1PN3/P1B1pP2/3P4/2P3PP/R1B1QRK1","2krq2r/2pb1pbp/P4np1/1p1Pp3/P1B1pP2/3P4/2P3PP/R1B1QRK1","2krq2r/2pb1pbp/P4np1/1P1Pp3/2B1pP2/3P4/2P3PP/R1B1QRK1","2krqb1r/2pb1p1p/P4np1/1P1Pp3/2B1pP2/3P4/2P3PP/R1B1QRK1","2krqb1r/2pb1p1p/P4np1/1P1Pp3/2B1pP2/3PB3/2P3PP/R3QRK1","2krqb1r/2p2p1p/P4np1/1P1Pp3/2B1pP2/3PB2b/2P3PP/R3QRK1","2krqb1r/2p2p1p/P4np1/QP1Pp3/2B1pP2/3PB2b/2P3PP/R4RK1","2krqb1r/2p2p1p/P4np1/QP1P4/2B1pp2/3PB2b/2P3PP/R4RK1","2krqb1r/P1p2p1p/5np1/QP1P4/2B1pp2/3PB2b/2P3PP/R4RK1","3rqb1r/P1pk1p1p/5np1/QP1P4/2B1pp2/3PB2b/2P3PP/R4RK1","3rqb1r/P1pk1p1p/1P3np1/Q2P4/2B1pp2/3PB2b/2P3PP/R4RK1","3rq2r/P1pk1p1p/1P1b1np1/Q2P4/2B1pp2/3PB2b/2P3PP/R4RK1","3rq2r/P1pk1p1p/1P1b1np1/QB1P4/4pp2/3PB2b/2P3PP/R4RK1","3rq2r/P1p1kp1p/1P1b1np1/QB1P4/4pp2/3PB2b/2P3PP/R4RK1","3rB2r/P1p1kp1p/1P1b1np1/Q2P4/4pp2/3PB2b/2P3PP/R4RK1","3rB2r/P1p1kp1p/1P1b1np1/Q2P4/4p3/3Pp2b/2P3PP/R4RK1","3rB2r/PPp1kp1p/3b1np1/Q2P4/4p3/3Pp2b/2P3PP/R4RK1","3rB2r/PPp1kp1p/3b1np1/Q2P1b2/4p3/3Pp3/2P3PP/R4RK1","1Q1rB2r/P1p1kp1p/3b1np1/Q2P1b2/4p3/3Pp3/2P3PP/R4RK1","1Q1rr3/P1p1kp1p/3b1np1/Q2P1b2/4p3/3Pp3/2P3PP/R4RK1","3rr3/P1p1kp1p/3b1np1/Q2P1b2/4p3/3Pp3/1QP3PP/R4RK1","3r1r2/P1p1kp1p/3b1np1/Q2P1b2/4p3/3Pp3/1QP3PP/R4RK1","3r1r2/P1p1kp1p/3b1np1/Q2P1b2/4P3/4p3/1QP3PP/R4RK1","3r1r2/P1p1kp1p/3b2p1/Q2P1b2/4n3/4p3/1QP3PP/R4RK1","3r1r2/P1p1kp1p/3b2p1/Q2P1b2/4n3/4p3/1QP3PP/R3R1K1","3r1r2/P1p1k2p/3b1pp1/Q2P1b2/4n3/4p3/1QP3PP/R3R1K1","3r1r2/P1p1k2p/3b1pp1/Q2P1b2/4n1P1/4p3/1QP4P/R3R1K1","3r1r2/P1p2k1p/3b1pp1/Q2P1b2/4n1P1/4p3/1QP4P/R3R1K1","3r1r2/P1p2k1p/3b1pp1/Q2P1P2/4n3/4p3/1QP4P/R3R1K1","3r1r2/P1p2k1p/3b1p2/Q2P1p2/4n3/4p3/1QP4P/R3R1K1","3r1r2/P1p2k1p/3b1p2/Q2P1p2/4n3/4R3/1QP4P/R5K1","3r1r2/P1p2k1p/5p2/Q1bP1p2/4n3/4R3/1QP4P/R5K1","3r1r2/P1Q2k1p/5p2/2bP1p2/4n3/4R3/1QP4P/R5K1","3r1r2/P1Q4p/5pk1/2bP1p2/4n3/4R3/1QP4P/R5K1","3r1r2/P6p/5pk1/2bP1p2/4nQ2/4R3/1QP4P/R5K1","3r1r2/P6p/5pk1/2bP1pn1/5Q2/4R3/1QP4P/R5K1","3r1r2/P6p/5pk1/2bP1pn1/5Q2/4R3/1QP4P/R6K","3r1r2/P7/5pkp/2bP1pn1/5Q2/4R3/1QP4P/R6K","3r1r2/PQ6/5pkp/2bP1pn1/5Q2/4R3/2P4P/R6K","3r1r2/PQ6/5pkp/3P1pn1/5Q2/4b3/2P4P/R6K","3r1r2/PQ6/5pkp/3P1pn1/8/4Q3/2P4P/R6K","r4r2/PQ6/5pkp/3P1pn1/8/4Q3/2P4P/R6K","r4r2/PQ6/3P1pkp/5pn1/8/4Q3/2P4P/R6K","r4r2/PQ6/3P1pk1/5pnp/8/4Q3/2P4P/R6K","r4r2/PQ1P4/5pk1/5pnp/8/4Q3/2P4P/R6K","r4r2/PQ1P4/5pk1/6np/5p2/4Q3/2P4P/R6K","r4r2/PQ1P4/5pk1/6np/5Q2/8/2P4P/R6K","3r1r2/PQ1P4/5pk1/6np/5Q2/8/2P4P/R6K","3r1r2/PQ1P4/5pk1/6np/5Q2/8/2P4P/6RK","3r1r2/PQ1P2k1/5p2/6np/5Q2/8/2P4P/6RK","3r1r2/P2P2k1/5p2/6np/5Q2/5Q2/2P4P/6RK","3r1r2/P2P4/5p1k/6np/5Q2/5Q2/2P4P/6RK","3r1r2/P2P4/5Q1k/6np/8/5Q2/2P4P/6RK","3r4/P2P4/5r1k/6np/8/5Q2/2P4P/6RK","3r4/P2P4/5Q1k/6np/8/8/2P4P/6RK","3r4/P2P3k/5Q2/6np/8/8/2P4P/6RK","3r4/P2P3k/8/6Qp/8/8/2P4P/6RK","8/P2r3k/8/6Qp/8/8/2P4P/6RK","8/P2r3k/8/7Q/8/8/2P4P/6RK"],"moves":[["a6","a7a6",0,90,26,"+0.90/d26"],["Bc4","b5c4",1,103,20,"+1.03/d20"],["O-O-O","e8c8",0,50,22,"+0.50/d22"],["Nc3","b1c3",1,118,20,"+1.18/d20"],["Nb4","c6b4",0,57,25,"+0.57/d25"],["Nd5","c3d5",1,165,19,"+1.65/d19"],["Nbxd5","b4d5",0,53,23,"+0.53/d23"],["exd5","e4d5",1,203,18,"+2.03/d18"],["g6","g7g6",0,51,25,"+0.51/d25"],["b4","b2b4",1,267,19,"+2.67/d19","Queenside pawn storm starts immediately."],["Bg7","f8g7",0,120,27,"+1.20/d27"],["b5","b4b5",1,376,19,"+3.76/d19","Ripping open Berserk's castled king."],["e4","e5e4",0,123,26,"+1.23/d26"],["bxa6","b5a6",1,413,18,"+4.13/d18"],["b5","b7b5",0,193,28,"+1.93/d28"],["Qe1","d1e1",1,412,18,"+4.12/d18"],["Qe8","e7e8",0,218,25,"+2.18/d25"],["Ne5","f3e5",1,781,16,"+7.81/d16","17. Ne5!! — NNUE spots the crushing attack; Berserk's eval drops sharply after dxe5."],["dxe5","d6e5",0,361,25,"+3.61/d25"],["axb5","a4b5",1,893,16,"+8.93/d16"],["Bf8","g7f8",0,627,21,"+6.27/d21"],["Be3","c1e3",1,1000,17,"+10.13/d17"],["Bh3","d7h3",0,899,19,"+8.99/d19"],["Qa5","e1a5",1,1000,15,"+15.19/d15"],["exf4","e5f4",0,1000,20,"+12.70/d20"],["a7","a6a7",1,1000,16,"+18.04/d16"],["Kd7","c8d7",0,1000,24,"+12.84/d24"],["b6","b5b6",1,1000,17,"+18.93/d17"],["Bd6","f8d6",0,1000,23,"+13.32/d23"],["Bb5+","c4b5",1,1000,17,"+19.69/d17"],["Ke7","d7e7",0,1000,26,"+13.00/d26"],["Bxe8","b5e8",1,1000,18,"+19.70/d18"],["fxe3","f4e3",0,1000,26,"+13.58/d26"],["b7","b6b7",1,1000,18,"+20.25/d18"],["Bf5","h3f5",0,1000,22,"+12.81/d22"],["b8=Q","b7b8",1,1000,18,"+21.21/d18","The passed pawn promotes."],["Rhxe8","h8e8",0,1000,28,"+11.24/d28"],["Qb2","b8b2",1,1000,17,"+22.74/d17"],["Rf8","e8f8",0,1000,20,"+10.70/d20"],["dxe4","d3e4",1,1000,17,"+25.25/d17"],["Nxe4","f6e4",0,1000,25,"+12.44/d25"],["Rfe1","f1e1",1,1000,18,"+26.51/d18"],["f6","f7f6",0,1000,26,"+13.04/d26"],["g4","g2g4",1,1000,18,"+26.77/d18"],["Kf7","e7f7",0,1000,22,"+13.12/d22"],["gxf5","g4f5",1,1000,17,"+27.26/d17"],["gxf5","g6f5",0,1000,22,"+13.42/d22"],["Rxe3","e1e3",1,1000,17,"+27.03/d17"],["Bc5","d6c5",0,1000,23,"+13.63/d23"],["Qxc7+","a5c7",1,1000,16,"+33.49/d16"],["Kg6","f7g6",0,1000,23,"+14.13/d23"],["Qf4","c7f4",1,1000,17,"+35.58/d17"],["Ng5","e4g5",0,1000,24,"+15.59/d24"],["Kh1","g1h1",1,1000,16,"+38.65/d16"],["h6","h7h6",0,1000,22,"+16.34/d22"],["Qb7","b2b7",1,1000,17,"+46.48/d17"],["Bxe3","c5e3",0,1000,23,"+18.56/d23"],["Qxe3","f4e3",1,1000,17,"+49.58/d17"],["Ra8","d8a8",0,1000,21,"+19.55/d21"],["d6","d5d6",1,1000,16,"+55.39/d16"],["h5","h6h5",0,1000,20,"+23.83/d20"],["d7","d6d7",1,1000,13,"+84.12/d13"],["f4","f5f4",0,1000,29,"#18/d29"],["Qxf4","e3f4",1,1000,13,"#15/d13"],["Rad8","a8d8",0,1000,51,"#12/d51"],["Rg1","a1g1",1,1000,12,"#13/d12"],["Kg7","g6g7",0,1000,64,"#10/d64"],["Qbf3","b7f3",1,1000,11,"#9/d11"],["Kh6","g7h6",0,1000,126,"#8/d126"],["Qxf6+","f4f6",1,1000,7,"#7/d7"],["Rxf6","f8f6",0,1000,126,"#6/d126"],["Qxf6+","f3f6",1,1000,5,"#5/d5"],["Kh7","h6h7",0,1000,126,"#4/d126"],["Qxg5","f6g5",1,1000,4,"#3/d4"],["Rxd7","d8d7",0,1000,126,"#2/d126"],["Qxh5#","g5h5",1,1000,4,"#1/d4","Forced checkmate in 46 moves."]],"pgn":"[Event \"Shamata NNUE 1.1.0 vs Berserk 4.5.1 — Round 10 — Pawns Storm & 17. Ne5!! Sacrifice\"]\n[Site \"?\"]\n[Date \"2027.01.01\"]\n[Round \"10\"]\n[White \"Shamata-1.1.0\"]\n[Black \"Berserk-4.5.1\"]\n[Result \"1-0\"]\n[EngineWhiteName \"Shamata NNUE 1.1.0\"]\n[EngineBlackName \"Berserk 4.5.1\"]\n[SetUp \"1\"]\n[FEN \"r3kb1r/pppbqppp/2np1n2/1B2p3/P3PP2/3P1N2/1PP3PP/RNBQ1RK1 b kq - 4 8\"]\n[TimeControl \"180+3\"]\n[PlyCount \"76\"]\n[Termination \"normal\"]\n[GameDuration \"00:07:49\"]\n\n8... a6 {[%eval +0.90] d26 30.680s} 9. Bc4 {[%eval +1.03] d20 5.320s}\nO-O-O {[%eval +0.50] d22 13.657s} 10. Nc3 {[%eval +1.18] d20 9.904s}\nNb4 {[%eval +0.57] d25 7.986s} 11. Nd5 {[%eval +1.65] d19 3.283s}\nNbxd5 {[%eval +0.53] d23 11.130s} 12. exd5 {[%eval +2.03] d18 5.545s}\ng6 {[%eval +0.51] d25 8.301s} 13. b4 {[%eval +2.67] d19 5.122s}\nBg7 {[%eval +1.20] d27 14.390s} 14. b5 {[%eval +3.76] d19 8.982s}\ne4 {[%eval +1.23] d26 6.823s} 15. bxa6 {[%eval +4.13] d18 5.021s}\nb5 {[%eval +1.93] d28 8.398s} 16. Qe1 {[%eval +4.12] d18 3.235s}\nQe8 {[%eval +2.18] d25 16.008s} 17. Ne5 {[%eval +7.81] d16 5.178s}\ndxe5 {[%eval +3.61] d25 24.334s} 18. axb5 {[%eval +8.93] d16 4.743s}\nBf8 {[%eval +6.27] d21 17.744s} 19. Be3 {[%eval +10.13] d17 5.759s}\nBh3 {[%eval +8.99] d19 13.893s} 20. Qa5 {[%eval +15.19] d15 4.093s}\nexf4 {[%eval +12.70] d20 18.077s} 21. a7 {[%eval +18.04] d16 5.465s}\nKd7 {[%eval +12.84] d24 8.485s} 22. b6 {[%eval +18.93] d17 5.799s}\nBd6 {[%eval +13.32] d23 9.059s} 23. Bb5+ {[%eval +19.69] d17 5.827s}\nKe7 {[%eval +13.00] d26 7.918s} 24. Bxe8 {[%eval +19.70] d18 8.531s}\nfxe3 {[%eval +13.58] d26 9.964s} 25. b7 {[%eval +20.25] d18 12.395s}\nBf5 {[%eval +12.81] d22 4.558s} 26. b8=Q {[%eval +21.21] d18 6.654s}\nRhxe8 {[%eval +11.24] d28 4.954s} 27. Qb2 {[%eval +22.74] d17 4.631s}\nRf8 {[%eval +10.70] d20 3.174s} 28. dxe4 {[%eval +25.25] d17 3.341s}\nNxe4 {[%eval +12.44] d25 3.030s} 29. Rfe1 {[%eval +26.51] d18 7.275s}\nf6 {[%eval +13.04] d26 3.004s} 30. g4 {[%eval +26.77] d18 4.052s}\nKf7 {[%eval +13.12] d22 2.997s} 31. gxf5 {[%eval +27.26] d17 5.787s}\ngxf5 {[%eval +13.42] d22 1.014s} 32. Rxe3 {[%eval +27.03] d17 13.512s}\nBc5 {[%eval +13.63] d23 2.406s} 33. Qxc7+ {[%eval +33.49] d16 3.232s}\nKg6 {[%eval +14.13] d23 4.185s} 34. Qf4 {[%eval +35.58] d17 6.480s}\nNg5 {[%eval +15.59] d24 4.251s} 35. Kh1 {[%eval +38.65] d16 4.050s}\nh6 {[%eval +16.34] d22 2.564s} 36. Qb7 {[%eval +46.48] d17 5.780s}\nBxe3 {[%eval +18.56] d23 3.519s} 37. Qxe3 {[%eval +49.58] d17 4.087s}\nRa8 {[%eval +19.55] d21 1.987s} 38. d6 {[%eval +55.39] d16 4.909s}\nh5 {[%eval +23.83] d20 3.980s} 39. d7 {[%eval +84.12] d13 6.136s}\nf4 {[%eval #18] d29 3.086s} 40. Qxf4 {[%eval #15] d13 3.650s} Rad8 {[%eval #12] d51 2.835s}\n41. Rg1 {[%eval #13] d12 1.447s} Kg7 {[%eval #10] d64 1.050s}\n42. Qbf3 {[%eval #9] d11 0.173s} Kh6 {[%eval #8] d126 0.735s}\n43. Qxf6+ {[%eval #7] d7 0.003s} Rxf6 {[%eval #6] d126 0.022s}\n44. Qxf6+ {[%eval #5] d5 0.000s} Kh7 {[%eval #4] d126 0.020s}\n45. Qxg5 {[%eval #3] d4 0.000s} Rxd7 {[%eval #2] d126 0.017s}\n46. Qxh5# {[%eval #1] d4 0.000s} 1-0\n"},{"id":"r11-queen-sac","tab":"R11 · 14. Nxf7!","title":"Round 11 — 14. Nxf7! Queen Sacrifice & Rook Endgame","blurb":"A bold positional sacrifice (14. Nxf7! Rxf7 15. Bxg6) leading into a queen-for-pieces imbalance (19. Kg1 Nxd1) and a disciplined 109-move conversion.","file":"./games/v110-berserk-r11-queen-sac.pgn","white":"Shamata-1.1.0","black":"Berserk-4.5.1","result":"1-0","round":"11","duration":"00:15:26","shamataSide":"w","startTurn":"w","startMove":6,"states":["rnbqkb1r/p1p2pp1/1p2pn2/3p3p/2PP4/2N1PN2/PP3PPP/R1BQKB1R","rnbqkb1r/p1p2pp1/1p2pn2/3p3p/2PP4/2NBPN2/PP3PPP/R1BQK2R","rn1qkb1r/pbp2pp1/1p2pn2/3p3p/2PP4/2NBPN2/PP3PPP/R1BQK2R","rn1qkb1r/pbp2pp1/1p2pn2/3p3p/2PP4/2NBPN2/PP3PPP/R1BQ1RK1","r2qkb1r/pbpn1pp1/1p2pn2/3p3p/2PP4/2NBPN2/PP3PPP/R1BQ1RK1","r2qkb1r/pbpn1pp1/1p2pn2/3P3p/3P4/2NBPN2/PP3PPP/R1BQ1RK1","r2qkb1r/pbpn1pp1/1p3n2/3p3p/3P4/2NBPN2/PP3PPP/R1BQ1RK1","r2qkb1r/pbpn1pp1/1p3n2/3p2Np/3P4/2NBP3/PP3PPP/R1BQ1RK1","r2qk2r/pbpnbpp1/1p3n2/3p2Np/3P4/2NBP3/PP3PPP/R1BQ1RK1","r2qk2r/pbpnbpp1/1p3n2/3p2Np/3PP3/2NB4/PP3PPP/R1BQ1RK1","r2qk2r/pbpnbpp1/1p3n2/6Np/3Pp3/2NB4/PP3PPP/R1BQ1RK1","r2qk2r/pbpnbpp1/1p3n2/6Np/3PN3/3B4/PP3PPP/R1BQ1RK1","r2q1rk1/pbpnbpp1/1p3n2/6Np/3PN3/3B4/PP3PPP/R1BQ1RK1","r2q1rk1/pbpnbpp1/1p3n2/6Np/3P4/3B2N1/PP3PPP/R1BQ1RK1","r2q1rk1/pbpnbp2/1p3np1/6Np/3P4/3B2N1/PP3PPP/R1BQ1RK1","r2q1rk1/pbpnbp2/1p3np1/6Np/3P4/3B2N1/PP3PPP/R1BQR1K1","r2q1rk1/pbpnbp2/1p4p1/3n2Np/3P4/3B2N1/PP3PPP/R1BQR1K1","r2q1rk1/pbpnbN2/1p4p1/3n3p/3P4/3B2N1/PP3PPP/R1BQR1K1","r2q2k1/pbpnbr2/1p4p1/3n3p/3P4/3B2N1/PP3PPP/R1BQR1K1","r2q2k1/pbpnbr2/1p4B1/3n3p/3P4/6N1/PP3PPP/R1BQR1K1","r2q2k1/pbpnb1r1/1p4B1/3n3p/3P4/6N1/PP3PPP/R1BQR1K1","r2q2k1/pbpnb1r1/1p6/3n3p/3P4/3B2N1/PP3PPP/R1BQR1K1","r2q2k1/pbpnb1r1/1p6/3n4/3P3p/3B2N1/PP3PPP/R1BQR1K1","r2q2k1/pbpnb1r1/1p6/3n1N2/3P3p/3B4/PP3PPP/R1BQR1K1","r2q2k1/pbpnb3/1p6/3n1N2/3P3p/3B4/PP3PrP/R1BQR1K1","r2q2k1/pbpnb3/1p6/3n1N2/3P3p/3B4/PP3PKP/R1BQR3","r2q2k1/pbpnb3/1p6/5N2/3P3p/3Bn3/PP3PKP/R1BQR3","r2q2k1/pbpnb3/1p6/5N2/3P3p/3Bn3/PP3P1P/R1BQR1K1","r2q2k1/pbpnb3/1p6/5N2/3P3p/3B4/PP3P1P/R1BnR1K1","r2q2k1/pbpnN3/1p6/8/3P3p/3B4/PP3P1P/R1BnR1K1","r2q4/pbpnN1k1/1p6/8/3P3p/3B4/PP3P1P/R1BnR1K1","r2q4/pbpnN1k1/1p6/6B1/3P3p/3B4/PP3P1P/R2nR1K1","r4q2/pbpnN1k1/1p6/6B1/3P3p/3B4/PP3P1P/R2nR1K1","r4q2/pbpn2k1/1p6/5NB1/3P3p/3B4/PP3P1P/R2nR1K1","r4q1k/pbpn4/1p6/5NB1/3P3p/3B4/PP3P1P/R2nR1K1","r4q1k/pbpn4/1p6/5NB1/3P3p/3B4/PP3P1P/3RR1K1","r6k/pbpn1q2/1p6/5NB1/3P3p/3B4/PP3P1P/3RR1K1","r6k/pbpn1q2/1p6/5N2/3P3B/3B4/PP3P1P/3RR1K1","6rk/pbpn1q2/1p6/5N2/3P3B/3B4/PP3P1P/3RR1K1","6rk/pbpn1q2/1p6/5N2/3P4/3B2B1/PP3P1P/3RR1K1","7k/pbpn1q2/1p6/5Nr1/3P4/3B2B1/PP3P1P/3RR1K1","7k/pbpnRq2/1p6/5Nr1/3P4/3B2B1/PP3P1P/3R2K1","7k/pbpnR3/1p6/5Nrq/3P4/3B2B1/PP3P1P/3R2K1","7k/pbpnR3/1p6/5Nrq/3P4/6B1/PP2BP1P/3R2K1","7k/p1pnR3/1p6/5Nrq/3P4/5bB1/PP2BP1P/3R2K1","7k/p1pnR3/1p6/5Nrq/3P4/5BB1/PP3P1P/3R2K1","7k/p1pnR3/1p6/5Nr1/3P4/5qB1/PP3P1P/3R2K1","7k/p1pnR3/1p6/6r1/3P4/4NqB1/PP3P1P/3R2K1","7k/p1p1R3/1p3n2/6r1/3P4/4NqB1/PP3P1P/3R2K1","7k/p1p1R3/1p3n2/6r1/3P4/4NqB1/PP3P1P/4R1K1","7k/p1p1R1r1/1p3n2/8/3P4/4NqB1/PP3P1P/4R1K1","7k/p1p3r1/1p3n2/4R3/3P4/4NqB1/PP3P1P/4R1K1","7k/p1p3r1/1p6/4R2n/3P4/4NqB1/PP3P1P/4R1K1","7k/p1p3r1/1p6/4R2n/3P4/5qB1/PP3PNP/4R1K1","7k/p1p3r1/1p6/4R3/3P1n2/5qB1/PP3PNP/4R1K1","7k/p1p3r1/1p6/4R3/3P1N2/5qB1/PP3P1P/4R1K1","7k/p1p3r1/1p6/4R3/3P1q2/6B1/PP3P1P/4R1K1","7k/p1p3r1/1p6/3PR3/5q2/6B1/PP3P1P/4R1K1","7k/p1p3r1/1p6/3PR3/q7/6B1/PP3P1P/4R1K1","7k/p1p3r1/1p6/3PR3/q7/P5B1/1P3P1P/4R1K1","7k/p1p3r1/1p6/3PR3/3q4/P5B1/1P3P1P/4R1K1","7k/p1p3r1/1p6/3PR3/1P1q4/P5B1/5P1P/4R1K1","8/p1p3rk/1p6/3PR3/1P1q4/P5B1/5P1P/4R1K1","8/p1p3rk/1p6/3PR3/1P1q4/P3R1B1/5P1P/6K1","8/p1p3rk/1p6/3PR3/1P6/P3R1B1/5P1P/3q2K1","8/p1p3rk/1p6/3PR3/1P6/P3R1B1/5PKP/3q4","8/p1p3r1/1p5k/3PR3/1P6/P3R1B1/5PKP/3q4","8/p1p3r1/1p5k/3PR3/1P6/P3R1BP/5PK1/3q4","8/p1p5/1p5k/3PR1r1/1P6/P3R1BP/5PK1/3q4","8/p1p5/1p2R2k/3P2r1/1P6/P3R1BP/5PK1/3q4","8/p1p4k/1p2R3/3P2r1/1P6/P3R1BP/5PK1/3q4","8/p1p1R2k/1p6/3P2r1/1P6/P3R1BP/5PK1/3q4","8/p1p1R1rk/1p6/3P4/1P6/P3R1BP/5PK1/3q4","8/p1p3rk/1p6/3PR3/1P6/P3R1BP/5PK1/3q4","8/p1p2r1k/1p6/3PR3/1P6/P3R1BP/5PK1/3q4","8/p1p2r1k/1p6/3PR3/1P2R3/P5BP/5PK1/3q4","8/p1p2rk1/1p6/3PR3/1P2R3/P5BP/5PK1/3q4","8/p1p2rk1/1p6/3PR3/1P5R/P5BP/5PK1/3q4","8/p1p2rk1/1p6/3PR3/1P5R/P2q2BP/5PK1/8","8/p1p2rk1/1p6/3PR3/1P4R1/P2q2BP/5PK1/8","5k2/p1p2r2/1p6/3PR3/1P4R1/P2q2BP/5PK1/8","5k2/p1p2r2/1p6/3PR3/1P2R3/P2q2BP/5PK1/8","8/p1p2rk1/1p6/3PR3/1P2R3/P2q2BP/5PK1/8","8/p1p2rk1/1p6/3PR3/PP2R3/3q2BP/5PK1/8","8/p1p3k1/1p6/3PRr2/PP2R3/3q2BP/5PK1/8","8/p1p3k1/1p6/3PRr2/PP6/3qR1BP/5PK1/8","8/p1p3k1/1p6/3PRr2/PP6/4R1BP/5PK1/1q6","8/p1p1R1k1/1p6/3P1r2/PP6/4R1BP/5PK1/1q6","8/p1p1Rrk1/1p6/3P4/PP6/4R1BP/5PK1/1q6","4R3/p1p2rk1/1p6/3P4/PP6/4R1BP/5PK1/1q6","4R3/p1p2rk1/1p6/3P4/PP6/4R1BP/5PK1/3q4","4R3/p1p2rk1/1p6/3PB3/PP6/4R2P/5PK1/3q4","4R3/p1p2r2/1p5k/3PB3/PP6/4R2P/5PK1/3q4","7R/p1p2r2/1p5k/3PB3/PP6/4R2P/5PK1/3q4","7R/p1p2r2/1p4k1/3PB3/PP6/4R2P/5PK1/3q4","3R4/p1p2r2/1p4k1/3PB3/PP6/4R2P/5PK1/3q4","3R4/p1p2r2/1p4k1/3PB3/PP6/4R2P/2q2PK1/8","3R4/p1p2r2/1p4k1/3PB3/PP6/6RP/2q2PK1/8","3R4/p1p2r2/1p6/3PB2k/PP6/6RP/2q2PK1/8","3R4/p1p2r2/1p6/3P3k/PP3B2/6RP/2q2PK1/8","3R4/p1p2r2/1p6/3P3k/PP2qB2/6RP/5PK1/8","3R4/p1p2r2/1p6/3P3k/PP2qB2/6RP/5P1K/8","3R4/p1p2r2/1p6/3P3k/PP3q2/6RP/5P1K/8","7R/p1p2r2/1p6/3P3k/PP3q2/6RP/5P1K/8","7R/p1p2r2/1p5q/3P3k/PP6/6RP/5P1K/8","8/p1p2r2/1p5R/3P3k/PP6/6RP/5P1K/8","8/p1p2r2/1p5k/3P4/PP6/6RP/5P1K/8","8/p1p2r2/1p5k/3P4/PP6/6RP/5PK1/8","8/2p2r2/1p5k/p2P4/PP6/6RP/5PK1/8","8/2p2r2/1p5k/P2P4/P7/6RP/5PK1/8","8/2p2r2/7k/p2P4/P7/6RP/5PK1/8","8/2p2r2/7k/p2P4/P7/2R4P/5PK1/8","8/2p5/7k/p2P4/P4r2/2R4P/5PK1/8","8/2p5/2R4k/p2P4/P4r2/7P/5PK1/8","8/2p3k1/2R5/p2P4/P4r2/7P/5PK1/8","8/2R3k1/8/p2P4/P4r2/7P/5PK1/8","8/2R5/5k2/p2P4/P4r2/7P/5PK1/8","8/R7/5k2/p2P4/P4r2/7P/5PK1/8","8/R7/5k2/p2P4/r7/7P/5PK1/8","8/8/R4k2/p2P4/r7/7P/5PK1/8","8/8/R7/p2Pk3/r7/7P/5PK1/8","8/8/R2P4/p3k3/r7/7P/5PK1/8","8/8/R2P4/p3k3/3r4/7P/5PK1/8","8/8/3P4/R3k3/3r4/7P/5PK1/8","8/8/3k4/R7/3r4/7P/5PK1/8","8/8/3k4/5R2/3r4/7P/5PK1/8","8/8/4k3/5R2/3r4/7P/5PK1/8","5R2/8/4k3/8/3r4/7P/5PK1/8","5R2/4k3/8/8/3r4/7P/5PK1/8","8/4k3/8/8/3r4/5R1P/5PK1/8","8/4k3/8/8/7r/5R1P/5PK1/8","8/4k3/8/8/7r/5RKP/5P2/8","7r/4k3/8/8/8/5RKP/5P2/8","7r/4k3/8/8/6K1/5R1P/5P2/8","6r1/4k3/8/8/6K1/5R1P/5P2/8","6r1/4k3/8/7K/8/5R1P/5P2/8","6r1/8/4k3/7K/8/5R1P/5P2/8","6r1/8/4k3/7K/8/6RP/5P2/8","7r/8/4k3/7K/8/6RP/5P2/8","7r/8/4k3/6K1/8/6RP/5P2/8","6r1/8/4k3/6K1/8/6RP/5P2/8","6r1/8/4k2K/8/8/6RP/5P2/8","7r/8/4k2K/8/8/6RP/5P2/8","7r/6K1/4k3/8/8/6RP/5P2/8","8/6K1/4k3/8/7r/6RP/5P2/8","8/8/4k1K1/8/7r/6RP/5P2/8","8/4k3/6K1/8/7r/6RP/5P2/8","8/4k3/6K1/8/7r/5R1P/5P2/8","7r/4k3/6K1/8/8/5R1P/5P2/8","7r/4k3/6K1/8/8/4R2P/5P2/8","5k1r/8/6K1/8/8/4R2P/5P2/8","5k1r/8/6K1/8/5P2/4R2P/8/8","5kr1/8/6K1/8/5P2/4R2P/8/8","5kr1/8/5K2/8/5P2/4R2P/8/8","5k1r/8/5K2/8/5P2/4R2P/8/8","5k1r/8/5K2/8/5P2/R6P/8/8","5k2/8/5K1r/8/5P2/R6P/8/8","5k2/8/7r/6K1/5P2/R6P/8/8","5k2/8/1r6/6K1/5P2/R6P/8/8","5k2/8/1r6/5PK1/8/R6P/8/8","5k2/1r6/8/5PK1/8/R6P/8/8","R4k2/1r6/8/5PK1/8/7P/8/8","R7/1r4k1/8/5PK1/8/7P/8/8","R7/1r4k1/8/5PK1/7P/8/8/8","R7/6k1/1r6/5PK1/7P/8/8/8","8/R5k1/1r6/5PK1/7P/8/8/8","6k1/R7/1r6/5PK1/7P/8/8/8","6k1/R7/1r6/5PKP/8/8/8/8","6k1/R7/8/5PKP/8/8/8/1r6","6k1/R7/6K1/5P1P/8/8/8/1r6","6k1/R7/6K1/5P1P/8/8/8/6r1","6k1/R7/5K2/5P1P/8/8/8/6r1","6k1/R7/5K2/5P1P/8/8/8/1r6","6k1/6R1/5K2/5P1P/8/8/8/1r6","5k2/6R1/5K2/5P1P/8/8/8/1r6","5k2/3R4/5K2/5P1P/8/8/8/1r6","5k2/3R4/1r3K2/5P1P/8/8/8/8","5k2/3R4/1r6/5PKP/8/8/8/8","6k1/3R4/1r6/5PKP/8/8/8/8","3R2k1/8/1r6/5PKP/8/8/8/8","3R4/7k/1r6/5PKP/8/8/8/8","3R4/7k/1r3P2/6KP/8/8/8/8","3R4/7k/5P2/1r4KP/8/8/8/8","3R4/7k/5P2/1r5P/6K1/8/8/8","3R4/7k/5P2/6rP/6K1/8/8/8","3R4/7k/5P2/6rP/5K2/8/8/8","3R4/7k/5P2/7P/5K2/8/8/6r1","3R4/7k/5P2/5K1P/8/8/8/6r1","3R4/7k/5P2/5K1P/8/8/8/5r2","3R4/7k/4KP2/7P/8/8/8/5r2","3R4/7k/4KP2/7P/8/8/8/4r3","3R4/3K3k/5P2/7P/8/8/8/4r3","3R4/3K3k/5P2/7P/8/8/8/3r4","3RK3/7k/5P2/7P/8/8/8/3r4","3RK3/8/5P1k/7P/8/8/8/3r4","4K3/8/5P1k/7P/8/8/8/3R4","4K3/8/5P2/6kP/8/8/8/3R4","4K3/5P2/8/6kP/8/8/8/3R4","4K3/5P2/8/7P/5k2/8/8/3R4","4KQ2/8/8/7P/5k2/8/8/3R4","4KQ2/8/8/7P/8/4k3/8/3R4","4K3/8/8/5Q1P/8/4k3/8/3R4","4K3/8/8/5Q1P/8/8/4k3/3R4","4K3/8/8/7P/8/3Q4/4k3/3R4","4K3/8/8/7P/8/3Q4/5k2/3R4","4K3/8/8/7P/8/3Q4/3R1k2/8","4K3/8/8/7P/8/3Q4/3R4/4k3","4K3/8/8/7P/8/8/3RQ3/4k3"],"moves":[["Bd3","f1d3",1,128,18,"+1.28/d18"],["Bb7","c8b7",0,68,23,"+0.68/d23"],["O-O","e1g1",1,142,18,"+1.42/d18"],["Nbd7","b8d7",0,64,24,"+0.64/d24"],["cxd5","c4d5",1,126,16,"+1.26/d16"],["exd5","e6d5",0,73,22,"+0.73/d22"],["Ng5","f3g5",1,164,20,"+1.64/d20"],["Be7","f8e7",0,53,23,"+0.53/d23"],["e4","e3e4",1,147,20,"+1.47/d20"],["dxe4","d5e4",0,58,26,"+0.58/d26"],["Ncxe4","c3e4",1,138,20,"+1.38/d20"],["O-O","e8g8",0,13,25,"+0.13/d25"],["Ng3","e4g3",1,155,19,"+1.55/d19"],["g6","g7g6",0,10,25,"+0.10/d25"],["Re1","f1e1",1,213,18,"+2.13/d18"],["Nd5","f6d5",0,30,24,"+0.30/d24"],["Nxf7","g5f7",1,228,18,"+2.28/d18","14. Nxf7! — opens the f-file and dark squares around Black's king."],["Rxf7","f8f7",0,18,30,"+0.18/d30"],["Bxg6","d3g6",1,281,18,"+2.81/d18"],["Rg7","f7g7",0,18,32,"+0.18/d32"],["Bd3","g6d3",1,167,18,"+1.67/d18"],["h4","h5h4",0,0,27,"-0.00/d27"],["Nf5","g3f5",1,260,18,"+2.60/d18"],["Rxg2+","g7g2",0,1,31,"+0.01/d31"],["Kxg2","g1g2",1,247,18,"+2.47/d18"],["Ne3+","d5e3",0,42,31,"+0.42/d31"],["Kg1","g2g1",1,291,18,"+2.91/d18","Allowing 19... Nxd1 in return for overwhelming piece coordination and attack."],["Nxd1","e3d1",0,42,31,"+0.42/d31"],["Nxe7+","f5e7",1,204,19,"+2.04/d19"],["Kg7","g8g7",0,55,33,"+0.55/d33"],["Bg5","c1g5",1,201,20,"+2.01/d20"],["Qf8","d8f8",0,47,30,"+0.47/d30"],["Nf5+","e7f5",1,223,21,"+2.23/d21"],["Kh8","g7h8",0,47,31,"+0.47/d31"],["Raxd1","a1d1",1,278,22,"+2.78/d22"],["Qf7","f8f7",0,38,28,"+0.38/d28"],["Bxh4","g5h4",1,312,21,"+3.12/d21"],["Rg8+","a8g8",0,34,29,"+0.34/d29"],["Bg3","h4g3",1,324,20,"+3.24/d20"],["Rg5","g8g5",0,42,28,"+0.42/d28"],["Re7","e1e7",1,287,20,"+2.87/d20"],["Qh5","f7h5",0,24,27,"+0.24/d27"],["Be2","d3e2",1,293,22,"+2.93/d22"],["Bf3","b7f3",0,26,29,"+0.26/d29"],["Bxf3","e2f3",1,299,21,"+2.99/d21"],["Qxf3","h5f3",0,26,27,"+0.26/d27"],["Ne3","f5e3",1,291,22,"+2.91/d22"],["Nf6","d7f6",0,27,28,"+0.27/d28"],["Re1","d1e1",1,321,19,"+3.21/d19"],["Rg7","g5g7",0,27,27,"+0.27/d27"],["Re5","e7e5",1,390,19,"+3.90/d19"],["Nh5","f6h5",0,37,27,"+0.37/d27"],["Ng2","e3g2",1,377,20,"+3.77/d20"],["Nf4","h5f4",0,51,24,"+0.51/d24"],["Nxf4","g2f4",1,408,19,"+4.08/d19"],["Qxf4","f3f4",0,42,27,"+0.42/d27"],["d5","d4d5",1,432,20,"+4.32/d20"],["Qa4","f4a4",0,81,27,"+0.81/d27"],["a3","a2a3",1,416,19,"+4.16/d19"],["Qd4","a4d4",0,102,25,"+1.02/d25"],["b4","b2b4",1,452,20,"+4.52/d20"],["Kh7","h8h7",0,143,26,"+1.43/d26"],["R1e3","e1e3",1,469,19,"+4.69/d19"],["Qd1+","d4d1",0,160,25,"+1.60/d25"],["Kg2","g1g2",1,487,19,"+4.87/d19"],["Kh6","h7h6",0,179,23,"+1.79/d23"],["h3","h2h3",1,495,19,"+4.95/d19"],["Rg5","g7g5",0,179,27,"+1.79/d27"],["Re6+","e5e6",1,495,20,"+4.95/d20"],["Kh7","h6h7",0,180,26,"+1.80/d26"],["Re7+","e6e7",1,497,20,"+4.97/d20"],["Rg7","g5g7",0,150,26,"+1.50/d26"],["R7e5","e7e5",1,473,20,"+4.73/d20"],["Rf7","g7f7",0,138,25,"+1.38/d25"],["R3e4","e3e4",1,499,18,"+4.99/d18"],["Kg7","h7g7",0,181,23,"+1.81/d23"],["Rh4","e4h4",1,492,20,"+4.92/d20"],["Qd3","d1d3",0,149,29,"+1.49/d29"],["Rg4+","h4g4",1,501,20,"+5.01/d20"],["Kf8","g7f8",0,144,27,"+1.44/d27"],["Rge4","g4e4",1,494,19,"+4.94/d19"],["Kg7","f8g7",0,150,24,"+1.50/d24"],["a4","a3a4",1,487,19,"+4.87/d19"],["Rf5","f7f5",0,143,23,"+1.43/d23"],["Re3","e4e3",1,454,17,"+4.54/d17"],["Qb1","d3b1",0,127,26,"+1.27/d26"],["Re7+","e5e7",1,496,17,"+4.96/d17"],["Rf7","f5f7",0,139,26,"+1.39/d26"],["Re8","e7e8",1,464,18,"+4.64/d18"],["Qd1","b1d1",0,105,25,"+1.05/d25"],["Be5+","g3e5",1,566,16,"+5.66/d16"],["Kh6","g7h6",0,235,26,"+2.35/d26"],["Rh8+","e8h8",1,565,16,"+5.65/d16"],["Kg6","h6g6",0,278,24,"+2.78/d24"],["Rd8","h8d8",1,587,18,"+5.87/d18"],["Qc2","d1c2",0,288,26,"+2.88/d26"],["Rg3+","e3g3",1,612,19,"+6.12/d19"],["Kh5","g6h5",0,280,30,"+2.80/d30"],["Bf4","e5f4",1,661,20,"+6.61/d20"],["Qe4+","c2e4",0,305,27,"+3.05/d27"],["Kh2","g2h2",1,691,20,"+6.91/d20"],["Qxf4","e4f4",0,302,25,"+3.02/d25"],["Rh8+","d8h8",1,714,21,"+7.14/d21"],["Qh6","f4h6",0,326,27,"+3.26/d27"],["Rxh6+","h8h6",1,734,21,"+7.34/d21"],["Kxh6","h5h6",0,330,27,"+3.30/d27"],["Kg2","h2g2",1,740,21,"+7.40/d21"],["a5","a7a5",0,334,25,"+3.34/d25"],["bxa5","b4a5",1,828,20,"+8.28/d20"],["bxa5","b6a5",0,346,28,"+3.46/d28"],["Rc3","g3c3",1,751,21,"+7.51/d21"],["Rf4","f7f4",0,293,27,"+2.93/d27"],["Rc6+","c3c6",1,712,22,"+7.12/d22"],["Kg7","h6g7",0,277,24,"+2.77/d24"],["Rxc7+","c6c7",1,708,22,"+7.08/d22"],["Kf6","g7f6",0,277,24,"+2.77/d24"],["Ra7","c7a7",1,733,22,"+7.33/d22"],["Rxa4","f4a4",0,261,23,"+2.61/d23"],["Ra6+","a7a6",1,708,23,"+7.08/d23"],["Ke5","f6e5",0,252,27,"+2.52/d27"],["d6","d5d6",1,730,23,"+7.30/d23"],["Rd4","a4d4",0,268,28,"+2.68/d28"],["Rxa5+","a6a5",1,735,24,"+7.35/d24"],["Kxd6","e5d6",0,268,27,"+2.68/d27"],["Rf5","a5f5",1,746,25,"+7.46/d25"],["Ke6","d6e6",0,318,27,"+3.18/d27"],["Rf8","f5f8",1,718,27,"+7.18/d27"],["Ke7","e6e7",0,318,28,"+3.18/d28"],["Rf3","f8f3",1,721,24,"+7.21/d24"],["Rh4","d4h4",0,326,25,"+3.26/d25"],["Kg3","g2g3",1,759,23,"+7.59/d23"],["Rh8","h4h8",0,326,24,"+3.26/d24"],["Kg4","g3g4",1,794,22,"+7.94/d22"],["Rg8+","h8g8",0,318,29,"+3.18/d29"],["Kh5","g4h5",1,788,22,"+7.88/d22"],["Ke6","e7e6",0,310,28,"+3.10/d28"],["Rg3","f3g3",1,790,22,"+7.90/d22"],["Rh8+","g8h8",0,230,24,"+2.30/d24"],["Kg5","h5g5",1,798,21,"+7.98/d21"],["Rg8+","h8g8",0,238,25,"+2.38/d25"],["Kh6","g5h6",1,832,19,"+8.32/d19"],["Rh8+","g8h8",0,334,25,"+3.34/d25"],["Kg7","h6g7",1,876,20,"+8.76/d20"],["Rh4","h8h4",0,334,27,"+3.34/d27"],["Kg6","g7g6",1,905,21,"+9.05/d21"],["Ke7","e6e7",0,334,28,"+3.34/d28"],["Rf3","g3f3",1,831,26,"+8.31/d26"],["Rh8","h4h8",0,367,25,"+3.67/d25"],["Re3+","f3e3",1,949,21,"+9.49/d21"],["Kf8","e7f8",0,411,25,"+4.11/d25"],["f4","f2f4",1,948,25,"+9.48/d25"],["Rg8+","h8g8",0,443,26,"+4.43/d26"],["Kf6","g6f6",1,934,26,"+9.34/d26"],["Rh8","g8h8",0,491,27,"+4.91/d27"],["Ra3","e3a3",1,942,28,"+9.42/d28"],["Rh6+","h8h6",0,515,27,"+5.15/d27"],["Kg5","f6g5",1,942,27,"+9.42/d27"],["Rb6","h6b6",0,563,29,"+5.63/d29"],["f5","f4f5",1,988,27,"+9.88/d27"],["Rb7","b6b7",0,563,28,"+5.63/d28"],["Ra8+","a3a8",1,970,25,"+9.70/d25"],["Kg7","f8g7",0,571,27,"+5.71/d27"],["h4","h3h4",1,1000,24,"+10.67/d24"],["Rb6","b7b6",0,587,27,"+5.87/d27"],["Ra7+","a8a7",1,1000,22,"+11.21/d22"],["Kg8","g7g8",0,724,22,"+7.24/d22"],["h5","h4h5",1,1000,22,"+11.69/d22"],["Rb1","b6b1",0,756,22,"+7.56/d22"],["Kg6","g5g6",1,1000,21,"+12.44/d21"],["Rg1+","b1g1",0,818,24,"+8.18/d24"],["Kf6","g6f6",1,1000,22,"+12.37/d22"],["Rb1","g1b1",0,835,25,"+8.35/d25"],["Rg7+","a7g7",1,1000,23,"+13.58/d23"],["Kf8","g8f8",0,844,26,"+8.44/d26"],["Rd7","g7d7",1,1000,23,"+13.75/d23"],["Rb6+","b1b6",0,868,27,"+8.68/d27"],["Kg5","f6g5",1,1000,22,"+14.21/d22"],["Kg8","f8g8",0,900,24,"+9.00/d24"],["Rd8+","d7d8",1,1000,25,"+14.49/d25"],["Kh7","g8h7",0,936,23,"+9.36/d23"],["f6","f5f6",1,1000,27,"+14.62/d27"],["Rb5+","b6b5",0,830,23,"+8.30/d23"],["Kg4","g5g4",1,1000,21,"+18.85/d21"],["Rg5+","b5g5",0,987,26,"+9.87/d26"],["Kf4","g4f4",1,1000,23,"+20.59/d23"],["Rg1","g5g1",0,1000,23,"+10.03/d23"],["Kf5","f4f5",1,1000,23,"+21.48/d23"],["Rf1+","g1f1",0,1000,25,"+11.94/d25"],["Ke6","f5e6",1,1000,22,"+22.27/d22"],["Re1+","f1e1",0,1000,25,"+11.94/d25"],["Kd7","e6d7",1,1000,21,"+27.24/d21"],["Rd1+","e1d1",0,1000,25,"+98.30/d25"],["Ke8","d7e8",1,1000,18,"+25.84/d18"],["Kh6","h7h6",0,1000,15,"+98.65/d15"],["Rxd1","d8d1",1,1000,12,"#13/d12"],["Kg5","h6g5",0,1000,36,"#12/d36"],["f7","f6f7",1,1000,11,"#11/d11"],["Kf4","g5f4",0,1000,64,"#10/d64"],["f8=Q+","f7f8",1,1000,9,"#9/d9"],["Ke3","f4e3",0,1000,126,"#8/d126"],["Qf5","f8f5",1,1000,7,"#7/d7"],["Ke2","e3e2",0,1000,126,"#6/d126"],["Qd3+","f5d3",1,1000,5,"#5/d5"],["Kf2","e2f2",0,1000,126,"#4/d126"],["Rd2+","d1d2",1,1000,4,"#3/d4"],["Ke1","f2e1",0,1000,126,"#2/d126"],["Qe2#","d3e2",1,1000,4,"#1/d4","Clean conversion after 109 moves."]],"pgn":"[Event \"Shamata NNUE 1.1.0 vs Berserk 4.5.1 — Round 11 — 14. Nxf7! Queen Sacrifice & Rook Endgame\"]\n[Site \"?\"]\n[Date \"2027.01.01\"]\n[Round \"11\"]\n[White \"Shamata-1.1.0\"]\n[Black \"Berserk-4.5.1\"]\n[Result \"1-0\"]\n[EngineWhiteName \"Shamata NNUE 1.1.0\"]\n[EngineBlackName \"Berserk 4.5.1\"]\n[SetUp \"1\"]\n[FEN \"rnbqkb1r/p1p2pp1/1p2pn2/3p3p/2PP4/2N1PN2/PP3PPP/R1BQKB1R w KQkq - 0 6\"]\n[TimeControl \"180+3\"]\n[PlyCount \"207\"]\n[Termination \"normal\"]\n[GameDuration \"00:15:26\"]\n\n6. Bd3 {[%eval +1.28] d18 3.680s} Bb7 {[%eval +0.68] d23 20.835s}\n7. O-O {[%eval +1.42] d18 4.131s} Nbd7 {[%eval +0.64] d24 11.100s}\n8. cxd5 {[%eval +1.26] d16 4.148s} exd5 {[%eval +0.73] d22 11.849s}\n9. Ng5 {[%eval +1.64] d20 7.127s} Be7 {[%eval +0.53] d23 8.422s}\n10. e4 {[%eval +1.47] d20 5.245s} dxe4 {[%eval +0.58] d26 9.917s}\n11. Ncxe4 {[%eval +1.38] d20 6.861s} O-O {[%eval +0.13] d25 14.574s}\n12. Ng3 {[%eval +1.55] d19 4.231s} g6 {[%eval +0.10] d25 13.548s}\n13. Re1 {[%eval +2.13] d18 5.991s} Nd5 {[%eval +0.30] d24 9.881s}\n14. Nxf7 {[%eval +2.28] d18 8.477s} Rxf7 {[%eval +0.18] d30 15.317s}\n15. Bxg6 {[%eval +2.81] d18 5.814s} Rg7 {[%eval +0.18] d32 9.494s}\n16. Bd3 {[%eval +1.67] d18 5.310s} h4 {[%eval -0.00] d27 8.635s}\n17. Nf5 {[%eval +2.60] d18 9.099s} Rxg2+ {[%eval +0.01] d31 9.968s}\n18. Kxg2 {[%eval +2.47] d18 4.199s} Ne3+ {[%eval +0.42] d31 8.937s}\n19. Kg1 {[%eval +2.91] d18 6.145s} Nxd1 {[%eval +0.42] d31 5.320s}\n20. Nxe7+ {[%eval +2.04] d19 6.869s} Kg7 {[%eval +0.55] d33 11.300s}\n21. Bg5 {[%eval +2.01] d20 6.600s} Qf8 {[%eval +0.47] d30 6.459s}\n22. Nf5+ {[%eval +2.23] d21 8.666s} Kh8 {[%eval +0.47] d31 5.127s}\n23. Raxd1 {[%eval +2.78] d22 10.629s} Qf7 {[%eval +0.38] d28 4.787s}\n24. Bxh4 {[%eval +3.12] d21 5.352s} Rg8+ {[%eval +0.34] d29 10.460s}\n25. Bg3 {[%eval +3.24] d20 3.649s} Rg5 {[%eval +0.42] d28 6.738s}\n26. Re7 {[%eval +2.87] d20 5.782s} Qh5 {[%eval +0.24] d27 6.967s}\n27. Be2 {[%eval +2.93] d22 12.908s} Bf3 {[%eval +0.26] d29 5.071s}\n28. Bxf3 {[%eval +2.99] d21 4.495s} Qxf3 {[%eval +0.26] d27 4.126s}\n29. Ne3 {[%eval +2.91] d22 4.327s} Nf6 {[%eval +0.27] d28 4.434s}\n30. Re1 {[%eval +3.21] d19 4.309s} Rg7 {[%eval +0.27] d27 4.662s}\n31. Re5 {[%eval +3.90] d19 3.717s} Nh5 {[%eval +0.37] d27 7.163s}\n32. Ng2 {[%eval +3.77] d20 6.894s} Nf4 {[%eval +0.51] d24 4.343s}\n33. Nxf4 {[%eval +4.08] d19 4.571s} Qxf4 {[%eval +0.42] d27 5.618s}\n34. d5 {[%eval +4.32] d20 5.754s} Qa4 {[%eval +0.81] d27 9.919s}\n35. a3 {[%eval +4.16] d19 8.994s} Qd4 {[%eval +1.02] d25 5.674s}\n36. b4 {[%eval +4.52] d20 5.132s} Kh7 {[%eval +1.43] d26 8.362s}\n37. R1e3 {[%eval +4.69] d19 11.416s} Qd1+ {[%eval +1.60] d25 4.550s}\n38. Kg2 {[%eval +4.87] d19 3.107s} Kh6 {[%eval +1.79] d23 2.371s}\n39. h3 {[%eval +4.95] d19 3.190s} Rg5 {[%eval +1.79] d27 1.900s}\n40. Re6+ {[%eval +4.95] d20 3.616s} Kh7 {[%eval +1.80] d26 2.115s}\n41. Re7+ {[%eval +4.97] d20 3.535s} Rg7 {[%eval +1.50] d26 2.684s}\n42. R7e5 {[%eval +4.73] d20 10.708s} Rf7 {[%eval +1.38] d25 3.421s}\n43. R3e4 {[%eval +4.99] d18 3.663s} Kg7 {[%eval +1.81] d23 2.905s}\n44. Rh4 {[%eval +4.92] d20 4.404s} Qd3 {[%eval +1.49] d29 5.853s}\n45. Rg4+ {[%eval +5.01] d20 7.669s} Kf8 {[%eval +1.44] d27 4.472s}\n46. Rge4 {[%eval +4.94] d19 2.650s} Kg7 {[%eval +1.50] d24 1.345s}\n47. a4 {[%eval +4.87] d19 4.053s} Rf5 {[%eval +1.43] d23 2.306s}\n48. Re3 {[%eval +4.54] d17 5.456s} Qb1 {[%eval +1.27] d26 4.257s}\n49. Re7+ {[%eval +4.96] d17 2.988s} Rf7 {[%eval +1.39] d26 1.684s}\n50. Re8 {[%eval +4.64] d18 9.443s} Qd1 {[%eval +1.05] d25 2.931s}\n51. Be5+ {[%eval +5.66] d16 4.589s} Kh6 {[%eval +2.35] d26 4.667s}\n52. Rh8+ {[%eval +5.65] d16 3.305s} Kg6 {[%eval +2.78] d24 3.013s}\n53. Rd8 {[%eval +5.87] d18 2.217s} Qc2 {[%eval +2.88] d26 2.816s}\n54. Rg3+ {[%eval +6.12] d19 3.604s} Kh5 {[%eval +2.80] d30 2.530s}\n55. Bf4 {[%eval +6.61] d20 4.364s} Qe4+ {[%eval +3.05] d27 4.343s}\n56. Kh2 {[%eval +6.91] d20 4.383s} Qxf4 {[%eval +3.02] d25 1.720s}\n57. Rh8+ {[%eval +7.14] d21 2.972s} Qh6 {[%eval +3.26] d27 2.154s}\n58. Rxh6+ {[%eval +7.34] d21 7.404s} Kxh6 {[%eval +3.30] d27 0.265s}\n59. Kg2 {[%eval +7.40] d21 2.881s} a5 {[%eval +3.34] d25 2.572s}\n60. bxa5 {[%eval +8.28] d20 3.218s} bxa5 {[%eval +3.46] d28 3.330s}\n61. Rc3 {[%eval +7.51] d21 8.223s} Rf4 {[%eval +2.93] d27 5.152s}\n62. Rc6+ {[%eval +7.12] d22 7.713s} Kg7 {[%eval +2.77] d24 2.361s}\n63. Rxc7+ {[%eval +7.08] d22 2.246s} Kf6 {[%eval +2.77] d24 2.383s}\n64. Ra7 {[%eval +7.33] d22 3.555s} Rxa4 {[%eval +2.61] d23 2.476s}\n65. Ra6+ {[%eval +7.08] d23 7.638s} Ke5 {[%eval +2.52] d27 3.013s}\n66. d6 {[%eval +7.30] d23 3.701s} Rd4 {[%eval +2.68] d28 2.495s}\n67. Rxa5+ {[%eval +7.35] d24 3.077s} Kxd6 {[%eval +2.68] d27 3.323s}\n68. Rf5 {[%eval +7.46] d25 2.789s} Ke6 {[%eval +3.18] d27 5.895s}\n69. Rf8 {[%eval +7.18] d27 2.026s} Ke7 {[%eval +3.18] d28 1.671s}\n70. Rf3 {[%eval +7.21] d24 2.464s} Rh4 {[%eval +3.26] d25 2.590s}\n71. Kg3 {[%eval +7.59] d23 2.432s} Rh8 {[%eval +3.26] d24 2.193s}\n72. Kg4 {[%eval +7.94] d22 2.894s} Rg8+ {[%eval +3.18] d29 5.277s}\n73. Kh5 {[%eval +7.88] d22 1.926s} Ke6 {[%eval +3.10] d28 3.722s}\n74. Rg3 {[%eval +7.90] d22 2.429s} Rh8+ {[%eval +2.30] d24 1.854s}\n75. Kg5 {[%eval +7.98] d21 3.037s} Rg8+ {[%eval +2.38] d25 1.877s}\n76. Kh6 {[%eval +8.32] d19 3.075s} Rh8+ {[%eval +3.34] d25 2.674s}\n77. Kg7 {[%eval +8.76] d20 1.961s} Rh4 {[%eval +3.34] d27 3.508s}\n78. Kg6 {[%eval +9.05] d21 2.784s} Ke7 {[%eval +3.34] d28 2.261s}\n79. Rf3 {[%eval +8.31] d26 3.781s} Rh8 {[%eval +3.67] d25 3.879s}\n80. Re3+ {[%eval +9.49] d21 1.968s} Kf8 {[%eval +4.11] d25 2.454s}\n81. f4 {[%eval +9.48] d25 2.839s} Rg8+ {[%eval +4.43] d26 3.710s}\n82. Kf6 {[%eval +9.34] d26 2.295s} Rh8 {[%eval +4.91] d27 4.211s}\n83. Ra3 {[%eval +9.42] d28 5.101s} Rh6+ {[%eval +5.15] d27 1.711s}\n84. Kg5 {[%eval +9.42] d27 3.781s} Rb6 {[%eval +5.63] d29 3.054s}\n85. f5 {[%eval +9.88] d27 3.227s} Rb7 {[%eval +5.63] d28 4.168s}\n86. Ra8+ {[%eval +9.70] d25 2.462s} Kg7 {[%eval +5.71] d27 3.158s}\n87. h4 {[%eval +10.67] d24 6.214s} Rb6 {[%eval +5.87] d27 2.838s}\n88. Ra7+ {[%eval +11.21] d22 1.855s} Kg8 {[%eval +7.24] d22 1.997s}\n89. h5 {[%eval +11.69] d22 2.023s} Rb1 {[%eval +7.56] d22 3.422s}\n90. Kg6 {[%eval +12.44] d21 2.304s} Rg1+ {[%eval +8.18] d24 2.306s}\n91. Kf6 {[%eval +12.37] d22 1.970s} Rb1 {[%eval +8.35] d25 2.967s}\n92. Rg7+ {[%eval +13.58] d23 5.346s} Kf8 {[%eval +8.44] d26 3.217s}\n93. Rd7 {[%eval +13.75] d23 2.227s} Rb6+ {[%eval +8.68] d27 6.107s}\n94. Kg5 {[%eval +14.21] d22 2.125s} Kg8 {[%eval +9.00] d24 1.359s}\n95. Rd8+ {[%eval +14.49] d25 2.439s} Kh7 {[%eval +9.36] d23 1.868s}\n96. f6 {[%eval +14.62] d27 7.552s} Rb5+ {[%eval +8.30] d23 2.847s}\n97. Kg4 {[%eval +18.85] d21 2.281s} Rg5+ {[%eval +9.87] d26 4.073s}\n98. Kf4 {[%eval +20.59] d23 3.072s} Rg1 {[%eval +10.03] d23 2.447s}\n99. Kf5 {[%eval +21.48] d23 5.225s} Rf1+ {[%eval +11.94] d25 1.851s}\n100. Ke6 {[%eval +22.27] d22 3.802s} Re1+ {[%eval +11.94] d25 2.652s}\n101. Kd7 {[%eval +27.24] d21 6.099s} Rd1+ {[%eval +98.30] d25 6.549s}\n102. Ke8 {[%eval +25.84] d18 2.287s} Kh6 {[%eval +98.65] d15 2.314s}\n103. Rxd1 {[%eval #13] d12 0.103s} Kg5 {[%eval #12] d36 2.624s}\n104. f7 {[%eval #11] d11 0.046s} Kf4 {[%eval #10] d64 1.553s}\n105. f8=Q+ {[%eval #9] d9 0.000s} Ke3 {[%eval #8] d126 1.888s}\n106. Qf5 {[%eval #7] d7 0.006s} Ke2 {[%eval #6] d126 0.025s}\n107. Qd3+ {[%eval #5] d5 0.000s} Kf2 {[%eval #4] d126 0.022s}\n108. Rd2+ {[%eval #3] d4 0.000s} Ke1 {[%eval #2] d126 0.020s}\n109. Qe2# {[%eval #1] d4 0.000s} 1-0\n"},{"id":"r05-counterattack","tab":"R5 · Black 0-1","title":"Round 5 — Sharp Black Counterattack","blurb":"With Black, Shamata seizes the initiative via 10... Nd4 and 14... Bb6, breaks open the kingside (22... Bxh3), and crashes into the 2nd rank (29... Rxa2).","file":"./games/v110-berserk-r05-counterattack.pgn","white":"Berserk-4.5.1","black":"Shamata-1.1.0","result":"0-1","round":"5","duration":"00:10:51","shamataSide":"b","startTurn":"b","startMove":8,"states":["r1bq1rk1/ppp2ppp/2n2n2/2b1p3/4P3/N1P3N1/PP1PB1PP/R1BQK2R","r1bq1rk1/ppp2pp1/2n2n2/2b1p2p/4P3/N1P3N1/PP1PB1PP/R1BQK2R","r1bq1rk1/ppp2pp1/2n2n2/2b1p2B/4P3/N1P3N1/PP1P2PP/R1BQK2R","r2q1rk1/ppp2pp1/2n1bn2/2b1p2B/4P3/N1P3N1/PP1P2PP/R1BQK2R","r2q1rk1/ppp2pp1/2n1bn2/2b1p3/4P3/N1P3N1/PP1PB1PP/R1BQK2R","r2q1rk1/ppp2pp1/4bn2/2b1p3/3nP3/N1P3N1/PP1PB1PP/R1BQK2R","r2q1rk1/ppp2pp1/4bn2/2b1p3/3nP3/N1P3N1/PP1PB1PP/R1BQKR2","r2q1rk1/ppp2pp1/4bn2/2b1p3/4P3/N1P3N1/PP1Pn1PP/R1BQKR2","r2q1rk1/ppp2pp1/4bn2/2b1p3/4P3/N1P3N1/PP1PQ1PP/R1B1KR2","r2q1rk1/ppp2pp1/5n2/2b1p3/4P1b1/N1P3N1/PP1PQ1PP/R1B1KR2","r2q1rk1/ppp2pp1/5n2/2b1p3/2Q1P1b1/N1P3N1/PP1P2PP/R1B1KR2","r2q1rk1/pppn1pp1/8/2b1p3/2Q1P1b1/N1P3N1/PP1P2PP/R1B1KR2","r2q1rk1/pppn1pp1/8/2b1p3/1PQ1P1b1/N1P3N1/P2P2PP/R1B1KR2","r2q1rk1/pppn1pp1/1b6/4p3/1PQ1P1b1/N1P3N1/P2P2PP/R1B1KR2","r2q1rk1/pppn1pp1/1b6/4p3/1PQ1P1b1/N1P3NP/P2P2P1/R1B1KR2","r2q1rk1/pppn1pp1/1b2b3/4p3/1PQ1P3/N1P3NP/P2P2P1/R1B1KR2","r2q1rk1/pppn1pp1/1b2b3/4p3/1P2P3/N1PQ2NP/P2P2P1/R1B1KR2","r4rk1/pppn1pp1/1b2b3/4p3/1P2P2q/N1PQ2NP/P2P2P1/R1B1KR2","r4rk1/pppn1pp1/1b2b3/4p3/1P2P2q/N1PQ1RNP/P2P2P1/R1B1K3","r4rk1/1ppn1pp1/1b2b3/p3p3/1P2P2q/N1PQ1RNP/P2P2P1/R1B1K3","r4rk1/1ppn1pp1/1b2b3/p3p3/1P2P2q/2PQ1RNP/P1NP2P1/R1B1K3","r4rk1/1ppn1pp1/1b2b3/4p3/1p2P2q/2PQ1RNP/P1NP2P1/R1B1K3","r4rk1/1ppn1pp1/1b2b3/4p3/1P2P2q/3Q1RNP/P1NP2P1/R1B1K3","r2r2k1/1ppn1pp1/1b2b3/4p3/1P2P2q/3Q1RNP/P1NP2P1/R1B1K3","r2r2k1/1ppn1pp1/1b2b3/4p3/1P2P2q/5RNP/P1NPQ1P1/R1B1K3","r2r1nk1/1pp2pp1/1b2b3/4p3/1P2P2q/5RNP/P1NPQ1P1/R1B1K3","r2r1nk1/1pp2pp1/1b2b3/4p3/1P2P2q/5RNP/P1NPQ1P1/R1B2K2","r2r2k1/1pp2pp1/1b2b1n1/4p3/1P2P2q/5RNP/P1NPQ1P1/R1B2K2","r2r2k1/1pp2pp1/1b2b1n1/4p3/1P2P2q/3P1RNP/P1N1Q1P1/R1B2K2","r2r2k1/1pp2pp1/1b4n1/4p3/1P2P2q/3P1RNb/P1N1Q1P1/R1B2K2","r2r2k1/1pp2pp1/1b4n1/4p3/1P2P2q/3P1RNP/P1N1Q3/R1B2K2","r2r2k1/1pp2pp1/1b4n1/4p3/1P2P3/3P1RNq/P1N1Q3/R1B2K2","r2r2k1/1pp2pp1/1b4n1/4p3/1P2P3/3P1RNq/P1N1Q3/R1B1K3","r2r2k1/1pp2pp1/1b6/4p3/1P2P2n/3P1RNq/P1N1Q3/R1B1K3","r2r2k1/1pp2pp1/1b6/4p1B1/1P2P2n/3P1RNq/P1N1Q3/R3K3","r2r2k1/1pp2pp1/1b6/4p1B1/1P2P3/3P1nNq/P1N1Q3/R3K3","r2r2k1/1pp2pp1/1b6/4p1B1/1P2P3/3P1QNq/P1N5/R3K3","r2r2k1/1pp2pp1/8/4p1B1/1P1bP3/3P1QNq/P1N5/R3K3","r2r2k1/1pp2pp1/8/4p1B1/1P1bP3/3P1QNq/P1N5/2R1K3","r2r2k1/1pp2pp1/8/4p1B1/1P2P3/3P1QNq/PbN5/2R1K3","r2r2k1/1pp2pp1/8/4p1B1/1P2P3/3P1QNq/PbN5/1R2K3","r2r2k1/1pp2pp1/8/4p1B1/1P2P3/2bP1QNq/P1N5/1R2K3","r2r2k1/1pp2pp1/8/4p3/1P2P3/2bP1QNq/P1NB4/1R2K3","3r2k1/1pp2pp1/8/4p3/1P2P3/2bP1QNq/r1NB4/1R2K3","3r2k1/1pp2pp1/8/4p3/1P2P3/2BP1QNq/r1N5/1R2K3","3r2k1/1pp2pp1/8/4p3/1P2P3/2BP1QNq/2r5/1R2K3","3r2k1/1pp2pp1/8/4B3/1P2P3/3P1QNq/2r5/1R2K3","r5k1/1pp2pp1/8/4B3/1P2P3/3P1QNq/2r5/1R2K3","r5k1/1pp2pp1/8/4BQ2/1P2P3/3P2Nq/2r5/1R2K3","r5k1/1pp2pp1/8/4BQ2/1P2P3/3P2N1/2r4q/1R2K3","r5k1/1pp2pp1/8/4BQ2/1P2P3/3P2N1/2r4q/3RK3","r5k1/1pp3p1/5p2/4BQ2/1P2P3/3P2N1/2r4q/3RK3","r5k1/1pB3p1/5p2/5Q2/1P2P3/3P2N1/2r4q/3RK3","r5k1/1pr3p1/5p2/5Q2/1P2P3/3P2N1/7q/3RK3","r5k1/1pr3p1/5p2/3Q4/1P2P3/3P2N1/7q/3RK3","r6k/1pr3p1/5p2/3Q4/1P2P3/3P2N1/7q/3RK3","r6k/1pr3p1/5p2/7Q/1P2P3/3P2N1/7q/3RK3","r6k/1pr3p1/5p2/7q/1P2P3/3P2N1/8/3RK3","r6k/1pr3p1/5p2/7N/1P2P3/3P4/8/3RK3","r6k/1p4p1/5p2/7N/1P2P3/3P4/2r5/3RK3","r6k/1p4p1/5p2/7N/1P2P3/3P4/2rR4/4K3","7k/1p4p1/5p2/7N/1P2P3/3P4/2rR4/r3K3","7k/1p4p1/5p2/7N/1P2P3/3P4/2rRK3/r7","7k/1p4p1/5p2/7N/1P2P3/3P4/r1rRK3/8","7k/1p4p1/5p2/7N/1P2P3/3P4/r1R1K3/8","7k/1p4p1/5p2/7N/1P2P3/3P4/2r1K3/8","7k/1p4p1/5p2/7N/1P2P3/3PK3/2r5/8","7k/1p4p1/5p2/7N/1P2P3/3PK3/1r6/8","7k/1p4p1/5p2/8/1P2PN2/3PK3/1r6/8","7k/1p4p1/5p2/8/1r2PN2/3PK3/8/8","7k/1p4p1/5p2/8/1r2PN2/3P4/3K4/8","6k1/1p4p1/5p2/8/1r2PN2/3P4/3K4/8","6k1/1p4p1/5p2/3N4/1r2P3/3P4/3K4/8","6k1/1p4p1/5p2/3N4/4P3/1r1P4/3K4/8","6k1/1p4p1/5p2/3N4/4P3/1r1P4/2K5/8","6k1/1p4p1/5p2/3N4/4P3/r2P4/2K5/8","6k1/1p2N1p1/5p2/8/4P3/r2P4/2K5/8","5k2/1p2N1p1/5p2/8/4P3/r2P4/2K5/8","5k2/1p4p1/5pN1/8/4P3/r2P4/2K5/8","8/1p3kp1/5pN1/8/4P3/r2P4/2K5/8","7N/1p3kp1/5p2/8/4P3/r2P4/2K5/8","7N/1p2k1p1/5p2/8/4P3/r2P4/2K5/8","8/1p2k1p1/5pN1/8/4P3/r2P4/2K5/8","8/1p4p1/3k1pN1/8/4P3/r2P4/2K5/8","8/1p4p1/3k1pN1/8/4P3/r2P4/3K4/8","8/6p1/3k1pN1/1p6/4P3/r2P4/3K4/8","8/6p1/3k1pN1/1p6/4P3/r2PK3/8/8","8/6p1/3k1pN1/8/1p2P3/r2PK3/8/8","8/6p1/3k1pN1/8/1p1KP3/r2P4/8/8","8/6p1/3k1pN1/8/1p1KP3/2rP4/8/8","8/6p1/3k1pN1/4P3/1p1K4/2rP4/8/8","8/6p1/3k2N1/4p3/1p1K4/2rP4/8/8","8/6p1/3k4/4N3/1p1K4/2rP4/8/8","8/6p1/3k4/4N3/1p1K4/3P4/2r5/8","8/6p1/3k4/8/1pNK4/3P4/2r5/8","8/6p1/4k3/8/1pNK4/3P4/2r5/8","8/6p1/4k3/N7/1p1K4/3P4/2r5/8","8/8/4k3/N5p1/1p1K4/3P4/2r5/8","8/8/4k3/6p1/1p1K4/1N1P4/2r5/8","8/8/4k3/6p1/1p1K4/1NrP4/8/8","8/8/4k3/6p1/1p1K4/2rP4/3N4/8","8/8/4k3/8/1p1K2p1/2rP4/3N4/8","8/8/4k3/8/1p1K2p1/2rP4/8/5N2","8/8/4k3/8/1p1K2p1/3P4/8/2r2N2","8/8/4k3/8/1p1K2p1/3P4/3N4/2r5","8/8/4k3/8/1p1K4/3P2p1/3N4/2r5","8/8/4k3/8/1p1K4/1N1P2p1/8/2r5","8/8/4k3/8/1p1K4/1N1P4/6p1/2r5","8/8/4k3/8/1p1K4/3P4/6p1/2N5","8/8/4k3/8/1p1K4/3P4/8/2N3q1","8/8/4k3/8/1pK5/3P4/8/2N3q1","8/8/4k3/8/1pK5/3P4/8/2q5","8/8/4k3/8/1K6/3P4/8/2q5","8/8/8/3k4/1K6/3P4/8/2q5","8/8/8/3k4/8/1K1P4/8/2q5","8/8/8/8/3k4/1K1P4/8/2q5","8/8/8/8/K2k4/3P4/8/2q5","8/8/2q5/8/K2k4/3P4/8/8","8/8/2q5/8/3k4/1K1P4/8/8","8/8/8/8/3k4/1KqP4/8/8","8/8/8/8/3k4/2qP4/K7/8","8/8/8/8/1q1k4/3P4/K7/8","8/8/8/8/1q1k4/3P4/8/K7","8/8/8/8/1q6/2kP4/8/K7","8/8/8/8/1q6/2kP4/K7/8","8/8/8/8/8/2kP4/Kq6/8"],"moves":[["h5","h7h5",1,-118,19,"-1.18/d19"],["Bxh5","e2h5",0,-33,30,"-0.33/d30"],["Be6","c8e6",1,-124,19,"-1.24/d19"],["Be2","h5e2",0,-36,26,"-0.36/d26"],["Nd4","c6d4",1,-179,19,"-1.79/d19","Active central knight jump seizing tempo."],["Rf1","h1f1",0,-89,28,"-0.89/d28"],["Nxe2","d4e2",1,-182,20,"-1.82/d20"],["Qxe2","d1e2",0,-91,27,"-0.91/d27"],["Bg4","e6g4",1,-160,22,"-1.60/d22"],["Qc4","e2c4",0,-116,27,"-1.16/d27"],["Nd7","f6d7",1,-171,22,"-1.71/d22"],["b4","b2b4",0,-91,27,"-0.91/d27"],["Bb6","c5b6",1,-219,20,"-2.19/d20","Preserving the bishop pair aimed directly at White's king."],["h3","h2h3",0,-102,28,"-1.02/d28"],["Be6","g4e6",1,-209,21,"-2.09/d21"],["Qd3","c4d3",0,-102,28,"-1.02/d28"],["Qh4","d8h4",1,-265,19,"-2.65/d19"],["Rf3","f1f3",0,-160,24,"-1.60/d24"],["a5","a7a5",1,-291,20,"-2.91/d20"],["Nc2","a3c2",0,-169,27,"-1.69/d27"],["axb4","a5b4",1,-249,18,"-2.49/d18"],["cxb4","c3b4",0,-219,25,"-2.19/d25"],["Rfd8","f8d8",1,-233,20,"-2.33/d20"],["Qe2","d3e2",0,-151,27,"-1.51/d27"],["Nf8","d7f8",1,-240,19,"-2.40/d19"],["Kf1","e1f1",0,-164,30,"-1.64/d30"],["Ng6","f8g6",1,-294,20,"-2.94/d20"],["d3","d2d3",0,-195,33,"-1.95/d33"],["Bxh3","e6h3",1,-304,20,"-3.04/d20","Opening the kingside shelter."],["gxh3","g2h3",0,-135,29,"-1.35/d29"],["Qxh3+","h4h3",1,-283,20,"-2.83/d20"],["Ke1","f1e1",0,-102,32,"-1.02/d32"],["Nh4","g6h4",1,-347,20,"-3.47/d20"],["Bg5","c1g5",0,-102,34,"-1.02/d34"],["Nxf3+","h4f3",1,-363,21,"-3.63/d21"],["Qxf3","e2f3",0,-111,32,"-1.11/d32"],["Bd4","b6d4",1,-358,21,"-3.58/d21"],["Rc1","a1c1",0,-101,33,"-1.01/d33"],["Bb2","d4b2",1,-315,19,"-3.15/d19"],["Rb1","c1b1",0,-155,29,"-1.55/d29"],["Bc3+","b2c3",1,-288,19,"-2.88/d19"],["Bd2","g5d2",0,-154,29,"-1.54/d29"],["Rxa2","a8a2",1,-683,19,"-6.83/d19","Invasion on the second rank seals the game."],["Bxc3","d2c3",0,-74,32,"-0.74/d32"],["Rxc2","a2c2",1,-697,21,"-6.97/d21"],["Bxe5","c3e5",0,-64,30,"-0.64/d30"],["Ra8","d8a8",1,-782,20,"-7.82/d20"],["Qf5","f3f5",0,-436,25,"-4.36/d25"],["Qh2","h3h2",1,-799,21,"-7.99/d21"],["Rd1","b1d1",0,-610,31,"-6.10/d31"],["f6","f7f6",1,-846,21,"-8.46/d21"],["Bxc7","e5c7",0,-490,24,"-4.90/d24"],["Rxc7","c2c7",1,-913,21,"-9.13/d21"],["Qd5+","f5d5",0,-487,29,"-4.87/d29"],["Kh8","g8h8",1,-973,21,"-9.73/d21"],["Qh5+","d5h5",0,-531,27,"-5.31/d27"],["Qxh5","h2h5",1,-1000,21,"-10.10/d21"],["Nxh5","g3h5",0,-539,23,"-5.39/d23"],["Rc2","c7c2",1,-1000,22,"-10.29/d22"],["Rd2","d1d2",0,-547,27,"-5.47/d27"],["Ra1+","a8a1",1,-1000,21,"-10.62/d21"],["Ke2","e1e2",0,-472,25,"-4.72/d25"],["Raa2","a1a2",1,-1000,20,"-10.57/d20"],["Rxc2","d2c2",0,-515,26,"-5.15/d26"],["Rxc2+","a2c2",1,-1000,21,"-10.78/d21"],["Ke3","e2e3",0,-536,24,"-5.36/d24"],["Rb2","c2b2",1,-1000,21,"-10.92/d21"],["Nf4","h5f4",0,-543,24,"-5.43/d24"],["Rxb4","b2b4",1,-1000,21,"-11.14/d21"],["Kd2","e3d2",0,-566,22,"-5.66/d22"],["Kg8","h8g8",1,-1000,21,"-11.64/d21"],["Nd5","f4d5",0,-576,22,"-5.76/d22"],["Rb3","b4b3",1,-1000,21,"-12.32/d21"],["Kc2","d2c2",0,-640,21,"-6.40/d21"],["Ra3","b3a3",1,-1000,20,"-12.59/d20"],["Ne7+","d5e7",0,-662,22,"-6.62/d22"],["Kf8","g8f8",1,-1000,20,"-13.28/d20"],["Ng6+","e7g6",0,-752,23,"-7.52/d23"],["Kf7","f8f7",1,-1000,20,"-14.11/d20"],["Nh8+","g6h8",0,-766,22,"-7.66/d22"],["Ke7","f7e7",1,-1000,20,"-14.64/d20"],["Ng6+","h8g6",0,-776,23,"-7.76/d23"],["Kd6","e7d6",1,-1000,19,"-15.78/d19"],["Kd2","c2d2",0,-768,24,"-7.68/d24"],["b5","b7b5",1,-1000,21,"-15.99/d21"],["Ke3","d2e3",0,-796,21,"-7.96/d21"],["b4","b5b4",1,-1000,19,"-18.30/d19"],["Kd4","e3d4",0,-950,27,"-9.50/d27"],["Rc3","a3c3",1,-1000,21,"-20.53/d21"],["e5+","e4e5",0,-928,24,"-9.28/d24"],["fxe5+","f6e5",1,-1000,20,"-22.28/d20"],["Nxe5","g6e5",0,-944,23,"-9.44/d23"],["Rc2","c3c2",1,-1000,22,"-22.52/d22"],["Nc4+","e5c4",0,-1000,26,"-10.47/d26"],["Ke6","d6e6",1,-1000,21,"-25.40/d21"],["Na5","c4a5",0,-1000,22,"-11.39/d22"],["g5","g7g5",1,-1000,21,"-26.03/d21"],["Nb3","a5b3",0,-1000,22,"-11.77/d22"],["Rc3","c2c3",1,-1000,18,"-27.30/d18"],["Nd2","b3d2",0,-1000,26,"-13.49/d26"],["g4","g5g4",1,-1000,18,"-31.10/d18"],["Nf1","d2f1",0,-1000,24,"-13.49/d24"],["Rc1","c3c1",1,-1000,17,"-36.47/d17"],["Nd2","f1d2",0,-1000,26,"-13.49/d26"],["g3","g4g3",1,-1000,17,"-47.81/d17"],["Nb3","d2b3",0,-1000,22,"-98.50/d22"],["g2","g3g2",1,-1000,16,"-54.92/d16"],["Nxc1","b3c1",0,-1000,27,"#-18/d27"],["g1=Q+","g2g1",1,-1000,14,"#-17/d14"],["Kc4","d4c4",0,-1000,30,"#-16/d30"],["Qxc1+","g1c1",1,-1000,12,"#-15/d12"],["Kxb4","c4b4",0,-1000,30,"#-14/d30"],["Kd5","e6d5",1,-1000,12,"#-13/d12"],["Kb3","b4b3",0,-1000,34,"#-12/d34"],["Kd4","d5d4",1,-1000,11,"#-11/d11"],["Ka4","b3a4",0,-1000,36,"#-10/d36"],["Qc6+","c1c6",1,-1000,9,"#-9/d9"],["Kb3","a4b3",0,-1000,43,"#-8/d43"],["Qc3+","c6c3",1,-1000,7,"#-7/d7"],["Ka2","b3a2",0,-1000,126,"#-6/d126"],["Qb4","c3b4",1,-1000,5,"#-5/d5"],["Ka1","a2a1",0,-1000,126,"#-4/d126"],["Kc3","d4c3",1,-1000,4,"#-3/d4"],["Ka2","a1a2",0,-1000,126,"#-2/d126"],["Qb2#","b4b2",1,-1000,4,"#-1/d4","Checkmate with Black against Berserk 4.5.1."]],"pgn":"[Event \"Shamata NNUE 1.1.0 vs Berserk 4.5.1 — Round 5 — Sharp Black Counterattack\"]\n[Site \"?\"]\n[Date \"2027.01.01\"]\n[Round \"5\"]\n[White \"Berserk-4.5.1\"]\n[Black \"Shamata-1.1.0\"]\n[Result \"0-1\"]\n[EngineWhiteName \"Berserk 4.5.1\"]\n[EngineBlackName \"Shamata NNUE 1.1.0\"]\n[SetUp \"1\"]\n[FEN \"r1bq1rk1/ppp2ppp/2n2n2/2b1p3/4P3/N1P3N1/PP1PB1PP/R1BQK2R b KQ - 4 8\"]\n[TimeControl \"180+3\"]\n[PlyCount \"125\"]\n[Termination \"normal\"]\n[GameDuration \"00:10:51\"]\n\n8... h5 {[%eval -1.18] d19 7.264s} 9. Bxh5 {[%eval -0.33] d30 31.550s}\nBe6 {[%eval -1.24] d19 3.411s} 10. Be2 {[%eval -0.36] d26 13.743s}\nNd4 {[%eval -1.79] d19 7.810s} 11. Rf1 {[%eval -0.89] d28 11.797s}\nNxe2 {[%eval -1.82] d20 4.310s} 12. Qxe2 {[%eval -0.91] d27 11.328s}\nBg4 {[%eval -1.60] d22 6.680s} 13. Qc4 {[%eval -1.16] d27 7.958s}\nNd7 {[%eval -1.71] d22 5.925s} 14. b4 {[%eval -0.91] d27 11.542s}\nBb6 {[%eval -2.19] d20 4.634s} 15. h3 {[%eval -1.02] d28 7.754s}\nBe6 {[%eval -2.09] d21 5.409s} 16. Qd3 {[%eval -1.02] d28 6.604s}\nQh4 {[%eval -2.65] d19 4.710s} 17. Rf3 {[%eval -1.60] d24 9.818s}\na5 {[%eval -2.91] d20 7.872s} 18. Nc2 {[%eval -1.69] d27 9.282s}\naxb4 {[%eval -2.49] d18 4.367s} 19. cxb4 {[%eval -2.19] d25 12.176s}\nRfd8 {[%eval -2.33] d20 13.865s} 20. Qe2 {[%eval -1.51] d27 10.695s}\nNf8 {[%eval -2.40] d19 3.361s} 21. Kf1 {[%eval -1.64] d30 16.402s}\nNg6 {[%eval -2.94] d20 4.309s} 22. d3 {[%eval -1.95] d33 11.109s}\nBxh3 {[%eval -3.04] d20 3.994s} 23. gxh3 {[%eval -1.35] d29 8.362s}\nQxh3+ {[%eval -2.83] d20 4.523s} 24. Ke1 {[%eval -1.02] d32 5.755s}\nNh4 {[%eval -3.47] d20 3.933s} 25. Bg5 {[%eval -1.02] d34 8.377s}\nNxf3+ {[%eval -3.63] d21 6.075s} 26. Qxf3 {[%eval -1.11] d32 4.499s}\nBd4 {[%eval -3.58] d21 7.920s} 27. Rc1 {[%eval -1.01] d33 6.218s}\nBb2 {[%eval -3.15] d19 7.822s} 28. Rb1 {[%eval -1.55] d29 7.299s}\nBc3+ {[%eval -2.88] d19 5.655s} 29. Bd2 {[%eval -1.54] d29 8.512s}\nRxa2 {[%eval -6.83] d19 5.148s} 30. Bxc3 {[%eval -0.74] d32 6.520s}\nRxc2 {[%eval -6.97] d21 6.974s} 31. Bxe5 {[%eval -0.64] d30 6.788s}\nRa8 {[%eval -7.82] d20 4.043s} 32. Qf5 {[%eval -4.36] d25 8.063s}\nQh2 {[%eval -7.99] d21 4.392s} 33. Rd1 {[%eval -6.10] d31 11.479s}\nf6 {[%eval -8.46] d21 5.150s} 34. Bxc7 {[%eval -4.90] d24 1.894s}\nRxc7 {[%eval -9.13] d21 5.535s} 35. Qd5+ {[%eval -4.87] d29 4.586s}\nKh8 {[%eval -9.73] d21 4.408s} 36. Qh5+ {[%eval -5.31] d27 3.415s}\nQxh5 {[%eval -10.10] d21 3.771s} 37. Nxh5 {[%eval -5.39] d23 1.007s}\nRc2 {[%eval -10.29] d22 5.068s} 38. Rd2 {[%eval -5.47] d27 1.943s}\nRa1+ {[%eval -10.62] d21 8.751s} 39. Ke2 {[%eval -4.72] d25 3.448s}\nRaa2 {[%eval -10.57] d20 3.349s} 40. Rxc2 {[%eval -5.15] d26 3.912s}\nRxc2+ {[%eval -10.78] d21 5.510s} 41. Ke3 {[%eval -5.36] d24 1.752s}\nRb2 {[%eval -10.92] d21 5.408s} 42. Nf4 {[%eval -5.43] d24 1.963s}\nRxb4 {[%eval -11.14] d21 11.902s} 43. Kd2 {[%eval -5.66] d22 2.281s}\nKg8 {[%eval -11.64] d21 4.399s} 44. Nd5 {[%eval -5.76] d22 2.800s}\nRb3 {[%eval -12.32] d21 9.457s} 45. Kc2 {[%eval -6.40] d21 3.336s}\nRa3 {[%eval -12.59] d20 3.461s} 46. Ne7+ {[%eval -6.62] d22 2.378s}\nKf8 {[%eval -13.28] d20 7.942s} 47. Ng6+ {[%eval -7.52] d23 7.694s}\nKf7 {[%eval -14.11] d20 3.714s} 48. Nh8+ {[%eval -7.66] d22 1.172s}\nKe7 {[%eval -14.64] d20 5.621s} 49. Ng6+ {[%eval -7.76] d23 2.780s}\nKd6 {[%eval -15.78] d19 3.772s} 50. Kd2 {[%eval -7.68] d24 4.567s}\nb5 {[%eval -15.99] d21 8.133s} 51. Ke3 {[%eval -7.96] d21 1.298s}\nb4 {[%eval -18.30] d19 2.824s} 52. Kd4 {[%eval -9.50] d27 5.453s}\nRc3 {[%eval -20.53] d21 5.245s} 53. e5+ {[%eval -9.28] d24 2.844s}\nfxe5+ {[%eval -22.28] d20 4.175s} 54. Nxe5 {[%eval -9.44] d23 1.117s}\nRc2 {[%eval -22.52] d22 4.431s} 55. Nc4+ {[%eval -10.47] d26 5.065s}\nKe6 {[%eval -25.40] d21 5.964s} 56. Na5 {[%eval -11.39] d22 1.843s}\ng5 {[%eval -26.03] d21 3.289s} 57. Nb3 {[%eval -11.77] d22 1.644s}\nRc3 {[%eval -27.30] d18 2.418s} 58. Nd2 {[%eval -13.49] d26 5.483s}\ng4 {[%eval -31.10] d18 2.423s} 59. Nf1 {[%eval -13.49] d24 3.243s}\nRc1 {[%eval -36.47] d17 2.649s} 60. Nd2 {[%eval -13.49] d26 1.001s}\ng3 {[%eval -47.81] d17 6.012s} 61. Nb3 {[%eval -98.50] d22 4.827s}\ng2 {[%eval -54.92] d16 8.966s} 62. Nxc1 {[%eval #-18] d27 2.888s}\ng1=Q+ {[%eval #-17] d14 1.243s} 63. Kc4 {[%eval #-16] d30 2.125s}\nQxc1+ {[%eval #-15] d12 0.034s} 64. Kxb4 {[%eval #-14] d30 2.117s}\nKd5 {[%eval #-13] d12 0.071s} 65. Kb3 {[%eval #-12] d34 2.017s}\nKd4 {[%eval #-11] d11 0.011s} 66. Ka4 {[%eval #-10] d36 1.905s} Qc6+ {[%eval #-9] d9 0.011s}\n67. Kb3 {[%eval #-8] d43 2.687s} Qc3+ {[%eval #-7] d7 0.000s}\n68. Ka2 {[%eval #-6] d126 0.054s} Qb4 {[%eval #-5] d5 0.000s}\n69. Ka1 {[%eval #-4] d126 0.021s} Kc3 {[%eval #-3] d4 0.000s}\n70. Ka2 {[%eval #-2] d126 0.018s} Qb2# {[%eval #-1] d4 0.000s} 0-1\n"},{"id":"r06-escape","tab":"R6 · Draw Escape","title":"Round 6 — Perpetual Check Rescue from −9.18","blurb":"Down to −9.18 on its own evaluation, Shamata refuses to fold, generates counterplay against White's king (36... g5 / 38... Qxg4+), and saves a perpetual check draw.","file":"./games/v110-berserk-r06-escape.pgn","white":"Berserk-4.5.1","black":"Shamata-1.1.0","result":"1/2-1/2","round":"6","duration":"00:10:10","shamataSide":"b","startTurn":"w","startMove":6,"states":["rnbqkbnr/4ppp1/2p4p/pp1p4/3P4/1P1BPN2/P1P2PPP/RNBQK2R","rnbqkbnr/4ppp1/2p4p/pp1p4/P2P4/1P1BPN2/2P2PPP/RNBQK2R","rnbqkbnr/4ppp1/2p4p/p2p4/Pp1P4/1P1BPN2/2P2PPP/RNBQK2R","rnbqkbnr/4ppp1/2p4p/p2p4/PpPP4/1P1BPN2/5PPP/RNBQK2R","rnbqkbnr/4ppp1/2p4p/p2p4/P2P4/1PpBPN2/5PPP/RNBQK2R","rnbqkbnr/4ppp1/2p4p/p2p4/P2P4/BPpBPN2/5PPP/RN1QK2R","rn1qkbnr/4ppp1/2p4p/p2p4/P2P2b1/BPpBPN2/5PPP/RN1QK2R","rn1qkbnr/4ppp1/2p4p/p2p4/P2P2b1/BPNBPN2/5PPP/R2QK2R","r2qkbnr/3nppp1/2p4p/p2p4/P2P2b1/BPNBPN2/5PPP/R2QK2R","r2qkbnr/3nppp1/2p4p/p2p4/P2P2b1/BPNBPN2/5PPP/R2Q1RK1","r2qkbnr/3n1pp1/2p4p/p2pp3/P2P2b1/BPNBPN2/5PPP/R2Q1RK1","r2qkBnr/3n1pp1/2p4p/p2pp3/P2P2b1/1PNBPN2/5PPP/R2Q1RK1","r2q1knr/3n1pp1/2p4p/p2pp3/P2P2b1/1PNBPN2/5PPP/R2Q1RK1","r2q1knr/3n1pp1/2p4p/p2pp3/P2P2b1/1PN1PN2/4BPPP/R2Q1RK1","r2q1knr/3n1pp1/2p4p/p2pp3/P2P4/1PN1Pb2/4BPPP/R2Q1RK1","r2q1knr/3n1pp1/2p4p/p2pp3/P2P4/1PN1PB2/5PPP/R2Q1RK1","r2q1knr/3n1pp1/2p4p/p2p4/P2Pp3/1PN1PB2/5PPP/R2Q1RK1","r2q1knr/3n1pp1/2p4p/p2p4/P2Pp3/1PN1P3/4BPPP/R2Q1RK1","r4knr/3nqpp1/2p4p/p2p4/P2Pp3/1PN1P3/4BPPP/R2Q1RK1","r4knr/3nqpp1/2p4p/p2p4/P2Pp3/1P2P3/N3BPPP/R2Q1RK1","r4knr/3nqp2/2p3pp/p2p4/P2Pp3/1P2P3/N3BPPP/R2Q1RK1","r4knr/3nqp2/2p3pp/p2p4/P2Pp3/1P2P3/N2QBPPP/R4RK1","r5nr/3nqpk1/2p3pp/p2p4/P2Pp3/1P2P3/N2QBPPP/R4RK1","r5nr/3nqpk1/2p3pp/p2p4/PP1Pp3/4P3/N2QBPPP/R4RK1","r5nr/3nqpk1/2p3pp/3p4/Pp1Pp3/4P3/N2QBPPP/R4RK1","r5nr/3nqpk1/2p3pp/3p4/PN1Pp3/4P3/3QBPPP/R4RK1","r5nr/3n1pk1/2pq2pp/3p4/PN1Pp3/4P3/3QBPPP/R4RK1","r5nr/3n1pk1/N1pq2pp/3p4/P2Pp3/4P3/3QBPPP/R4RK1","6nr/r2n1pk1/N1pq2pp/3p4/P2Pp3/4P3/3QBPPP/R4RK1","6nr/r2n1pk1/N1pq2pp/P2p4/3Pp3/4P3/3QBPPP/R4RK1","7r/r2n1pk1/N1pq1npp/P2p4/3Pp3/4P3/3QBPPP/R4RK1","7r/r2n1pk1/N1pq1npp/P2p4/1Q1Pp3/4P3/4BPPP/R4RK1","7r/r2n1pk1/N1p1qnpp/P2p4/1Q1Pp3/4P3/4BPPP/R4RK1","7r/r2n1pk1/2p1qnpp/P1Np4/1Q1Pp3/4P3/4BPPP/R4RK1","7r/r4pk1/2p1qnpp/P1np4/1Q1Pp3/4P3/4BPPP/R4RK1","7r/r4pk1/2p1qnpp/P1Qp4/3Pp3/4P3/4BPPP/R4RK1","r7/r4pk1/2p1qnpp/P1Qp4/3Pp3/4P3/4BPPP/R4RK1","r7/r4pk1/2p1qnpp/P1Qp4/R2Pp3/4P3/4BPPP/5RK1","r7/r2n1pk1/2p1q1pp/P1Qp4/R2Pp3/4P3/4BPPP/5RK1","r7/r2n1pk1/2p1q1pp/P2p4/R2Pp3/2Q1P3/4BPPP/5RK1","r7/r2n1pk1/2p2qpp/P2p4/R2Pp3/2Q1P3/4BPPP/5RK1","r7/r2n1pk1/2p2qpp/P2p4/R2Pp3/2Q1P3/4BPPP/2R3K1","r7/2rn1pk1/2p2qpp/P2p4/R2Pp3/2Q1P3/4BPPP/2R3K1","r7/2rn1pk1/2p2qpp/P2p4/R2Pp3/Q3P3/4BPPP/2R3K1","8/r1rn1pk1/2p2qpp/P2p4/R2Pp3/Q3P3/4BPPP/2R3K1","8/r1rn1pk1/P1p2qpp/3p4/R2Pp3/Q3P3/4BPPP/2R3K1","8/r1r2pk1/Pnp2qpp/3p4/R2Pp3/Q3P3/4BPPP/2R3K1","8/r1r2pk1/Pnp2qpp/3p4/1R1Pp3/Q3P3/4BPPP/2R3K1","2n5/r1r2pk1/P1p2qpp/3p4/1R1Pp3/Q3P3/4BPPP/2R3K1","1Rn5/r1r2pk1/P1p2qpp/3p4/3Pp3/Q3P3/4BPPP/2R3K1","1Rnq4/r1r2pk1/P1p3pp/3p4/3Pp3/Q3P3/4BPPP/2R3K1","1Rnq4/r1r2pk1/P1p3pp/2Qp4/3Pp3/4P3/4BPPP/2R3K1","1Rn5/r1rq1pk1/P1p3pp/2Qp4/3Pp3/4P3/4BPPP/2R3K1","1Rn5/r1rq1pk1/P1p3pp/2Qp4/3Pp3/4P2P/4BPP1/2R3K1","1Rn5/r1rq1pk1/P1p3p1/2Qp3p/3Pp3/4P2P/4BPP1/2R3K1","1Rn5/r1rq1pk1/P1p3p1/2Qp3p/3Pp2P/4P3/4BPP1/2R3K1","1Rn5/r1r2pk1/P1p3p1/2Qp1q1p/3Pp2P/4P3/4BPP1/2R3K1","1Rn5/r1r2pk1/P1p3p1/2Qp1q1p/3Pp2P/4P1P1/4BP2/2R3K1","1Rn5/r1r2pk1/P1p1q1p1/2Qp3p/3Pp2P/4P1P1/4BP2/2R3K1","1Rn5/r1r2pk1/P1p1q1p1/2Qp3p/3Pp2P/4P1P1/4BP2/1R4K1","1Rn5/r1rq1pk1/P1p3p1/2Qp3p/3Pp2P/4P1P1/4BP2/1R4K1","1Rn5/r1rq1pk1/P1p3p1/2Qp3p/3Pp2P/4P1P1/5P2/1R3BK1","1Rn5/r1rq1pk1/P1p5/2Qp2pp/3Pp2P/4P1P1/5P2/1R3BK1","1Rn5/r1rq1pk1/P1p5/2Qp2Pp/3Pp3/4P1P1/5P2/1R3BK1","1Rn5/r1rq1pk1/P1p5/2Qp2P1/3Pp2p/4P1P1/5P2/1R3BK1","1Rn5/r1rq1pk1/P1p5/2Qp2P1/3Pp1Pp/4P3/5P2/1R3BK1","1Rn5/r1r2pk1/P1p5/2Qp2P1/3Pp1qp/4P3/5P2/1R3BK1","1Rn5/r1r2pk1/P1p5/2Qp2P1/3Pp1qp/4P3/5P1K/1R3B2","1Rn5/r1r2pk1/P1p5/2Qp2P1/3Pp1q1/4P2p/5P1K/1R3B2","1Rn5/r1r2pk1/P1p5/2Qp2P1/3Pp1q1/4P2p/1R3P1K/5B2","1Rn5/2r2pk1/r1p5/2Qp2P1/3Pp1q1/4P2p/1R3P1K/5B2","1Rn5/2r2pk1/r1p5/2Qp2P1/3Pp1q1/4PP1p/1R5K/5B2","1Rn5/2r2pk1/r1p5/2Qp2P1/3Pp3/4Pq1p/1R5K/5B2","1Rn5/2r2pk1/B1p5/2Qp2P1/3Pp3/4Pq1p/1R5K/8","1Rn5/2r2pk1/B1p5/2Qp2P1/3Pp3/4q2p/1R5K/8","1RB5/2r2pk1/2p5/2Qp2P1/3Pp3/4q2p/1R5K/8","1RB5/2r2pk1/2p5/2Qp2P1/3Ppq2/7p/1R5K/8","1RB5/2r2pk1/2p5/2Qp2P1/3Ppq2/7K/1R6/8","1RB5/2r2pk1/2p5/2Qp2P1/3Pp3/5q1K/1R6/8","1RB5/2r2pk1/2p5/2Qp2P1/3Pp2K/5q2/1R6/8","1Rr5/5pk1/2p5/2Qp2P1/3Pp2K/5q2/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Pp2K/5q2/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Ppq1K/8/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Ppq2/7K/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Pp3/5q1K/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Pp3/5q2/1R5K/8","2R5/5pk1/2p5/2Qp2P1/3Ppq2/8/1R5K/8","2R5/5pk1/2p5/2Qp2P1/3Ppq2/7K/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Pp3/5q1K/1R6/8","2R5/5pk1/2p5/2Qp2P1/3Pp3/5q2/1R5K/8","2R5/5pk1/2p5/2Qp2P1/3Ppq2/8/1R5K/8","2R5/5pk1/2p5/2Qp2P1/3Ppq2/8/1R6/7K","2R5/5pk1/2p5/2Qp2P1/3Pp3/8/1R6/5q1K","2R5/5pk1/2p5/2Qp2P1/3Pp3/8/1R5K/5q2","2R5/5pk1/2p5/2Qp2P1/3Ppq2/8/1R5K/8"],"moves":[["a4","a2a4",0,97,21,"+0.97/d21"],["b4","b5b4",1,21,19,"+0.21/d19"],["c4","c2c4",0,85,22,"+0.85/d22"],["bxc3","b4c3",1,6,19,"+0.06/d19"],["Ba3","c1a3",0,82,23,"+0.82/d23"],["Bg4","c8g4",1,-13,20,"-0.13/d20"],["Nxc3","b1c3",0,37,25,"+0.37/d25"],["Nd7","b8d7",1,-21,21,"-0.21/d21"],["O-O","e1g1",0,19,25,"+0.19/d25"],["e5","e7e5",1,-24,21,"-0.24/d21"],["Bxf8","a3f8",0,28,25,"+0.28/d25"],["Kxf8","e8f8",1,-40,20,"-0.40/d20"],["Be2","d3e2",0,49,27,"+0.49/d27"],["Bxf3","g4f3",1,-60,20,"-0.60/d20"],["Bxf3","e2f3",0,57,25,"+0.57/d25"],["e4","e5e4",1,-80,20,"-0.80/d20"],["Be2","f3e2",0,62,24,"+0.62/d24"],["Qe7","d8e7",1,-46,21,"-0.46/d21"],["Na2","c3a2",0,108,24,"+1.08/d24"],["g6","g7g6",1,-112,21,"-1.12/d21"],["Qd2","d1d2",0,120,23,"+1.20/d23"],["Kg7","f8g7",1,-108,22,"-1.08/d22"],["b4","b3b4",0,138,25,"+1.38/d25"],["axb4","a5b4",1,-110,22,"-1.10/d22"],["Nxb4","a2b4",0,170,29,"+1.70/d29"],["Qd6","e7d6",1,-91,23,"-0.91/d23"],["Na6","b4a6",0,156,28,"+1.56/d28"],["Ra7","a8a7",1,-81,23,"-0.81/d23"],["a5","a4a5",0,124,27,"+1.24/d27"],["Ngf6","g8f6",1,-76,23,"-0.76/d23"],["Qb4","d2b4",0,170,29,"+1.70/d29"],["Qe6","d6e6",1,-58,27,"-0.58/d27"],["Nc5","a6c5",0,170,30,"+1.70/d30"],["Nxc5","d7c5",1,-58,28,"-0.58/d28"],["Qxc5","b4c5",0,170,31,"+1.70/d31"],["Rha8","h8a8",1,-50,27,"-0.50/d27"],["Ra4","a1a4",0,170,32,"+1.70/d32"],["Nd7","f6d7",1,-77,22,"-0.77/d22"],["Qc3","c5c3",0,152,30,"+1.52/d30"],["Qf6","e6f6",1,-65,23,"-0.65/d23"],["Rc1","f1c1",0,152,31,"+1.52/d31"],["Rc7","a7c7",1,-56,24,"-0.56/d24"],["Qa3","c3a3",0,170,26,"+1.70/d26"],["Raa7","a8a7",1,-57,24,"-0.57/d24"],["a6","a5a6",0,205,26,"+2.05/d26"],["Nb6","d7b6",1,-54,26,"-0.54/d26"],["Rb4","a4b4",0,207,27,"+2.07/d27"],["Nc8","b6c8",1,33,26,"+0.33/d26"],["Rb8","b4b8",0,234,28,"+2.34/d28"],["Qd8","f6d8",1,200,27,"+2.00/d27"],["Qc5","a3c5",0,238,31,"+2.38/d31"],["Qd7","d8d7",1,240,26,"+2.40/d26"],["h3","h2h3",0,244,33,"+2.44/d33"],["h5","h6h5",1,244,22,"+2.44/d22"],["h4","h3h4",0,253,33,"+2.53/d33"],["Qf5","d7f5",1,264,24,"+2.64/d24"],["g3","g2g3",0,253,32,"+2.53/d32"],["Qe6","f5e6",1,374,24,"+3.74/d24"],["Rcb1","c1b1",0,253,34,"+2.53/d34"],["Qd7","e6d7",1,381,27,"+3.81/d27"],["Bf1","e2f1",0,253,33,"+2.53/d33"],["g5","g6g5",1,357,22,"+3.57/d22","Desperate kingside counterplay."],["hxg5","h4g5",0,444,33,"+4.44/d33"],["h4","h5h4",1,442,19,"+4.42/d19"],["g4","g3g4",0,448,32,"+4.48/d32"],["Qxg4+","d7g4",1,441,21,"+4.41/d21","Breaking through the king shelter."],["Kh2","g1h2",0,462,32,"+4.62/d32"],["h3","h4h3",1,580,21,"+5.80/d21"],["R1b2","b1b2",0,612,28,"+6.12/d28"],["Rxa6","a7a6",1,514,20,"+5.14/d20"],["f3","f2f3",0,696,28,"+6.96/d28"],["Qxf3","g4f3",1,550,20,"+5.50/d20","Forcing perpetual check threats after 42. Bxa6 Qxe3."],["Bxa6","f1a6",0,695,28,"+6.95/d28"],["Qxe3","f3e3",1,734,20,"+7.34/d20"],["Bxc8","a6c8",0,728,28,"+7.28/d28"],["Qf4+","e3f4",1,766,21,"+7.66/d21"],["Kxh3","h2h3",0,748,26,"+7.48/d26"],["Qf3+","f4f3",1,808,20,"+8.08/d20"],["Kh4","h3h4",0,789,26,"+7.89/d26"],["Rxc8","c7c8",1,789,20,"+7.89/d20"],["Rxc8","b8c8",0,797,26,"+7.97/d26"],["Qf4+","f3f4",1,849,22,"+8.49/d22"],["Kh3","h4h3",0,827,28,"+8.27/d28"],["Qf3+","f4f3",1,826,21,"+8.26/d21"],["Kh2","h3h2",0,843,27,"+8.43/d27"],["Qf4+","f3f4",1,881,20,"+8.81/d20"],["Kh3","h2h3",0,853,28,"+8.53/d28"],["Qf3+","f4f3",1,895,22,"+8.95/d22"],["Kh2","h3h2",0,853,28,"+8.53/d28"],["Qf4+","f3f4",1,918,20,"+9.18/d20"],["Kh1","h2h1",0,853,28,"+8.53/d28"],["Qf1+","f4f1",1,0,31,"-0.00/d31"],["Kh2","h1h2",0,0,38,"+0.00/d38"],["Qf4+","f1f4",1,0,42,"-0.00/d42","Draw by threefold repetition."]],"pgn":"[Event \"Shamata NNUE 1.1.0 vs Berserk 4.5.1 — Round 6 — Perpetual Check Rescue from −9.18\"]\n[Site \"?\"]\n[Date \"2027.01.01\"]\n[Round \"6\"]\n[White \"Berserk-4.5.1\"]\n[Black \"Shamata-1.1.0\"]\n[Result \"1/2-1/2\"]\n[EngineWhiteName \"Berserk 4.5.1\"]\n[EngineBlackName \"Shamata NNUE 1.1.0\"]\n[SetUp \"1\"]\n[FEN \"rnbqkbnr/4ppp1/2p4p/pp1p4/3P4/1P1BPN2/P1P2PPP/RNBQK2R w KQkq - 0 6\"]\n[TimeControl \"180+3\"]\n[PlyCount \"94\"]\n[Termination \"normal\"]\n[GameDuration \"00:10:10\"]\n\n6. a4 {[%eval +0.97] d21 15.180s} b4 {[%eval +0.21] d19 4.087s}\n7. c4 {[%eval +0.85] d22 8.691s} bxc3 {[%eval +0.06] d19 4.449s}\n8. Ba3 {[%eval +0.82] d23 10.658s} Bg4 {[%eval -0.13] d20 3.374s}\n9. Nxc3 {[%eval +0.37] d25 21.484s} Nd7 {[%eval -0.21] d21 6.931s}\n10. O-O {[%eval +0.19] d25 9.566s} e5 {[%eval -0.24] d21 6.143s}\n11. Bxf8 {[%eval +0.28] d25 12.870s} Kxf8 {[%eval -0.40] d20 4.011s}\n12. Be2 {[%eval +0.49] d27 12.284s} Bxf3 {[%eval -0.60] d20 4.059s}\n13. Bxf3 {[%eval +0.57] d25 11.079s} e4 {[%eval -0.80] d20 4.772s}\n14. Be2 {[%eval +0.62] d24 8.163s} Qe7 {[%eval -0.46] d21 8.528s}\n15. Na2 {[%eval +1.08] d24 7.125s} g6 {[%eval -1.12] d21 6.468s}\n16. Qd2 {[%eval +1.20] d23 6.841s} Kg7 {[%eval -1.08] d22 6.724s}\n17. b4 {[%eval +1.38] d25 9.633s} axb4 {[%eval -1.10] d22 4.312s}\n18. Nxb4 {[%eval +1.70] d29 10.559s} Qd6 {[%eval -0.91] d23 7.337s}\n19. Na6 {[%eval +1.56] d28 6.613s} Ra7 {[%eval -0.81] d23 6.084s}\n20. a5 {[%eval +1.24] d27 6.352s} Ngf6 {[%eval -0.76] d23 5.658s}\n21. Qb4 {[%eval +1.70] d29 5.370s} Qe6 {[%eval -0.58] d27 5.508s}\n22. Nc5 {[%eval +1.70] d30 6.426s} Nxc5 {[%eval -0.58] d28 4.365s}\n23. Qxc5 {[%eval +1.70] d31 5.164s} Rha8 {[%eval -0.50] d27 9.315s}\n24. Ra4 {[%eval +1.70] d32 5.103s} Nd7 {[%eval -0.77] d22 6.035s}\n25. Qc3 {[%eval +1.52] d30 5.820s} Qf6 {[%eval -0.65] d23 7.536s}\n26. Rc1 {[%eval +1.52] d31 7.320s} Rc7 {[%eval -0.56] d24 6.972s}\n27. Qa3 {[%eval +1.70] d26 4.977s} Raa7 {[%eval -0.57] d24 5.247s}\n28. a6 {[%eval +2.05] d26 5.530s} Nb6 {[%eval -0.54] d26 13.872s}\n29. Rb4 {[%eval +2.07] d27 6.421s} Nc8 {[%eval +0.33] d26 6.141s}\n30. Rb8 {[%eval +2.34] d28 5.559s} Qd8 {[%eval +2.00] d27 11.805s}\n31. Qc5 {[%eval +2.38] d31 4.518s} Qd7 {[%eval +2.40] d26 8.565s}\n32. h3 {[%eval +2.44] d33 4.384s} h5 {[%eval +2.44] d22 6.816s}\n33. h4 {[%eval +2.53] d33 4.337s} Qf5 {[%eval +2.64] d24 11.430s}\n34. g3 {[%eval +2.53] d32 4.284s} Qe6 {[%eval +3.74] d24 5.075s}\n35. Rcb1 {[%eval +2.53] d34 4.265s} Qd7 {[%eval +3.81] d27 5.077s}\n36. Bf1 {[%eval +2.53] d33 4.215s} g5 {[%eval +3.57] d22 10.654s}\n37. hxg5 {[%eval +4.44] d33 8.559s} h4 {[%eval +4.42] d19 3.354s}\n38. g4 {[%eval +4.48] d32 13.282s} Qxg4+ {[%eval +4.41] d21 8.745s}\n39. Kh2 {[%eval +4.62] d32 5.719s} h3 {[%eval +5.80] d21 8.864s}\n40. R1b2 {[%eval +6.12] d28 5.412s} Rxa6 {[%eval +5.14] d20 4.667s}\n41. f3 {[%eval +6.96] d28 3.673s} Qxf3 {[%eval +5.50] d20 9.126s}\n42. Bxa6 {[%eval +6.95] d28 4.088s} Qxe3 {[%eval +7.34] d20 8.687s}\n43. Bxc8 {[%eval +7.28] d28 5.168s} Qf4+ {[%eval +7.66] d21 6.878s}\n44. Kxh3 {[%eval +7.48] d26 3.118s} Qf3+ {[%eval +8.08] d20 3.813s}\n45. Kh4 {[%eval +7.89] d26 3.589s} Rxc8 {[%eval +7.89] d20 3.279s}\n46. Rxc8 {[%eval +7.97] d26 2.857s} Qf4+ {[%eval +8.49] d22 5.721s}\n47. Kh3 {[%eval +8.27] d28 3.493s} Qf3+ {[%eval +8.26] d21 2.918s}\n48. Kh2 {[%eval +8.43] d27 2.749s} Qf4+ {[%eval +8.81] d20 2.664s}\n49. Kh3 {[%eval +8.53] d28 2.878s} Qf3+ {[%eval +8.95] d22 5.500s}\n50. Kh2 {[%eval +8.53] d28 2.854s} Qf4+ {[%eval +9.18] d20 2.443s}\n51. Kh1 {[%eval +8.53] d28 2.895s} Qf1+ {[%eval -0.00] d31 7.614s}\n52. Kh2 {[%eval +0.00] d38 0.256s} Qf4+ {[%eval -0.00] d42 7.284s} 1/2-1/2\n"}];
  /*__HIGHLIGHT_GAMES_END__*/

  const SVG_NS = "http://www.w3.org/2000/svg";
  const FILES = "abcdefgh";
  const SQ = 52;
  const BOARD_PX = SQ * 8;
  const CLAMP_CP = 1000;

  // Original minimal Staunton-inspired geometric SVG paths (viewBox 0 0 40 40), GPL-3.0-only.
  const PIECE_SHAPES = {
    K: [
      "M19 4h2v3h3v2h-3v3h-2V9h-3V7h3z",
      "M20 12c-5.5 0-9 3.6-9 8.2 0 3.2 1.6 5.6 3.5 7.3L13 33h14l-1.5-5.5c1.9-1.7 3.5-4.1 3.5-7.3 0-4.6-3.5-8.2-9-8.2z",
      "M11 33h18v3H11z",
    ],
    Q: [
      "M9 13l4.5 11L17 11l3 13 3-13 3.5 13L31 13l-3 19H12z",
      "M11 32h18v4H11z",
    ],
    R: [
      "M10 9h4v4h4V9h4v4h4V9h4v6l-3 3v11l2 3H11l2-3V18l-3-3z",
      "M10 32h20v4H10z",
    ],
    B: [
      "M20 6a2.3 2.3 0 1 0 0 4.6A2.3 2.3 0 0 0 20 6z",
      "M20 11c-4.4 3.4-7 7.6-7 12.2 0 3.1 1.6 5.5 3.6 6.8h6.8c2-1.3 3.6-3.7 3.6-6.8 0-4.6-2.6-8.8-7-12.2zm-1 6.5h2v4h3v2h-3v3h-2v-3h-3v-2h3z",
      "M11 31h18v5H11z",
    ],
    N: [
      "M13 31c0-6 2.8-10.2 5.4-13.2-1.5.7-3.4 2.2-4.8 3.6l-2.6-3.2c2.2-3.4 4.8-6.4 7.8-8.2l1.2-3 3 2.2c4.4 1.3 7 5.2 7 10.6 0 4.4-1 8.4-2.2 11.2z",
      "M11 31h19v5H11z",
    ],
    P: [
      "M20 9.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z",
      "M14.5 31c.6-5.2 2.4-8.8 3.5-12h4c1.1 3.2 2.9 6.8 3.5 12z",
      "M11.5 31h17v5h-17z",
    ],
  };

  function el(tag, attrs, text) {
    const node = document.createElement(tag);
    if (attrs) {
      Object.keys(attrs).forEach(function (k) {
        node.setAttribute(k, String(attrs[k]));
      });
    }
    if (text !== undefined && text !== null) node.textContent = String(text);
    return node;
  }

  function svgEl(tag, attrs) {
    const node = document.createElementNS(SVG_NS, tag);
    if (attrs) {
      Object.keys(attrs).forEach(function (k) {
        node.setAttribute(k, String(attrs[k]));
      });
    }
    return node;
  }

  function parsePlacement(placement) {
    const rows = placement.split("/");
    const grid = [];
    for (let r = 0; r < 8; r += 1) {
      const row = [];
      const line = rows[r] || "";
      for (let i = 0; i < line.length; i += 1) {
        const ch = line[i];
        if (ch >= "1" && ch <= "8") {
          const n = parseInt(ch, 10);
          for (let j = 0; j < n; j += 1) row.push("");
        } else {
          row.push(ch);
        }
      }
      grid.push(row);
    }
    return grid;
  }

  function sqIndex(sq) {
    if (!sq || sq.length < 2) return null;
    const c = FILES.indexOf(sq[0]);
    const r = 8 - parseInt(sq[1], 10);
    if (c < 0 || r < 0 || r > 7) return null;
    return [r, c];
  }

  function mountViewer(root) {
    if (!root || !HIGHLIGHT_GAMES.length) return;

    let gameIdx = 0;
    let ply = 0;
    let flipped = false;
    let timer = null;

    const tabsEl = el("div", { class: "pv-tabs", role: "tablist" });
    const headerEl = el("div", { class: "pv-head" });
    const titleEl = el("h3", { class: "pv-title" });
    const metaEl = el("div", { class: "pv-meta" });
    const blurbEl = el("p", { class: "pv-blurb" });
    headerEl.append(titleEl, metaEl, blurbEl);

    const layoutEl = el("div", { class: "pv-grid" });
    const boardCol = el("div", { class: "pv-board-col" });
    const boardSvg = svgEl("svg", {
      viewBox: "0 0 " + BOARD_PX + " " + BOARD_PX,
      class: "pv-board",
      role: "img",
      "aria-label": "Chessboard replay",
    });

    const controlsEl = el("div", { class: "pv-controls" });
    const btnFirst = el("button", { type: "button", class: "pv-btn", title: "Start (Home)" }, "|<");
    const btnPrev = el("button", { type: "button", class: "pv-btn", title: "Previous (←)" }, "<");
    const btnPlay = el("button", { type: "button", class: "pv-btn pv-btn-play", title: "Auto-play" }, "Play");
    const btnNext = el("button", { type: "button", class: "pv-btn", title: "Next (→)" }, ">");
    const btnLast = el("button", { type: "button", class: "pv-btn", title: "End (End)" }, ">|");
    const btnFlip = el("button", { type: "button", class: "pv-btn", title: "Flip board" }, "Flip");
    controlsEl.append(btnFirst, btnPrev, btnPlay, btnNext, btnLast, btnFlip);

    const evalReadout = el("div", { class: "pv-readout" });
    const chartWrap = el("div", { class: "pv-chart-wrap" });
    const chartSvg = svgEl("svg", {
      viewBox: "0 0 420 96",
      class: "pv-chart",
      role: "img",
      "aria-label": "Evaluation graph clamped to ±1000 centipawns",
    });
    const legendEl = el("div", { class: "pv-legend" });
    legendEl.append(
      el("span", { class: "pv-leg-shamata" }, "— Shamata 1.1.0"),
      el("span", { class: "pv-leg-berserk" }, "— Berserk 4.5.1"),
      el("span", { class: "pv-leg-scale" }, "White perspective · clamped ±10.00")
    );
    chartWrap.append(chartSvg, legendEl);
    boardCol.append(boardSvg, controlsEl, evalReadout, chartWrap);

    const sideCol = el("div", { class: "pv-side-col" });
    const noteBox = el("div", { class: "pv-note" });
    const movesEl = el("div", { class: "pv-moves", role: "list" });
    const actionsEl = el("div", { class: "pv-actions" });
    const dlLink = el("a", { class: "btn btn-primary pv-dl", download: "" }, "Download .pgn");
    const copyBtn = el("button", { type: "button", class: "btn btn-secondary pv-copy" }, "Copy PGN");
    const hintEl = el("div", { class: "pv-hint" });
    hintEl.append(
      document.createTextNode("Open in Shamata Desktop Studio via "),
      el("strong", null, "File → Open PGN File..."),
      document.createTextNode(" (or paste via "),
      el("strong", null, "Notation → Paste"),
      document.createTextNode("). Original GPL-3.0 SVG piece set.")
    );
    actionsEl.append(dlLink, copyBtn);
    sideCol.append(noteBox, movesEl, actionsEl, hintEl);

    layoutEl.append(boardCol, sideCol);
    root.textContent = "";
    root.append(tabsEl, headerEl, layoutEl);

    function stopAuto() {
      if (timer !== null) {
        window.clearInterval(timer);
        timer = null;
        btnPlay.textContent = "Play";
      }
    }

    function currentGame() {
      return HIGHLIGHT_GAMES[gameIdx];
    }

    function renderTabs() {
      tabsEl.textContent = "";
      HIGHLIGHT_GAMES.forEach(function (g, i) {
        const b = el(
          "button",
          {
            type: "button",
            role: "tab",
            class: "pv-tab" + (i === gameIdx ? " active" : ""),
            "aria-selected": i === gameIdx ? "true" : "false",
          },
          g.tab
        );
        b.addEventListener("click", function () {
          stopAuto();
          gameIdx = i;
          ply = 0;
          flipped = g.shamataSide === "b";
          renderAll();
        });
        tabsEl.appendChild(b);
      });
    }

    function renderBoard() {
      const g = currentGame();
      const grid = parsePlacement(g.states[ply]);
      const lastMv = ply > 0 ? g.moves[ply - 1] : null;
      const fromSq = lastMv ? sqIndex(lastMv[1].slice(0, 2)) : null;
      const toSq = lastMv ? sqIndex(lastMv[1].slice(2, 4)) : null;

      boardSvg.textContent = "";
      for (let vr = 0; vr < 8; vr += 1) {
        for (let vc = 0; vc < 8; vc += 1) {
          const r = flipped ? 7 - vr : vr;
          const c = flipped ? 7 - vc : vc;
          const isLight = (r + c) % 2 === 0;
          const isHl =
            (fromSq && fromSq[0] === r && fromSq[1] === c) ||
            (toSq && toSq[0] === r && toSq[1] === c);
          let fill = isLight ? "#c9b99f" : "#4b4034";
          if (isHl) fill = isLight ? "#d8b473" : "#8c6935";

          boardSvg.appendChild(
            svgEl("rect", {
              x: vc * SQ,
              y: vr * SQ,
              width: SQ,
              height: SQ,
              fill: fill,
            })
          );

          if (vc === 0) {
            const rl = svgEl("text", {
              x: vc * SQ + 3,
              y: vr * SQ + 12,
              fill: isLight ? "#4b4034" : "#d8cbb8",
              "font-size": 10,
              "font-weight": 600,
            });
            rl.textContent = String(8 - r);
            boardSvg.appendChild(rl);
          }
          if (vr === 7) {
            const fl = svgEl("text", {
              x: vc * SQ + SQ - 9,
              y: vr * SQ + SQ - 4,
              fill: isLight ? "#4b4034" : "#d8cbb8",
              "font-size": 10,
              "font-weight": 600,
            });
            fl.textContent = FILES[c];
            boardSvg.appendChild(fl);
          }

          const piece = grid[r][c];
          if (piece) {
            const isWhite = piece === piece.toUpperCase();
            const pt = piece.toUpperCase();
            const shapes = PIECE_SHAPES[pt];
            if (shapes) {
              const grp = svgEl("g", {
                transform:
                  "translate(" + (vc * SQ + 4) + "," + (vr * SQ + 4) + ") scale(1.1)",
              });
              shapes.forEach(function (d) {
                grp.appendChild(
                  svgEl("path", {
                    d: d,
                    fill: isWhite ? "#f5efe4" : "#1c1917",
                    stroke: isWhite ? "#241f1a" : "#c99a5b",
                    "stroke-width": isWhite ? 1.5 : 1.35,
                    "stroke-linejoin": "round",
                  })
                );
              });
              boardSvg.appendChild(grp);
            }
          }
        }
      }
    }

    function renderChart() {
      const g = currentGame();
      const W = 420;
      const H = 96;
      const PAD_Y = 8;
      const total = g.moves.length;
      const xOf = function (idx) {
        if (total <= 1) return 0;
        return ((idx - 1) / (total - 1)) * W;
      };
      const yOf = function (cp) {
        const c = Math.max(-CLAMP_CP, Math.min(CLAMP_CP, cp));
        return PAD_Y + ((CLAMP_CP - c) / (2 * CLAMP_CP)) * (H - 2 * PAD_Y);
      };

      chartSvg.textContent = "";
      chartSvg.appendChild(svgEl("rect", { x: 0, y: 0, width: W, height: H, fill: "#141210", rx: 3 }));
      chartSvg.appendChild(svgEl("line", { x1: 0, y1: yOf(0), x2: W, y2: yOf(0), stroke: "#3a342e", "stroke-dasharray": "4,3" }));
      chartSvg.appendChild(svgEl("line", { x1: 0, y1: yOf(500), x2: W, y2: yOf(500), stroke: "#24201c" }));
      chartSvg.appendChild(svgEl("line", { x1: 0, y1: yOf(-500), x2: W, y2: yOf(-500), stroke: "#24201c" }));

      const ptsS = [];
      const ptsB = [];
      for (let i = 0; i < total; i += 1) {
        const mv = g.moves[i];
        if (mv[3] === null || mv[3] === undefined) continue;
        const coord = xOf(i + 1).toFixed(1) + "," + yOf(mv[3]).toFixed(1);
        if (mv[2] === 1) ptsS.push(coord);
        else ptsB.push(coord);
      }
      if (ptsB.length > 1) {
        chartSvg.appendChild(
          svgEl("polyline", {
            fill: "none",
            stroke: "#56b4e9",
            "stroke-width": 1.6,
            points: ptsB.join(" "),
            opacity: "0.9",
          })
        );
      }
      if (ptsS.length > 1) {
        chartSvg.appendChild(
          svgEl("polyline", {
            fill: "none",
            stroke: "#c99a5b",
            "stroke-width": 1.9,
            points: ptsS.join(" "),
          })
        );
      }
      if (ply > 0) {
        const cx = xOf(ply);
        const mv = g.moves[ply - 1];
        chartSvg.appendChild(
          svgEl("line", { x1: cx, y1: 0, x2: cx, y2: H, stroke: "#ece6dc", "stroke-width": 1, opacity: "0.65" })
        );
        if (mv[3] !== null && mv[3] !== undefined) {
          chartSvg.appendChild(
            svgEl("circle", {
              cx: cx,
              cy: yOf(mv[3]),
              r: 3.4,
              fill: mv[2] === 1 ? "#c99a5b" : "#56b4e9",
              stroke: "#161514",
              "stroke-width": 1,
            })
          );
        }
      }
    }

    function renderMoves() {
      const g = currentGame();
      movesEl.textContent = "";
      let i = 0;
      let moveNo = g.startMove;
      let isWhite = g.startTurn === "w";
      while (i < g.moves.length) {
        const row = el("div", { class: "pv-mrow" });
        row.appendChild(el("span", { class: "pv-mnum" }, moveNo + "."));
        if (!isWhite) {
          row.appendChild(el("span", { class: "pv-mempty" }, "..."));
          isWhite = true;
        } else {
          row.appendChild(makeMoveBtn(g.moves[i], i + 1));
          i += 1;
        }
        if (i < g.moves.length) {
          row.appendChild(makeMoveBtn(g.moves[i], i + 1));
          i += 1;
        }
        movesEl.appendChild(row);
        moveNo += 1;
      }
      const active = movesEl.querySelector(".pv-mbtn.active");
      if (active && typeof active.scrollIntoView === "function") {
        active.scrollIntoView({ block: "nearest" });
      }
    }

    function makeMoveBtn(mv, targetPly) {
      const cls = "pv-mbtn" + (targetPly === ply ? " active" : "") + (mv[6] ? " has-note" : "");
      const btn = el("button", { type: "button", class: cls }, mv[0]);
      btn.addEventListener("click", function () {
        stopAuto();
        ply = targetPly;
        renderDynamic();
      });
      return btn;
    }

    function renderDynamic() {
      const g = currentGame();
      renderBoard();
      renderChart();
      // Update active move button highlight without full DOM rebuild if same game
      const prev = movesEl.querySelector(".pv-mbtn.active");
      if (prev) prev.classList.remove("active");
      if (ply > 0) {
        const mv = g.moves[ply - 1];
        const moverName = mv[2] === 1 ? "Shamata 1.1.0" : "Berserk 4.5.1";
        evalReadout.textContent =
          "Ply " + ply + "/" + g.moves.length + " · " + mv[0] + " (" + moverName + ") · " + (mv[5] || "—");
        noteBox.textContent = mv[6] || "Use arrow keys, move list, or click the eval graph to inspect any position.";
      } else {
        evalReadout.textContent = "Start position · " + g.moves.length + " plies · " + g.result;
        noteBox.textContent = "Starting position from tools/openings.epd (SetUp=1 FEN). Click > or Play to step through.";
      }
      renderMoves();
    }

    function renderAll() {
      const g = currentGame();
      renderTabs();
      titleEl.textContent = g.title;
      metaEl.textContent =
        "Round " + g.round + " · " + g.white + " vs " + g.black + " · " + g.result + " · " + g.duration;
      blurbEl.textContent = g.blurb;
      dlLink.setAttribute("href", g.file);
      dlLink.setAttribute("download", g.file.split("/").pop());
      copyBtn.textContent = "Copy PGN";
      renderDynamic();
    }

    btnFirst.addEventListener("click", function () { stopAuto(); ply = 0; renderDynamic(); });
    btnPrev.addEventListener("click", function () { stopAuto(); if (ply > 0) { ply -= 1; renderDynamic(); } });
    btnNext.addEventListener("click", function () {
      stopAuto();
      const maxP = currentGame().moves.length;
      if (ply < maxP) { ply += 1; renderDynamic(); }
    });
    btnLast.addEventListener("click", function () {
      stopAuto();
      ply = currentGame().moves.length;
      renderDynamic();
    });
    btnFlip.addEventListener("click", function () { flipped = !flipped; renderBoard(); });
    btnPlay.addEventListener("click", function () {
      if (timer !== null) {
        stopAuto();
        return;
      }
      btnPlay.textContent = "Pause";
      timer = window.setInterval(function () {
        const maxP = currentGame().moves.length;
        if (ply < maxP) {
          ply += 1;
          renderDynamic();
        } else {
          stopAuto();
        }
      }, 900);
    });

    chartSvg.addEventListener("click", function (ev) {
      stopAuto();
      const rect = chartSvg.getBoundingClientRect();
      if (!rect.width) return;
      const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
      const maxP = currentGame().moves.length;
      ply = Math.max(1, Math.min(maxP, Math.round(ratio * (maxP - 1)) + 1));
      renderDynamic();
    });

    copyBtn.addEventListener("click", function () {
      const pgn = currentGame().pgn;
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(pgn).then(function () {
          copyBtn.textContent = "Copied!";
          window.setTimeout(function () { copyBtn.textContent = "Copy PGN"; }, 1800);
        }).catch(function () {
          copyBtn.textContent = "Use Download .pgn";
        });
      } else {
        copyBtn.textContent = "Use Download .pgn";
      }
    });

    document.addEventListener("keydown", function (ev) {
      const tag = ev.target && ev.target.tagName ? ev.target.tagName.toLowerCase() : "";
      if (tag === "input" || tag === "textarea") return;
      if (ev.key === "ArrowLeft") {
        if (ply > 0) { stopAuto(); ply -= 1; renderDynamic(); }
      } else if (ev.key === "ArrowRight") {
        const maxP = currentGame().moves.length;
        if (ply < maxP) { stopAuto(); ply += 1; renderDynamic(); }
      } else if (ev.key === "Home") {
        stopAuto(); ply = 0; renderDynamic();
      } else if (ev.key === "End") {
        stopAuto(); ply = currentGame().moves.length; renderDynamic();
      }
    });

    // Expose read-only metadata for automated verification
    root.dataset.gamesLoaded = String(HIGHLIGHT_GAMES.length);
    flipped = currentGame().shamataSide === "b";
    renderAll();
  }

  document.addEventListener("DOMContentLoaded", function () {
    mountViewer(document.getElementById("pgn-viewer-root"));
  });
})();
