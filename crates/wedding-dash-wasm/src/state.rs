//! Application state: save data (localStorage), i18n, screen machine.

use crate::assets::Assets;
use crate::audio::AudioEngine;
use crate::data::LevelsFile;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlInputElement, Window};

pub const W: f64 = 800.0;
pub const H: f64 = 600.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}
impl Lang {
    pub fn code(&self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
        }
    }
}

pub struct I18n {
    en: HashMap<String, String>,
    fr: HashMap<String, String>,
    pub lang: Lang,
}
impl I18n {
    pub fn new(fr_preferred: bool) -> Self {
        let en: HashMap<String, String> = serde_json::from_str(crate::data::STRINGS_EN_JSON).unwrap_or_default();
        let fr: HashMap<String, String> = serde_json::from_str(crate::data::STRINGS_FR_JSON).unwrap_or_default();
        I18n { en, fr, lang: if fr_preferred { Lang::Fr } else { Lang::En } }
    }
    pub fn t(&self, key: &str) -> String {
        let primary = match self.lang {
            Lang::Fr => self.fr.get(key),
            Lang::En => self.en.get(key),
        };
        if let Some(v) = primary {
            return v.clone();
        }
        self.en.get(key).cloned().unwrap_or_else(|| key.to_string())
    }
    ///%d / %%d placeholders (original strings use printf style)
    pub fn t_fmt(&self, key: &str, value: i64) -> String {
        self.t(key).replace("%%d", &value.to_string()).replace("%d", &value.to_string())
    }
    /// %1% %2% placeholders
    pub fn t_args(&self, key: &str, args: &[&str]) -> String {
        let mut s = self.t(key);
        for (i, a) in args.iter().enumerate() {
            s = s.replace(&format!("%{}%", i + 1), a);
        }
        s
    }
}

// `serde(default)`: a save written by an older build (missing fields) must
// still load instead of being silently replaced by an empty save.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Player {
    pub name: String,
    /// venue -> level -> best score
    pub completed: BTreeMap<String, BTreeMap<String, i64>>,
    pub lifetime_earned: i64,
    pub spent: i64,
    pub upgrades: Vec<i64>,
    /// Endless Reception upgrades ("arcadeUpgradeFlag"): a list separate
    /// from the career one, one free pick per goal reached
    pub arcade_upgrades: Vec<i64>,
    pub seen_intro_comic: bool,
    pub rules_seen: Vec<String>,
}
impl Player {
    pub fn new(name: String) -> Self {
        Player { name, ..Default::default() }
    }
    pub fn balance(&self) -> i64 {
        self.lifetime_earned - self.spent
    }
    pub fn best(&self, venue: u32, level: u32) -> Option<i64> {
        self.completed.get(&venue.to_string()).and_then(|m| m.get(&level.to_string())).copied()
    }
    pub fn level_done(&self, venue: u32, level: u32) -> bool {
        self.best(venue, level).is_some()
    }
    pub fn venue_unlocked(&self, venue: u32) -> bool {
        venue <= 1 || self.level_done(venue - 1, 10)
    }
    pub fn level_unlocked(&self, venue: u32, level: u32) -> bool {
        if level <= 1 { self.venue_unlocked(venue) } else { self.level_done(venue, level - 1) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveData {
    pub lang: Option<String>,
    pub music_volume: f64,
    pub sfx_volume: f64,
    pub muted: bool,
    pub current_player: Option<String>,
    pub players: Vec<Player>,
    /// local endless high scores: (name, score, venue)
    pub arcade_scores: Vec<(String, i64, u32)>,
    pub cheatmode: bool,
}
impl Default for SaveData {
    fn default() -> Self {
        SaveData {
            lang: None,
            music_volume: 0.7,
            sfx_volume: 0.9,
            muted: false,
            current_player: None,
            players: Vec::new(),
            arcade_scores: Vec::new(),
            cheatmode: false,
        }
    }
}

pub enum Screen {
    Taken,
    Splash {
        t: f64,
    },
    MainMenu,
    ChoosePlayer {
        selected: Option<String>,
        confirm_delete: bool,
    },
    EnterName {
        after: EnterAfter,
        error: Option<String>,
    },
    Comic {
        page: usize,
        caption: usize,
        caption_t: f64,
        after: ComicAfter,
    },
    Metamap {
        venue: u32,
        selected: u32,
    },
    ArcadeSelect {
        selected: u32,
    },
    LevelIntro {
        venue: u32,
        level: u32,
        planning: bool,
        choices: [Option<usize>; 3],
        revealed: bool,
        tip: bool,
    },
    Shop {
        venue: u32,
        after: ShopAfter,
    },
    Game(Box<crate::game::Game>),
    Help {
        page: usize,
        back: HelpBack,
    },
    Credits {
        scroll: f64,
    },
    HighScores {
        tab_global: bool,
    },
    GameOver,
    Loading {
        until: f64,
        venue: u32,
        level: Option<u32>,
        arcade: bool,
        planning_correct: usize,
        choices: [Option<usize>; 3],
    },
    Goodbye,
}

#[derive(Clone, Copy)]
pub enum ComicAfter {
    StartCareer,
    ToVenue(u32),
    Ending,
}

#[derive(Clone)]
pub enum EnterAfter {
    Career,
    PlayerList,
    Rename(String),
}

#[derive(Clone, Copy)]
pub enum ShopAfter {
    /// shop shown after winning (venue, level): continue to level + 1
    ToLevel(u32, u32),
}

#[derive(Clone, Copy)]
pub enum HelpBack {
    MainMenu,
}

pub struct App {
    pub window: Window,
    pub canvas: HtmlCanvasElement,
    pub ctx: CanvasRenderingContext2d,
    pub assets: Assets,
    pub audio: AudioEngine,
    pub data: LevelsFile,
    pub i18n: I18n,
    pub save: SaveData,
    pub screen: Screen,
    /// css-px per logical px, and letterbox offset in css px
    pub scale: f64,
    pub dpr: f64,
    pub mouse: (f64, f64),
    pub mouse_down: bool,
    /// id of the pointer that is pressing (other pointers are ignored)
    pub active_pointer: Option<i32>,
    pub hover: (f64, f64),
    /// a touch was released: the hover ends with the current frame
    pub hover_ends: bool,
    /// pointer-down position this frame (logical coords)
    pub press: Option<(f64, f64)>,
    /// persistent pointer-down position (for button press-capture semantics)
    pub down_pos: Option<(f64, f64)>,
    /// pointer-up position this frame (logical coords)
    pub release: Option<(f64, f64)>,
    pub time_ms: f64,
    pub rng: u64,
    pub name_input: Option<HtmlInputElement>,
    pub options_open: bool,
    pub quit_confirm: bool,
    pub hiscore_page: usize,
    pub hiscore_venue: u32,
    pub hiscore_arcade: bool,
    pub started: bool,
    /// set by the bot API (cheatmode only): the frame loop stops advancing
    /// the level, which then only moves through `wd_advance`
    pub bot_frozen: bool,
    pub credits_text: Option<String>,
    /// time (app.time_ms) the planning reveal animation started, -1 idle
    pub planning_reveal_at: f64,
}

impl App {
    pub fn t(&self, key: &str) -> String {
        self.i18n.t(key)
    }
    pub fn t_fmt(&self, key: &str, value: i64) -> String {
        self.i18n.t_fmt(key, value)
    }
    pub fn t_args(&self, key: &str, args: &[&str]) -> String {
        self.i18n.t_args(key, args)
    }
    pub fn next_f64(&mut self) -> f64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn rand_range(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_f64() * ((hi - lo + 1) as f64)) as i64
    }
    pub fn rand_f64_range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next_f64() * (hi - lo).max(0.0)
    }
    pub fn chance(&mut self, percent: f64) -> bool {
        self.next_f64() * 100.0 < percent
    }

    pub fn player(&self) -> Option<&Player> {
        let name = self.save.current_player.as_ref()?;
        self.save.players.iter().find(|p| &p.name == name)
    }
    pub fn player_mut(&mut self) -> Option<&mut Player> {
        let name = self.save.current_player.clone()?;
        self.save.players.iter_mut().find(|p| p.name == name)
    }

    /// Test mode (?test=1 in the URL): an isolated save
    /// slot so a tester can unlock everything without touching the
    /// real progression. Seeded once (all levels done at expert score,
    /// all upgrades, cheat keys on), then persisted separately.
    pub fn test_mode(&self) -> bool {
        self.window.location().search().map(|s| s.contains("test=1")).unwrap_or(false)
    }
    fn save_key(&self) -> &'static str {
        if self.test_mode() { "wedding-dash-test-v1" } else { "wedding-dash-wasm-v1" }
    }
    fn test_seed(&self) -> SaveData {
        let mut completed: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i64>> =
            Default::default();
        let mut lifetime: i64 = 0;
        for l in &self.data.levels {
            if let Some(level) = l.level {
                let high = l.settings.f("highScore", 0.0) as i64;
                lifetime += high;
                completed.entry(l.venue.to_string()).or_default().insert(level.to_string(), high);
            }
        }
        let player = Player {
            name: "Test".to_string(),
            completed,
            lifetime_earned: lifetime,
            spent: 0,
            upgrades: (1..=32).collect(),
            arcade_upgrades: Vec::new(),
            seen_intro_comic: true,
            rules_seen: Vec::new(),
        };
        SaveData {
            current_player: Some("Test".to_string()),
            players: vec![player],
            cheatmode: true,
            ..Default::default()
        }
    }
    /// Export the current save as a portable code (base64url of the
    /// SaveData JSON) — copy it to another device/browser and use
    /// "Restaurer l'état" (or ?save=<code> in the URL) to restore.
    pub fn export_save_code(&self) -> String {
        let json = serde_json::to_string(&self.save).unwrap_or_default();
        b64url_encode(json.as_bytes())
    }
    /// Import a save code into the REAL save slot; returns true on success.
    pub fn import_save_code(&self, code: &str) -> bool {
        import_save_code(&self.window, code)
    }
    pub fn load_save(&self) -> SaveData {
        // ?save=<code> import (transfer from another device): decode
        // into the real slot, strip the parameter, continue with it.
        if let Ok(search) = self.window.location().search() {
            for part in search.trim_start_matches('?').split('&') {
                if let Some(code) = part.strip_prefix("save=")
                    && self.import_save_code(code)
                {
                    let clean = if self.test_mode() { "?test=1" } else { "" };
                    let loc = self.window.location();
                    let _ = loc.set_search(clean);
                    if let Some(storage) = self.window.local_storage().ok().flatten()
                        && let Ok(Some(s)) = storage.get_item("wedding-dash-wasm-v1")
                        && let Ok(d) = serde_json::from_str::<SaveData>(&s)
                    {
                        return d;
                    }
                }
            }
        }
        let key = self.save_key();
        if let Some(storage) = self.window.local_storage().ok().flatten() {
            if let Ok(Some(s)) = storage.get_item(key) {
                if let Ok(d) = serde_json::from_str::<SaveData>(&s) {
                    return d;
                }
                // Unreadable save: keep a copy before the next store_save()
                // overwrites it with a fresh profile list.
                let _ = storage.set_item(&format!("{key}-unreadable-backup"), &s);
            }
            if key == "wedding-dash-test-v1" {
                let seeded = self.test_seed();
                if let Ok(s) = serde_json::to_string(&seeded) {
                    let _ = storage.set_item(key, &s);
                }
                return seeded;
            }
        }
        SaveData::default()
    }
    pub fn store_save(&self) {
        if let Some(storage) = self.window.local_storage().ok().flatten()
            && let Ok(s) = serde_json::to_string(&self.save)
        {
            let _ = storage.set_item(self.save_key(), &s);
        }
    }
    pub fn apply_lang(&mut self, lang: Lang) {
        self.i18n.lang = lang;
        // keep <html lang> in step (screen readers, browser translation)
        if let Some(el) = self.window.document().and_then(|d| d.document_element()) {
            let _ = el.set_attribute("lang", lang.code());
        }
        self.save.lang = Some(lang.code().to_string());
        self.store_save();
    }
    pub fn apply_audio_settings(&mut self) {
        self.audio.music_volume = self.save.music_volume;
        self.audio.sfx_volume = self.save.sfx_volume;
        self.audio.muted = self.save.muted;
        self.audio.sync_gains();
    }
    pub fn sfx(&self, path: &str) {
        self.audio.play_sfx(&self.assets, path);
    }
    pub fn music(&self, path: &str) {
        self.audio.queue_music(&self.assets, path);
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// base64url encode (no padding)
pub fn b64url_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(B64[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(B64[n as usize & 63] as char);
        }
    }
    out
}

/// The save a code holds, if it is a valid one (with at least a player).
pub fn decode_save_code(code: &str) -> Option<SaveData> {
    let text = String::from_utf8(b64url_decode(code.trim())?).ok()?;
    let data = serde_json::from_str::<SaveData>(&text).ok()?;
    (!data.players.is_empty()).then_some(data)
}

/// Write the save of a code into the REAL save slot; true on success.
pub fn import_save_code(window: &web_sys::Window, code: &str) -> bool {
    let Some(data) = decode_save_code(code) else { return false };
    if let Some(storage) = window.local_storage().ok().flatten()
        && let Ok(s) = serde_json::to_string(&data)
    {
        return storage.set_item("wedding-dash-wasm-v1", &s).is_ok();
    }
    false
}

/// base64url decode (padding optional)
pub fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals: Vec<u8> = Vec::with_capacity(s.len());
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'+' => 62,
            b'_' => 63,
            b'/' => 63,
            b'=' => break,
            b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        let mut n: u32 = 0;
        for (i, &v) in chunk.iter().enumerate() {
            n |= (v as u32) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}
