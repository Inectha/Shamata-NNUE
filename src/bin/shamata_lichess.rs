//! Native Rust Lichess Bot client for Shamata (`shamata_lichess.exe`).
//!
//! Built behind `--features lichess` so `shamata.exe` stays 100% pure zero-network UCI.
//! Directly embeds Shamata's engine library (`SearchPool`, lock-free `TranspositionTable`,
//! Polyglot book, local Syzygy WDL/DTZ, `HumanGM` layer) without UCI pipe overhead,
//! plus Lichess Cloud 7-piece Syzygy fallback, background pondering, and GM etiquette.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;

use shamata::attacks::init_attacks;
use shamata::board::Board;
use shamata::book::probe_book_move_styled;
use shamata::eval::evaluate;
use shamata::human::{compute_objective_wdl_with_material, HumanConfig, HumanDecision};
use shamata::movegen::generate_legal_moves;
use shamata::nnue::{active_network, load_network_from_path};
use shamata::search::{SearchLimits, SearchPool, SearchResult, MAX_DEPTH};
use shamata::syzygy::{SyzygyTablebase, TB_WIN};
use shamata::tt::TranspositionTable;
use shamata::types::{Color, Move};
use shamata::uci::{compute_move_budget, resolve_post_search_move, MoveBudget};

const BOT_VERSION: &str = env!("CARGO_PKG_VERSION");

// =============================================================================
// Configuration (`lichess.toml` + `lichess.local.toml` + `LICHESS_TOKEN`)
// =============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct BotConfig {
    pub token: String,
    pub lichess_url: String,
    pub cloud_tablebase_url: String,

    // Engine & HumanGM settings
    pub eval_file: String,
    pub threads: usize,
    pub hash_mb: usize,
    pub move_overhead_ms: u64,
    pub ponder: bool,
    pub verbose_uci: bool,

    pub human_mode: bool,
    pub auto_mode_by_opponent: bool,
    pub style: String,
    pub time_pressure: u8,
    pub sparring_focus: String,
    pub limit_strength: bool,
    pub elo: u16,
    pub adapt_elo_to_human: String,
    pub human_elo_offset: i32,
    pub unrated_human_elo: u16,
    pub human_pacing: bool,

    // Hybrid Book & Tablebases
    pub own_book: bool,
    pub book_file: String,
    pub book_best_only: bool,
    pub syzygy_path: String,
    pub cloud_tablebase: bool,
    pub cloud_tablebase_max_pieces: u32,
    pub cloud_tablebase_timeout_ms: u64,

    // Matchmaking & Challenge filters
    pub accept_variants: Vec<String>,
    pub min_initial_sec: u64,
    pub min_estimated_sec: u64,
    pub max_initial_sec: u64,
    pub allow_correspondence: bool,
    pub accept_rated: bool,
    pub accept_casual: bool,
    pub accept_casual_bots: bool,
    pub accept_humans: bool,
    pub accept_bots: bool,
    pub max_concurrent_casual_games: usize,
    pub max_challenger_rating: u32,
    pub max_rating_diff: u32,

    // Proactive Auto-Matchmaker (outgoing challenges to online bots when idle)
    pub auto_challenge_bots: bool,
    pub auto_challenge_idle_sec: u64,
    pub auto_challenge_interval_sec: u64,
    pub auto_challenge_rating_range: u32,
    pub auto_challenge_rated: bool,
    pub auto_challenge_time_controls: Vec<String>,

    // GM Etiquette
    pub greeting: bool,
    pub greeting_message: String,
    pub abort_unstarted_sec: u64,
    pub draw_accept_min_move: u16,
    pub draw_accept_max_cp: i32,
    pub allow_resign: bool,
    pub allow_resign_vs_bots: bool,
    pub resign_min_move: u16,
    pub resign_threshold_cp: i32,
    pub resign_consecutive_moves: usize,

    // Persistent Telemetry & Console Log
    pub log_dir: String,
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            token: String::new(),
            lichess_url: "https://lichess.org".to_string(),
            cloud_tablebase_url: "https://tablebase.lichess.ovh/standard".to_string(),

            eval_file: "<embedded>".to_string(),
            threads: 4,
            hash_mb: 256,
            move_overhead_ms: 150,
            ponder: true,
            verbose_uci: false,

            human_mode: true,
            auto_mode_by_opponent: true,
            style: "Practical".to_string(),
            time_pressure: 0,
            sparring_focus: "Normal".to_string(),
            limit_strength: false,
            elo: 2750,
            adapt_elo_to_human: "casual".to_string(),
            human_elo_offset: -250,
            unrated_human_elo: 1500,
            human_pacing: true,

            own_book: true,
            book_file: "books/gm2001.bin".to_string(),
            book_best_only: false,
            syzygy_path: "syzygy".to_string(),
            cloud_tablebase: true,
            cloud_tablebase_max_pieces: 7,
            cloud_tablebase_timeout_ms: 800,

            accept_variants: vec!["standard".to_string()],
            min_initial_sec: 60,
            min_estimated_sec: 60,
            max_initial_sec: 3600,
            allow_correspondence: false,
            accept_rated: true,
            accept_casual: true,
            accept_casual_bots: true,
            accept_humans: true,
            accept_bots: true,
            max_concurrent_casual_games: 2,
            max_challenger_rating: 0,
            max_rating_diff: 250,

            auto_challenge_bots: true,
            auto_challenge_idle_sec: 20,
            auto_challenge_interval_sec: 35,
            auto_challenge_rating_range: 200,
            auto_challenge_rated: true,
            auto_challenge_time_controls: vec!["180+2".to_string(), "300+3".to_string()],

            greeting: true,
            greeting_message:
                "Hello! I'm Shamata NNUE {version} (Rust NNUE, {mode}). Good luck & have fun!"
                    .to_string(),
            abort_unstarted_sec: 45,
            draw_accept_min_move: 20,
            draw_accept_max_cp: 0,
            allow_resign: false,
            allow_resign_vs_bots: true,
            resign_min_move: 25,
            resign_threshold_cp: 900,
            resign_consecutive_moves: 3,

            log_dir: "data/lichess_games".to_string(),
        }
    }
}

impl BotConfig {
    pub fn sanitize(&mut self) {
        self.threads = self.threads.clamp(1, 64);
        self.hash_mb = self.hash_mb.clamp(8, 4096);
        self.move_overhead_ms = self.move_overhead_ms.clamp(20, 5000);
        self.time_pressure = self.time_pressure.min(100);
        self.elo = self.elo.clamp(800, 3000);
        self.human_elo_offset = self.human_elo_offset.clamp(-800, 400);
        self.unrated_human_elo = self.unrated_human_elo.clamp(800, 3000);
        self.max_concurrent_casual_games = self.max_concurrent_casual_games.clamp(1, 4);
        let adapt_norm = self.adapt_elo_to_human.trim().to_ascii_lowercase();
        self.adapt_elo_to_human = match adapt_norm.as_str() {
            "off" | "casual" | "always" => adapt_norm,
            _ => "casual".to_string(),
        };
        self.cloud_tablebase_max_pieces = self.cloud_tablebase_max_pieces.clamp(3, 7);
        self.cloud_tablebase_timeout_ms = self.cloud_tablebase_timeout_ms.clamp(150, 5000);
        self.auto_challenge_idle_sec = self.auto_challenge_idle_sec.clamp(10, 3600);
        self.auto_challenge_interval_sec = self.auto_challenge_interval_sec.clamp(15, 3600);
        self.auto_challenge_rating_range = self.auto_challenge_rating_range.clamp(50, 1500);
        if self.auto_challenge_time_controls.is_empty() {
            self.auto_challenge_time_controls = vec!["180+2".to_string()];
        }
        self.eval_file = self.eval_file.trim().to_string();
        self.lichess_url = self.lichess_url.trim_end_matches('/').to_string();
        self.token = self.token.trim().to_string();
        self.log_dir = self.log_dir.trim().to_string();
    }

    pub fn resolve_for_opponent(
        &self,
        opponent_is_bot: bool,
        rated: bool,
        opponent_rating: Option<u32>,
        opponent_provisional: bool,
    ) -> Self {
        let mut resolved = self.clone();
        if opponent_is_bot {
            resolved.human_mode = false;
            resolved.style = "Balanced".to_string();
            resolved.time_pressure = 0;
            resolved.sparring_focus = "Normal".to_string();
            resolved.limit_strength = false;
            resolved.human_pacing = false;
            return resolved;
        }

        if self.auto_mode_by_opponent {
            resolved.human_mode = true;
        }

        // Unconditional hard Rated guard: Rated games NEVER downgrade strength or burn pacing clock.
        if rated {
            resolved.limit_strength = false;
            resolved.human_pacing = false;
            return resolved;
        }

        // Casual human sparring: optionally adapt Elo with negative Glicko-2 offset + provisional fallback.
        if matches!(self.adapt_elo_to_human.as_str(), "casual" | "always") {
            resolved.limit_strength = true;
            resolved.elo = match opponent_rating {
                Some(r) if !opponent_provisional => {
                    ((r as i32) + self.human_elo_offset).clamp(800, 3000) as u16
                }
                _ => self.unrated_human_elo.clamp(800, 3000),
            };
        }

        if resolved.limit_strength && resolved.elo < 2450 {
            resolved.own_book = false;
            resolved.cloud_tablebase = false;
        }

        resolved
    }

    pub fn base_human_config(&self) -> HumanConfig {
        HumanConfig {
            human_mode: self.human_mode,
            limit_strength: self.limit_strength,
            elo: self.elo,
            style: self.style.clone(),
            sparring_focus: self.sparring_focus.clone(),
            time_pressure: self.time_pressure,
            show_wdl: true,
            broadcast_json: false,
            emit_commentary: self.verbose_uci,
            human_pacing: self.human_pacing,
            dynamic_contempt: 0,
            our_clock_ms: None,
            opp_clock_ms: None,
        }
    }
}

fn resolve_resource_path(raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.exists() || p.is_absolute() {
        return p;
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(raw);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    p
}

fn merge_toml_values(base: &mut toml::Value, overlay: toml::Value) {
    match (base, overlay) {
        (toml::Value::Table(base_map), toml::Value::Table(overlay_map)) => {
            for (k, v) in overlay_map {
                if let Some(existing) = base_map.get_mut(&k) {
                    merge_toml_values(existing, v);
                } else {
                    base_map.insert(k, v);
                }
            }
        }
        (base_slot, overlay_val) => {
            *base_slot = overlay_val;
        }
    }
}

fn read_dotenv_token(dotenv_path: &Path) -> Option<String> {
    let content = fs::read_to_string(dotenv_path).ok()?;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == "LICHESS_TOKEN" {
                let cleaned = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

pub fn load_bot_config(explicit_path: Option<&Path>) -> Result<(BotConfig, Vec<PathBuf>), String> {
    let mut loaded_files = Vec::new();
    let base_path = explicit_path
        .map(PathBuf::from)
        .unwrap_or_else(|| resolve_resource_path("lichess.toml"));

    let mut merged = toml::Value::Table(toml::map::Map::new());

    if base_path.exists() {
        let raw = fs::read_to_string(&base_path)
            .map_err(|e| format!("Failed to read '{}': {e}", base_path.display()))?;
        let parsed: toml::Value = toml::from_str(&raw)
            .map_err(|e| format!("TOML syntax error in '{}': {e}", base_path.display()))?;
        merge_toml_values(&mut merged, parsed);
        loaded_files.push(base_path.clone());
    } else if explicit_path.is_some() {
        return Err(format!(
            "Config file '{}' does not exist",
            base_path.display()
        ));
    }

    // Overlay untracked `lichess.local.toml` if present alongside base config or CWD
    if explicit_path.is_none() {
        let local_path = resolve_resource_path("lichess.local.toml");
        if local_path.exists() {
            let raw = fs::read_to_string(&local_path)
                .map_err(|e| format!("Failed to read '{}': {e}", local_path.display()))?;
            let parsed: toml::Value = toml::from_str(&raw)
                .map_err(|e| format!("TOML syntax error in '{}': {e}", local_path.display()))?;
            merge_toml_values(&mut merged, parsed);
            loaded_files.push(local_path);
        }
    }

    let mut cfg: BotConfig = if merged.as_table().is_some_and(|t| t.is_empty()) {
        BotConfig::default()
    } else {
        merged
            .try_into()
            .map_err(|e| format!("Invalid configuration values: {e}"))?
    };

    // Token resolution: local/TOML non-empty override, or LICHESS_TOKEN env var, or .env
    if cfg.token.trim().is_empty() {
        if let Ok(env_tok) = env::var("LICHESS_TOKEN") {
            if !env_tok.trim().is_empty() {
                cfg.token = env_tok.trim().to_string();
            }
        }
    }
    if cfg.token.trim().is_empty() {
        let dotenv = resolve_resource_path(".env");
        if let Some(tok) = read_dotenv_token(&dotenv) {
            cfg.token = tok;
        }
    }

    cfg.sanitize();
    Ok((cfg, loaded_files))
}

fn mask_token(tok: &str) -> String {
    let trimmed = tok.trim();
    if trimmed.is_empty() {
        "<missing>".to_string()
    } else if trimmed.len() <= 8 {
        "****".to_string()
    } else {
        format!("{}...{}", &trimmed[..6], &trimmed[trimmed.len() - 3..])
    }
}

// =============================================================================
// Lichess API & Cloud Tablebase Data Structures
// =============================================================================

#[derive(Clone, Debug, Default, Deserialize)]
struct PerfStat {
    #[serde(default)]
    rating: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct BotPerfs {
    #[serde(default)]
    bullet: PerfStat,
    #[serde(default)]
    blitz: PerfStat,
    #[serde(default)]
    rapid: PerfStat,
}

impl BotPerfs {
    fn rating_for_clock(&self, clock_sec: u64, inc_sec: u64) -> Option<u32> {
        let est = clock_sec.saturating_add(inc_sec.saturating_mul(40));
        if est < 180 {
            self.bullet.rating.or(self.blitz.rating)
        } else if est < 480 {
            self.blitz.rating.or(self.rapid.rating)
        } else {
            self.rapid.rating.or(self.blitz.rating)
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct BotProfile {
    #[serde(default)]
    bio: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct OnlineBotEntry {
    id: String,
    username: String,
    #[serde(default)]
    perfs: BotPerfs,
    #[serde(default)]
    profile: Option<BotProfile>,
}

#[derive(Debug, Deserialize)]
struct AccountResponse {
    id: String,
    username: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    perfs: BotPerfs,
}

#[derive(Debug, Deserialize)]
struct StreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    #[serde(default)]
    challenge: Option<ChallengeInfo>,
    #[serde(default)]
    game: Option<GameEventInfo>,
}

#[derive(Debug, Deserialize)]
struct GameEventInfo {
    #[serde(default)]
    id: String,
    #[serde(default, rename = "gameId")]
    game_id: String,
    #[serde(default)]
    rated: Option<bool>,
}

impl GameEventInfo {
    fn resolved_id(&self) -> &str {
        if !self.game_id.is_empty() {
            &self.game_id
        } else {
            &self.id
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ChallengeInfo {
    pub id: String,
    #[serde(default)]
    pub rated: bool,
    #[serde(default)]
    pub speed: String,
    #[serde(default)]
    pub variant: VariantInfo,
    #[serde(default)]
    pub challenger: PlayerSummary,
    #[serde(default, rename = "destUser")]
    pub dest_user: Option<PlayerSummary>,
    #[serde(default, rename = "timeControl")]
    pub time_control: TimeControlInfo,
    #[serde(default, rename = "declineReasonKey")]
    pub decline_reason_key: Option<String>,
    #[serde(default, rename = "declineReason")]
    pub decline_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct VariantInfo {
    #[serde(default)]
    pub key: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PlayerSummary {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub rating: Option<u32>,
    #[serde(default)]
    pub provisional: bool,
}

impl PlayerSummary {
    fn display_name(&self) -> String {
        let name = self
            .name
            .as_deref()
            .or(self.id.as_deref())
            .unwrap_or("Anonymous");
        let rating = self.rating.map_or_else(String::new, |r| format!(" ({r})"));
        if let Some(ref title) = self.title {
            format!("{title} {name}{rating}")
        } else {
            format!("{name}{rating}")
        }
    }

    fn is_bot(&self) -> bool {
        self.title
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("BOT"))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TimeControlInfo {
    #[serde(default, rename = "type")]
    pub tc_type: String,
    #[serde(default)]
    pub limit: Option<u64>,
    #[serde(default)]
    pub increment: Option<u64>,
    #[serde(default)]
    pub show: Option<String>,
}

impl TimeControlInfo {
    fn display_tc(&self) -> String {
        if let Some(ref s) = self.show {
            if !s.is_empty() {
                return s.clone();
            }
        }
        match self.tc_type.as_str() {
            "clock" => {
                let lim = self.limit.unwrap_or(0);
                let inc = self.increment.unwrap_or(0);
                if lim.is_multiple_of(60) {
                    format!("{}+{inc}", lim / 60)
                } else {
                    format!("{lim}s+{inc}s")
                }
            }
            other if !other.is_empty() => other.to_string(),
            _ => "unknown".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct GameClock {
    #[serde(default)]
    initial: u64,
    #[serde(default)]
    increment: u64,
}

#[derive(Debug, Deserialize)]
struct GameStreamLine {
    #[serde(rename = "type")]
    line_type: String,

    // Present on `gameFull`:
    #[serde(default)]
    variant: VariantInfo,
    #[serde(default)]
    white: PlayerSummary,
    #[serde(default)]
    black: PlayerSummary,
    #[serde(default, rename = "initialFen")]
    initial_fen: Option<String>,
    #[serde(default)]
    rated: Option<bool>,
    #[serde(default)]
    speed: Option<String>,
    #[serde(default)]
    clock: Option<GameClock>,
    #[serde(default)]
    state: Option<GameStatePayload>,

    // Present directly when `type == "gameState"`:
    #[serde(default)]
    moves: Option<String>,
    #[serde(default)]
    wtime: Option<u64>,
    #[serde(default)]
    btime: Option<u64>,
    #[serde(default)]
    winc: Option<u64>,
    #[serde(default)]
    binc: Option<u64>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    winner: Option<String>,
    #[serde(default)]
    wdraw: Option<bool>,
    #[serde(default)]
    bdraw: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct GameStatePayload {
    #[serde(default)]
    moves: String,
    #[serde(default)]
    wtime: u64,
    #[serde(default)]
    btime: u64,
    #[serde(default)]
    winc: u64,
    #[serde(default)]
    binc: u64,
    #[serde(default)]
    status: String,
    #[serde(default)]
    winner: Option<String>,
    #[serde(default)]
    wdraw: bool,
    #[serde(default)]
    bdraw: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CloudTbResponse {
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub wdl: Option<i32>,
    #[serde(default)]
    pub dtz: Option<i32>,
    #[serde(default)]
    pub moves: Vec<CloudTbMove>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CloudTbMove {
    pub uci: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub wdl: Option<i32>,
    #[serde(default)]
    pub dtz: Option<i32>,
    #[serde(default)]
    pub zeroing: bool,
    #[serde(default)]
    pub checkmate: bool,
}

// =============================================================================
// Challenge Filtering & GM Etiquette Rules
// =============================================================================

/// Tracks active Rated (strictly 1 exclusive slot) and Casual sparring games (`1..=4` parallel).
#[derive(Default, Debug)]
struct ActiveGamesState {
    rated_game: Option<String>,
    casual_games: HashSet<String>,
}

impl ActiveGamesState {
    fn is_any_active(&self) -> bool {
        self.rated_game.is_some() || !self.casual_games.is_empty()
    }

    fn contains(&self, game_id: &str) -> bool {
        self.rated_game.as_deref() == Some(game_id) || self.casual_games.contains(game_id)
    }

    fn can_accept_challenge(
        &self,
        cfg: &BotConfig,
        rated: bool,
        pending_rated: bool,
        pending_casual: usize,
    ) -> bool {
        if self.rated_game.is_some() || pending_rated {
            return false;
        }
        if rated {
            self.casual_games.is_empty() && pending_casual == 0
        } else {
            self.casual_games.len().saturating_add(pending_casual) < cfg.max_concurrent_casual_games
        }
    }
}

/// Cross-platform single-instance lockfile preventing token collision with GUI `LichessBotPanel`.
struct BotInstanceLock {
    _file: fs::File,
    #[cfg(not(windows))]
    path: PathBuf,
}

impl BotInstanceLock {
    fn acquire(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0)
                .open(path)
                .map_err(|e| {
                    format!(
                        "Another shamata_lichess instance (or GUI LichessBotPanel) already holds '{}': {e}",
                        path.display()
                    )
                })?;
            let _ = file.set_len(0);
            let _ = writeln!(file, "{}", std::process::id());
            Ok(Self { _file: file })
        }
        #[cfg(not(windows))]
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|e| {
                    format!(
                        "Another shamata_lichess instance already holds '{}': {e}",
                        path.display()
                    )
                })?;
            let _ = writeln!(file, "{}", std::process::id());
            Ok(Self {
                _file: file,
                path: path.to_path_buf(),
            })
        }
    }
}

#[cfg(not(windows))]
impl Drop for BotInstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Evaluates an incoming Lichess challenge against `cfg`.
/// Returns `Ok(())` to accept, or `Err(lichess_decline_reason)` to decline politely.
pub fn evaluate_challenge(
    cfg: &BotConfig,
    ch: &ChallengeInfo,
    is_busy_in_game: bool,
) -> Result<(), &'static str> {
    if is_busy_in_game {
        return Err("later");
    }

    let variant_ok = cfg
        .accept_variants
        .iter()
        .any(|v| v.eq_ignore_ascii_case(&ch.variant.key));
    if !variant_ok {
        return Err("standard");
    }

    let challenger_is_bot = ch.challenger.is_bot();
    if challenger_is_bot && !cfg.accept_bots {
        return Err("noBot");
    }
    if !challenger_is_bot && !cfg.accept_humans {
        return Err("onlyBot");
    }

    if ch.rated && !cfg.accept_rated {
        return Err("casual");
    }
    if !ch.rated && !cfg.accept_casual {
        return Err("rated");
    }
    if !ch.rated && challenger_is_bot && !cfg.accept_casual_bots {
        return Err("rated");
    }
    let adaptive_casual_human = !ch.rated
        && !challenger_is_bot
        && matches!(cfg.adapt_elo_to_human.as_str(), "casual" | "always");
    if !adaptive_casual_human {
        if cfg.max_challenger_rating > 0
            && ch
                .challenger
                .rating
                .is_some_and(|r| r > cfg.max_challenger_rating)
        {
            return Err("generic");
        }
        if cfg.max_rating_diff > 0 {
            if let (Some(challenger_r), Some(our_r)) = (
                ch.challenger.rating,
                ch.dest_user.as_ref().and_then(|d| d.rating),
            ) {
                if challenger_r > our_r.saturating_add(cfg.max_rating_diff) {
                    return Err("generic");
                }
                if ch.challenger.is_bot()
                    && our_r > challenger_r.saturating_add(cfg.max_rating_diff)
                {
                    return Err("generic");
                }
            }
        }
    }

    match ch.time_control.tc_type.as_str() {
        "clock" => {
            if ch.speed.eq_ignore_ascii_case("ultraBullet") {
                return Err("tooFast");
            }
            let initial = ch.time_control.limit.unwrap_or(0);
            let inc = ch.time_control.increment.unwrap_or(0);
            let estimated = initial.saturating_add(inc.saturating_mul(40));

            // Require initial >= min_initial_sec (e.g. 1+0 = 60s), OR incremented clock with
            // at least 30s base and estimated >= min_estimated_sec (rejects 0+1, 15s+0, 30s+0).
            let fast_ok = initial >= cfg.min_initial_sec
                || (initial >= 30 && estimated >= cfg.min_estimated_sec);
            if !fast_ok {
                return Err("tooFast");
            }
            if initial > cfg.max_initial_sec {
                return Err("tooSlow");
            }
        }
        "correspondence" | "unlimited" => {
            if !cfg.allow_correspondence {
                return Err("timeControl");
            }
        }
        _ => return Err("timeControl"),
    }

    Ok(())
}

#[inline]
fn update_resign_streak(
    cfg: &BotConfig,
    is_bot_opponent: bool,
    fullmove: u16,
    piece_count: u32,
    our_eval_cp: i32,
    prev_streak: usize,
) -> Option<usize> {
    let resign_enabled = cfg.allow_resign || (is_bot_opponent && cfg.allow_resign_vs_bots);
    if !resign_enabled || fullmove < cfg.resign_min_move {
        return None;
    }
    let proven_loss = our_eval_cp <= -shamata::tt::MATE_THRESHOLD;
    let tb_safe = piece_count > 7 || proven_loss;
    if tb_safe && our_eval_cp <= -cfg.resign_threshold_cp {
        Some(prev_streak + 1)
    } else {
        None
    }
}

/// GM-etiquette draw decision: accept draw offers only from `draw_accept_min_move` (default 20)
/// onwards when Shamata's evaluation from its own perspective is `<= draw_accept_max_cp` (default 0 cp).
#[inline]
pub fn should_accept_draw_offer(cfg: &BotConfig, fullmove: u16, our_eval_cp: i32) -> bool {
    fullmove >= cfg.draw_accept_min_move && our_eval_cp <= cfg.draw_accept_max_cp
}

// =============================================================================
// Time Management (shared in `shamata::uci::compute_move_budget`), Hybrid Book, Local Syzygy & Cloud 7-Piece Tablebase
// =============================================================================

pub fn url_encode_query_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn would_repeat_history(board: &mut Board, mv: Move) -> bool {
    let Some(undo) = board.make_move(mv) else {
        return false;
    };
    // `make_move` pushes the new post-move `board.hash` to the end of `board.history`,
    // so check all prior history entries before that newly pushed slot.
    let prior_len = board.history.len().saturating_sub(1);
    let repeats =
        !mv.is_capture() && board.halfmove > 0 && board.history[..prior_len].contains(&board.hash);
    board.unmake_move(mv, undo);
    repeats
}

fn cloud_tb_score_cp(root_wdl: i32, dtz: Option<i32>) -> i32 {
    let dtz_abs = dtz.unwrap_or(0).abs().min(500);
    if root_wdl >= 2 {
        TB_WIN - dtz_abs
    } else if root_wdl == 1 {
        120 // cursed win (50-move draw under perfect defense, still press!)
    } else if root_wdl == -1 {
        -120 // blessed loss
    } else if root_wdl <= -2 {
        -TB_WIN + dtz_abs
    } else {
        0
    }
}

/// Selects the optimal legal move from a parsed `tablebase.lichess.ovh/standard` payload,
/// avoiding position repetition in `board.history` when winning.
pub fn select_cloud_tb_move(
    board: &mut Board,
    resp: &CloudTbResponse,
) -> Option<(Move, i32, String)> {
    if resp.moves.is_empty() {
        return None;
    }

    let root_wdl = resp.wdl.unwrap_or(match resp.category.as_str() {
        "win" | "maybe-win" => 2,
        "cursed-win" => 1,
        "draw" => 0,
        "blessed-loss" => -1,
        "loss" | "maybe-loss" => -2,
        _ => 0,
    });

    // `lila-tablebase` returns `resp.moves` pre-sorted from best to worst for side-to-move.
    // `m.wdl` is from the opponent's perspective AFTER the move (so `-root_wdl` preserves optimal tier).
    let best_opp_wdl = resp.moves.first().and_then(|m| m.wdl).unwrap_or(-root_wdl);

    let mut fallback_repeating_win: Option<(Move, i32, String)> = None;

    for m in &resp.moves {
        let Some(mv) = board.parse_uci_move(&m.uci) else {
            continue;
        };
        let opp_wdl = m.wdl.unwrap_or(best_opp_wdl);
        // When winning, don't drop to a non-winning tier just to avoid repetition
        if root_wdl > 0 && opp_wdl > best_opp_wdl {
            break;
        }

        let dtz_for_us = m.dtz.map(|d| -d).or(resp.dtz);
        let score_cp = if m.checkmate {
            TB_WIN
        } else {
            cloud_tb_score_cp(root_wdl, dtz_for_us)
        };
        let label = format!(
            "{}{}",
            resp.category,
            dtz_for_us.map_or_else(String::new, |d| format!(", dtz={d}"))
        );

        if root_wdl > 0 && !m.zeroing && !m.checkmate && would_repeat_history(board, mv) {
            if fallback_repeating_win.is_none() {
                fallback_repeating_win = Some((mv, score_cp, label));
            }
            continue;
        }

        return Some((mv, score_cp, label));
    }

    // If every winning tablebase move repeats `board.history`, return `None` so Shamata's
    // repetition-aware engine search finds a non-repeating conversion path!
    if root_wdl > 0 && fallback_repeating_win.is_some() {
        None
    } else {
        fallback_repeating_win
    }
}

fn build_tls_agent(
    timeout_connect: Duration,
    timeout_read: Duration,
    timeout_write: Option<Duration>,
    user_agent: &str,
) -> ureq::Agent {
    let connector =
        native_tls::TlsConnector::new().expect("Failed to initialize native-tls TLS connector");
    let mut builder = ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .timeout_connect(timeout_connect)
        .timeout_read(timeout_read)
        .user_agent(user_agent);
    if let Some(write) = timeout_write {
        builder = builder.timeout_write(write);
    }
    builder.build()
}

fn probe_cloud_tablebase(
    client: &LichessClient,
    cfg: &BotConfig,
    board: &mut Board,
    our_time_ms: u64,
) -> Option<(Move, i32, String)> {
    let timeout_ms = cfg
        .cloud_tablebase_timeout_ms
        .min((our_time_ms / 12).max(200));

    let fen = board.to_fen();
    let url = format!(
        "{}?fen={}",
        cfg.cloud_tablebase_url,
        url_encode_query_value(&fen)
    );

    let resp = client
        .cloud_tb_agent
        .get(&url)
        .timeout(Duration::from_millis(timeout_ms))
        .call()
        .ok()?;
    let body: CloudTbResponse = resp.into_json().ok()?;
    select_cloud_tb_move(board, &body)
}

// =============================================================================
// HTTP Helpers for Lichess Bot REST Endpoints
// =============================================================================

struct LichessClient {
    base_url: String,
    auth_header: String,
    api_agent: ureq::Agent,
    stream_agent: ureq::Agent,
    cloud_tb_agent: ureq::Agent,
}

impl LichessClient {
    fn new(cfg: &BotConfig) -> Self {
        let ua = format!("Shamata-Lichess-Bot/{BOT_VERSION}");
        let api_agent = build_tls_agent(
            Duration::from_secs(10),
            Duration::from_secs(15),
            Some(Duration::from_secs(10)),
            &ua,
        );
        // Lichess emits a newline heartbeat every ~6-7s on event & game streams;
        // 75s read timeout catches dead sockets cleanly without false timeouts.
        let stream_agent =
            build_tls_agent(Duration::from_secs(15), Duration::from_secs(75), None, &ua);
        let tb_timeout = Duration::from_millis(cfg.cloud_tablebase_timeout_ms.max(200));
        let cloud_tb_agent = build_tls_agent(tb_timeout, tb_timeout, None, &ua);

        Self {
            base_url: cfg.lichess_url.clone(),
            auth_header: format!("Bearer {}", cfg.token),
            api_agent,
            stream_agent,
            cloud_tb_agent,
        }
    }

    fn get_account(&self) -> Result<AccountResponse, String> {
        let url = format!("{}/api/account", self.base_url);
        match self
            .api_agent
            .get(&url)
            .set("Authorization", &self.auth_header)
            .call()
        {
            Ok(resp) => resp
                .into_json::<AccountResponse>()
                .map_err(|e| format!("Invalid /api/account JSON: {e}")),
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                Err(format!("HTTP {code} from /api/account: {body}"))
            }
            Err(e) => Err(format!("Network error contacting Lichess: {e}")),
        }
    }

    fn open_stream(&self, path: &str) -> Result<Box<dyn BufRead + Send>, String> {
        let url = format!("{}{path}", self.base_url);
        match self
            .stream_agent
            .get(&url)
            .set("Authorization", &self.auth_header)
            .set("Accept-Encoding", "identity")
            .call()
        {
            Ok(resp) => Ok(Box::new(BufReader::new(resp.into_reader()))),
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                Err(format!("HTTP {code} opening {path}: {body}"))
            }
            Err(e) => Err(format!("Stream error on {path}: {e}")),
        }
    }

    fn post_empty(&self, path: &str) -> Result<(), String> {
        let url = format!("{}{path}", self.base_url);
        match self
            .api_agent
            .post(&url)
            .set("Authorization", &self.auth_header)
            .call()
        {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                Err(format!("HTTP {code} on POST {path}: {body}"))
            }
            Err(e) => Err(format!("Network error on POST {path}: {e}")),
        }
    }

    fn post_form(&self, path: &str, pairs: &[(&str, &str)]) -> Result<(), String> {
        let url = format!("{}{path}", self.base_url);
        match self
            .api_agent
            .post(&url)
            .set("Authorization", &self.auth_header)
            .send_form(pairs)
        {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                Err(format!("HTTP {code} on POST {path}: {body}"))
            }
            Err(e) => Err(format!("Network error on POST {path}: {e}")),
        }
    }

    fn accept_challenge(&self, challenge_id: &str) -> Result<(), String> {
        let path = format!("/api/challenge/{challenge_id}/accept");
        match self.post_empty(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.contains("HTTP 429") => {
                thread::sleep(Duration::from_millis(1500));
                self.post_empty(&path)
            }
            Err(err) => Err(err),
        }
    }

    fn cancel_challenge(&self, challenge_id: &str) -> Result<(), String> {
        self.post_empty(&format!("/api/challenge/{challenge_id}/cancel"))
    }

    fn fetch_online_bots(&self, max_nb: usize) -> Result<Vec<OnlineBotEntry>, String> {
        let url = format!("{}/api/bot/online?nb={max_nb}", self.base_url);
        let resp = match self
            .api_agent
            .get(&url)
            .set("Authorization", &self.auth_header)
            .set("Accept", "application/x-ndjson")
            .call()
        {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let body = r.into_string().unwrap_or_default();
                return Err(format!("HTTP {code} from /api/bot/online: {body}"));
            }
            Err(e) => return Err(format!("Network error on /api/bot/online: {e}")),
        };
        let reader = BufReader::new(resp.into_reader());
        let mut bots = Vec::new();
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(entry) = serde_json::from_str::<OnlineBotEntry>(trimmed) {
                bots.push(entry);
            }
        }
        Ok(bots)
    }

    fn create_challenge(
        &self,
        username: &str,
        clock_sec: u64,
        inc_sec: u64,
        rated: bool,
    ) -> Result<Option<String>, String> {
        let path = format!("/api/challenge/{username}");
        let url = format!("{}{path}", self.base_url);
        let lim_s = clock_sec.to_string();
        let inc_s = inc_sec.to_string();
        let rated_s = if rated { "true" } else { "false" };
        let pairs = [
            ("rated", rated_s),
            ("clock.limit", lim_s.as_str()),
            ("clock.increment", inc_s.as_str()),
            ("variant", "standard"),
            ("color", "random"),
        ];
        match self
            .api_agent
            .post(&url)
            .set("Authorization", &self.auth_header)
            .send_form(&pairs)
        {
            Ok(resp) => {
                let val: serde_json::Value = resp.into_json().unwrap_or_default();
                let cid = val
                    .get("id")
                    .and_then(|v| v.as_str())
                    .or_else(|| {
                        val.get("challenge")
                            .and_then(|c| c.get("id"))
                            .and_then(|v| v.as_str())
                    })
                    .map(|s| s.to_string());
                Ok(cid)
            }
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                Err(format!("HTTP {code} on POST {path}: {body}"))
            }
            Err(e) => Err(format!("Network error on POST {path}: {e}")),
        }
    }

    fn decline_challenge(&self, challenge_id: &str, reason: &str) -> Result<(), String> {
        self.post_form(
            &format!("/api/challenge/{challenge_id}/decline"),
            &[("reason", reason)],
        )
    }

    fn send_move(&self, game_id: &str, uci_move: &str) -> Result<(), String> {
        let path = format!("/api/bot/game/{game_id}/move/{uci_move}");
        let mut last_err = String::new();
        for attempt in 0..3 {
            match self.post_empty(&path) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    if err.contains("HTTP 400") {
                        return Err(err);
                    }
                    let delay_ms = if err.contains("HTTP 429") {
                        if attempt == 0 {
                            250
                        } else {
                            500
                        }
                    } else if attempt == 0 {
                        120
                    } else {
                        return Err(err);
                    };
                    last_err = err;
                    if attempt < 2 {
                        thread::sleep(Duration::from_millis(delay_ms));
                    }
                }
            }
        }
        Err(last_err)
    }

    fn send_chat(&self, game_id: &str, room: &str, text: &str) {
        let _ = self.post_form(
            &format!("/api/bot/game/{game_id}/chat"),
            &[("room", room), ("text", text)],
        );
    }

    fn handle_draw_offer(&self, game_id: &str, accept: bool) -> Result<(), String> {
        let yn = if accept { "yes" } else { "no" };
        self.post_empty(&format!("/api/bot/game/{game_id}/draw/{yn}"))
    }

    fn abort_game(&self, game_id: &str) -> Result<(), String> {
        self.post_empty(&format!("/api/bot/game/{game_id}/abort"))
    }

    fn resign_game(&self, game_id: &str) -> Result<(), String> {
        self.post_empty(&format!("/api/bot/game/{game_id}/resign"))
    }
}

// =============================================================================
// Background Pondering & Move Execution Pipeline
// =============================================================================

struct PonderSession {
    expected_ply: usize,
    expected_hash: u64,
    expected_opp_move: Move,
    effective_tp: u8,
    started_at: Instant,
    ponder_flag: Arc<AtomicBool>,
    ponder_budget: Arc<(AtomicU64, AtomicU64)>,
    stop_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<(SearchResult, Move, Option<HumanDecision>)>>,
}

impl PonderSession {
    fn cancel_and_join(&mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.stop_flag.store(true, Ordering::Relaxed);
        self.ponder_flag.store(false, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for PonderSession {
    fn drop(&mut self) {
        self.cancel_and_join();
    }
}

enum MoveTelemetry {
    Book {
        book_file: String,
    },
    LocalSyzygy {
        score_cp: i32,
        pieces: u32,
    },
    CloudSyzygy {
        score_cp: i32,
        pieces: u32,
        summary: String,
    },
    Search {
        ponder_hit: bool,
        ponder_ms: u64,
        think_ms: u64,
        effective_tp: u8,
        result: SearchResult,
        decision: Option<HumanDecision>,
    },
}

fn prepare_search_config(
    cfg: &BotConfig,
    budget: MoveBudget,
    ponder_flag: Option<Arc<AtomicBool>>,
    ponder_budget: Option<Arc<(AtomicU64, AtomicU64)>>,
) -> (HumanConfig, SearchLimits) {
    let mut human_cfg = cfg.base_human_config();
    if (human_cfg.human_mode || human_cfg.limit_strength)
        && human_cfg.time_pressure == 0
        && budget.auto_tp > 0
    {
        human_cfg.time_pressure = if human_cfg.limit_strength {
            budget.auto_tp
        } else {
            budget.auto_tp.min(35)
        };
    }

    let raw_limits = SearchLimits {
        max_depth: MAX_DEPTH,
        soft_time_ms: Some(budget.soft_ms),
        hard_time_ms: Some(budget.hard_ms),
        max_nodes: None,
        multi_pv: 1,
        emit_info: cfg.verbose_uci,
        show_wdl: true,
        live_broadcast: false,
        ponder: ponder_flag,
        ponder_budget,
    };
    let limits = human_cfg.adjust_limits(raw_limits);

    (human_cfg, limits)
}

fn extract_ponder_reply(result: &SearchResult, chosen_move: Move) -> Option<Move> {
    result
        .pv_lines
        .iter()
        .find(|line| line.mv == chosen_move)
        .or_else(|| {
            result
                .pv_lines
                .first()
                .filter(|line| line.mv == chosen_move)
        })
        .and_then(|line| line.pv.get(1).copied())
        .filter(|&m| m != Move::NONE)
}

#[allow(clippy::too_many_arguments)]
fn spawn_ponder_session(
    cfg: &BotConfig,
    board_after_our_move: &Board,
    predicted_opp_move: Move,
    expected_ply: usize,
    our_time_ms: u64,
    opp_time_ms: u64,
    our_inc_ms: u64,
    tt: &Arc<TranspositionTable>,
    pool: &Arc<Mutex<SearchPool>>,
    tb: &Option<Arc<SyzygyTablebase>>,
) -> Option<PonderSession> {
    if !cfg.ponder || our_time_ms <= cfg.move_overhead_ms.saturating_add(2_500) {
        return None;
    }

    let mut ponder_board = board_after_our_move.clone();
    let legal_opp = generate_legal_moves(&mut ponder_board);
    if !legal_opp.contains(&predicted_opp_move) {
        return None;
    }
    ponder_board.make_move(predicted_opp_move)?;

    let legal_our_replies = generate_legal_moves(&mut ponder_board);
    if legal_our_replies.len() < 2 {
        return None;
    }

    // Skip spinning CPU cores if the predicted position is still inside the opening book or local Syzygy!
    if !ponder_board.chess960 && cfg.own_book && (!cfg.limit_strength || cfg.elo >= 2450) {
        let book_path = resolve_resource_path(&cfg.book_file);
        if probe_book_move_styled(&book_path, &mut ponder_board, true, &cfg.style).is_some() {
            return None;
        }
    }
    if !cfg.limit_strength || cfg.elo >= 2450 {
        if let Some(ref tablebase) = tb {
            if ponder_board.castling == 0
                && ponder_board.all_occupied.count_ones() <= tablebase.max_pieces()
            {
                return None;
            }
        }
    }

    let expected_hash = ponder_board.hash;
    let budget = compute_move_budget(
        our_time_ms,
        Some(opp_time_ms),
        our_inc_ms,
        cfg.move_overhead_ms,
        None,
        ponder_board.fullmove,
    );
    let ponder_flag = Arc::new(AtomicBool::new(true));
    let ponder_budget = Arc::new((AtomicU64::new(0), AtomicU64::new(0)));
    let stop_flag = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::new(AtomicBool::new(false));

    let (mut human_cfg, limits) = prepare_search_config(
        cfg,
        budget,
        Some(ponder_flag.clone()),
        Some(ponder_budget.clone()),
    );
    human_cfg.our_clock_ms = Some(our_time_ms);
    human_cfg.opp_clock_ms = Some(opp_time_ms);
    let effective_tp = human_cfg.time_pressure;

    let tt_search = tt.clone();
    let tt_human = tt.clone();
    let pool_clone = pool.clone();
    let tb_clone = tb.clone();
    let threads = cfg.threads;
    let stop_clone = stop_flag.clone();
    let cancel_clone = cancel_flag.clone();

    let handle = thread::spawn(move || {
        let result = {
            let mut p = pool_clone.lock().unwrap();
            p.search(
                &ponder_board,
                tt_search,
                threads,
                limits,
                stop_clone.clone(),
                None,
                tb_clone,
            )
        };
        if cancel_clone.load(Ordering::Relaxed) {
            return (result.clone(), result.best_move, None);
        }
        let (chosen, decision) = if stop_clone.load(Ordering::Relaxed) {
            shamata::uci::resolve_post_search_move_fast(
                &ponder_board,
                &result,
                &tt_human,
                &human_cfg,
            )
        } else {
            resolve_post_search_move(&ponder_board, &result, &tt_human, &human_cfg)
        };
        (result, chosen, decision)
    });

    Some(PonderSession {
        expected_ply,
        expected_hash,
        expected_opp_move: predicted_opp_move,
        effective_tp,
        started_at: Instant::now(),
        ponder_flag,
        ponder_budget,
        stop_flag,
        cancel_flag,
        handle: Some(handle),
    })
}

fn format_clock_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    if total_secs < 20 {
        let tenths = (ms % 1000) / 100;
        format!("{mins}:{secs:02}.{tenths}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

fn format_nodes(nodes: u64) -> String {
    if nodes >= 1_000_000 {
        format!("{:.2}M", nodes as f64 / 1_000_000.0)
    } else if nodes >= 1_000 {
        format!("{:.1}k", nodes as f64 / 1_000.0)
    } else {
        format!("{nodes}")
    }
}

fn unix_ts_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn append_engine_log(cfg: &BotConfig, line: &str) {
    if cfg.log_dir.is_empty() {
        return;
    }
    let dir = resolve_resource_path(&cfg.log_dir);
    let _ = fs::create_dir_all(&dir);
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("engine_output.log"))
    {
        let _ = writeln!(f, "{line}");
    }
}

fn append_telemetry_jsonl(cfg: &BotConfig, payload: &serde_json::Value) {
    if cfg.log_dir.is_empty() {
        return;
    }
    let dir = resolve_resource_path(&cfg.log_dir);
    let _ = fs::create_dir_all(&dir);
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("telemetry.jsonl"))
    {
        if let Ok(raw) = serde_json::to_string(payload) {
            let _ = writeln!(f, "{raw}");
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn log_move_telemetry(
    cfg: &BotConfig,
    game_id: &str,
    board: &Board,
    fen: &str,
    fullmove: u16,
    our_color: Color,
    chosen_move: Move,
    ponder_next: Option<Move>,
    our_time_ms: u64,
    opp_time_ms: u64,
    prev_eval_cp: Option<i32>,
    telemetry: &MoveTelemetry,
) {
    let side_str = if our_color == Color::White {
        "White"
    } else {
        "Black"
    };
    let clock_str = format!(
        "clock={} vs {}",
        format_clock_ms(our_time_ms),
        format_clock_ms(opp_time_ms)
    );
    let ponder_uci = ponder_next.map(|m| {
        if board.chess960 {
            let mut after = board.clone();
            if after.make_move(chosen_move).is_some() {
                after.move_to_uci(m)
            } else {
                m.to_uci()
            }
        } else {
            m.to_uci()
        }
    });
    let ponder_str = ponder_uci
        .as_deref()
        .map_or_else(String::new, |u| format!(" | ponder={u}"));
    let mv_uci = board.move_to_uci(chosen_move);
    let ts = unix_ts_secs();

    match telemetry {
        MoveTelemetry::Book { book_file } => {
            let line = format!(
                "  [Move {fullmove} {side_str} | {mv_uci}] src=Book({book_file}) | {clock_str}"
            );
            println!("{line}");
            append_engine_log(cfg, &line);
            append_telemetry_jsonl(
                cfg,
                &json!({
                    "event": "move",
                    "ts_unix": ts,
                    "game_id": game_id,
                    "fullmove": fullmove,
                    "side": side_str,
                    "fen": fen,
                    "uci": mv_uci,
                    "src": "Book",
                    "book_file": book_file,
                    "our_time_ms": our_time_ms,
                    "opp_time_ms": opp_time_ms,
                }),
            );
        }
        MoveTelemetry::LocalSyzygy { score_cp, pieces } => {
            let (w, d, l) = if *score_cp == 0 {
                (0, 1000, 0)
            } else {
                compute_objective_wdl_with_material(*score_cp, board.wdl_material())
            };
            let line = format!(
                "  [Move {fullmove} {side_str} | {mv_uci}] src=Local-TB({pieces}p) | eval={score_cp:+} cp WDL={}/{}/{}% | {clock_str}",
                w / 10,
                d / 10,
                l / 10
            );
            println!("{line}");
            append_engine_log(cfg, &line);
            append_telemetry_jsonl(
                cfg,
                &json!({
                    "event": "move",
                    "ts_unix": ts,
                    "game_id": game_id,
                    "fullmove": fullmove,
                    "side": side_str,
                    "fen": fen,
                    "uci": mv_uci,
                    "src": "LocalSyzygy",
                    "pieces": pieces,
                    "eval_cp": score_cp,
                    "our_time_ms": our_time_ms,
                    "opp_time_ms": opp_time_ms,
                }),
            );
        }
        MoveTelemetry::CloudSyzygy {
            score_cp,
            pieces,
            summary,
        } => {
            let line = format!(
                "  [Move {fullmove} {side_str} | {mv_uci}] src=Cloud-TB({pieces}p: {summary}) | eval={score_cp:+} cp | {clock_str}"
            );
            println!("{line}");
            append_engine_log(cfg, &line);
            append_telemetry_jsonl(
                cfg,
                &json!({
                    "event": "move",
                    "ts_unix": ts,
                    "game_id": game_id,
                    "fullmove": fullmove,
                    "side": side_str,
                    "fen": fen,
                    "uci": mv_uci,
                    "src": "CloudSyzygy",
                    "pieces": pieces,
                    "summary": summary,
                    "eval_cp": score_cp,
                    "our_time_ms": our_time_ms,
                    "opp_time_ms": opp_time_ms,
                }),
            );
        }
        MoveTelemetry::Search {
            ponder_hit,
            ponder_ms,
            think_ms,
            effective_tp,
            result,
            decision,
        } => {
            let src_label = if *ponder_hit {
                format!("Search(PonderHit +{:.2}s)", *ponder_ms as f64 / 1000.0)
            } else {
                "Search".to_string()
            };

            let eval_cp = decision
                .as_ref()
                .and_then(|dec| {
                    dec.candidates
                        .iter()
                        .find(|c| c.mv == chosen_move)
                        .map(|c| c.objective_cp)
                })
                .unwrap_or(result.score);

            let (ow, od, ol) = decision.as_ref().map_or_else(
                || compute_objective_wdl_with_material(eval_cp, board.wdl_material()),
                |d| d.obj_wdl,
            );

            let human_summary = if let Some(ref dec) = decision {
                let (hw, hd, hl) = dec.human_wdl;
                let chosen_rep = dec.candidates.iter().find(|c| c.mv == chosen_move);
                let reason = chosen_rep
                    .map(|r| r.reason.as_str())
                    .unwrap_or("Objective #1");
                if chosen_move != result.best_move {
                    let delta = eval_cp - result.score;
                    format!(
                        "WDL(obj)={}/{}/{}% WDL(hum)={}/{}/{}% | HumanGM({}, tp={}%): OVERRIDE #1 {} ({:+} -> {:+} cp, {:+} cp; sharp={}, \"{}\")",
                        ow / 10,
                        od / 10,
                        ol / 10,
                        hw / 10,
                        hd / 10,
                        hl / 10,
                        cfg.style,
                        effective_tp,
                        board.move_to_uci(result.best_move),
                        result.score,
                        eval_cp,
                        delta,
                        dec.sharpness_score,
                        reason
                    )
                } else {
                    format!(
                        "WDL(obj)={}/{}/{}% WDL(hum)={}/{}/{}% | HumanGM({}, tp={}%): kept #1 (cand={}, sharp={}, \"{}\")",
                        ow / 10,
                        od / 10,
                        ol / 10,
                        hw / 10,
                        hd / 10,
                        hl / 10,
                        cfg.style,
                        effective_tp,
                        dec.candidates.len(),
                        dec.sharpness_score,
                        reason
                    )
                }
            } else {
                format!("WDL(obj)={}/{}/{}% | Objective", ow / 10, od / 10, ol / 10)
            };

            let line = format!(
                "  [Move {fullmove} {side_str} | {mv_uci}] src={src_label} d={} nodes={} time={:.2}s | eval={eval_cp:+} cp | {human_summary} | {clock_str}{ponder_str}",
                result.depth,
                format_nodes(result.nodes),
                *think_ms as f64 / 1000.0,
            );
            println!("{line}");
            append_engine_log(cfg, &line);
            let total_ms = think_ms.saturating_add(if *ponder_hit { *ponder_ms } else { 0 });
            let nps = result.nodes.saturating_mul(1000) / total_ms.max(1);
            let eval_delta_cp = prev_eval_cp.map(|p| eval_cp - p);
            let best_uci = board.move_to_uci(result.best_move);
            let pv_str: String = result
                .pv_lines
                .first()
                .map(|pl| {
                    pl.pv
                        .iter()
                        .copied()
                        .filter(|&m| m != Move::NONE)
                        .take(8)
                        .map(|m| board.move_to_uci(m))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            append_telemetry_jsonl(
                cfg,
                &json!({
                    "event": "move",
                    "ts_unix": ts,
                    "game_id": game_id,
                    "fullmove": fullmove,
                    "side": side_str,
                    "fen": fen,
                    "uci": mv_uci,
                    "best_uci": best_uci,
                    "ponder": ponder_uci,
                    "src": "Search",
                    "ponder_hit": ponder_hit,
                    "ponder_ms": ponder_ms,
                    "think_ms": think_ms,
                    "depth": result.depth,
                    "nodes": result.nodes,
                    "nps": nps,
                    "move_budget_ms": result.move_budget_ms,
                    "tb_hit": result.tb_hit,
                    "eval_cp": eval_cp,
                    "eval_delta_cp": eval_delta_cp,
                    "obj_cp": result.score,
                    "pv": pv_str,
                    "effective_tp": effective_tp,
                    "our_time_ms": our_time_ms,
                    "opp_time_ms": opp_time_ms,
                }),
            );
        }
    }
}

// =============================================================================
// Active Game Session Runner
// =============================================================================

struct ActiveGameSlotGuard {
    game_id: String,
    rated: bool,
    slot: Arc<Mutex<ActiveGamesState>>,
}

impl Drop for ActiveGameSlotGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.slot.lock() {
            if self.rated {
                if guard.rated_game.as_deref() == Some(self.game_id.as_str()) {
                    guard.rated_game = None;
                }
            } else {
                guard.casual_games.remove(&self.game_id);
            }
        }
    }
}

struct AbortWatchState {
    plies: usize,
    waiting_for_opp_since: Option<Instant>,
    finished: bool,
}

fn is_active_game_status(status: &str) -> bool {
    matches!(status, "" | "created" | "started")
}

fn reconstruct_board(
    initial_fen: &str,
    moves_str: &str,
    chess960: bool,
) -> Result<(Board, usize), String> {
    let mut board = if initial_fen.is_empty() || initial_fen == "startpos" {
        let mut b = Board::startpos();
        b.chess960 = chess960;
        b
    } else {
        Board::from_fen_ext(initial_fen, chess960)?
    };
    let mut ply_count = 0usize;
    for tok in moves_str.split_whitespace() {
        let mv = board
            .parse_uci_move(tok)
            .ok_or_else(|| format!("Illegal move '{tok}' in game stream"))?;
        board
            .make_move(mv)
            .ok_or_else(|| format!("Failed to apply move '{tok}'"))?;
        ply_count += 1;
    }
    Ok((board, ply_count))
}

#[allow(clippy::too_many_arguments)]
fn run_game_session(
    game_id: String,
    rated_hint: bool,
    bot_id: String,
    base_cfg: BotConfig,
    eval_net_name: String,
    client: Arc<LichessClient>,
    tt: Arc<TranspositionTable>,
    pool: Arc<Mutex<SearchPool>>,
    tb: Option<Arc<SyzygyTablebase>>,
    active_slot: Arc<Mutex<ActiveGamesState>>,
) {
    let _slot_guard = ActiveGameSlotGuard {
        game_id: game_id.clone(),
        rated: rated_hint,
        slot: active_slot,
    };
    let mut cfg = base_cfg.clone();

    println!("\n================================================================================");
    println!("[GAME {game_id}] Connecting to game stream...");

    // Reset TT and thread histories cleanly for the new game
    tt.clear();
    if let Ok(mut p) = pool.lock() {
        p.clear();
    }

    let mut is_rated = rated_hint;
    let mut is_bot_opponent = false;
    let mut is_chess960 = false;
    let mut our_color = Color::White;
    let mut initial_fen = "startpos".to_string();
    let mut greeted = false;
    let mut logged_game_start = false;
    let mut last_ply_count: usize = 0;
    let mut moved_for_ply: Option<usize> = None;
    let mut handled_draw_ply: Option<usize> = None;
    let mut last_our_eval_cp: Option<i32> = None;
    let mut bad_eval_streak: usize = 0;
    let mut ponder_session: Option<PonderSession> = None;

    // 45s auto-abort watcher for unstarted games (< 2 plies)
    let abort_state = Arc::new((
        Mutex::new(AbortWatchState {
            plies: 0,
            waiting_for_opp_since: None,
            finished: false,
        }),
        Condvar::new(),
    ));
    let mut abort_watcher: Option<JoinHandle<()>> = None;
    if cfg.abort_unstarted_sec > 0 {
        let abort_clone = abort_state.clone();
        let client_clone = client.clone();
        let gid = game_id.clone();
        let timeout_dur = Duration::from_secs(cfg.abort_unstarted_sec);
        abort_watcher = Some(thread::spawn(move || {
            let (lock, cvar) = &*abort_clone;
            let mut st = lock.lock().unwrap();
            loop {
                if st.finished || st.plies >= 2 {
                    return;
                }
                if let Some(since) = st.waiting_for_opp_since {
                    let elapsed = since.elapsed();
                    if elapsed >= timeout_dur {
                        drop(st);
                        println!(
                            "[ETIQUETTE] Opponent has not played first move after {}s — aborting {gid}.",
                            timeout_dur.as_secs()
                        );
                        let _ = client_clone.abort_game(&gid);
                        return;
                    }
                    let rem = timeout_dur - elapsed;
                    let (new_st, _) = cvar.wait_timeout(st, rem).unwrap();
                    st = new_st;
                } else {
                    st = cvar.wait(st).unwrap();
                }
            }
        }));
    }

    let mut reconnect_attempts = 0u32;
    'stream_loop: loop {
        let stream_path = format!("/api/bot/game/stream/{game_id}");
        let reader = match client.open_stream(&stream_path) {
            Ok(r) => {
                reconnect_attempts = 0;
                r
            }
            Err(e) => {
                reconnect_attempts += 1;
                if reconnect_attempts > 5 || e.contains("HTTP 404") {
                    eprintln!("[GAME {game_id}] Stream closed: {e}");
                    break;
                }
                let backoff = Duration::from_secs((reconnect_attempts as u64 * 2).min(10));
                eprintln!(
                    "[GAME {game_id}] Stream error ({e}), reconnecting in {}s...",
                    backoff.as_secs()
                );
                thread::sleep(backoff);
                continue;
            }
        };

        for line_res in reader.lines() {
            let raw = match line_res {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[GAME {game_id}] Read timeout/disconnect ({e}), reconnecting...");
                    continue 'stream_loop;
                }
            };
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue; // Lichess keep-alive heartbeat
            }

            let parsed: GameStreamLine = match serde_json::from_str(trimmed) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("[GAME {game_id}] Ignoring malformed JSON ({e})");
                    continue;
                }
            };

            let state_payload = match parsed.line_type.as_str() {
                "gameFull" => {
                    let white_is_us = parsed
                        .white
                        .id
                        .as_deref()
                        .is_some_and(|id| id.eq_ignore_ascii_case(&bot_id));
                    let black_is_us = parsed
                        .black
                        .id
                        .as_deref()
                        .is_some_and(|id| id.eq_ignore_ascii_case(&bot_id));
                    our_color = if black_is_us && !white_is_us {
                        Color::Black
                    } else {
                        Color::White
                    };
                    if let Some(fen) = parsed.initial_fen {
                        if !fen.is_empty() {
                            initial_fen = fen;
                        }
                    }
                    is_chess960 = parsed.variant.key.eq_ignore_ascii_case("chess960");

                    let (opponent_is_bot, opp_rating, opp_provisional) = match our_color {
                        Color::White => (
                            parsed.black.is_bot(),
                            parsed.black.rating,
                            parsed.black.provisional,
                        ),
                        Color::Black => (
                            parsed.white.is_bot(),
                            parsed.white.rating,
                            parsed.white.provisional,
                        ),
                    };
                    is_rated = parsed.rated.unwrap_or(rated_hint);
                    is_bot_opponent = opponent_is_bot;
                    cfg = base_cfg.resolve_for_opponent(
                        opponent_is_bot,
                        is_rated,
                        opp_rating,
                        opp_provisional,
                    );
                    let mode_label = if cfg.limit_strength {
                        format!("HumanSparring(Elo {}, {})", cfg.elo, cfg.style)
                    } else if cfg.human_mode {
                        format!("HumanGM ({})", cfg.style)
                    } else {
                        "Objective".to_string()
                    };

                    let rated_label = if is_rated { "Rated" } else { "Casual" };
                    let speed_str = parsed.speed.as_deref().unwrap_or("unknown");
                    let (clock_initial_ms, clock_inc_ms, tc_str) =
                        if let Some(ref clk) = parsed.clock {
                            let inc_sec = clk.increment / 1000;
                            let init_sec = clk.initial / 1000;
                            let tc = if init_sec.is_multiple_of(60) {
                                format!("{}+{inc_sec}", init_sec / 60)
                            } else {
                                format!("{init_sec}+{inc_sec}")
                            };
                            (Some(clk.initial), Some(clk.increment), tc)
                        } else {
                            (None, None, "unknown".to_string())
                        };
                    if !logged_game_start {
                        logged_game_start = true;
                        let header_line = format!(
                            "[GAME {game_id}] {rated_label} | {tc_str} ({speed_str}) | White: {} vs Black: {} | Playing as {:?} | Mode: {mode_label} | Net: {eval_net_name}",
                            parsed.white.display_name(),
                            parsed.black.display_name(),
                            our_color
                        );
                        println!("{header_line}");
                        append_engine_log(
                            &cfg,
                            &format!(
                                "\n================================================================================\n{header_line}"
                            ),
                        );
                        append_telemetry_jsonl(
                            &cfg,
                            &json!({
                                "event": "game_start",
                                "ts_unix": unix_ts_secs(),
                                "version": BOT_VERSION,
                                "game_id": game_id,
                                "rated": is_rated,
                                "chess960": is_chess960,
                                "white": parsed.white.display_name(),
                                "black": parsed.black.display_name(),
                                "our_color": format!("{our_color:?}"),
                                "opponent_is_bot": opponent_is_bot,
                                "human_mode": cfg.human_mode,
                                "limit_strength": cfg.limit_strength,
                                "elo": cfg.elo,
                                "style": cfg.style,
                                "threads": cfg.threads,
                                "hash_mb": cfg.hash_mb,
                                "eval_net": eval_net_name,
                                "eval_file": cfg.eval_file,
                                "speed": speed_str,
                                "clock_initial_ms": clock_initial_ms,
                                "clock_inc_ms": clock_inc_ms,
                                "tc": tc_str,
                                "move_overhead_ms": cfg.move_overhead_ms,
                                "ponder": cfg.ponder,
                                "book_file": cfg.book_file,
                                "book_best_only": cfg.book_best_only,
                            }),
                        );
                    }

                    if cfg.greeting && !greeted && !cfg.greeting_message.trim().is_empty() {
                        let msg = cfg
                            .greeting_message
                            .replace("{version}", BOT_VERSION)
                            .replace("{style}", &cfg.style)
                            .replace("{mode}", &mode_label);
                        client.send_chat(&game_id, "player", &msg);
                        greeted = true;
                    }

                    let Some(st) = parsed.state else {
                        continue;
                    };
                    st
                }
                "gameState" => GameStatePayload {
                    moves: parsed.moves.unwrap_or_default(),
                    wtime: parsed.wtime.unwrap_or(60_000),
                    btime: parsed.btime.unwrap_or(60_000),
                    winc: parsed.winc.unwrap_or(0),
                    binc: parsed.binc.unwrap_or(0),
                    status: parsed.status.unwrap_or_default(),
                    winner: parsed.winner,
                    wdraw: parsed.wdraw.unwrap_or(false),
                    bdraw: parsed.bdraw.unwrap_or(false),
                },
                _ => continue,
            };

            if !is_active_game_status(&state_payload.status) {
                if let Some(mut ps) = ponder_session.take() {
                    ps.cancel_and_join();
                }
                let win_info = state_payload
                    .winner
                    .as_deref()
                    .map_or_else(String::new, |w| format!(" (winner: {w})"));
                let fin_line = format!(
                    "[GAME {game_id}] Finished — status: {}{win_info}",
                    state_payload.status
                );
                println!("{fin_line}");
                append_engine_log(&cfg, &fin_line);
                if !state_payload.moves.trim().is_empty() {
                    last_ply_count = state_payload.moves.split_whitespace().count();
                }
                append_telemetry_jsonl(
                    &cfg,
                    &json!({
                        "event": "game_end",
                        "ts_unix": unix_ts_secs(),
                        "game_id": game_id,
                        "status": state_payload.status,
                        "winner": state_payload.winner,
                        "our_color": format!("{our_color:?}"),
                        "plies": last_ply_count,
                    }),
                );
                break 'stream_loop;
            }

            let (mut board, ply_count) =
                match reconstruct_board(&initial_fen, &state_payload.moves, is_chess960) {
                    Ok(pair) => pair,
                    Err(e) => {
                        eprintln!("[GAME {game_id}] Board reconstruction failed: {e}");
                        break 'stream_loop;
                    }
                };
            last_ply_count = ply_count;

            let is_our_turn = board.side == our_color;

            // Update 45s unstarted-game abort watchdog
            {
                let (lock, cvar) = &*abort_state;
                if let Ok(mut st) = lock.lock() {
                    st.plies = ply_count;
                    if ply_count >= 2 || is_our_turn {
                        st.waiting_for_opp_since = None;
                    } else if st.waiting_for_opp_since.is_none() {
                        st.waiting_for_opp_since = Some(Instant::now());
                    }
                    cvar.notify_all();
                }
            }

            let opp_offered_draw = match our_color {
                Color::White => state_payload.bdraw,
                Color::Black => state_payload.wdraw,
            };

            // If opponent offered a draw while waiting on their turn / mid-ply (not a new turn for us)
            if opp_offered_draw && !is_our_turn && handled_draw_ply != Some(ply_count) {
                handled_draw_ply = Some(ply_count);
                let eval_est = last_our_eval_cp.unwrap_or_else(|| {
                    let raw = evaluate(&board);
                    if board.side == our_color {
                        raw
                    } else {
                        -raw
                    }
                });
                let accept = should_accept_draw_offer(&cfg, board.fullmove, eval_est);
                println!(
                    "  [ETIQUETTE] Draw offer from opponent at move {} (last eval {:+} cp) -> {}",
                    board.fullmove,
                    eval_est,
                    if accept { "ACCEPT" } else { "DECLINE" }
                );
                let _ = client.handle_draw_offer(&game_id, accept);
                if accept {
                    continue;
                }
            }

            if !is_our_turn || moved_for_ply == Some(ply_count) {
                continue;
            }

            // It is OUR turn!
            let (our_time_ms, opp_time_ms, our_inc_ms) = match our_color {
                Color::White => (state_payload.wtime, state_payload.btime, state_payload.winc),
                Color::Black => (state_payload.btime, state_payload.wtime, state_payload.binc),
            };

            // Check if no legal moves exist (checkmate/stalemate already reached)
            let legal_now = generate_legal_moves(&mut board);
            if legal_now.is_empty() {
                if let Some(mut ps) = ponder_session.take() {
                    ps.cancel_and_join();
                }
                continue;
            }

            // 1. Check active background PonderSession for PONDERHIT vs PONDERMISS
            let mut chosen_and_telemetry: Option<(Move, Option<Move>, i32, MoveTelemetry)> = None;

            if let Some(mut ps) = ponder_session.take() {
                if ps.expected_ply == ply_count && ps.expected_hash == board.hash {
                    let ponder_ms = ps.started_at.elapsed().as_millis() as u64;
                    let think_start = Instant::now();
                    let actual_budget = compute_move_budget(
                        our_time_ms,
                        Some(opp_time_ms),
                        our_inc_ms,
                        cfg.move_overhead_ms,
                        None,
                        board.fullmove,
                    );

                    let (_, actual_limits) = prepare_search_config(&cfg, actual_budget, None, None);
                    // Sync exact post-ponder budget (with HumanGM headroom) BEFORE releasing `ponder_flag`
                    // so the running search transitions `self.pondering = false` with safe Lichess clock bounds.
                    ps.ponder_budget.0.store(
                        actual_limits.soft_time_ms.unwrap_or(actual_budget.soft_ms),
                        Ordering::Relaxed,
                    );
                    ps.ponder_budget.1.store(
                        actual_limits.hard_time_ms.unwrap_or(actual_budget.hard_ms),
                        Ordering::Relaxed,
                    );
                    ps.ponder_flag.store(false, Ordering::Release);

                    // Safety watchdog: always enforce `actual_budget.hard_ms` from `think_start`
                    let watchdog_done = Arc::new((Mutex::new(false), Condvar::new()));
                    let wd = watchdog_done.clone();
                    let sf = ps.stop_flag.clone();
                    let cap = Duration::from_millis(
                        actual_limits.hard_time_ms.unwrap_or(actual_budget.hard_ms),
                    );
                    let watchdog_handle = Some(thread::spawn(move || {
                        let (lk, cv) = &*wd;
                        let finished = lk.lock().unwrap();
                        if !*finished {
                            let (fin_after, _) = cv.wait_timeout(finished, cap).unwrap();
                            if !*fin_after {
                                sf.store(true, Ordering::Relaxed);
                            }
                        }
                    }));

                    if let Some(h) = ps.handle.take() {
                        if let Ok((result, chosen_mv, decision)) = h.join() {
                            if let Some(wh) = watchdog_handle {
                                let (lk, cv) = &*watchdog_done;
                                *lk.lock().unwrap() = true;
                                cv.notify_all();
                                let _ = wh.join();
                            }
                            if legal_now.contains(&chosen_mv) {
                                let think_ms = think_start.elapsed().as_millis() as u64;
                                let ponder_next = extract_ponder_reply(&result, chosen_mv);
                                let eval_cp = decision
                                    .as_ref()
                                    .and_then(|d| {
                                        d.candidates
                                            .iter()
                                            .find(|c| c.mv == chosen_mv)
                                            .map(|c| c.objective_cp)
                                    })
                                    .unwrap_or(result.score);
                                chosen_and_telemetry = Some((
                                    chosen_mv,
                                    ponder_next,
                                    eval_cp,
                                    MoveTelemetry::Search {
                                        ponder_hit: true,
                                        ponder_ms,
                                        think_ms,
                                        effective_tp: ps.effective_tp,
                                        result,
                                        decision,
                                    },
                                ));
                            }
                        }
                    }
                } else {
                    // Ponder miss (`expected_opp_move` was not played): stop ponder thread cleanly, keeping warm TT!
                    let _ = ps.expected_opp_move;
                    ps.cancel_and_join();
                }
            }

            // 2. Normal Root Pipeline (Book -> Local Syzygy -> Cloud 7-piece Syzygy -> Search + HumanGM)
            let (chosen_move, ponder_next, our_eval_cp, telemetry) = if let Some(hit) =
                chosen_and_telemetry
            {
                hit
            } else if legal_now.len() == 1 {
                // Forced single legal reply: play immediately without burning clock!
                let forced_mv = legal_now[0];
                let ev = evaluate(&board);
                let dummy_res = SearchResult {
                    best_move: forced_mv,
                    score: ev,
                    depth: 1,
                    seldepth: 1,
                    nodes: 1,
                    time_ms: 0,
                    pv_lines: Vec::new(),
                    shallow_scores: Vec::new(),
                    root_nodes: vec![(forced_mv, 1)],
                    depth_scores: vec![(forced_mv, vec![ev])],
                    tb_hit: false,
                    move_budget_ms: 0,
                    ponder_hit: false,
                };
                (
                    forced_mv,
                    None,
                    ev,
                    MoveTelemetry::Search {
                        ponder_hit: false,
                        ponder_ms: 0,
                        think_ms: 0,
                        effective_tp: 0,
                        result: dummy_res,
                        decision: None,
                    },
                )
            } else {
                let mut picked: Option<(Move, Option<Move>, i32, MoveTelemetry)> = None;

                // 2a. Local Polyglot Opening Book (standard chess only)
                if !board.chess960 && cfg.own_book && (!cfg.limit_strength || cfg.elo >= 2450) {
                    let book_path = resolve_resource_path(&cfg.book_file);
                    if let Some(book_mv) = probe_book_move_styled(
                        &book_path,
                        &mut board,
                        cfg.book_best_only,
                        &cfg.style,
                    ) {
                        picked = Some((
                            book_mv,
                            None,
                            last_our_eval_cp.unwrap_or(15),
                            MoveTelemetry::Book {
                                book_file: cfg.book_file.clone(),
                            },
                        ));
                    }
                }

                // 2b. Local Syzygy DTZ (3-5 pieces)
                if picked.is_none() && (!cfg.limit_strength || cfg.elo >= 2450) {
                    if let Some(ref tablebase) = tb {
                        if let Some((tb_mv, tb_score)) = tablebase.probe_root_move(&mut board) {
                            if tb_score <= 0 || !would_repeat_history(&mut board, tb_mv) {
                                let pieces = board.all_occupied.count_ones();
                                picked = Some((
                                    tb_mv,
                                    None,
                                    tb_score,
                                    MoveTelemetry::LocalSyzygy {
                                        score_cp: tb_score,
                                        pieces,
                                    },
                                ));
                            }
                        }
                    }
                }

                // 2c. Lichess Cloud 7-Piece Syzygy Fallback (`tablebase.lichess.ovh/standard`, standard chess only)
                if picked.is_none()
                    && !board.chess960
                    && cfg.cloud_tablebase
                    && (!cfg.limit_strength || cfg.elo >= 2450)
                {
                    let pieces = board.all_occupied.count_ones();
                    let local_max = tb.as_ref().map_or(0, |t| t.max_pieces());
                    if board.castling == 0
                        && pieces <= cfg.cloud_tablebase_max_pieces
                        && pieces > local_max
                        && our_time_ms > cfg.move_overhead_ms.saturating_add(5_000)
                    {
                        if let Some((cloud_mv, cloud_score, summary)) =
                            probe_cloud_tablebase(&client, &cfg, &mut board, our_time_ms)
                        {
                            picked = Some((
                                cloud_mv,
                                None,
                                cloud_score,
                                MoveTelemetry::CloudSyzygy {
                                    score_cp: cloud_score,
                                    pieces,
                                    summary,
                                },
                            ));
                        }
                    }
                }

                // 2d. Full Shamata Search + HumanGM Layer
                if let Some(found) = picked {
                    found
                } else {
                    let think_start = Instant::now();
                    let budget = compute_move_budget(
                        our_time_ms,
                        Some(opp_time_ms),
                        our_inc_ms,
                        cfg.move_overhead_ms,
                        None,
                        board.fullmove,
                    );
                    let (mut human_cfg, limits) = prepare_search_config(&cfg, budget, None, None);
                    human_cfg.our_clock_ms = Some(our_time_ms);
                    human_cfg.opp_clock_ms = Some(opp_time_ms);
                    let effective_tp = human_cfg.time_pressure;
                    let stop_flag = Arc::new(AtomicBool::new(false));

                    let result = {
                        let mut p = pool.lock().unwrap();
                        p.search(
                            &board,
                            tt.clone(),
                            cfg.threads,
                            limits,
                            stop_flag,
                            None,
                            tb.clone(),
                        )
                    };
                    let (chosen, decision) =
                        resolve_post_search_move(&board, &result, &tt, &human_cfg);
                    if cfg.human_pacing && !is_rated {
                        if let Some(ref dec) = decision {
                            let elapsed_ms = think_start.elapsed().as_millis() as u64;
                            let delay_ms = shamata::human::compute_human_pacing_delay_ms(
                                &human_cfg,
                                &result,
                                dec,
                                Some(our_time_ms),
                                legal_now.len(),
                                elapsed_ms,
                            );
                            if delay_ms > 0 {
                                let dummy_stop = AtomicBool::new(false);
                                let _ = shamata::human::sleep_human_pacing(delay_ms, &dummy_stop);
                            }
                        }
                    }
                    let think_ms = think_start.elapsed().as_millis() as u64;
                    let ponder_reply = extract_ponder_reply(&result, chosen);
                    let eval_cp = decision
                        .as_ref()
                        .and_then(|d| {
                            d.candidates
                                .iter()
                                .find(|c| c.mv == chosen)
                                .map(|c| c.objective_cp)
                        })
                        .unwrap_or(result.score);

                    (
                        chosen,
                        ponder_reply,
                        eval_cp,
                        MoveTelemetry::Search {
                            ponder_hit: false,
                            ponder_ms: 0,
                            think_ms,
                            effective_tp,
                            result,
                            decision,
                        },
                    )
                }
            };

            let prev_eval_cp = last_our_eval_cp;
            last_our_eval_cp = Some(our_eval_cp);

            // 3. GM Etiquette: Draw offer evaluation on our turn (>= move 20 & eval <= 0 cp)
            if opp_offered_draw && handled_draw_ply != Some(ply_count) {
                handled_draw_ply = Some(ply_count);
                let accept = should_accept_draw_offer(&cfg, board.fullmove, our_eval_cp);
                println!(
                    "  [ETIQUETTE] Draw offer from opponent at move {} (eval {:+} cp) -> {}",
                    board.fullmove,
                    our_eval_cp,
                    if accept { "ACCEPT" } else { "DECLINE" }
                );
                if accept && client.handle_draw_offer(&game_id, true).is_ok() {
                    moved_for_ply = Some(ply_count);
                    continue;
                } else if !accept {
                    let _ = client.handle_draw_offer(&game_id, false);
                }
            }

            // 4. Optional resign etiquette (humans stay `allow_resign = false`; BOTs default `allow_resign_vs_bots = true`, TB-safe)
            let piece_count = board.all_occupied.count_ones();
            if let Some(next_streak) = update_resign_streak(
                &cfg,
                is_bot_opponent,
                board.fullmove,
                piece_count,
                our_eval_cp,
                bad_eval_streak,
            ) {
                bad_eval_streak = next_streak;
                if bad_eval_streak >= cfg.resign_consecutive_moves {
                    println!(
                        "  [ETIQUETTE] Resigning at move {} (eval {:+} cp for {} moves, bot={}, pieces={}).",
                        board.fullmove, our_eval_cp, bad_eval_streak, is_bot_opponent, piece_count
                    );
                    if client.resign_game(&game_id).is_ok() {
                        break 'stream_loop;
                    }
                }
            } else {
                bad_eval_streak = 0;
            }

            // 5. Submit move to Lichess & log rich telemetry
            let move_uci = board.move_to_uci(chosen_move);
            if let Err(e) = client.send_move(&game_id, &move_uci) {
                eprintln!("[GAME {game_id}] Failed to submit move {move_uci}: {e}");
                continue;
            }
            moved_for_ply = Some(ply_count);

            let pre_move_fen = board.to_fen();
            log_move_telemetry(
                &cfg,
                &game_id,
                &board,
                &pre_move_fen,
                board.fullmove,
                our_color,
                chosen_move,
                ponder_next,
                our_time_ms,
                opp_time_ms,
                prev_eval_cp,
                &telemetry,
            );

            // 6. Launch background pondering on `pv[1]` during opponent's turn
            if let Some(opp_mv) = ponder_next {
                let mut next_board = board.clone();
                if next_board.make_move(chosen_move).is_some() {
                    // Arm unstarted-game abort timer if we played White's move 1 (`ply_count == 0 -> 1`)
                    if ply_count + 1 < 2 {
                        let (lock, cvar) = &*abort_state;
                        if let Ok(mut st) = lock.lock() {
                            st.plies = ply_count + 1;
                            st.waiting_for_opp_since = Some(Instant::now());
                            cvar.notify_all();
                        }
                    }

                    let spent_ms = match &telemetry {
                        MoveTelemetry::Search { think_ms, .. } => *think_ms,
                        _ => 0,
                    };
                    let est_our_remaining = our_time_ms
                        .saturating_sub(spent_ms)
                        .saturating_add(our_inc_ms);
                    ponder_session = spawn_ponder_session(
                        &cfg,
                        &next_board,
                        opp_mv,
                        ply_count + 2,
                        est_our_remaining,
                        opp_time_ms,
                        our_inc_ms,
                        &tt,
                        &pool,
                        &tb,
                    );
                }
            } else if ply_count + 1 < 2 {
                let (lock, cvar) = &*abort_state;
                if let Ok(mut st) = lock.lock() {
                    st.plies = ply_count + 1;
                    st.waiting_for_opp_since = Some(Instant::now());
                    cvar.notify_all();
                }
            }
        }
    }

    // Cleanly stop any pondering & wake the 45s abort watcher
    if let Some(mut ps) = ponder_session.take() {
        ps.cancel_and_join();
    }
    {
        let (lock, cvar) = &*abort_state;
        if let Ok(mut st) = lock.lock() {
            st.finished = true;
            cvar.notify_all();
        }
    }
    if let Some(h) = abort_watcher {
        let _ = h.join();
    }
    println!("[GAME {game_id}] Ready for next challenge.");
    println!("================================================================================\n");
}

// =============================================================================
// Main Event Loop (`/api/stream/event`) & CLI Entrypoint
// =============================================================================

fn print_help() {
    println!("Shamata NNUE Native Lichess Bot v{BOT_VERSION}");
    println!("Usage: shamata_lichess.exe [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --config <PATH>     Path to TOML configuration file (default: lichess.toml)");
    println!("  --eval-file <PATH>  Override NNUE .nnue path (or <embedded>)");
    println!(
        "  --check-config      Validate configuration, NNUE, book & tablebases without connecting"
    );
    println!("  -h, --help          Show this help message");
}

fn main() {
    init_attacks();
    let args: Vec<String> = env::args().skip(1).collect();
    let mut explicit_config: Option<PathBuf> = None;
    let mut explicit_eval_file: Option<String> = None;
    let mut check_only = false;

    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "--check-config" | "--dry-run" => {
                check_only = true;
            }
            "--config" => {
                idx += 1;
                if idx >= args.len() {
                    eprintln!("Error: --config requires a file path");
                    std::process::exit(1);
                }
                explicit_config = Some(PathBuf::from(&args[idx]));
            }
            "--eval-file" => {
                idx += 1;
                if idx >= args.len() {
                    eprintln!("Error: --eval-file requires a file path");
                    std::process::exit(1);
                }
                explicit_eval_file = Some(args[idx].clone());
            }
            other => {
                eprintln!("Unknown argument '{other}'. Run with --help for usage.");
                std::process::exit(1);
            }
        }
        idx += 1;
    }

    let (mut cfg, loaded_files) = match load_bot_config(explicit_config.as_deref()) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("[ERROR] {e}");
            std::process::exit(1);
        }
    };
    if let Some(eval_override) = explicit_eval_file {
        cfg.eval_file = eval_override.trim().to_string();
    }

    let nnue_net = if !cfg.eval_file.is_empty() && !cfg.eval_file.eq_ignore_ascii_case("<embedded>")
    {
        let eval_path = resolve_resource_path(&cfg.eval_file);
        match load_network_from_path(&eval_path) {
            Ok(net) => net,
            Err(e) => {
                eprintln!(
                    "[ERROR] Failed to load NNUE EvalFile '{}': {e}",
                    eval_path.display()
                );
                std::process::exit(1);
            }
        }
    } else {
        active_network()
    };

    let book_path = resolve_resource_path(&cfg.book_file);
    let book_exists = cfg.own_book && book_path.exists();
    let syzygy_dir = resolve_resource_path(&cfg.syzygy_path);
    let tb = if cfg.syzygy_path.trim().is_empty() {
        None
    } else {
        SyzygyTablebase::load_dir(&syzygy_dir.to_string_lossy())
            .ok()
            .map(Arc::new)
    };

    println!("================================================================================");
    println!("  Shamata NNUE Lichess Bot v{BOT_VERSION} — Rust NNUE + HumanGM");
    println!("================================================================================");
    if loaded_files.is_empty() {
        println!("  Config      : built-in defaults (no lichess.toml found)");
    } else {
        let joined: Vec<String> = loaded_files
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        println!("  Config      : {}", joined.join(" + "));
    }
    println!("  Token       : {}", mask_token(&cfg.token));
    println!(
        "  NNUE        : {} ({})",
        nnue_net.name,
        if cfg.eval_file.is_empty() || cfg.eval_file.eq_ignore_ascii_case("<embedded>") {
            "<embedded>".to_string()
        } else {
            resolve_resource_path(&cfg.eval_file).display().to_string()
        }
    );
    println!(
        "  Engine      : {} threads | {} MB Hash | Ponder={} | Overhead={} ms",
        cfg.threads, cfg.hash_mb, cfg.ponder, cfg.move_overhead_ms
    );
    println!(
        "  HumanGM     : HumanMode={} | AutoMode={} | Style={} | TimePressure={} (0=auto <=35%) | Limit={}",
        cfg.human_mode, cfg.auto_mode_by_opponent, cfg.style, cfg.time_pressure, cfg.limit_strength
    );
    println!(
        "  Book        : {} ({})",
        if book_exists {
            "ACTIVE"
        } else {
            "NOT FOUND / OFF"
        },
        book_path.display()
    );
    println!(
        "  Tablebases  : Local={} | Cloud 7-piece={} (<= {}p, {} ms timeout)",
        tb.as_ref().map_or_else(
            || "none".to_string(),
            |t| format!("up to {}p", t.max_pieces())
        ),
        cfg.cloud_tablebase,
        cfg.cloud_tablebase_max_pieces,
        cfg.cloud_tablebase_timeout_ms
    );
    let dyn_band = if cfg.max_rating_diff > 0 {
        format!("+/-{} Elo", cfg.max_rating_diff)
    } else {
        "off".to_string()
    };
    println!(
        "  Matchmaking : rated=1 excl | casual={} parallel | variants={:?} | min={}s (est>={}s) | rated={} casual={} | humans={} bots={} | adapt={} ({:+} off) | dyn={}",
        cfg.max_concurrent_casual_games,
        cfg.accept_variants,
        cfg.min_initial_sec,
        cfg.min_estimated_sec,
        cfg.accept_rated,
        cfg.accept_casual,
        cfg.accept_humans,
        cfg.accept_bots,
        cfg.adapt_elo_to_human,
        cfg.human_elo_offset,
        dyn_band
    );
    let [band_min, _, band_max] =
        auto_match_rating_bands(cfg.auto_challenge_rating_range, cfg.max_rating_diff);
    println!(
        "  Auto-Match  : {}",
        if cfg.auto_challenge_bots {
            format!(
                "ACTIVE (idle={}s, interval={}s, +/-{}..{} Elo, rated={}, TCs={:?})",
                cfg.auto_challenge_idle_sec,
                cfg.auto_challenge_interval_sec,
                band_min,
                band_max,
                cfg.auto_challenge_rated,
                cfg.auto_challenge_time_controls
            )
        } else {
            "OFF (passive listener only)".to_string()
        }
    );
    println!(
        "  Etiquette   : greeting={} | abort_unstarted={}s | draw>=m{} (<={:+} cp) | resign={} (vs_bots={})",
        cfg.greeting,
        cfg.abort_unstarted_sec,
        cfg.draw_accept_min_move,
        cfg.draw_accept_max_cp,
        cfg.allow_resign,
        cfg.allow_resign_vs_bots
    );
    println!(
        "  Telemetry   : {}",
        if cfg.log_dir.is_empty() {
            "OFF".to_string()
        } else {
            format!("{} (engine_output.log + telemetry.jsonl)", cfg.log_dir)
        }
    );
    println!("================================================================================");

    if check_only {
        println!("[OK] Configuration check completed.");
        return;
    }

    let lock_path = if cfg.log_dir.is_empty() {
        env::temp_dir().join("shamata_lichess.lock")
    } else {
        resolve_resource_path(&cfg.log_dir).join("shamata_lichess.lock")
    };
    let _instance_lock = match BotInstanceLock::acquire(&lock_path) {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("[ERROR] {e}");
            std::process::exit(1);
        }
    };

    if cfg.token.is_empty() {
        eprintln!("[ERROR] No Lichess API token configured!");
        eprintln!("Set the LICHESS_TOKEN environment variable (`bot:play` scope):");
        eprintln!("  PowerShell: $env:LICHESS_TOKEN = \"<your-lichess-bot-token>\"");
        eprintln!("Or create an untracked `lichess.local.toml` with `token = \"lip_...\"`.");
        std::process::exit(1);
    }

    let client = Arc::new(LichessClient::new(&cfg));
    let account = match client.get_account() {
        Ok(acc) => acc,
        Err(e) => {
            eprintln!("[ERROR] Failed to authenticate with Lichess: {e}");
            std::process::exit(1);
        }
    };

    let title_str = account.title.as_deref().unwrap_or("");
    println!(
        "[AUTH] Signed in as {} (id: '{}', title: '{}')",
        account.username,
        account.id,
        if title_str.is_empty() {
            "none"
        } else {
            title_str
        }
    );
    if !title_str.eq_ignore_ascii_case("BOT") {
        eprintln!(
            "[WARN] Account '{}' does not have the 'BOT' title! Upgrade it via Lichess Bot API before accepting bot challenges.",
            account.username
        );
    }

    let bot_id = account.id;
    let initial_perfs = account.perfs;
    let tt = Arc::new(TranspositionTable::new(cfg.hash_mb));
    let pool = Arc::new(Mutex::new(SearchPool::new(cfg.threads)));
    let active_games: Arc<Mutex<ActiveGamesState>> =
        Arc::new(Mutex::new(ActiveGamesState::default()));
    let mm_state = Arc::new(Mutex::new(MatchmakerState::new()));
    spawn_auto_matchmaker(
        cfg.clone(),
        bot_id.clone(),
        initial_perfs,
        client.clone(),
        active_games.clone(),
        mm_state.clone(),
    );
    let mut pending_accepts: Vec<(String, bool, Instant)> = Vec::new();

    let mut backoff_secs = 1u64;
    loop {
        println!("[STREAM] Listening for challenges and games on /api/stream/event...");
        let reader = match client.open_stream("/api/stream/event") {
            Ok(r) => {
                backoff_secs = 1;
                r
            }
            Err(e) => {
                eprintln!("[STREAM] Connection failed ({e}). Retrying in {backoff_secs}s...");
                thread::sleep(Duration::from_secs(backoff_secs));
                backoff_secs = (backoff_secs * 2).min(30);
                continue;
            }
        };

        for line_res in reader.lines() {
            let raw = match line_res {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[STREAM] Event stream disconnected ({e}), reconnecting...");
                    break;
                }
            };
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }

            let ev: StreamEvent = match serde_json::from_str(trimmed) {
                Ok(parsed) => parsed,
                Err(e) => {
                    eprintln!("[STREAM] Ignoring malformed event JSON ({e})");
                    continue;
                }
            };

            match ev.event_type.as_str() {
                "challenge" => {
                    let Some(ch) = ev.challenge else { continue };
                    // Ignore outgoing challenges initiated by our own bot account
                    if ch
                        .challenger
                        .id
                        .as_deref()
                        .is_some_and(|id| id.eq_ignore_ascii_case(&bot_id))
                    {
                        continue;
                    }
                    if let Some(ref dest) = ch.dest_user {
                        if dest
                            .id
                            .as_deref()
                            .is_some_and(|id| !id.eq_ignore_ascii_case(&bot_id))
                        {
                            continue;
                        }
                    }

                    // Expire stale pending accept guards after 8s
                    pending_accepts.retain(|(_, _, t)| t.elapsed() <= Duration::from_secs(8));
                    let pending_rated = pending_accepts.iter().any(|(_, r, _)| *r);
                    let pending_casual = pending_accepts.iter().filter(|(_, r, _)| !*r).count();
                    let is_busy = !active_games.lock().unwrap().can_accept_challenge(
                        &cfg,
                        ch.rated,
                        pending_rated,
                        pending_casual,
                    );

                    let rated_tag = if ch.rated { "rated" } else { "casual" };
                    let tc_tag = ch.time_control.display_tc();
                    let who = ch.challenger.display_name();

                    match evaluate_challenge(&cfg, &ch, is_busy) {
                        Ok(()) => {
                            let stale_out = mm_state
                                .lock()
                                .ok()
                                .and_then(|mut st| st.pending_outgoing.take());
                            if let Some((out_id, _, _)) = stale_out {
                                let _ = client.cancel_challenge(&out_id);
                            }
                            println!(
                                "[CHALLENGE] Accepting {} ({rated_tag} {} {tc_tag}, id={})",
                                who, ch.variant.key, ch.id
                            );
                            if let Err(e) = client.accept_challenge(&ch.id) {
                                eprintln!("[CHALLENGE] Accept failed for {}: {e}", ch.id);
                            } else {
                                pending_accepts.push((ch.id.clone(), ch.rated, Instant::now()));
                            }
                        }
                        Err(reason) => {
                            println!(
                                "[CHALLENGE] Declining {} ({rated_tag} {} {tc_tag}) -> reason='{reason}'",
                                who, ch.variant.key
                            );
                            let _ = client.decline_challenge(&ch.id, reason);
                        }
                    }
                }
                "challengeDeclined" => {
                    if let Some(ch) = ev.challenge {
                        let dest_name = ch
                            .dest_user
                            .as_ref()
                            .map(|u| u.display_name())
                            .unwrap_or_else(|| "opponent".to_string());
                        let dest_id = ch
                            .dest_user
                            .as_ref()
                            .and_then(|u| u.id.as_deref())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let key = ch
                            .decline_reason_key
                            .as_deref()
                            .or(ch.decline_reason.as_deref())
                            .unwrap_or("declined");
                        println!(
                            "[MATCHMAKER] Challenge to {dest_name} declined (reason='{key}')."
                        );
                        if let Ok(mut st) = mm_state.lock() {
                            if st
                                .pending_outgoing
                                .as_ref()
                                .is_some_and(|(cid, _, _)| cid == &ch.id)
                            {
                                st.pending_outgoing = None;
                            }
                            if !dest_id.is_empty() {
                                if matches!(
                                    key,
                                    "noBot"
                                        | "onlyBot"
                                        | "standard"
                                        | "variant"
                                        | "rated"
                                        | "casual"
                                ) {
                                    st.blocked_session.insert(dest_id);
                                } else {
                                    st.cooldowns
                                        .insert(dest_id, Instant::now() + Duration::from_secs(600));
                                }
                            }
                        }
                    }
                }
                "gameStart" => {
                    let Some(g) = ev.game else { continue };
                    let game_id = g.resolved_id().to_string();
                    if game_id.is_empty() {
                        continue;
                    }
                    let game_rated = g.rated.unwrap_or(true);
                    pending_accepts.retain(|(id, _, _)| id != &game_id);
                    if let Ok(mut st) = mm_state.lock() {
                        st.pending_outgoing = None;
                        st.last_idle_since = Instant::now();
                    }

                    let (allowed, casual_count) = {
                        let mut slots = active_games.lock().unwrap();
                        if slots.contains(&game_id) {
                            (false, slots.casual_games.len())
                        } else if game_rated {
                            if slots.is_any_active() {
                                eprintln!(
                                    "[WARN] Rated game '{}' started while another game is active; skipping.",
                                    game_id
                                );
                                (false, slots.casual_games.len())
                            } else {
                                slots.rated_game = Some(game_id.clone());
                                (true, 0)
                            }
                        } else if slots.rated_game.is_some()
                            || slots.casual_games.len() >= cfg.max_concurrent_casual_games
                        {
                            eprintln!(
                                "[WARN] Casual game '{}' skipped (slots full: rated={}, casual={}).",
                                game_id,
                                slots.rated_game.is_some(),
                                slots.casual_games.len()
                            );
                            (false, slots.casual_games.len())
                        } else {
                            slots.casual_games.insert(game_id.clone());
                            (true, slots.casual_games.len())
                        }
                    };
                    if !allowed {
                        continue;
                    }

                    let gid = game_id;
                    let bid = bot_id.clone();
                    let mut cfg_clone = cfg.clone();
                    let eval_net_clone = nnue_net.name.clone();
                    let client_clone = client.clone();
                    let (game_tt, game_pool) = if !game_rated && cfg.max_concurrent_casual_games > 1
                    {
                        let per_slot_hash = (cfg.hash_mb / cfg.max_concurrent_casual_games).max(16);
                        let per_slot_threads =
                            (cfg.threads / cfg.max_concurrent_casual_games).max(1);
                        cfg_clone.hash_mb = per_slot_hash;
                        cfg_clone.threads = per_slot_threads;
                        if casual_count > 1 {
                            cfg_clone.ponder = false;
                        }
                        (
                            Arc::new(TranspositionTable::new(per_slot_hash)),
                            Arc::new(Mutex::new(SearchPool::new(per_slot_threads))),
                        )
                    } else {
                        (tt.clone(), pool.clone())
                    };
                    let tb_clone = tb.clone();
                    let slot_clone = active_games.clone();

                    thread::spawn(move || {
                        run_game_session(
                            gid,
                            game_rated,
                            bid,
                            cfg_clone,
                            eval_net_clone,
                            client_clone,
                            game_tt,
                            game_pool,
                            tb_clone,
                            slot_clone,
                        );
                    });
                }
                "gameFinish" => {
                    if let Ok(mut st) = mm_state.lock() {
                        st.last_idle_since = Instant::now();
                    }
                }
                _ => {}
            }
        }

        thread::sleep(Duration::from_secs(backoff_secs));
        backoff_secs = (backoff_secs * 2).min(30);
    }
}

// =============================================================================
// Proactive Bot Auto-Matchmaker
// =============================================================================

struct MatchmakerState {
    last_idle_since: Instant,
    last_challenge_at: Option<Instant>,
    pending_outgoing: Option<(String, String, Instant)>,
    cooldowns: HashMap<String, Instant>,
    blocked_session: HashSet<String>,
    tc_cursor: usize,
    pick_cursor: usize,
}

impl MatchmakerState {
    fn new() -> Self {
        Self {
            last_idle_since: Instant::now(),
            last_challenge_at: None,
            pending_outgoing: None,
            cooldowns: HashMap::new(),
            blocked_session: HashSet::new(),
            tc_cursor: 0,
            pick_cursor: 0,
        }
    }
}

pub fn parse_tc_pair(spec: &str) -> Option<(u64, u64)> {
    let mut parts = spec.trim().split('+');
    let raw_base: u64 = parts.next()?.trim().parse().ok()?;
    let inc: u64 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    // Support both seconds ("180+2", "300+3", "60+0") and shorthand minutes ("3+2", "5+3")
    let clock_sec = if (1..=25).contains(&raw_base) {
        raw_base * 60
    } else {
        raw_base
    };
    if !(60..=3600).contains(&clock_sec) || inc > 180 {
        return None;
    }
    Some((clock_sec, inc))
}

pub fn bio_rejects_bots(username: &str, bio: Option<&str>) -> bool {
    let lower_id = username.to_ascii_lowercase();
    if matches!(lower_id.as_str(), "maia1" | "maia5" | "maia9") {
        return true;
    }
    let Some(raw) = bio else {
        return false;
    };
    let b = raw.to_ascii_lowercase();
    const REJECT_PHRASES: [&str; 9] = [
        "no bots",
        "not accept bots",
        "don't accept bots",
        "do not accept bots",
        "doesn't play bots",
        "does not play bots",
        "humans only",
        "only humans",
        "no bot challenges",
    ];
    REJECT_PHRASES.iter().any(|p| b.contains(p))
}

fn auto_match_rating_bands(rating_range: u32, max_rating_diff: u32) -> [u32; 3] {
    let cap = if max_rating_diff > 0 {
        max_rating_diff
    } else {
        450
    };
    let step1 = rating_range.min(cap);
    let step2 = rating_range
        .saturating_add(100)
        .min(350)
        .min(cap)
        .max(step1);
    let step3 = rating_range
        .saturating_add(200)
        .min(450)
        .min(cap)
        .max(step2);
    [step1, step2, step3]
}

#[allow(clippy::too_many_arguments)]
fn select_online_bot_candidate<'a>(
    bots: &'a [OnlineBotEntry],
    our_bot_id: &str,
    our_rating: u32,
    rating_range: u32,
    max_rating_diff: u32,
    clock_sec: u64,
    inc_sec: u64,
    blocked: &HashSet<String>,
    cooldowns: &HashMap<String, Instant>,
    now: Instant,
    pick_cursor: usize,
) -> Option<(&'a OnlineBotEntry, u32)> {
    for range in auto_match_rating_bands(rating_range, max_rating_diff) {
        let mut eligible: Vec<(&OnlineBotEntry, u32, u32)> = bots
            .iter()
            .filter(|b| {
                let id_low = b.id.to_ascii_lowercase();
                if id_low == our_bot_id.to_ascii_lowercase() {
                    return false;
                }
                if blocked.contains(&id_low) {
                    return false;
                }
                if cooldowns.get(&id_low).is_some_and(|&until| now < until) {
                    return false;
                }
                let bio = b.profile.as_ref().and_then(|p| p.bio.as_deref());
                !bio_rejects_bots(&b.username, bio)
            })
            .filter_map(|b| {
                let r = b.perfs.rating_for_clock(clock_sec, inc_sec)?;
                if r < 1400 {
                    return None;
                }
                let dist = r.abs_diff(our_rating);
                (dist <= range).then_some((b, r, dist))
            })
            .collect();

        if !eligible.is_empty() {
            eligible.sort_by_key(|&(_, _, dist)| dist);
            let pool_len = eligible.len().min(5);
            let idx = pick_cursor % pool_len;
            let (chosen, r, _) = eligible[idx];
            return Some((chosen, r));
        }
    }
    None
}

fn spawn_auto_matchmaker(
    cfg: BotConfig,
    bot_id: String,
    initial_perfs: BotPerfs,
    client: Arc<LichessClient>,
    active_game: Arc<Mutex<ActiveGamesState>>,
    mm_state: Arc<Mutex<MatchmakerState>>,
) {
    if !cfg.auto_challenge_bots {
        return;
    }

    let valid_tcs: Vec<(u64, u64)> = cfg
        .auto_challenge_time_controls
        .iter()
        .filter_map(|s| parse_tc_pair(s))
        .collect();
    let tcs = if valid_tcs.is_empty() {
        vec![(180, 2)]
    } else {
        valid_tcs
    };

    thread::spawn(move || {
        let mut our_perfs = initial_perfs;
        let mut rate_limit_until: Option<Instant> = None;

        loop {
            thread::sleep(Duration::from_secs(5));
            let now = Instant::now();

            if rate_limit_until.is_some_and(|until| now < until) {
                continue;
            }

            if active_game.lock().unwrap().is_any_active() {
                if let Ok(mut st) = mm_state.lock() {
                    st.last_idle_since = now;
                }
                continue;
            }

            let mut stale_to_cancel: Option<(String, String)> = None;
            let should_probe = {
                let mut st = mm_state.lock().unwrap();
                if let Some((ref cid, ref target, sent_at)) = st.pending_outgoing {
                    if sent_at.elapsed() >= Duration::from_secs(25) {
                        stale_to_cancel = Some((cid.clone(), target.clone()));
                        st.pending_outgoing = None;
                    }
                }

                st.pending_outgoing.is_none()
                    && st.last_idle_since.elapsed()
                        >= Duration::from_secs(cfg.auto_challenge_idle_sec)
                    && st.last_challenge_at.is_none_or(|t| {
                        t.elapsed() >= Duration::from_secs(cfg.auto_challenge_interval_sec)
                    })
            };

            if let Some((cid, target)) = stale_to_cancel {
                println!(
                    "[MATCHMAKER] No response from {target} after 25s; cancelling challenge {cid}."
                );
                let _ = client.cancel_challenge(&cid);
                continue;
            }

            if !should_probe {
                continue;
            }

            // Refresh our live rating occasionally so range tracks our real Elo
            if let Ok(acc) = client.get_account() {
                our_perfs = acc.perfs;
            }

            let (clock_sec, inc_sec, pick_cursor, blocked_snap, cooldown_snap) = {
                let mut st = mm_state.lock().unwrap();
                st.cooldowns.retain(|_, &mut until| now < until);
                let (c, i) = tcs[st.tc_cursor % tcs.len()];
                st.tc_cursor = st.tc_cursor.wrapping_add(1);
                let pc = st.pick_cursor;
                st.pick_cursor = st.pick_cursor.wrapping_add(1);
                (c, i, pc, st.blocked_session.clone(), st.cooldowns.clone())
            };

            if active_game.lock().unwrap().is_any_active() {
                continue;
            }

            let our_rating = our_perfs
                .rating_for_clock(clock_sec, inc_sec)
                .unwrap_or(2600);

            let bots = match client.fetch_online_bots(150) {
                Ok(list) => list,
                Err(e) => {
                    eprintln!("[MATCHMAKER] Could not fetch /api/bot/online: {e}");
                    if let Ok(mut st) = mm_state.lock() {
                        st.last_challenge_at = Some(now);
                    }
                    continue;
                }
            };

            let Some((target, target_rating)) = select_online_bot_candidate(
                &bots,
                &bot_id,
                our_rating,
                cfg.auto_challenge_rating_range,
                cfg.max_rating_diff,
                clock_sec,
                inc_sec,
                &blocked_snap,
                &cooldown_snap,
                now,
                pick_cursor,
            ) else {
                println!(
                    "[MATCHMAKER] No eligible online bot found near {our_rating} Elo; retrying later."
                );
                if let Ok(mut st) = mm_state.lock() {
                    st.last_challenge_at = Some(now);
                }
                continue;
            };

            if active_game.lock().unwrap().is_any_active() {
                continue;
            }

            let rated_label = if cfg.auto_challenge_rated {
                "rated"
            } else {
                "casual"
            };
            let tc_label = if clock_sec % 60 == 0 {
                format!("{}+{inc_sec}", clock_sec / 60)
            } else {
                format!("{clock_sec}s+{inc_sec}s")
            };
            let diff = target_rating as i64 - our_rating as i64;
            println!(
                "[MATCHMAKER] Challenging BOT {} ({target_rating}, vs our {our_rating}, diff {diff:+}) ({rated_label} standard {tc_label})...",
                target.username
            );
            append_engine_log(
                &cfg,
                &format!(
                    "[MATCHMAKER] Challenging BOT {} ({target_rating}, vs our {our_rating}, diff {diff:+}) ({rated_label} standard {tc_label})",
                    target.username
                ),
            );

            match client.create_challenge(
                &target.username,
                clock_sec,
                inc_sec,
                cfg.auto_challenge_rated,
            ) {
                Ok(cid_opt) => {
                    let mut st = mm_state.lock().unwrap();
                    st.last_challenge_at = Some(now);
                    st.cooldowns.insert(
                        target.id.to_ascii_lowercase(),
                        now + Duration::from_secs(1200),
                    );
                    if let Some(cid) = cid_opt {
                        st.pending_outgoing = Some((cid, target.username.clone(), now));
                    }
                }
                Err(e) => {
                    eprintln!("[MATCHMAKER] Challenge to {} failed: {e}", target.username);
                    let mut st = mm_state.lock().unwrap();
                    st.last_challenge_at = Some(now);
                    if e.contains("HTTP 429") {
                        rate_limit_until = Some(now + Duration::from_secs(120));
                    } else {
                        st.cooldowns.insert(
                            target.id.to_ascii_lowercase(),
                            now + Duration::from_secs(1800),
                        );
                    }
                }
            }
        }
    });
}

// =============================================================================
// Unit Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_challenge(
        variant: &str,
        tc_type: &str,
        limit: u64,
        inc: u64,
        speed: &str,
        rated: bool,
        is_bot: bool,
    ) -> ChallengeInfo {
        ChallengeInfo {
            id: "chal123".to_string(),
            rated,
            speed: speed.to_string(),
            variant: VariantInfo {
                key: variant.to_string(),
            },
            challenger: PlayerSummary {
                id: Some("opp".to_string()),
                name: Some("Opponent".to_string()),
                title: is_bot.then(|| "BOT".to_string()),
                rating: Some(2600),
                provisional: false,
            },
            dest_user: None,
            time_control: TimeControlInfo {
                tc_type: tc_type.to_string(),
                limit: Some(limit),
                increment: Some(inc),
                show: None,
            },
            decline_reason_key: None,
            decline_reason: None,
        }
    }

    #[test]
    fn default_config_matches_v018_lichess_spec() {
        let cfg = BotConfig::default();
        assert!(cfg.human_mode);
        assert_eq!(cfg.style, "Practical");
        assert_eq!(cfg.time_pressure, 0);
        assert_eq!(cfg.threads, 4);
        assert_eq!(cfg.hash_mb, 256);
        assert_eq!(cfg.move_overhead_ms, 150);
        assert!(cfg.ponder);
        assert!(cfg.greeting);
        assert!(!cfg.allow_resign);
        assert!(cfg.allow_resign_vs_bots);
        assert_eq!(cfg.abort_unstarted_sec, 45);
        assert_eq!(cfg.draw_accept_min_move, 20);
        assert_eq!(cfg.draw_accept_max_cp, 0);
    }

    #[test]
    fn challenge_filter_enforces_standard_and_1plus0_floor() {
        let cfg = BotConfig::default();

        // 1+0 Bullet (both human & BOT, rated & casual) -> ACCEPTED
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 60, 0, "bullet", true, false),
                false
            ),
            Ok(())
        );
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 60, 0, "bullet", false, true),
                false
            ),
            Ok(())
        );

        // 45s+1s (estimated 85s >= 60s) -> ACCEPTED
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 45, 1, "bullet", true, false),
                false
            ),
            Ok(())
        );

        // 30s+0 Hyperbullet & 15s+0 Ultrabullet & 0+1 -> DECLINED ("tooFast")
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 30, 0, "bullet", true, false),
                false
            ),
            Err("tooFast")
        );
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 15, 0, "ultraBullet", true, false),
                false
            ),
            Err("tooFast")
        );
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 0, 1, "bullet", true, false),
                false
            ),
            Err("tooFast")
        );

        // Non-standard variant -> DECLINED ("standard")
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("chess960", "clock", 180, 2, "blitz", true, false),
                false
            ),
            Err("standard")
        );

        // Correspondence -> DECLINED ("timeControl")
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge(
                    "standard",
                    "correspondence",
                    0,
                    0,
                    "correspondence",
                    false,
                    false
                ),
                false
            ),
            Err("timeControl")
        );

        // Busy in active game -> DECLINED ("later")
        assert_eq!(
            evaluate_challenge(
                &cfg,
                &sample_challenge("standard", "clock", 180, 2, "blitz", true, false),
                true
            ),
            Err("later")
        );
    }

    #[test]
    fn challenge_filter_respects_max_challenger_rating() {
        let cfg = BotConfig {
            max_challenger_rating: 2750,
            ..Default::default()
        };

        let mut ch = sample_challenge("standard", "clock", 180, 2, "blitz", true, true);
        ch.challenger.rating = Some(2750);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Ok(()));

        ch.challenger.rating = Some(2950);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Err("generic"));
    }

    #[test]
    fn challenge_filter_scales_dynamically_with_dest_user_rating() {
        let cfg = BotConfig {
            max_rating_diff: 250,
            ..Default::default()
        };

        let mut ch = sample_challenge("standard", "clock", 180, 2, "blitz", true, true);
        ch.dest_user = Some(PlayerSummary {
            id: Some("shamatabot".to_string()),
            name: Some("ShamataBot".to_string()),
            title: Some("BOT".to_string()),
            rating: Some(2476),
            provisional: false,
        });
        ch.challenger.rating = Some(2726);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Ok(()));

        ch.challenger.rating = Some(2750);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Err("generic"));

        // Symmetric lower-bound filter applies to BOTs...
        ch.challenger.rating = Some(2226);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Ok(()));
        ch.challenger.rating = Some(2200);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Err("generic"));

        // ...but humans below the band are still accepted for HumanGM sparring
        let mut human_ch = sample_challenge("standard", "clock", 180, 2, "blitz", true, false);
        human_ch.dest_user = ch.dest_user.clone();
        human_ch.challenger.rating = Some(1800);
        assert_eq!(evaluate_challenge(&cfg, &human_ch, false), Ok(()));

        // When ShamataBot climbs to 2650, the dynamic band moves with it
        ch.dest_user.as_mut().unwrap().rating = Some(2650);
        ch.challenger.rating = Some(2750);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Ok(()));
        ch.challenger.rating = Some(2400);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Ok(()));
        ch.challenger.rating = Some(2200);
        assert_eq!(evaluate_challenge(&cfg, &ch, false), Err("generic"));
    }

    #[test]
    fn gm_etiquette_draw_offer_rule() {
        let cfg = BotConfig::default();
        assert!(!should_accept_draw_offer(&cfg, 19, -50)); // Too early (< move 20)
        assert!(!should_accept_draw_offer(&cfg, 25, 12)); // Better (+12 cp > 0)
        assert!(should_accept_draw_offer(&cfg, 20, 0)); // Equal at move 20
        assert!(should_accept_draw_offer(&cfg, 34, -45)); // Slightly worse at move 34
    }

    #[test]
    fn cloud_tablebase_selects_optimal_and_avoids_winning_repetition() {
        // K+Q vs K endgame: White Kc6, Qd5 vs Black Ka8
        let mut board = Board::from_fen("k7/8/2K5/3Q4/8/8/8/8 w - - 4 40").unwrap();
        // Simulate that playing Qd5-d6 (`d5d6`) would land on a hash already seen in `board.history`!
        let d5d6 = board.parse_uci_move("d5d6").unwrap();
        let undo = board.make_move(d5d6).unwrap();
        let repeated_hash = board.hash;
        board.unmake_move(d5d6, undo);
        board.history.push(repeated_hash);

        let payload: CloudTbResponse = serde_json::from_str(
            r#"{
                "category": "win",
                "wdl": 2,
                "dtz": 3,
                "moves": [
                    { "uci": "d5d6", "category": "loss", "wdl": -2, "dtz": -4, "zeroing": false, "checkmate": false },
                    { "uci": "d5a5", "category": "loss", "wdl": -2, "dtz": -2, "zeroing": false, "checkmate": false }
                ]
            }"#,
        )
        .unwrap();

        let (mv, score, _) = select_cloud_tb_move(&mut board, &payload).expect("non-repeating win");
        assert_eq!(mv.to_uci(), "d5a5");
        assert!(score > 19_000);
    }

    #[test]
    fn toml_overlay_and_budget_cap_auto_tp_at_35() {
        let mut base: toml::Value = toml::from_str(include_str!("../../lichess.toml")).unwrap();
        let overlay: toml::Value = toml::from_str("token = \"lip_test_override_123\"").unwrap();
        merge_toml_values(&mut base, overlay);
        let mut cfg: BotConfig = base.try_into().unwrap();
        cfg.sanitize();
        assert_eq!(cfg.token, "lip_test_override_123");
        assert!(cfg.human_mode);
        assert!(cfg.auto_mode_by_opponent);
        assert_eq!(cfg.style, "Balanced");

        let budget = compute_move_budget(8_000, Some(30_000), 0, cfg.move_overhead_ms, None, 20);
        assert!(budget.auto_tp >= 85);

        // In Objective mode (`human_mode = false`, e.g. against a BOT), HumanGM must stay inactive
        cfg.human_mode = false;
        cfg.style = "Practical".to_string();
        let (obj_hcfg, _) = prepare_search_config(&cfg, budget, None, None);
        assert!(!obj_hcfg.is_active());

        // Under 10s bullet scramble on full GM strength with HumanMode active, `auto_tp` is 85..100 raw,
        // but `prepare_search_config` caps `human_cfg.time_pressure` at 35% so search isn't blunted!
        cfg.human_mode = true;
        let (hcfg, _) = prepare_search_config(&cfg, budget, None, None);
        assert!(hcfg.is_active());
        assert_eq!(hcfg.time_pressure, 35);
    }

    #[test]
    fn ponder_session_handles_hit_and_miss_cleanly() {
        let cfg = BotConfig {
            own_book: false,
            threads: 1,
            hash_mb: 16,
            ..Default::default()
        };

        let tt = Arc::new(TranspositionTable::new(cfg.hash_mb));
        let pool = Arc::new(Mutex::new(SearchPool::new(cfg.threads)));
        let tb: Option<Arc<SyzygyTablebase>> = None;

        // Complex out-of-book middlegame position
        let board =
            Board::from_fen("r1bq1rk1/pp2ppbp/2np1np1/8/3NP3/2N1BP2/PPPQ2PP/R3KB1R b KQ - 3 8")
                .unwrap();
        let opp_move = {
            let mut tmp = board.clone();
            tmp.parse_uci_move("c6d4").unwrap()
        };

        // 1. Test PonderMiss cancellation
        let mut ps_miss = spawn_ponder_session(
            &cfg, &board, opp_move, 16, 15_000, 15_000, 0, &tt, &pool, &tb,
        )
        .expect("should spawn ponder session");
        thread::sleep(Duration::from_millis(25));
        ps_miss.cancel_and_join();

        // 2. Test PonderHit seamless transition -> valid legal reply
        let mut ps_hit =
            spawn_ponder_session(&cfg, &board, opp_move, 16, 3_000, 3_000, 0, &tt, &pool, &tb)
                .expect("should spawn second ponder session");
        thread::sleep(Duration::from_millis(25));
        ps_hit.ponder_flag.store(false, Ordering::Relaxed);
        let (res, chosen, dec) = ps_hit.handle.take().unwrap().join().unwrap();
        assert!(res.depth >= 1);
        assert!(chosen != Move::NONE);
        assert!(dec.is_some());
    }

    #[test]
    fn lichess_ndjson_event_and_game_stream_deserialization() {
        // Real Lichess `gameStart` event includes BOTH `gameId` AND `id` in `game`
        let game_start_json = r#"{"type":"gameStart","game":{"fullId":"j08JRM9hxxxx","gameId":"j08JRM9h","fen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","color":"black","lastMove":"","source":"friend","status":{"id":20,"name":"started"},"variant":{"key":"standard","name":"Standard"},"speed":"blitz","perf":"blitz","rated":false,"hasMoved":false,"opponent":{"id":"inectha","username":"Inectha","rating":1500},"isMyTurn":false,"secondsLeft":180,"id":"j08JRM9h","compat":{"bot":true,"board":true}}}"#;
        let ev: StreamEvent = serde_json::from_str(game_start_json).expect("gameStart must parse");
        assert_eq!(ev.event_type, "gameStart");
        assert_eq!(ev.game.unwrap().resolved_id(), "j08JRM9h");

        // Real Lichess `gameFull`, `gameState`, `chatLine`, and `opponentGone` payloads
        let game_full_json = r#"{"id":"j08JRM9h","variant":{"key":"standard","name":"Standard","short":"Std"},"clock":{"initial":180000,"increment":2000},"speed":"blitz","perf":{"name":"Blitz"},"rated":false,"createdAt":1700000000000,"white":{"id":"inectha","name":"Inectha","title":null,"rating":1500,"provisional":true},"black":{"id":"shamatabot","name":"ShamataBot","title":"BOT","rating":3000,"provisional":true},"initialFen":"startpos","type":"gameFull","state":{"type":"gameState","moves":"g1f3","wtime":180000,"btime":180000,"winc":2000,"binc":2000,"status":"started"}}"#;
        let gf: GameStreamLine = serde_json::from_str(game_full_json).expect("gameFull must parse");
        assert_eq!(gf.line_type, "gameFull");
        assert_eq!(gf.state.unwrap().moves, "g1f3");

        let chat_json =
            r#"{"type":"chatLine","room":"player","username":"ShamataBot","text":"Hello!"}"#;
        let cl: GameStreamLine = serde_json::from_str(chat_json).expect("chatLine must parse");
        assert_eq!(cl.line_type, "chatLine");
    }

    #[test]
    fn auto_matchmaker_filters_bios_cooldowns_and_selects_closest_rating() {
        assert_eq!(parse_tc_pair("180+2"), Some((180, 2)));
        assert_eq!(parse_tc_pair("300+3"), Some((300, 3)));
        assert_eq!(parse_tc_pair("3+2"), Some((180, 2)));
        assert_eq!(parse_tc_pair("0+1"), None);

        assert!(bio_rejects_bots("maia1", None));
        assert!(bio_rejects_bots(
            "pseudo0",
            Some("Strong engine. Humans only, no bots please.")
        ));
        assert!(!bio_rejects_bots(
            "KirinChessBot",
            Some("Accepts bots and humans 1+0 to 15+10")
        ));

        let bots: Vec<OnlineBotEntry> = vec![
            serde_json::from_str(r#"{"id":"shamatabot","username":"ShamataBot","perfs":{"blitz":{"rating":2600}}}"#).unwrap(),
            serde_json::from_str(r#"{"id":"pseudo0","username":"pseudo0","perfs":{"blitz":{"rating":2590}},"profile":{"bio":"Humans only"}}"#).unwrap(),
            serde_json::from_str(r#"{"id":"kirin","username":"KirinChessBot","perfs":{"blitz":{"rating":2540}},"profile":{"bio":"Accepts all"}}"#).unwrap(),
            serde_json::from_str(r#"{"id":"stardust","username":"StardustEngine","perfs":{"blitz":{"rating":2750}}}"#).unwrap(),
        ];

        let blocked = HashSet::new();
        let cooldowns = HashMap::new();
        let now = Instant::now();
        let (picked, r) = select_online_bot_candidate(
            &bots,
            "shamatabot",
            2600,
            200,
            0,
            180,
            2,
            &blocked,
            &cooldowns,
            now,
            0,
        )
        .expect("must pick eligible bot");
        assert_eq!(picked.username, "KirinChessBot");
        assert_eq!(r, 2540);

        // When our rating climbs to 2850, candidate selection shifts upward dynamically
        let (shifted, sr) = select_online_bot_candidate(
            &bots,
            "shamatabot",
            2850,
            200,
            0,
            180,
            2,
            &blocked,
            &cooldowns,
            now,
            0,
        )
        .expect("must shift target band upward");
        assert_eq!(shifted.username, "StardustEngine");
        assert_eq!(sr, 2750);

        // Progressive widening allows +/-400 (capped at 450) when max_rating_diff = 0,
        // while hard-rejecting extreme >450 mismatches.
        let far_bots: Vec<OnlineBotEntry> = vec![
            serde_json::from_str(
                r#"{"id":"mid","username":"MidBot","perfs":{"blitz":{"rating":2960}}}"#,
            )
            .unwrap(),
            serde_json::from_str(
                r#"{"id":"huge","username":"HugeBot","perfs":{"blitz":{"rating":3060}}}"#,
            )
            .unwrap(),
        ];
        let (fallback, fr) = select_online_bot_candidate(
            &far_bots,
            "shamatabot",
            2600,
            200,
            0,
            180,
            2,
            &blocked,
            &cooldowns,
            now,
            0,
        )
        .expect("must fall back to step3 within 450");
        assert_eq!(fallback.username, "MidBot");
        assert_eq!(fr, 2960);

        // When max_rating_diff is active (e.g. 250), outgoing auto-challenges MUST NOT widen past it
        assert!(select_online_bot_candidate(
            &far_bots,
            "shamatabot",
            2600,
            200,
            250,
            180,
            2,
            &blocked,
            &cooldowns,
            now,
            0,
        )
        .is_none());

        let too_far: Vec<OnlineBotEntry> = vec![serde_json::from_str(
            r#"{"id":"huge","username":"HugeBot","perfs":{"blitz":{"rating":3060}}}"#,
        )
        .unwrap()];
        assert!(select_online_bot_candidate(
            &too_far,
            "shamatabot",
            2600,
            200,
            0,
            180,
            2,
            &blocked,
            &cooldowns,
            now,
            0,
        )
        .is_none());
    }

    #[test]
    fn resolve_for_opponent_switches_between_human_mode_and_objective() {
        let cfg = BotConfig {
            auto_mode_by_opponent: true,
            human_mode: false,
            style: "Practical".to_string(),
            limit_strength: true,
            human_pacing: true,
            adapt_elo_to_human: "always".to_string(),
            human_elo_offset: -250,
            unrated_human_elo: 1500,
            time_pressure: 25,
            ..Default::default()
        };

        // Casual human (1650) -> adaptive sparring (1400), book & cloud TB disabled
        let vs_casual = cfg.resolve_for_opponent(false, false, Some(1650), false);
        assert!(vs_casual.human_mode);
        assert_eq!(vs_casual.style, "Practical");
        assert!(vs_casual.limit_strength);
        assert_eq!(vs_casual.elo, 1400);
        assert!(!vs_casual.own_book);
        assert!(!vs_casual.cloud_tablebase);
        assert!(vs_casual.human_pacing);
        assert_eq!(vs_casual.time_pressure, 25);

        // Casual provisional human -> unrated fallback (1500)
        let vs_prov = cfg.resolve_for_opponent(false, false, Some(2100), true);
        assert!(vs_prov.limit_strength);
        assert_eq!(vs_prov.elo, 1500);
        assert!(!vs_prov.own_book);

        // Casual GM human (2800 -> 2550 >= 2450) -> keeps own_book
        let vs_gm = cfg.resolve_for_opponent(false, false, Some(2800), false);
        assert!(vs_gm.limit_strength);
        assert_eq!(vs_gm.elo, 2550);
        assert!(vs_gm.own_book);

        // HARD RATED GUARD: even with limit_strength=true and adapt_elo_to_human="always",
        // Rated games MUST NEVER downgrade strength or enable HumanPacing!
        let vs_rated_human = cfg.resolve_for_opponent(false, true, Some(1200), false);
        assert!(vs_rated_human.human_mode);
        assert!(!vs_rated_human.limit_strength);
        assert!(!vs_rated_human.human_pacing);

        let vs_bot = cfg.resolve_for_opponent(true, true, Some(2600), false);
        assert!(!vs_bot.human_mode);
        assert_eq!(vs_bot.style, "Balanced");
        assert!(!vs_bot.limit_strength);
        assert!(!vs_bot.human_pacing);
        assert_eq!(vs_bot.time_pressure, 0);
        assert_eq!(vs_bot.sparring_focus, "Normal");
    }

    #[test]
    fn multi_slot_casual_and_lockfile_collision_guard() {
        let cfg = BotConfig {
            max_concurrent_casual_games: 2,
            ..Default::default()
        };
        let mut slots = ActiveGamesState::default();
        assert!(slots.can_accept_challenge(&cfg, true, false, 0));
        assert!(slots.can_accept_challenge(&cfg, false, false, 0));
        // Pending Rated accept blocks ALL incoming challenges (both Rated and Casual!)
        assert!(!slots.can_accept_challenge(&cfg, false, true, 0));
        assert!(!slots.can_accept_challenge(&cfg, true, true, 0));

        slots.casual_games.insert("c1".to_string());
        assert!(!slots.can_accept_challenge(&cfg, true, false, 0)); // Rated blocked while casual active
        assert!(slots.can_accept_challenge(&cfg, false, false, 0)); // 2nd casual allowed
        assert!(!slots.can_accept_challenge(&cfg, false, false, 1)); // pending takes 2nd slot

        slots.casual_games.insert("c2".to_string());
        assert!(!slots.can_accept_challenge(&cfg, false, false, 0)); // full

        slots.casual_games.clear();
        slots.rated_game = Some("r1".to_string());
        assert!(!slots.can_accept_challenge(&cfg, true, false, 0));
        assert!(!slots.can_accept_challenge(&cfg, false, false, 0));

        let lock_path = env::temp_dir().join(format!(
            "shamata_lichess_lock_test_{}.lock",
            std::process::id()
        ));
        let _ = fs::remove_file(&lock_path);
        let first = BotInstanceLock::acquire(&lock_path).expect("first lock succeeds");
        assert!(BotInstanceLock::acquire(&lock_path).is_err());
        drop(first);
        let second = BotInstanceLock::acquire(&lock_path).expect("re-acquire after drop");
        drop(second);
        let _ = fs::remove_file(&lock_path);
    }

    #[test]
    fn bot_config_sanitize_explicit_missing_path_and_cloud_tb_all_repeat_fallback() {
        // 1. Extreme BotConfig fields clamp cleanly
        let mut cfg = BotConfig {
            threads: 0,
            hash_mb: 99_999,
            move_overhead_ms: 1,
            time_pressure: 255,
            elo: 4000,
            cloud_tablebase_max_pieces: 12,
            cloud_tablebase_timeout_ms: 5,
            auto_challenge_time_controls: Vec::new(),
            lichess_url: "https://lichess.org///".to_string(),
            token: "  tok_123  ".to_string(),
            ..Default::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.threads, 1);
        assert_eq!(cfg.hash_mb, 4096);
        assert_eq!(cfg.move_overhead_ms, 20);
        assert_eq!(cfg.time_pressure, 100);
        assert_eq!(cfg.elo, 3000);
        assert_eq!(cfg.cloud_tablebase_max_pieces, 7);
        assert_eq!(cfg.cloud_tablebase_timeout_ms, 150);
        assert_eq!(cfg.auto_challenge_time_controls, vec!["180+2".to_string()]);
        assert_eq!(cfg.lichess_url, "https://lichess.org");
        assert_eq!(cfg.token, "tok_123");

        // 2. Explicit nonexistent config file fails cleanly instead of panicking
        let missing = Path::new("nonexistent_lichess_test_config_xyz.toml");
        assert!(load_bot_config(Some(missing)).is_err());

        // 3. Cloud TB returns None when moves list is empty or when all winning TB moves repeat history
        let mut board = Board::from_fen("k7/8/2K5/3Q4/8/8/8/8 w - - 4 40").unwrap();
        let d5d6 = board.parse_uci_move("d5d6").unwrap();
        let u = board.make_move(d5d6).unwrap();
        let rep_hash = board.hash;
        board.unmake_move(d5d6, u);
        board.history.push(rep_hash);

        let empty_payload: CloudTbResponse =
            serde_json::from_str(r#"{"category":"win","wdl":2,"dtz":3,"moves":[]}"#).unwrap();
        assert!(select_cloud_tb_move(&mut board, &empty_payload).is_none());

        let all_repeat_payload: CloudTbResponse = serde_json::from_str(
            r#"{
                "category": "win",
                "wdl": 2,
                "dtz": 3,
                "moves": [
                    { "uci": "invalid_uci", "category": "loss", "wdl": -2, "dtz": -4, "zeroing": false, "checkmate": false },
                    { "uci": "d5d6", "category": "loss", "wdl": -2, "dtz": -4, "zeroing": false, "checkmate": false }
                ]
            }"#,
        )
        .unwrap();
        assert!(select_cloud_tb_move(&mut board, &all_repeat_payload).is_none());
    }

    #[test]
    fn game_full_deserializes_clock_and_speed_and_filters_casual_bots() {
        let payload = r#"{
            "type": "gameFull",
            "id": "abc12345",
            "rated": true,
            "speed": "blitz",
            "clock": { "initial": 180000, "increment": 2000 },
            "white": { "id": "shamatabot", "name": "ShamataBot", "title": "BOT", "rating": 2490 },
            "black": { "id": "oppbot", "name": "OppBot", "title": "BOT", "rating": 2500 },
            "state": { "type": "gameState", "moves": "", "wtime": 180000, "btime": 180000, "winc": 2000, "binc": 2000, "status": "started" }
        }"#;
        let parsed: GameStreamLine = serde_json::from_str(payload).expect("gameFull must parse");
        assert_eq!(parsed.speed.as_deref(), Some("blitz"));
        let clk = parsed.clock.expect("clock present");
        assert_eq!(clk.initial, 180_000);
        assert_eq!(clk.increment, 2_000);

        let cfg = BotConfig {
            accept_casual: true,
            accept_casual_bots: false,
            min_initial_sec: 180,
            min_estimated_sec: 180,
            ..BotConfig::default()
        };
        let make_ch = |is_bot: bool, rated: bool, initial: u64, inc: u64| ChallengeInfo {
            id: "c1".to_string(),
            rated,
            speed: "blitz".to_string(),
            variant: VariantInfo {
                key: "standard".to_string(),
            },
            time_control: TimeControlInfo {
                tc_type: "clock".to_string(),
                limit: Some(initial),
                increment: Some(inc),
                show: None,
            },
            challenger: PlayerSummary {
                id: Some("u1".to_string()),
                name: Some("U1".to_string()),
                title: is_bot.then(|| "BOT".to_string()),
                rating: Some(2400),
                provisional: false,
            },
            dest_user: Some(PlayerSummary {
                id: Some("shamatabot".to_string()),
                name: Some("ShamataBot".to_string()),
                title: Some("BOT".to_string()),
                rating: Some(2490),
                provisional: false,
            }),
            decline_reason_key: None,
            decline_reason: None,
        };

        // Casual BOT declined, rated BOT accepted, casual human accepted, 1+0 bullet declined
        assert!(evaluate_challenge(&cfg, &make_ch(true, false, 180, 2), false).is_err());
        assert!(evaluate_challenge(&cfg, &make_ch(true, true, 180, 2), false).is_ok());
        assert!(evaluate_challenge(&cfg, &make_ch(false, false, 180, 2), false).is_ok());
        assert!(evaluate_challenge(&cfg, &make_ch(true, true, 60, 0), false).is_err());
    }

    #[test]
    fn chess960_game_stream_and_reconstruct_board_kxr() {
        init_attacks();
        let payload = r#"{
            "type": "gameFull",
            "id": "frc960ab",
            "variant": { "key": "chess960", "name": "Chess960" },
            "initialFen": "4k3/8/8/8/8/8/8/2RK4 w C - 0 1",
            "rated": false,
            "white": { "id": "shamatabot", "name": "ShamataBot", "title": "BOT", "rating": 2490 },
            "black": { "id": "opp", "name": "Opp", "rating": 1800 },
            "state": { "type": "gameState", "moves": "d1c1", "wtime": 180000, "btime": 180000, "winc": 2000, "binc": 2000, "status": "started" }
        }"#;
        let parsed: GameStreamLine = serde_json::from_str(payload).expect("frc gameFull parses");
        let is_frc = parsed.variant.key.eq_ignore_ascii_case("chess960");
        assert!(is_frc);

        let initial_fen = parsed.initial_fen.as_deref().unwrap();
        let (mut pre, _) = reconstruct_board(initial_fen, "", is_frc).unwrap();
        let castle_mv = pre.parse_uci_move("d1c1").expect("d1c1 castle parses");
        assert!(castle_mv.is_castle());
        assert_eq!(pre.move_to_uci(castle_mv), "d1c1");

        let (post, plies) = reconstruct_board(initial_fen, "d1c1", is_frc).unwrap();
        assert_eq!(plies, 1);
        assert!(post.chess960);
        assert_eq!(
            post.mailbox[2],
            Some((Color::White, shamata::types::Piece::King))
        );
        assert_eq!(
            post.mailbox[3],
            Some((Color::White, shamata::types::Piece::Rook))
        );
    }

    #[test]
    fn allow_resign_vs_bots_is_tb_safe_and_never_resigns_humans() {
        let cfg = BotConfig::default();
        assert!(!cfg.allow_resign);
        assert!(cfg.allow_resign_vs_bots);

        // Human opponent: never resigns when allow_resign = false
        assert_eq!(update_resign_streak(&cfg, false, 30, 14, -950, 2), None);
        // BOT before move 25: never resigns
        assert_eq!(update_resign_streak(&cfg, true, 24, 14, -950, 2), None);
        // BOT in <= 7-piece TB endgame without proven mate: waits for TB/mate
        assert_eq!(update_resign_streak(&cfg, true, 30, 7, -950, 2), None);
        // BOT in <= 7-piece TB endgame WITH proven forced mate: allowed to resign cleanly
        assert_eq!(update_resign_streak(&cfg, true, 30, 5, -28_500, 2), Some(3));
        // BOT on move 25+, >7 pieces, -950 cp x3: triggers resign on 3rd consecutive move
        assert_eq!(update_resign_streak(&cfg, true, 25, 14, -950, 0), Some(1));
        assert_eq!(update_resign_streak(&cfg, true, 26, 14, -950, 1), Some(2));
        assert_eq!(update_resign_streak(&cfg, true, 27, 14, -950, 2), Some(3));
        // Recovery resets streak
        assert_eq!(update_resign_streak(&cfg, true, 28, 14, -400, 2), None);
    }
}
