fn main() {
    shamata::attacks::init_attacks();
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("bench") {
        let depth = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(9);
        let threads = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
        shamata::uci::run_bench(depth, threads);
        return;
    }
    shamata::uci::run_uci_loop();
}
