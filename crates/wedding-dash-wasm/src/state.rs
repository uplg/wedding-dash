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
        let en: HashMap<String, String> =
            serde_json::from_str(crate::data::STRINGS_EN_JSON).unwrap_or_default();
        let fr: HashMap<String, String> =
            serde_json::from_str(crate::data::STRINGS_FR_JSON).unwrap_or_default();
        I18n {
            en,
            fr,
            lang: if fr_preferred { Lang::Fr } else { Lang::En },
        }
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
        self.t(key)
            .replace("%%d", &value.to_string())
            .replace("%d", &value.to_string())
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Player {
    pub name: String,
    /// venue -> level -> best score
    pub completed: BTreeMap<String, BTreeMap<String, i64>>,
    pub lifetime_earned: i64,
    pub spent: i64,
    pub upgrades: Vec<i64>,
    pub seen_intro_comic: bool,
    pub rules_seen: Vec<String>,
}
impl Player {
    pub fn new(name: String) -> Self {
        Player {
            name,
            ..Default::default()
        }
    }
    pub fn balance(&self) -> i64 {
        self.lifetime_earned - self.spent
    }
    pub fn best(&self, venue: u32, level: u32) -> Option<i64> {
        self.completed
            .get(&venue.to_string())
            .and_then(|m| m.get(&level.to_string()))
            .copied()
    }
    pub fn level_done(&self, venue: u32, level: u32) -> bool {
        self.best(venue, level).is_some()
    }
    pub fn venue_unlocked(&self, venue: u32) -> bool {
        venue <= 1 || self.level_done(venue - 1, 10)
    }
    pub fn level_unlocked(&self, venue: u32, level: u32) -> bool {
        if level <= 1 {
            self.venue_unlocked(venue)
        } else {
            self.level_done(venue, level - 1)
        }
    }
    pub fn has_upgrade(&self, id: i64) -> bool {
        self.upgrades.contains(&id)
    }
    pub fn upgrade_tier(&self, ids: &[i64]) -> i64 {
        ids.iter().filter(|id| self.upgrades.contains(id)).count() as i64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    pub lang: Option<String>,
    pub music_volume: f64,
    pub sfx_volume: f64,
    pub muted: bool,
    pub current_player: Option<String>,
    pub players: Vec<Player>,
    /// local endless high scores: (name, score, venue)
    pub arcade_scores: Vec<(String, i64, u32)>,
    #[serde(default)]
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
    Splash { t: f64 },
    MainMenu,
    ChoosePlayer { selected: Option<String>, confirm_delete: bool },
    EnterName { after: EnterAfter, error: Option<String> },
    Comic { page: usize, caption: usize, caption_t: f64, after: ComicAfter },
    Metamap { venue: u32, selected: u32 },
    ArcadeSelect { selected: u32 },
    LevelIntro { venue: u32, level: u32, planning: bool, choices: [Option<usize>; 3], revealed: bool, tip: bool },
    Shop { venue: u32, after: ShopAfter },
    Game(Box<crate::game::Game>),
    Help { page: usize, back: HelpBack },
    Credits { scroll: f64 },
    HighScores { tab_global: bool },
    GameOver,
    Loading { until: f64, venue: u32, level: Option<u32>, arcade: bool, planning_correct: usize, choices: [Option<usize>; 3] },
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
    ToLevel(u32, u32),
    ToMetamap(u32),
    ToMainMenu,
}

#[derive(Clone, Copy)]
pub enum HelpBack {
    MainMenu,
    Metamap(u32),
    Intro(u32, u32),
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
    pub off_x: f64,
    pub off_y: f64,
    pub dpr: f64,
    pub mouse: (f64, f64),
    pub mouse_down: bool,
    pub hover: (f64, f64),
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
    pub xsell_open: bool,
    pub started: bool,
    pub credits_text: Option<String>,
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

    pub fn load_save(&self) -> SaveData {
        if let Some(storage) = self.window.local_storage().ok().flatten() {
            if let Ok(Some(s)) = storage.get_item("wedding-dash-wasm-v1") {
                if let Ok(d) = serde_json::from_str::<SaveData>(&s) {
                    return d;
                }
            }
        }
        SaveData::default()
    }
    pub fn store_save(&self) {
        if let Some(storage) = self.window.local_storage().ok().flatten() {
            if let Ok(s) = serde_json::to_string(&self.save) {
                let _ = storage.set_item("wedding-dash-wasm-v1", &s);
            }
        }
    }
    pub fn apply_lang(&mut self, lang: Lang) {
        self.i18n.lang = lang;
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
