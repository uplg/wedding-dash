//! Automation API for the playtest bot (`tools/bot`). Every entry point is a
//! no-op unless the save has `cheatmode` on, so normal players never see it.
//!
//! The bot imports the same wasm module as the page and drives a level
//! directly: start it, freeze the real-time loop, then alternate between
//! reading `wd_state()` and sending pointer actions / `wd_advance(ms)`.
//! Coordinates are logical (800x600), like the game's own hit tests.

use crate::BOT_APP;
use crate::game::Game;
use crate::state::{App, Screen};
use wasm_bindgen::prelude::*;

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    BOT_APP.with(|b| {
        let rc = b.borrow().clone()?;
        let mut app = rc.try_borrow_mut().ok()?;
        if !app.save.cheatmode {
            return None;
        }
        Some(f(&mut app))
    })
}

fn with_level(f: impl FnOnce(&mut App, &mut Game)) {
    with_app(|app| crate::with_game(app, f));
}

fn screen_name(s: &Screen) -> &'static str {
    match s {
        Screen::Game(_) => "game",
        Screen::Taken => "taken",
        Screen::Splash { .. } => "splash",
        Screen::MainMenu => "menu",
        Screen::Loading { .. } => "loading",
        Screen::LevelIntro { planning: true, .. } => "planning",
        Screen::LevelIntro { .. } => "intro",
        Screen::Metamap { .. } => "metamap",
        _ => "other",
    }
}

/// `{"screen":..}` plus, inside a level, the full debug dump fields.
#[wasm_bindgen]
pub fn wd_state() -> String {
    with_app(|app| match &app.screen {
        Screen::Game(g) => {
            let json = g.debug_json(app);
            format!("{{\"screen\":\"game\",\"level\":{},{}", json_level(g), &json[1..])
        }
        other => format!("{{\"screen\":\"{}\"}}", screen_name(other)),
    })
    .unwrap_or_else(|| "{\"screen\":\"disabled\"}".into())
}

fn json_level(g: &Game) -> String {
    format!(
        "{{\"venue\":{},\"level\":{},\"arcade\":{},\"pass\":{},\"expert\":{},\"breakdown\":{}}}",
        g.venue,
        g.level.map(|l| l as i64).unwrap_or(-1),
        g.arcade,
        g.pass_score(),
        g.high_score(),
        serde_json::to_string(&g.breakdown).unwrap_or_else(|_| "{}".into())
    )
}

/// Start a career level directly, or the arcade level of `venue` when
/// `level` is 0. The planning step is skipped and counted as
/// `planning_correct` right answers (0-3); `seed` fixes the random draws.
/// Returns false if it does not exist.
#[wasm_bindgen]
pub fn wd_start(venue: u32, level: u32, planning_correct: u32, seed: u32) -> bool {
    with_app(|app| {
        // fixed seed + bot-owned clock: the same strategy replays identically
        app.rng = 0x9E37_79B9_7F4A_7C15 ^ u64::from(seed);
        app.time_ms = 0.0;
        let arcade = level == 0;
        let def = if arcade {
            app.data.arcade.iter().find(|l| l.venue == venue).cloned()
        } else {
            app.data.levels.iter().find(|l| l.venue == venue && l.level == Some(level)).cloned()
        };
        let Some(def) = def else { return false };
        let game = Game::new(app, def, arcade, planning_correct.min(3) as usize, [None; 3]);
        app.screen = Screen::Game(Box::new(game));
        true
    })
    .unwrap_or(false)
}

/// Stop (true) or resume (false) the real-time simulation.
#[wasm_bindgen]
pub fn wd_freeze(frozen: bool) {
    with_app(|app| app.bot_frozen = frozen);
}

/// Advance the level by `ms` of game time in 16 ms ticks, without drawing.
#[wasm_bindgen]
pub fn wd_advance(ms: f64) {
    with_level(|app, g| {
        let mut left = ms;
        while left > 0.0 {
            let dt = left.min(16.0);
            left -= dt;
            app.time_ms += dt;
            g.update(app, dt);
            if !matches!(app.screen, Screen::Taken) {
                break; // the level switched screens
            }
        }
    });
}

#[wasm_bindgen]
pub fn wd_press(x: f64, y: f64) {
    with_level(|app, g| g.on_mouse_down(app, (x, y)));
}

#[wasm_bindgen]
pub fn wd_move(x: f64, y: f64) {
    with_level(|app, g| g.on_mouse_move(app, (x, y)));
}

#[wasm_bindgen]
pub fn wd_release(x: f64, y: f64) {
    with_level(|app, g| g.on_mouse_up(app, (x, y)));
}

/// Click = press + release at the same point.
#[wasm_bindgen]
pub fn wd_click(x: f64, y: f64) {
    with_level(|app, g| {
        g.on_mouse_down(app, (x, y));
        g.on_mouse_up(app, (x, y));
    });
}

/// Drag from one point to another (a guest onto a chair).
#[wasm_bindgen]
pub fn wd_drag(x1: f64, y1: f64, x2: f64, y2: f64) {
    with_level(|app, g| {
        g.on_mouse_down(app, (x1, y1));
        g.on_mouse_move(app, ((x1 + x2) / 2.0, (y1 + y2) / 2.0));
        g.on_mouse_move(app, (x2, y2));
        g.on_mouse_up(app, (x2, y2));
    });
}

/// Jump to a screen for visual checks (`tools/bot/screens.mjs`):
/// menu, players, name, comic (a = page), metamap (a = venue), arcade,
/// intro / planning (a = venue, b = level), shop (a, b), help (a = page),
/// credits, scores, gameover, goodbye; in a level: pause, win, lose,
/// expert (win at the expert score), arcadeshop. Returns false for an unknown name.
#[wasm_bindgen]
pub fn wd_goto(name: &str, a: u32, b: u32) -> bool {
    use crate::state::{ComicAfter, EnterAfter, HelpBack, ShopAfter};
    if matches!(name, "pause" | "win" | "lose" | "expert" | "arcadeshop") {
        let mut ok = false;
        with_level(|app, g| ok = g.debug_overlay(app, name));
        return ok;
    }
    with_app(|app| {
        app.screen = match name {
            "menu" => Screen::MainMenu,
            "players" => Screen::ChoosePlayer { selected: app.save.current_player.clone(), confirm_delete: false },
            "name" => Screen::EnterName { after: EnterAfter::PlayerList, error: None },
            "comic" => Screen::Comic { page: a as usize, caption: 0, caption_t: 0.0, after: ComicAfter::Ending },
            "metamap" => Screen::Metamap { venue: a.max(1), selected: 1 },
            "arcade" => Screen::ArcadeSelect { selected: a.max(1) },
            "intro" | "planning" => Screen::LevelIntro {
                venue: a.max(1),
                level: b.max(1),
                planning: name == "planning",
                choices: [None; 3],
                revealed: false,
                tip: false,
            },
            "shop" => Screen::Shop { venue: a.max(1), after: ShopAfter::ToLevel(a.max(1), b.max(1)) },
            "help" => Screen::Help { page: a as usize, back: HelpBack::MainMenu },
            "credits" => Screen::Credits { scroll: 0.0 },
            "scores" => Screen::HighScores { tab_global: false },
            "gameover" => Screen::GameOver,
            "goodbye" => Screen::Goodbye,
            _ => return false,
        };
        true
    })
    .unwrap_or(false)
}

/// Start (true) or stop collecting text-overflow reports (ui::report_overflow).
#[wasm_bindgen]
pub fn wd_overflow_check(on: bool) {
    with_app(|_| crate::ui::overflow_check(on));
}

/// JSON array of the overflow reports collected since the last call.
#[wasm_bindgen]
pub fn wd_overflows() -> String {
    with_app(|_| serde_json::to_string(&crate::ui::take_overflows()).unwrap_or_else(|_| "[]".into()))
        .unwrap_or_else(|| "[]".into())
}

/// Select the next waitress, like the Space key.
#[wasm_bindgen]
pub fn wd_switch() {
    with_level(|app, g| g.switch_server(app));
}

/// Replace the in-memory save (JSON SaveData) so each bot level starts from
/// the same profile when a page is reused; cheatmode stays on. Not stored.
#[wasm_bindgen]
pub fn wd_set_save(json: &str) -> bool {
    with_app(|app| match serde_json::from_str::<crate::state::SaveData>(json) {
        Ok(mut save) => {
            save.cheatmode = true;
            app.save = save;
            true
        }
        Err(_) => false,
    })
    .unwrap_or(false)
}
