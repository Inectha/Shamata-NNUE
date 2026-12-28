fn main() {
    shamata::attacks::init_attacks();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("bench") => {
            let depth = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(9);
            let threads = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
            shamata::uci::run_bench(depth, threads);
        }
        Some("eval") => {
            let fen = if args.len() > 2 {
                args[2..].join(" ")
            } else {
                shamata::board::Board::START_FEN.to_string()
            };
            let board = match shamata::board::Board::from_fen(&fen) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("Invalid FEN: {e}");
                    std::process::exit(1);
                }
            };
            let net = shamata::nnue::active_network();
            let eval_cp = shamata::nnue::evaluate_board_full(&board, &net);
            let mat = board.wdl_material();
            let (w, d, l) = shamata::human::compute_objective_wdl_with_material(eval_cp, mat);
            let attrs = shamata::nnue::piece_attribution(&board, &net);
            println!(
                "net={} eval_cp={} material={} obj_wdl=[{},{},{}]",
                net.name, eval_cp, mat, w, d, l
            );
            for a in attrs.iter().take(8) {
                let sq = shamata::bitboard::square_to_uci(a.sq);
                let side = if a.color == shamata::types::Color::White {
                    "W"
                } else {
                    "B"
                };
                println!("  {side} {:?}@{sq}: {:+} cp", a.piece, a.delta_cp);
            }
        }
        _ => shamata::uci::run_uci_loop(),
    }
}
