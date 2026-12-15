//! Top-level screens: splash, main menu, players, comics, meta-map,
//! level intro + wedding planning, credits, goodbye.
//! Screen-local state is snapshotted into locals at entry and written back
//! at exit (avoids holding &mut app.screen borrows across App calls).

use web_sys::CanvasRenderingContext2d;

use crate::game::Game;
use crate::state::{App, ComicAfter, EnterAfter, HelpBack, Lang, Screen, ShopAfter};
use crate::ui::*;

mod comic;
mod intro;
mod menu;
mod metamap;
mod scores;
pub use comic::*;
pub use intro::*;
pub use menu::*;
pub use metamap::*;
pub use scores::*;

pub fn venue_name(app: &App, venue: u32) -> &'static str {
    match (venue, app.i18n.lang) {
        (1, Lang::Fr) => "Le Jardin",
        (2, Lang::Fr) => "Grand Hôtel",
        (3, Lang::Fr) => "Le Navire",
        (4, Lang::Fr) => "L'Île",
        (5, Lang::Fr) => "Le Château",
        (1, Lang::En) => "Backyard",
        (2, Lang::En) => "Grand Hotel Ballroom",
        (3, Lang::En) => "Cruise Ship",
        (4, Lang::En) => "Island Resort",
        _ => "Castle",
    }
}

pub fn current_level(app: &App) -> (u32, u32) {
    if let Some(p) = app.player() {
        for v in 1..=5 {
            for l in 1..=10 {
                if !p.level_done(v, l) {
                    return (v, l);
                }
            }
        }
    }
    (5, 10)
}

pub fn draw_splash(app: &mut App, dt_ms: f64) {
    let mut t = match &app.screen {
        Screen::Splash { t } => *t,
        _ => 0.0,
    };
    t += dt_ms;
    let ctx = app.ctx.clone();
    let img = if t < 1500.0 { "splash/playfirst_logo.jpg" } else { "splash/IE_fullcolor.jpg" };
    draw_image_rect(&ctx, app, img, 0.0, 0.0, 800.0, 600.0);
    if t > 2900.0 || app.press.is_some() {
        app.screen = Screen::MainMenu;
        app.music("audio/music/cannon_in_d.ogg");
    } else if let Screen::Splash { t: st } = &mut app.screen {
        *st = t;
    }
}

pub fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    for c in s.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' => {
                in_tag = false;
                if tag.trim().to_lowercase().starts_with("br") {
                    out.push(' ');
                }
            }
            _ => {
                if in_tag {
                    tag.push(c);
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn draw_shop_screen(app: &mut App) {
    let (venue, after) = match &app.screen {
        Screen::Shop { venue, after } => (*venue, *after),
        _ => return,
    };
    let ctx = app.ctx.clone();
    ctx.set_fill_style_str("#2a1a3a");
    ctx.fill_rect(0.0, 0.0, 800.0, 600.0);
    // One click buys and closes the shop (original upgrade1.lua flow)
    let bought = draw_shop(&ctx, app, venue, false).map(|id| buy_upgrade(app, id, false)).unwrap_or(false);
    if bought || script_button(&ctx, app, (700.0, 556.0, 100.0, 44.0), &app.t("common.ok.label"), BtnKind::GoldLong) {
        // the shop only follows odd levels below 10 (see advance_after_win)
        let ShopAfter::ToLevel(v, l) = after;
        app.screen = Screen::LevelIntro {
            venue: v,
            level: l + 1,
            planning: false,
            choices: [None; 3],
            revealed: false,
            tip: false,
        };
    }
}

pub fn draw_help_screen(app: &mut App) {
    let (mut page, back) = match &app.screen {
        Screen::Help { page, back } => (*page, *back),
        _ => return,
    };
    let ctx = app.ctx.clone();
    let closed = draw_help(&ctx, app, &mut page);
    if closed {
        app.screen = match back {
            HelpBack::MainMenu => Screen::MainMenu,
        };
        return;
    }
    if let Screen::Help { page: p, .. } = &mut app.screen {
        *p = page;
    }
}

pub fn canvas_css_point(app: &App, client_x: f64, client_y: f64) -> (f64, f64) {
    let rect = app.canvas.get_bounding_client_rect();
    let scale = rect.width() / 800.0;
    ((client_x - rect.left()) / scale, (client_y - rect.top()) / scale)
}
