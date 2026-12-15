//! Top-level screens: splash, main menu, players, comics, meta-map,
//! level intro + wedding planning, credits, goodbye.
//! Screen-local state is snapshotted into locals at entry and written back
//! at exit (avoids holding &mut app.screen borrows across App calls).

use web_sys::CanvasRenderingContext2d;

use crate::game::Game;
use crate::state::{App, ComicAfter, EnterAfter, HelpBack, Lang, Screen, ShopAfter};
use crate::ui::*;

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

pub fn draw_main_menu(app: &mut App) {
    // main_menu_scrn.lua layout (recording): invited text (112,160),
    // Career (125,224) / Arcade (125,295) purple 158x51, Options
    // (70,375) / Highscores (202,375) / Help (70,422) / Quit (202,422)
    // gold 130x44, welcome text (505,515), ChangePlayer (500,535),
    // MoreGames (640,535), copyright (495,580).
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "bitmaps/ui/backgrounds/menu_main.jpg", 0.0, 0.0, 800.0, 600.0);
    draw_text_left(&ctx, FONT_SCRIPT, 40.0, "#4c1736", 112.0, 185.0, &app.t("invited"));
    if button(
        &ctx,
        app,
        (125.0, 224.0, 158.0, 51.0),
        &app.t("gamemode1"),
        BtnKind::PurpleLong,
        24.0,
        FONT_SCRIPT,
        "#1a1a1a",
    ) {
        app.sfx("audio/sfx/lets_plan_a_wedding_button.ogg");
        start_career(app);
        return;
    }
    if button(
        &ctx,
        app,
        (125.0, 295.0, 158.0, 51.0),
        &app.t("gamemode2"),
        BtnKind::PurpleLong,
        24.0,
        FONT_SCRIPT,
        "#1a1a1a",
    ) {
        app.screen = Screen::ArcadeSelect { selected: 1 };
        return;
    }
    if button(
        &ctx,
        app,
        (70.0, 375.0, 130.0, 44.0),
        &app.t("ui.dialog.options.label"),
        BtnKind::GoldLong,
        24.0,
        FONT_SCRIPT,
        BURGUNDY,
    ) {
        app.options_open = true;
    }
    if button(
        &ctx,
        app,
        (202.0, 375.0, 130.0, 44.0),
        &app.t("highscores"),
        BtnKind::GoldLong,
        24.0,
        FONT_SCRIPT,
        BURGUNDY,
    ) {
        app.screen = Screen::HighScores { tab_global: false };
        return;
    }
    if button(
        &ctx,
        app,
        (70.0, 422.0, 130.0, 44.0),
        &app.t("ui.dialog.help.title"),
        BtnKind::GoldLong,
        24.0,
        FONT_SCRIPT,
        BURGUNDY,
    ) {
        app.screen = Screen::Help { page: 0, back: HelpBack::MainMenu };
        return;
    }
    if button(
        &ctx,
        app,
        (202.0, 422.0, 130.0, 44.0),
        &app.t("common.quit.label"),
        BtnKind::GoldLong,
        24.0,
        FONT_SCRIPT,
        BURGUNDY,
    ) {
        // quit -> DisplayDialog yesno.lua (ui.dialog.quit.title/confirm)
        app.quit_confirm = true;
    }
    // port additions (kept out of the original Options layout):
    // language toggle + save transfer between devices
    let other_lang = match app.i18n.lang {
        crate::state::Lang::En => "Français",
        crate::state::Lang::Fr => "English",
    };
    if button(&ctx, app, (70.0, 469.0, 130.0, 44.0), other_lang, BtnKind::GoldLong, 20.0, FONT_SCRIPT, BURGUNDY) {
        let next = match app.i18n.lang {
            crate::state::Lang::En => crate::state::Lang::Fr,
            crate::state::Lang::Fr => crate::state::Lang::En,
        };
        app.apply_lang(next);
    }
    if button(
        &ctx,
        app,
        (212.0, 469.0, 190.0, 44.0),
        &app.t("savestate"),
        BtnKind::GoldLong,
        20.0,
        FONT_SCRIPT,
        BURGUNDY,
    ) {
        let code = app.export_save_code();
        let _ = app.window.prompt_with_message_and_default(&app.t("savestate_code"), &code);
    }
    if button(
        &ctx,
        app,
        (414.0, 469.0, 190.0, 44.0),
        &app.t("restorestate"),
        BtnKind::GoldLong,
        20.0,
        FONT_SCRIPT,
        BURGUNDY,
    ) && let Ok(Some(code)) = app.window.prompt_with_message_and_default(&app.t("restorestate_prompt"), "")
        && app.import_save_code(&code)
    {
        let loc = app.window.location();
        let _ = loc.set_search("");
        let _ = loc.reload();
    }
    if let Some(p) = app.player() {
        let welcome = app.t_args("ui.dialog.highscores.global.welcome.label", &[&p.name.clone()]);
        draw_text_left(&ctx, FONT_SCRIPT, 20.0, "#000000", 505.0, 527.0, &welcome);
    }
    if script_button(
        &ctx,
        app,
        (500.0, 535.0, 130.0, 44.0),
        &app.t("ui.dialog.highscores.global.enter_name.label"),
        BtnKind::GoldLong,
    ) {
        app.screen = Screen::ChoosePlayer { selected: app.save.current_player.clone(), confirm_delete: false };
        return;
    }
    // MoreGames (TXSellWindow): TMainMenu slot4 (FUN_0040e3c0) checks
    // FUN_00482030("xsell/xsell.xml") and, when the file is absent (always
    // in this build — the ads XML was fetched from the PlayFirst server at
    // runtime), clears button flag 0x100 on the "moregames" button:
    // rendered but disabled, clicks do nothing.
    draw_button_disabled(
        &ctx,
        app,
        (640.0, 535.0, 130.0, 44.0),
        &app.t("ui.dialog.highscores.global.more_games.label"),
        BtnKind::GoldLong,
    );
    draw_text_left(&ctx, FONT_SCRIPT, 15.0, "#000000", 495.0, 589.0, &app.t("copyright"));
    if app.quit_confirm {
        draw_yesno_quit(app, &ctx);
    }
}

/// yesno.lua quit confirmation (title (12,175), body (12,240),
/// Yes (255,315), No (430,315), generic 100x44 buttons).
fn draw_yesno_quit(app: &mut App, ctx: &CanvasRenderingContext2d) {
    draw_dialog_frame(ctx, app, "dialog");
    // yesno recording: title (12,175) Monotype30 black flags18,
    // body (12,240) Monotype24 black flags18 — centered in the
    // clamped window box (centers x=406, y=200/265)
    draw_centered_text(ctx, &app.t("ui.dialog.quit.title"), 406.0, 209.0, &format!("30px {}", FONT_SCRIPT), "#000000");
    draw_centered_text(
        ctx,
        &app.t("ui.dialog.quit.confirm"),
        406.0,
        272.0,
        &format!("24px {}", FONT_SCRIPT),
        "#000000",
    );
    if script_button(ctx, app, (255.0, 315.0, 100.0, 44.0), &app.t("yes"), BtnKind::GoldLong) {
        app.quit_confirm = false;
        app.screen = Screen::Goodbye;
        app.audio.stop_music();
        return;
    }
    if script_button(ctx, app, (430.0, 315.0, 100.0, 44.0), &app.t("no"), BtnKind::GoldLong) {
        app.quit_confirm = false;
    }
}

pub fn start_career(app: &mut App) {
    if app.player().is_none() {
        app.screen = Screen::EnterName { after: EnterAfter::Career, error: None };
        return;
    }
    let seen = app.player().map(|p| p.seen_intro_comic).unwrap_or(false);
    if !seen {
        app.screen = Screen::Comic { page: 0, caption: 0, caption_t: 0.0, after: ComicAfter::StartCareer };
    } else {
        let (v, l) = current_level(app);
        app.screen = Screen::Metamap { venue: v, selected: l };
    }
}

pub fn draw_choose_player(app: &mut App) {
    // chooseplayer.lua: talldialog bg, title (400,66), 10 name rows
    // y=100+i*33 centered, EditName (320,445) / NewPlayer (480,445) /
    // DeletePlayer (320,488) / OK (480,488), cp buttons 116x44.
    let (mut selected, mut confirm_delete) = match &app.screen {
        Screen::ChoosePlayer { selected, confirm_delete } => (selected.clone(), *confirm_delete),
        _ => return,
    };
    let ctx = app.ctx.clone();
    draw_dialog_frame(&ctx, app, "tall");
    draw_centered_text(&ctx, &app.t("selectaplayer"), 400.0, 92.0, &format!("34px {}", FONT_SCRIPT), BURGUNDY);
    let names: Vec<String> = app.save.players.iter().map(|p| p.name.clone()).collect();
    for (i, name) in names.iter().enumerate() {
        let y = 100.0 + i as f64 * 33.0;
        let is_sel = selected.as_deref() == Some(name.as_str());
        draw_centered_text(
            &ctx,
            name,
            400.0,
            y + 22.0,
            &format!("{} 22px {}", if is_sel { "700" } else { "400" }, FONT_COMIC),
            if is_sel { "#a02020" } else { "#1a1a1a" },
        );
        if app.release.map(|p| in_rect(p, 280.0, y, 240.0, 30.0)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, 280.0, y, 240.0, 30.0)).unwrap_or(false)
        {
            selected = Some(name.clone());
            confirm_delete = false;
            app.sfx("audio/sfx/select.ogg");
        }
    }
    if selected.is_some()
        && script_button(&ctx, app, (320.0, 445.0, 116.0, 44.0), &app.t("editname"), BtnKind::GoldLong)
    {
        if let Some(input) = app.name_input.clone() {
            input.set_value(selected.as_deref().unwrap_or(""));
        }
        app.screen = Screen::EnterName { after: EnterAfter::Rename(selected.clone().unwrap_or_default()), error: None };
        return;
    }
    if script_button(&ctx, app, (480.0, 445.0, 116.0, 44.0), &app.t("newplayer"), BtnKind::GoldLong) {
        if let Some(input) = app.name_input.clone() {
            input.set_value("");
        }
        app.screen = Screen::EnterName { after: EnterAfter::PlayerList, error: None };
        return;
    }
    if selected.is_some()
        && script_button(&ctx, app, (320.0, 488.0, 116.0, 44.0), &app.t("deleteplayer"), BtnKind::GoldLong)
    {
        if confirm_delete {
            if let Some(sel) = selected.clone() {
                let cur = app.save.current_player.clone();
                app.save.players.retain(|p| p.name != sel);
                if cur.as_deref() == Some(sel.as_str()) {
                    app.save.current_player = app.save.players.first().map(|p| p.name.clone());
                }
                selected = None;
                confirm_delete = false;
                app.store_save();
            }
        } else {
            confirm_delete = true;
            app.sfx("audio/sfx/planning_lose.ogg");
        }
    }
    if confirm_delete {
        let sel = selected.clone().unwrap_or_default();
        let msg = app.t_args("ui.dialog.deleteplayer.confirm", &[&sel]);
        draw_centered_text(&ctx, &msg, 400.0, 552.0, &format!("700 17px {}", FONT_COMIC), "#a02020");
    }
    if script_button(&ctx, app, (480.0, 488.0, 116.0, 44.0), &app.t("common.ok.label"), BtnKind::GoldLong) {
        if let Some(sel) = selected.clone() {
            app.save.current_player = Some(sel);
            app.store_save();
        }
        app.screen = Screen::MainMenu;
        return;
    }
    if let Screen::ChoosePlayer { selected: s, confirm_delete: c } = &mut app.screen {
        *s = selected;
        *c = confirm_delete;
    }
}

pub fn illegal_name_chars_ok(name: &str) -> bool {
    const ILLEGAL: &str = "!@#$%^&*()><\"'[]{}|?/+=~`.,;:-";
    !name.is_empty() && name.trim() == name && !name.chars().any(|c| ILLEGAL.contains(c))
}

pub fn position_name_input(app: &mut App, rect: (f64, f64, f64, f64)) {
    let Some(input) = app.name_input.clone() else { return };
    let canvas_rect = app.canvas.get_bounding_client_rect();
    let scale = app.scale;
    let x = canvas_rect.left() + rect.0 * scale;
    let y = canvas_rect.top() + rect.1 * scale;
    let w = rect.2 * scale;
    let h = rect.3 * scale;
    let _ = input.style().set_property("left", &format!("{x}px"));
    let _ = input.style().set_property("top", &format!("{y}px"));
    let _ = input.style().set_property("width", &format!("{w}px"));
    let _ = input.style().set_property("height", &format!("{h}px"));
    let _ = input.style().set_property("font-size", &format!("{}px", (20.0 * scale).max(12.0)));
    let _ = input.style().set_property("display", "block");
    let _ = input.focus();
}

pub fn hide_name_input(app: &App) {
    if let Some(input) = &app.name_input {
        let _ = input.style().set_property("display", "none");
    }
}

pub fn draw_enter_name(app: &mut App) {
    let error = match &app.screen {
        Screen::EnterName { error, .. } => error.clone(),
        _ => return,
    };
    // entername.lua: dialog bg, title text (0,180,w100000), textfield
    // bitmap centered (400,240) 210x64, OK (325,340), Cancel (475,340)
    let ctx = app.ctx.clone();
    draw_dialog_frame(&ctx, app, "dialog");
    draw_image_rect(&ctx, app, "backgrounds/textfield.png", 295.0, 208.0, 210.0, 64.0);
    position_name_input(app, (307.0, 228.0, 186.0, 28.0));
    // entername recording: Monotype30 black at y180 (baseline ~199)
    draw_centered_text(&ctx, &app.t("entername"), 400.0, 199.0, &format!("30px {}", FONT_SCRIPT), "#000000");
    if let Some(err) = &error {
        rich_text(&ctx, err, 200.0, 292.0, 400.0, FONT_COMIC, 16.0, "#a02020", true);
    }
    if script_button(&ctx, app, (325.0, 340.0, 100.0, 44.0), &app.t("common.ok.label"), BtnKind::GoldLong) {
        if let Some(input) = app.name_input.clone() {
            let v = input.value();
            submit_name(app, &v);
        }
        return;
    }
    if script_button(&ctx, app, (475.0, 340.0, 100.0, 44.0), &app.t("common.cancel.label"), BtnKind::GoldLong) {
        hide_name_input(app);
        let after = match &app.screen {
            Screen::EnterName { after, .. } => after.clone(),
            _ => EnterAfter::PlayerList,
        };
        app.screen = match after {
            EnterAfter::Career => Screen::MainMenu,
            _ => Screen::ChoosePlayer { selected: app.save.current_player.clone(), confirm_delete: false },
        };
    }
}

/// Returns true if accepted (and navigates away).
pub fn submit_name(app: &mut App, raw: &str) -> bool {
    let name = raw.trim().to_string();
    let after = match &app.screen {
        Screen::EnterName { after, .. } => after.clone(),
        _ => return false,
    };
    let reject = |app: &mut App| {
        let msg = app.t("ui.dialog.highscores.global.welcome.name_in_use.label");
        if let Screen::EnterName { error, .. } = &mut app.screen {
            *error = Some(msg);
        }
        app.sfx("audio/sfx/planning_lose.ogg");
        false
    };
    if !illegal_name_chars_ok(&name) {
        return reject(app);
    }
    if let EnterAfter::Rename(old) = &after {
        let clash = app.save.players.iter().any(|p| p.name != *old && p.name.eq_ignore_ascii_case(&name));
        if clash {
            return reject(app);
        }
        hide_name_input(app);
        for p in app.save.players.iter_mut() {
            if p.name == *old {
                p.name = name.clone();
            }
        }
        if app.save.current_player.as_deref() == Some(old.as_str()) {
            app.save.current_player = Some(name.clone());
        }
        app.store_save();
        app.sfx("audio/sfx/lets_plan_a_wedding_button.ogg");
        app.screen = Screen::ChoosePlayer { selected: Some(name), confirm_delete: false };
        return true;
    }
    if app.save.players.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
        return reject(app);
    }
    hide_name_input(app);
    app.save.players.push(crate::state::Player::new(name.clone()));
    app.save.current_player = Some(name);
    app.store_save();
    app.sfx("audio/sfx/lets_plan_a_wedding_button.ogg");
    match after {
        EnterAfter::Career => start_career(app),
        EnterAfter::PlayerList => {
            app.screen = Screen::ChoosePlayer { selected: app.save.current_player.clone(), confirm_delete: false }
        }
        EnterAfter::Rename(_) => unreachable!(),
    }
    true
}

const COMIC_IMAGES: [&str; 4] = [
    "images/ComicPanel1Sketch.jpg",
    "images/ComicPanel1Sketch2.jpg",
    "images/ComicPanel2Sketch.jpg",
    "images/ComicPanel3Sketch.jpg",
];
/// Static caption layouts from the Lua recordings: (x, y, w, h, size, key),
/// Comic Book black, flags 18 (h-center + v-middle in the box).
const COMIC_CAPTIONS: [&[(f64, f64, f64, f64, f64, &str)]; 4] = [
    &[
        (75.0, 48.0, 236.0, 19.0, 18.0, "comic_1_1_a"),
        (77.0, 82.0, 130.0, 85.0, 15.0, "comic_1_1_b"),
        (404.0, 40.0, 128.0, 35.0, 18.0, "comic_1_1_c"),
        (380.0, 90.0, 65.0, 45.0, 14.0, "comic_1_1_d"),
        (449.0, 97.0, 120.0, 50.0, 22.0, "comic_1_1_e"),
        (667.0, 50.0, 78.0, 55.0, 14.0, "comic_1_1_f"),
        (658.0, 255.0, 85.0, 50.0, 16.0, "comic_1_1_g"),
        (62.0, 383.0, 150.0, 86.0, 14.0, "comic_1_1_h"),
        (258.0, 381.0, 90.0, 65.0, 16.0, "comic_1_1_i"),
        (532.0, 360.0, 135.0, 102.0, 20.0, "comic_1_1_j"),
    ],
    &[
        (57.0, 52.0, 78.0, 46.0, 14.0, "comic_1_2_a"),
        (223.0, 216.0, 75.0, 44.0, 14.0, "comic_1_2_b"),
        (320.0, 56.0, 145.0, 49.0, 13.0, "comic_1_2_c"),
        (455.0, 86.0, 60.0, 40.0, 13.0, "comic_1_2_d"),
        (528.0, 50.0, 160.0, 58.0, 14.0, "comic_1_2_e"),
        (704.0, 51.0, 56.0, 75.0, 13.0, "comic_1_2_f"),
        (705.0, 138.0, 54.0, 45.0, 13.0, "comic_1_2_m"),
        (83.0, 328.0, 227.0, 33.0, 13.0, "comic_1_2_g"),
        (72.0, 466.0, 89.0, 55.0, 13.0, "comic_1_2_h"),
        (244.0, 481.0, 64.0, 35.0, 12.0, "comic_1_2_n"),
        (318.0, 268.0, 81.0, 55.0, 13.0, "comic_1_2_i"),
        (436.0, 268.0, 68.0, 49.0, 13.0, "comic_1_2_j"),
        (510.0, 326.0, 130.0, 50.0, 13.0, "comic_1_2_k"),
        (666.0, 324.0, 100.0, 50.0, 18.0, "comic_1_2_l"),
    ],
    &[
        (65.0, 34.0, 163.0, 36.0, 17.0, "comic_2_1_a"),
        (169.0, 71.0, 105.0, 50.0, 15.0, "comic_2_1_b"),
        (320.0, 64.0, 105.0, 50.0, 16.0, "comic_2_1_c"),
        (376.0, 271.0, 44.0, 22.0, 16.0, "comic_2_1_h"),
        (534.0, 46.0, 195.0, 60.0, 17.0, "comic_2_1_d"),
        (125.0, 348.0, 177.0, 54.0, 16.0, "comic_2_1_e"),
        (352.0, 313.0, 126.0, 64.0, 16.0, "comic_2_1_f"),
        (498.0, 326.0, 180.0, 57.0, 18.0, "comic_2_1_g"),
    ],
    &[
        (65.0, 35.0, 156.0, 51.0, 20.0, "comic_3_1_a"),
        (453.0, 47.0, 249.0, 61.0, 18.0, "comic_3_1_b"),
        (541.0, 113.0, 200.0, 61.0, 18.0, "comic_3_1_c"),
        (268.0, 368.0, 138.0, 35.0, 20.0, "comic_3_1_d"),
        (453.0, 339.0, 133.0, 43.0, 18.0, "comic_3_1_e"),
        (589.0, 341.0, 131.0, 59.0, 14.0, "comic_3_1_f"),
    ],
];

pub fn draw_comic(app: &mut App, dt_ms: f64) {
    // comic1.lua: full-screen sketch + static captions; right-arrow button
    // (x=kMax-60, y=550) and comic-screen timer advance to comic1b.
    // comic1b/2/3: Done button (680,550).
    let (mut page, caption, mut caption_t, after) = match &app.screen {
        Screen::Comic { page, caption, caption_t, after } => (*page, *caption, *caption_t, *after),
        _ => return,
    };
    let _ = caption;
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, COMIC_IMAGES[page.min(3)], 0.0, 0.0, 800.0, 600.0);
    for &(x, y, w, h, size, key) in COMIC_CAPTIONS[page.min(3)] {
        let text = app.t(key);
        // flags 18 in the recordings: h-center + v-middle inside the box
        rich_text_box(&ctx, &text, x, y, w, h, FONT_COMIC, size, "#000000", true, true);
    }
    caption_t += dt_ms;
    if page == 0 && caption_t > 12000.0 {
        page = 1;
        caption_t = 0.0;
    }
    if page == 0 {
        // arrowright button bottom-right (84x66 art)
        let (ax, ay) = (656.0, 534.0);
        let hover = in_rect(app.hover, ax, ay, 84.0, 66.0);
        let down = hover && app.mouse_down && app.down_pos.map(|p| in_rect(p, ax, ay, 84.0, 66.0)).unwrap_or(false);
        let img = if down {
            "buttons/arrowright_down.png"
        } else if hover {
            "buttons/arrowright_over.png"
        } else {
            "buttons/arrowright_up.png"
        };
        draw_image_rect(&ctx, app, img, ax, ay, 84.0, 66.0);
        if hover
            && app.release.map(|p| in_rect(p, ax, ay, 84.0, 66.0)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, ax, ay, 84.0, 66.0)).unwrap_or(false)
        {
            page = 1;
            caption_t = 0.0;
        }
        if let Screen::Comic { page: p, caption_t: ct, .. } = &mut app.screen {
            *p = page;
            *ct = caption_t;
        }
        return;
    }
    if script_button(&ctx, app, (680.0, 550.0, 100.0, 44.0), &app.t("done"), BtnKind::GoldLong) {
        match after {
            ComicAfter::StartCareer => {
                if let Some(p) = app.player_mut() {
                    p.seen_intro_comic = true;
                }
                app.store_save();
                let (v, l) = current_level(app);
                app.screen = Screen::Metamap { venue: v, selected: l };
            }
            ComicAfter::ToVenue(v) => {
                // comic2 Done -> PopModal to album (updateMetamap)
                app.screen = Screen::Metamap { venue: v, selected: 1 };
            }
            ComicAfter::Ending => {
                // comic3 Done -> game_over.lua dialog -> PopModal to album
                app.screen = Screen::GameOver;
            }
        }
        return;
    }
    if let Screen::Comic { page: p, caption: c, caption_t: ct, .. } = &mut app.screen {
        *p = page;
        *c = caption;
        *ct = caption_t;
    }
}

/// Cake-tier meta-map, following the original album.lua layout:
/// 5 tiers (venues), 10 level markers per tier along the cake.
pub fn draw_metamap(app: &mut App) {
    let (mut venue, mut selected) = match &app.screen {
        Screen::Metamap { venue, selected } => (*venue, *selected),
        _ => return,
    };
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "images/MetaMap/metamap_bg.jpg", 0.0, 0.0, 800.0, 600.0);

    // Colored cake-tier overlays (FUN_00410b80): tier v (2..5) side
    // image appears once the previous venue's level 10 is unlocked.
    for v in 2..=5u32 {
        let show = app.player().map(|p| p.level_unlocked(v - 1, 10)).unwrap_or(false);
        if show {
            let img = format!("images/MetaMap/metamap_venue{}.png", v);
            draw_image_rect(&ctx, app, &img, 0.0, 0.0, 800.0, 600.0);
        }
    }

    // Level markers on the cake tiers, at the exact positions computed by
    // the original album.lua (levelMarker{v}_{n} globals, dumped by
    // executing the script). Venue 5 markers are only 15px apart, so
    // clicks resolve to the nearest marker center.
    const MARKERS: [[(f64, f64); 10]; 5] = [
        [
            (75.0, 448.0),
            (113.0, 453.0),
            (151.0, 454.0),
            (189.0, 451.0),
            (227.0, 448.0),
            (265.0, 441.0),
            (303.0, 434.0),
            (341.0, 425.0),
            (379.0, 416.0),
            (417.0, 403.0),
        ],
        [
            (97.0, 320.0),
            (128.0, 306.0),
            (159.0, 297.0),
            (190.0, 291.0),
            (221.0, 287.0),
            (252.0, 283.0),
            (283.0, 281.0),
            (314.0, 282.0),
            (345.0, 286.0),
            (376.0, 294.0),
        ],
        [
            (130.0, 223.0),
            (155.0, 216.0),
            (180.0, 212.0),
            (205.0, 210.0),
            (230.0, 210.0),
            (255.0, 210.0),
            (280.0, 213.0),
            (305.0, 217.0),
            (330.0, 222.0),
            (355.0, 232.0),
        ],
        [
            (150.0, 142.0),
            (172.0, 139.0),
            (194.0, 138.0),
            (216.0, 138.0),
            (238.0, 138.0),
            (260.0, 139.0),
            (282.0, 142.0),
            (304.0, 146.0),
            (326.0, 152.0),
            (348.0, 162.0),
        ],
        [
            (200.0, 51.0),
            (215.0, 49.5),
            (230.0, 50.0),
            (245.0, 51.5),
            (260.0, 53.0),
            (275.0, 54.5),
            (290.0, 58.0),
            (305.0, 61.5),
            (320.0, 66.0),
            (335.0, 73.5),
        ],
    ];
    // Nearest-marker click resolution (also used for the click sound).
    if let Some(p) = app.release {
        let mut best: Option<(u32, u32, f64)> = None;
        for v in 1..=5u32 {
            if v != venue {
                // any venue's markers remain clickable, like the original
            }
            for (i, (mx, my)) in MARKERS[(v - 1) as usize].iter().enumerate() {
                let level = i as u32 + 1;
                let unlocked = match app.player() {
                    Some(pl) => pl.level_unlocked(v, level),
                    None => v == 1 && level == 1,
                };
                if !unlocked {
                    continue;
                }
                let d = (p.0 - mx).powi(2) + (p.1 - my).powi(2);
                if d <= 20.0 * 20.0 && best.map(|(_, _, bd)| d < bd).unwrap_or(true) {
                    best = Some((v, level, d));
                }
            }
        }
        if let Some((v, level, _)) = best {
            if v != venue || level != selected {
                app.sfx("audio/sfx/meta_map_click.ogg");
            }
            venue = v;
            selected = level;
        }
    }

    for v in 1..=5u32 {
        for (i, (mx, my)) in MARKERS[(v - 1) as usize].iter().enumerate() {
            let level = i as u32 + 1;
            let (mx, my) = (*mx, *my);
            let (unlocked, expert) = match app.player() {
                Some(p) => (
                    p.level_unlocked(v, level),
                    p.best(v, level)
                        .map(|b| {
                            app.data
                                .levels
                                .iter()
                                .find(|l| l.venue == v && l.level == Some(level))
                                .map(|d| b >= d.settings.f("highScore", 0.0) as i64)
                                .unwrap_or(false)
                        })
                        .unwrap_or(false),
                ),
                None => (v == 1 && level == 1, false),
            };
            let img = if expert {
                "images/MetaMap/level_open_expert.png"
            } else if unlocked {
                "images/MetaMap/level_open.png"
            } else {
                "images/MetaMap/level_locked.png"
            };
            let disc = 20.0;
            draw_image_rect(&ctx, app, img, mx - disc / 2.0, my - disc / 2.0, disc, disc);
            if venue == v && selected == level {
                draw_image_rect(&ctx, app, "images/MetaMap/level_selected.png", mx - 13.5, my - 13.5, 27.0, 27.0);
            }
            let _ = unlocked;
        }
    }

    // Level-info plaque (original album.lua: levelinfo_bg at (445,465) scale
    // 0.75, "current_level" Text at (509,522) and "best_score" Text at
    // (509,542), 18px Monotype Corsiva, Play button at (616,532)).
    // album recording: level_info_background at (445,465) scale 0.75 of
    // 300x200, texts at (509,522)/(509,542) INSIDE it -> top-left anchor
    // (center-anchor would put the second text line below the card)
    draw_image_rect(&ctx, app, "backgrounds/levelinfo_bg.png", 445.0, 465.0, 225.0, 150.0);
    // album texts flags=9 = kHAlignLeft+kVAlignTop: TL at (509,522)/
    // (509,542), Monotype18 BlackColor, inside the TL plaque
    // album update formats (FUN_00468fd0): "%s: %d %s: %d" =
    // "{current_level}: {level} {current_venue}: {venue}", best "%s: %d"
    let lvl_txt = format!("{}: {} {}: {}", app.t("current_level"), selected, app.t("current_venue"), venue);
    draw_text_left(&ctx, FONT_SCRIPT, 18.0, "#000000", 509.0, 533.0, &lvl_txt);
    if let Some(best) = app.player().and_then(|p| p.best(venue, selected)) {
        let best_txt = format!("{}: {}", app.t("best_score"), best);
        draw_text_left(&ctx, FONT_SCRIPT, 18.0, "#000000", 509.0, 553.0, &best_txt);
    }
    let unlocked = app.player().map(|p| p.level_unlocked(venue, selected)).unwrap_or(selected == 1);
    if unlocked
        && button(
            &ctx,
            app,
            (616.0, 532.0, 158.0, 51.0),
            &app.t("common.play.label"),
            BtnKind::PurpleLong,
            36.0,
            FONT_SCRIPT,
            "#4c1736",
        )
    {
        app.screen = Screen::LevelIntro {
            venue,
            level: selected,
            planning: false,
            choices: [None; 3],
            revealed: false,
            tip: venue == 1 && selected == 1,
        };
        return;
    }
    if script_button(&ctx, app, (20.0, 550.0, 100.0, 44.0), &app.t("common.back.label"), BtnKind::GoldLong) {
        app.screen = Screen::MainMenu;
        return;
    }
    if let Screen::Metamap { venue: v, selected: s } = &mut app.screen {
        *v = venue;
        *s = selected;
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

pub fn draw_arcade_select(app: &mut App) {
    // arcadeMetamap.lua: metamap_bg + 5 venue art buttons (click ->
    // ToLevel(venue,1) starts that arcade level), Play (540,540),
    // Back (20,550). Current venue's normal art is blank.
    let mut selected = match &app.screen {
        Screen::ArcadeSelect { selected } => *selected,
        _ => return,
    };
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "images/MetaMap/metamap_bg.jpg", 0.0, 0.0, 800.0, 600.0);
    // (x, y, w, h) per recording button positions and art sizes
    let spots: [(f64, f64, f64, f64); 5] = [
        (82.0, 385.0, 350.0, 169.0),
        (105.0, 288.0, 286.0, 158.0),
        (133.0, 219.0, 240.0, 92.0),
        (162.0, 143.0, 196.0, 86.0),
        (207.0, 7.0, 146.0, 150.0),
    ];
    let start_arcade = |app: &mut App, venue: u32| {
        if app.data.arcade.iter().any(|d| d.venue == venue) {
            app.screen = Screen::Loading {
                until: app.time_ms + 900.0,
                venue,
                level: None,
                arcade: true,
                planning_correct: 0,
                choices: [None; 3],
            };
        }
    };
    for (i, &(x, y, w, h)) in spots.iter().enumerate() {
        let v = i as u32 + 1;
        let hover = in_rect(app.hover, x, y, w, h);
        if hover {
            draw_image_rect(&ctx, app, &format!("images/metamap/metamap_venue{v}_over.png"), x, y, w, h);
        } else if v != selected {
            draw_image_rect(&ctx, app, &format!("images/metamap/metamap_venue{v}_active.png"), x, y, w, h);
        }
        let _ = v;
    }
    // hit test topmost (last added) first
    if let Some(p) = app.release {
        for i in (0..5).rev() {
            let (x, y, w, h) = spots[i];
            if in_rect(p, x, y, w, h) {
                selected = i as u32 + 1;
                app.sfx("audio/sfx/meta_map_click.ogg");
                start_arcade(app, selected);
                return;
            }
        }
    }
    let venue = selected;
    if script_button(&ctx, app, (540.0, 540.0, 158.0, 51.0), &app.t("common.play.label"), BtnKind::PurpleLong) {
        start_arcade(app, venue);
        return;
    }
    if script_button(&ctx, app, (20.0, 550.0, 100.0, 44.0), &app.t("common.back.label"), BtnKind::GoldLong) {
        app.screen = Screen::MainMenu;
        return;
    }
    if let Screen::ArcadeSelect { selected: s } = &mut app.screen {
        *s = selected;
    }
}

pub fn draw_level_intro(app: &mut App) {
    let (venue, level, mut planning, mut choices, mut revealed, mut tip) = match &app.screen {
        Screen::LevelIntro { venue, level, planning, choices, revealed, tip } => {
            (*venue, *level, *planning, *choices, *revealed, *tip)
        }
        _ => return,
    };
    let ctx = app.ctx.clone();
    let def = match app.data.levels.iter().find(|l| l.venue == venue && l.level == Some(level)) {
        Some(d) => d.clone(),
        None => return,
    };
    if !planning {
        // FUN_00409880 (mode0 intro show): bride sprite (174,443), groom
        // (305,426) inside the bg heart frames; lets_plan_wedding planner
        // button at (190,538) 284x70. Main text sprite (+0x104): resized to
        // 800x245 at (120,100), text = texts[0] = "current_level" prefix
        // ("Level %d.%d\n\n", ctor) + introText{V}.{L}. Sprites +0x1e8 /
        // +0x234 at (160,335)/(160,360) show the passscore / masterscore
        // lines set by FUN_00409fb0(score=0, pass, high, total) — NOT the
        // noteText (that lives in the in-game Quinn bubble). The texts[3]
        // sprite (580,260) is empty in career mode.
        let bg = def.settings.s("introBG2", "assets/images/intro/intro_bg02");
        draw_image_rect(&ctx, app, &bg, 0.0, 0.0, 800.0, 600.0);
        let intro_key = format!("introText{venue}.{level}");
        // Sprite align=1 (FUN_0047e4e0): bit0 = horizontal center,
        // vertical bits (4/8) clear = top (FUN_0047d8c0 LAB block).
        // The sprite BOUNDS are resized to 800x245 at
        // (120,100) (FUN_00409880), but the text object created by
        // FUN_0047e120 stores its wrap width/height at CREATION (230x120
        // for +0x104 in builder FUN_0040b040) and nothing ever rewrites
        // those fields: resize/setPos only move the sprite bounds, and
        // setText (slot24 FUN_0047e400 -> FUN_0047e0b0 -> FUN_0047d8c0)
        // relayouts with the creation 230x120. So lines wrap at 230 and
        // <center> lines center at 120+115=235, inside the gold sheet
        // (yellow interior x~89..~, measured on intro_bg02).
        let body = app.t(&intro_key);
        let main_text = format!("{} {}.{}<br><br>{}", app.t("current_level"), venue, level, body);
        // align=1 bits (FUN_0047d8c0 LAB block): bit0 = horizontal CENTER
        // within the creation width, vertical bits (4/8) clear = TOP.
        // First baseline = bounds_y0 + ascent (Monotype 20px ~12px).
        rich_text_box(&ctx, &main_text, 120.0, 112.0, 230.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
        let pass = def.settings.f("passScore", 0.0) as i64;
        let high = def.settings.f("highScore", 0.0) as i64;
        // passscore/masterscore sprites: arial 20px at (160,335)/(160,360)
        let pass_txt = format!("{}{}", app.t("passscore"), pass);
        if !draw_text_mvec_left(&ctx, FONT_ARIAL, 20.0, "#1a1a1a", 160.0, 335.0 + 15.0, &pass_txt) {
            ctx.set_font(&format!("20px {}", FONT_ARIAL));
            ctx.set_fill_style_str("#1a1a1a");
            let _ = ctx.fill_text(&pass_txt, 160.0, 335.0 + 15.0);
        }
        let high_txt = format!("{}{}", app.t("masterscore"), high);
        if !draw_text_mvec_left(&ctx, FONT_ARIAL, 20.0, "#1a1a1a", 160.0, 360.0 + 15.0, &high_txt) {
            ctx.set_font(&format!("20px {}", FONT_ARIAL));
            ctx.set_fill_style_str("#1a1a1a");
            let _ = ctx.fill_text(&high_txt, 160.0, 360.0 + 15.0);
        }
        // portrait sprite (+0x84, Quinn_poor at score 0 per FUN_00409fb0)
        // drawn after the dialog texts (covers overflow at the frame edge)
        draw_image(&ctx, app, "images/Quinn_poor.png", 45.0, 0.0);
        let (bname, gname) = if venue <= 4 {
            (
                format!("images/character/Brides and Grooms/bfg{venue}_normal"),
                format!("images/character/Brides and Grooms/gmg{venue}_normal"),
            )
        } else {
            (
                "images/character/Brides and Grooms/gen_b1_normal".to_string(),
                "images/character/Brides and Grooms/gen_g1_normal".to_string(),
            )
        };
        let (_, _, brx, bry) = crate::ui::anim_frame_size(app, &bname);
        draw_anim(&ctx, app, &bname, 174.0 + brx, 443.0 + bry, app.time_ms, false);
        let (_, _, grx, gry) = crate::ui::anim_frame_size(app, &gname);
        draw_anim(&ctx, app, &gname, 305.0 + grx, 426.0 + gry, app.time_ms, false);
        // special intro image sprite (+0x400 at (645,395), shown when the
        // builder created it from a nonempty specialIntroImage string)
        let special_key = format!("specialIntroImage{venue}.{level}");
        let special = app.t(&special_key);
        if !special.is_empty() && special != "#####" && special != special_key {
            let (_, _, srx, sry) = crate::ui::anim_frame_size(app, &special);
            draw_anim(&ctx, app, &special, 645.0 + srx, 395.0 + sry, app.time_ms, false);
        }
        let _ = &def;
        // lets_plan_wedding planner button (190,538) 284x70
        {
            let (bx, by, bw, bh) = (190.0, 538.0, 284.0, 70.0);
            let hover = in_rect(app.hover, bx, by, bw, bh);
            let pressed = hover && app.mouse_down && app.down_pos.map(|p| in_rect(p, bx, by, bw, bh)).unwrap_or(false);
            let img = if pressed {
                "buttons/planner_btn_down.png"
            } else if hover {
                "buttons/planner_btn_hl.png"
            } else {
                "buttons/planner_btn_idle.png"
            };
            draw_image_rect(&ctx, app, img, bx, by, bw, bh);
            // original capture: label ink centers ~15px right of button center
            draw_centered_text(
                &ctx,
                &app.t("lets_plan_wedding"),
                bx + bw / 2.0 + 15.0,
                by + 42.0,
                &format!("24px {}", FONT_SCRIPT),
                "#1a1a1a",
            );
            if hover
                && app.release.map(|p| in_rect(p, bx, by, bw, bh)).unwrap_or(false)
                && app.down_pos.map(|p| in_rect(p, bx, by, bw, bh)).unwrap_or(false)
            {
                planning = true;
                app.sfx("audio/sfx/lets_plan_a_wedding_button.ogg");
            }
        }
        if let Screen::LevelIntro { planning: p, .. } = &mut app.screen {
            *p = planning;
        }
        return;
    }
    // Planning stage (SelectionDialogGenerator.lua: line1 (0,10) w100000,
    // line2 (0,65), option buttons at x=127/327/527, y=111/245/379,
    // chooseok telephone button at (800,600) 375x105 bottom-right)
    draw_image_rect(&ctx, app, "images/Wedding Panning/planner_bg.jpg", 0.0, 0.0, 800.0, 600.0);
    // SelectionDialogGenerator recording: line1 (0,10) Monotype34 black,
    // line2 (0,65) Monotype24 black. Line1 sits in the golden plaque
    // (y~3..58, center ~30): baseline 37 centers the ink in the frame
    // (same correction as the help title).
    draw_centered_text(&ctx, &app.t("selectionDialog"), 400.0, 37.0, &format!("34px {}", FONT_SCRIPT), "#000000");
    let title = app.t("selectionDialog2");
    draw_centered_text(&ctx, &title, 400.0, 80.0, &format!("24px {}", FONT_SCRIPT), "#000000");
    if tip {
        // planning_tutorial.lua (venue1/level1 only, FUN_00453870): modal
        // tip dialog over the planning screen with the option buttons not
        // yet revealed; OK button (kCenter-30, 128) runs
        // PopModal + RevealPlanningButtons. Balloon bitmap at
        // (kCenter-145, kCenter-70) = (255,330), tip text at (370,403)
        // w255 center-aligned 21px.
        // planning_tutorial.lua MakeDialog has NO frame bitmap child:
        // modal dim only (TModalWindow), then balloon/text/button per
        // Lua. (draw_dialog_frame's full-screen dialog.png here broke
        // the gold frame above the selectionDialog2 title.)
        ctx.set_fill_style_str("rgba(24,4,36,0.45)");
        ctx.fill_rect(0.0, 0.0, 800.0, 600.0);
        draw_image(&ctx, app, "images/Intro/introballoon.png", 255.0, 330.0);
        // TipFont = standardFont (fonts/monotype_corsiva.mvec) 21px black.
        // Lua Text x=370 is the CENTER of the 255 box under the
        // kHAlignCenter flag: box 242..497 sits inside the balloon body
        // (255..561 at TL 255,330).
        rich_text(&ctx, &app.t("planning_tip"), 242.0, 416.0, 255.0, FONT_SCRIPT, 21.0, "#1a1a1a", true);
        if script_button(&ctx, app, (370.0, 128.0, 100.0, 44.0), &app.t("ok"), BtnKind::GoldLong) {
            tip = false;
        }
        if let Screen::LevelIntro { tip: t, .. } = &mut app.screen {
            *t = tip;
        }
        return;
    }
    let sel = match app.data.selection.iter().find(|s| s.venue == venue && s.level == level) {
        Some(s) => s.clone(),
        None => {
            start_level(app, venue, level, 0);
            return;
        }
    };
    let cat_names: [&str; 6] = match app.i18n.lang {
        Lang::Fr => ["Entrée", "Plat", "Gâteau", "Fleurs", "Lune de miel", "Couleur"],
        Lang::En => ["Appetizer", "Meal", "Cake", "Flowers", "Honeymoon", "Color"],
    };
    // (planning_end_note center card appears during the reveal
    // animation below, then fades; no persistent panel remains)
    // Option buttons (Lua): x = 127 + ci*200, y = 111 + oi*134 (160x104 cells)
    let col_cx = [207.0, 407.0, 607.0];
    for (ci, cat) in sel.categories.iter().enumerate() {
        let cx = col_cx[ci.min(2)];
        let _ = cat_names.get(cat.cat_type.max(0) as usize).copied().unwrap_or("—");
        for (oi, opt) in cat.options.iter().enumerate() {
            let oy = 111.0 + oi as f64 * 134.0;
            let x = cx - 80.0;
            let chosen = choices[ci] == Some(oi);
            let hovered = app.release.map(|p| in_rect(p, x, oy, 160.0, 104.0)).unwrap_or(false);
            if revealed {
                // original reveal: glowing ring around the chosen
                // option's oval icon (blue if correct, red if wrong)
                if chosen {
                    ctx.set_stroke_style_str(if opt.correct { "#38b6e8" } else { "#c01818" });
                    ctx.set_line_width(5.0);
                    ctx.begin_path();
                    let _ = ctx.ellipse(cx, oy + 37.0, 58.0, 36.0, 0.0, 0.0, std::f64::consts::TAU);
                    ctx.stroke();
                    ctx.set_line_width(1.0);
                }
            } else if chosen || hovered {
                ctx.set_stroke_style_str(if chosen { "#c01818" } else { "#e8b64a" });
                ctx.set_line_width(if chosen { 4.0 } else { 2.5 });
                ctx.stroke_rect(x, oy, 160.0, 104.0);
                ctx.set_line_width(1.0);
            }
            draw_image_rect(&ctx, app, &opt.icon, cx - 52.0, oy + 6.0, 104.0, 62.0);
            // option name under the icon (original strings key per option)
            let opt_name = app.t(&opt.key);
            rich_text(&ctx, &opt_name, x + 6.0, oy + 84.0, 148.0, FONT_COMIC, 12.5, "#3a2a12", true);
            if !revealed && app.release.map(|p| in_rect(p, x, oy, 160.0, 104.0)).unwrap_or(false) {
                choices[ci] = Some(oi);
                if opt.correct {
                    app.sfx("audio/sfx/planning_right_choice.ogg");
                } else {
                    app.sfx("audio/sfx/planning_wrong_choice.ogg");
                }
            }
        }
    }
    let all_chosen = choices.iter().all(|c| c.is_some());
    let correct = sel
        .categories
        .iter()
        .zip(choices.iter())
        .filter(|(cat, ch)| ch.map(|oi| cat.options.get(oi).map(|o| o.correct).unwrap_or(false)).unwrap_or(false))
        .count();
    // chooseok telephone button (800,600) 375x105 anchored bottom-right
    {
        let (tx, ty, tw, th) = (425.0, 495.0, 375.0, 105.0);
        let hover = in_rect(app.hover, tx, ty, tw, th);
        let pressed = hover && app.down_pos.map(|p| in_rect(p, tx, ty, tw, th)).unwrap_or(false) && app.mouse_down;
        let img = if pressed {
            "buttons/telephone_btn_down.png"
        } else if hover {
            "buttons/telephone_btn_hl.png"
        } else {
            "buttons/telephone_btn_idle.png"
        };
        draw_image_rect(&ctx, app, img, tx, ty, tw, th);
        let reveal_animating =
            revealed && app.planning_reveal_at >= 0.0 && app.time_ms - app.planning_reveal_at < 1900.0;
        let lbl = app.t("telephonebutton");
        draw_centered_text(&ctx, &lbl, tx + tw / 2.0, ty + th / 2.0 + 8.0, &format!("24px {}", FONT_SCRIPT), "#1a1a1a");
        let clicked = hover
            && app.release.map(|p| in_rect(p, tx, ty, tw, th)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, tx, ty, tw, th)).unwrap_or(false);
        if clicked {
            if !revealed {
                if all_chosen {
                    revealed = true;
                    app.planning_reveal_at = app.time_ms;
                    if correct > 0 {
                        app.sfx("audio/sfx/planning_win.ogg");
                    }
                }
            } else if !reveal_animating {
                start_level_choices(app, venue, level, correct, choices);
                return;
            }
        }
    }
    if revealed {
        // Reveal animation (original): a center square card shows the
        // result briefly, and each correct card's bonus flies straight
        // into the champagne glass at top-right. Afterwards only the
        // rings + Commander button remain (no persistent panel).
        let age = if app.planning_reveal_at >= 0.0 { app.time_ms - app.planning_reveal_at } else { 1e9 };
        // Original flow: Commander plays the reveal animation, then
        // the level starts by itself (no second click needed).
        if age >= 1900.0 {
            start_level_choices(app, venue, level, correct, choices);
            return;
        }
        let total = sel.categories.len();
        let result_key = if correct >= total {
            "planning_result_perfect"
        } else if correct > 0 {
            "planning_result_okay"
        } else {
            "planning_result_bad"
        };
        if age < 1900.0 {
            // champagne glass target, top-right
            draw_image_rect(&ctx, app, "images/food/champagneglass.png", 748.0, 14.0, 20.0, 50.0);
        }
        if age < 1150.0 {
            // center square card: scales in, holds, fades out
            let scale = if age < 220.0 { 0.82 + 0.18 * (age / 220.0) } else { 1.0 };
            let alpha = if age > 850.0 { ((1150.0 - age) / 300.0).clamp(0.0, 1.0) } else { 1.0 };
            let (cw, ch) = (304.0 * scale, 288.0 * scale);
            ctx.set_global_alpha(alpha);
            draw_image_rect(
                &ctx,
                app,
                "images/Wedding Panning/planning_end_note.png",
                400.0 - cw / 2.0,
                300.0 - ch / 2.0,
                cw,
                ch,
            );
            rich_text(&ctx, &app.t(result_key), 400.0 - 100.0, 268.0, 200.0, FONT_COMIC, 12.5, BURGUNDY, true);
            let msg = crate::screens::strip_tags(&app.t_args("gotPlanningPoints", &[&(100 * correct).to_string()]));
            draw_centered_text(&ctx, &msg, 400.0, 332.0, &format!("700 16px {}", FONT_COMIC), BURGUNDY);
            ctx.set_global_alpha(1.0);
        }
        // bonuses fly from each correct card into the glass
        let mut flight = 0usize;
        for (ci, cat) in sel.categories.iter().enumerate() {
            let Some(oi) = choices[ci] else { continue };
            let Some(opt) = cat.options.get(oi) else { continue };
            if !opt.correct {
                continue;
            }
            let start = 350.0 + flight as f64 * 280.0;
            flight += 1;
            let ft = (age - start) / 750.0;
            if !(0.0..=1.0).contains(&ft) {
                continue;
            }
            let oy = 111.0 + oi as f64 * 134.0;
            let (sx, sy) = (col_cx[ci.min(2)], oy + 52.0);
            let e = ft * ft;
            let (bx, by) = (sx + (758.0 - sx) * e, sy + (40.0 - sy) * e);
            ctx.set_global_alpha(1.0 - ft * 0.35);
            draw_centered_text(
                &ctx,
                "+100",
                bx,
                by,
                &format!("700 {}px {}", (22.0 - ft * 8.0) as i64, FONT_COMIC),
                BURGUNDY,
            );
            ctx.set_global_alpha(1.0);
        }
    }
    if let Screen::LevelIntro { planning: p, choices: ch, revealed: r, tip: t, .. } = &mut app.screen {
        *p = planning;
        *ch = choices;
        *r = revealed;
        *t = tip;
    }
}

pub fn start_level(app: &mut App, venue: u32, level: u32, planning_correct: usize) {
    start_level_choices(app, venue, level, planning_correct, [None; 3]);
}

pub fn start_level_choices(
    app: &mut App,
    venue: u32,
    level: u32,
    planning_correct: usize,
    choices: [Option<usize>; 3],
) {
    // TGameLevel ctor shows the loading dialog (FUN_00439190:
    // metamap_bg + longdialog + loadscreen_quinn + "loading" text)
    // while the level loads; shown briefly here, click skips.
    app.screen = Screen::Loading {
        until: app.time_ms + 900.0,
        venue,
        level: Some(level),
        arcade: false,
        planning_correct,
        choices,
    };
}

/// Loading dialog (FUN_00439190): metamap_bg, longdialog frame,
/// loadscreen_quinn anim, "loading" text (Monotype, align center).
/// Sprite positions are register-hidden in the decompile; Quinn is
/// placed right-of-center as in the original layout.
pub fn draw_loading(app: &mut App) {
    let (until, venue, level, arcade, planning_correct, choices) = match &app.screen {
        Screen::Loading { until, venue, level, arcade, planning_correct, choices } => {
            (*until, *venue, *level, *arcade, *planning_correct, *choices)
        }
        _ => return,
    };
    if app.time_ms >= until || app.press.is_some() {
        let def = if arcade {
            app.data.arcade.iter().find(|l| l.venue == venue).cloned()
        } else {
            app.data.levels.iter().find(|l| l.venue == venue && l.level == level).cloned()
        };
        if let Some(def) = def {
            let game = Game::new(app, def, arcade, planning_correct, choices);
            app.screen = Screen::Game(Box::new(game));
        }
        return;
    }
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "images/MetaMap/metamap_bg.jpg", 0.0, 0.0, 800.0, 600.0);
    draw_image_rect(&ctx, app, "backgrounds/longdialog.png", 0.0, 0.0, 800.0, 600.0);
    // Quinn anim sprite setPos(400.0, 350.0, -1) (float consts
    // @0x5354ac/b0): anim-sprite pos IS the frame registration point
    // (ctor FUN_0043cd60 +0x90=0), so draw_anim takes (400,350) directly
    // (frame TL = 400-42, 350-219 = (358,131), upper-middle of frame)
    draw_anim(&ctx, app, "images/loading/loadscreen_quinn", 400.0, 350.0, app.time_ms, false);
    // "loading" text sprite box (305,415) 200x50 align5 Monotype36
    // (float consts @0x53549c/a0 = 305.0/415.0)
    rich_text_box(&ctx, &app.t("loading"), 305.0, 415.0, 200.0, 50.0, FONT_SCRIPT, 36.0, "#1a1a1a", true, true);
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
    let bought = draw_shop(&ctx, app, venue, false).map(|id| buy_upgrade(app, id)).unwrap_or(false);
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

pub fn draw_credits(app: &mut App, dt_ms: f64) {
    let mut scroll = match &app.screen {
        Screen::Credits { scroll } => *scroll,
        _ => return,
    };
    let text = app.credits_text.clone().unwrap_or_default();
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "credits/creditsbg.png", 0.0, 0.0, 800.0, 600.0);
    // credits.lua: title Monotype50 at (400,5), CreditsWindow
    // (0,140,800,375) Monotype16 color #6a0047, version (400,522) 20px
    draw_centered_text(&ctx, &app.t("credits"), 400.0, 36.0, &format!("50px {}", FONT_SCRIPT), "#000000");
    scroll += dt_ms * 0.03;
    ctx.save();
    ctx.begin_path();
    ctx.rect(0.0, 140.0, 800.0, 375.0);
    ctx.clip();
    let mut y = 515.0 - scroll;
    for line in text.lines() {
        if y > 120.0 && y < 540.0 {
            draw_centered_text(&ctx, line, 400.0, y, &format!("16px {}", FONT_SCRIPT), "#6a0047");
        }
        y += 22.0;
    }
    ctx.restore();
    if scroll > (text.lines().count() as f64) * 22.0 + 375.0 {
        scroll = 0.0;
    }
    draw_centered_text(&ctx, &app.t("version"), 400.0, 534.0, &format!("20px {}", FONT_SCRIPT), "#1a1a1a");
    if script_button(&ctx, app, (350.0, 540.0, 100.0, 44.0), &app.t("back"), BtnKind::GoldLong) {
        app.screen = Screen::MainMenu;
        return;
    }
    if let Screen::Credits { scroll: s } = &mut app.screen {
        *s = scroll;
    }
}

pub fn draw_highscores_screen(app: &mut App) {
    // hiscore.lua layout: hiscores_BG full, header (0,7), gamemode text
    // (405,100) with arrows (450,92)/(690,92), category (168,170) with
    // blue arrows (167,165)/(337,165), rows rank(13,y) icon(89,y+2)
    // name(110,y) score right, scroll arrows (420,225)/(420,430),
    // view button (188,501), back (400,553), right panel (470,150) with
    // server connecting/error text at (475,400).
    let mut tab_global = match &app.screen {
        Screen::HighScores { tab_global } => *tab_global,
        _ => return,
    };
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "hiscore/hiscores_BG.jpg", 0.0, 0.0, 800.0, 600.0);
    draw_image_rect(&ctx, app, "hiscore/global-hs-bb_large.png", 70.0, 140.0, 280.0, 355.0);
    // hiscore recording: header Monotype40 black at y7 (ink y15..37 in the
    // original capture); gamemode Monotype30 black centered cx602
    draw_centered_text(&ctx, &app.t("highscoreheader"), 400.0, 37.0, &format!("40px {}", FONT_SCRIPT), "#000000");
    // gamemode selector
    let mode_lbl = if app.hiscore_arcade { app.t("gamemode2") } else { app.t("gamemode1") };
    draw_centered_text(&ctx, &mode_lbl, 602.0, 123.0, &format!("30px {}", FONT_SCRIPT), "#000000");
    let arrow_btn = |ctx: &CanvasRenderingContext2d, app: &App, x: f64, y: f64, kind: &str| -> bool {
        let (up, down, over) = match kind {
            "l" => ("buttons/arrowleft_up.png", "buttons/arrowleft_down.png", "buttons/arrowleft_over.png"),
            "r" => ("buttons/arrowright_up.png", "buttons/arrowright_down.png", "buttons/arrowright_over.png"),
            "bl" => {
                ("buttons/bluearrowleft_up.png", "buttons/bluearrowleft_down.png", "buttons/bluearrowleft_over.png")
            }
            "br" => {
                ("buttons/bluearrowright_up.png", "buttons/bluearrowright_down.png", "buttons/bluearrowright_over.png")
            }
            "u" => ("buttons/arrowup_up.png", "buttons/arrowup_down.png", "buttons/arrowup_over.png"),
            _ => ("buttons/arrowdown_up.png", "buttons/arrowdown_down.png", "buttons/arrowdown_over.png"),
        };
        let (w, h) = if kind == "l" || kind == "r" {
            (84.0, 66.0)
        } else if kind == "u" || kind == "d" {
            (47.0, 43.0)
        } else {
            (43.0, 47.0)
        };
        let hover = in_rect(app.hover, x, y, w, h);
        let pressed = hover && app.mouse_down && app.down_pos.map(|p| in_rect(p, x, y, w, h)).unwrap_or(false);
        draw_image_rect(
            ctx,
            app,
            if pressed {
                down
            } else if hover {
                over
            } else {
                up
            },
            x,
            y,
            w,
            h,
        );
        hover
            && app.release.map(|p| in_rect(p, x, y, w, h)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, x, y, w, h)).unwrap_or(false)
    };
    if arrow_btn(&ctx, app, 450.0, 92.0, "l") {
        app.hiscore_arcade = !app.hiscore_arcade;
        app.hiscore_page = 0;
    }
    if arrow_btn(&ctx, app, 690.0, 92.0, "r") {
        app.hiscore_arcade = !app.hiscore_arcade;
        app.hiscore_page = 0;
    }
    // score list (local) / server state (global)
    let venue = app.hiscore_venue;
    let mut entries: Vec<(String, i64)> = Vec::new();
    if !tab_global {
        if app.hiscore_arcade {
            entries = app
                .save
                .arcade_scores
                .iter()
                .filter(|(_, _, v)| *v == venue)
                .map(|(n, s, _)| (n.clone(), *s))
                .collect();
        } else {
            entries = app
                .save
                .players
                .iter()
                .map(|p| {
                    let total: i64 =
                        p.completed.get(&venue.to_string()).map(|lv| lv.values().sum::<i64>()).unwrap_or(0);
                    (p.name.clone(), total)
                })
                .filter(|(_, s)| *s > 0)
                .collect();
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.1));
    }
    let page = app.hiscore_page;
    let cur_name = app.save.current_player.clone().unwrap_or_default();
    let mut my_rank: Option<usize> = None;
    for (i, (name, _)) in entries.iter().enumerate() {
        if *name == cur_name {
            my_rank = Some(i + 1);
        }
    }
    // category (venue) selector: hidden by the original when the list
    // is empty (no ink in captures at (168,170) in that state)
    if !entries.is_empty() {
        draw_centered_text(&ctx, venue_name(app, venue), 268.0, 185.0, &format!("20px {}", FONT_SCRIPT), BURGUNDY);
        if arrow_btn(&ctx, app, 167.0, 165.0, "bl") {
            app.hiscore_venue = if app.hiscore_venue <= 1 { 5 } else { app.hiscore_venue - 1 };
            app.hiscore_page = 0;
        }
        if arrow_btn(&ctx, app, 337.0, 165.0, "br") {
            app.hiscore_venue = if app.hiscore_venue >= 5 { 1 } else { app.hiscore_venue + 1 };
            app.hiscore_page = 0;
        }
    }
    // score rows (recording: rank right box (13,y,75), icon (89,y+2),
    // name left (110,y,220), score right box (13,y,100000 clamped to 800);
    // Mono20/Arial17 burgundy, rows y=62+25i; empty rows draw nothing)
    for i in 0..10usize {
        let idx = page * 10 + i;
        let Some((name, score)) = entries.get(idx) else { continue };
        let y = 62.0 + i as f64 * 25.0;
        draw_text_right(&ctx, FONT_SCRIPT, 20.0, BURGUNDY, 88.0, y + 15.0, &format!("{}.", idx + 1));
        draw_image_rect(&ctx, app, "hiscore/p1icon.png", 89.0, y + 2.0, 16.0, 16.0);
        draw_text_left(&ctx, FONT_SCRIPT, 20.0, BURGUNDY, 110.0, y + 15.0, name);
        draw_text_right(&ctx, FONT_ARIAL, 17.0, BURGUNDY, 800.0, y + 12.0, &score.to_string());
    }
    if entries.len() > 10 {
        if arrow_btn(&ctx, app, 420.0, 225.0, "u") && app.hiscore_page > 0 {
            app.hiscore_page -= 1;
        }
        if arrow_btn(&ctx, app, 420.0, 430.0, "d") && (app.hiscore_page + 1) * 10 < entries.len() {
            app.hiscore_page += 1;
        }
    }
    // right panel
    if tab_global {
        draw_image_rect(&ctx, app, "hiscore/global-hs-bb_small.png", 470.0, 150.0, 256.0, 206.0);
        // server/error texts: box (475,400,258,130) flags18 Mono18 black
        // (original server defunct: error state, as captured)
        rich_text_box(
            &ctx,
            &app.t("ui.dialog.highscores.global.server_error.message"),
            475.0,
            400.0,
            258.0,
            130.0,
            FONT_SCRIPT,
            18.0,
            "#000000",
            true,
            true,
        );
    } else {
        draw_image_rect(&ctx, app, "hiscore/local-hs-bb.png", 470.0, 150.0, 270.0, 297.0);
        // tab labels stacked in the panel (captured ink baselines
        // ~220/240/260 centered cx~602, Mono30)
        for (key, by) in [("localhighscores", 220.0), ("globalhighscores", 240.0), ("topplayers", 260.0)] {
            draw_centered_text(&ctx, &app.t(key), 602.0, by, &format!("30px {}", FONT_SCRIPT), "#000000");
        }
        if let Some(rank) = my_rank {
            rich_text(
                &ctx,
                &app.t_args("yourrank", &[&rank.to_string()]),
                485.0,
                175.0,
                240.0,
                FONT_COMIC,
                15.0,
                "#1a1a1a",
                true,
            );
            rich_text(&ctx, &app.t("congratshighscore"), 485.0, 205.0, 240.0, FONT_COMIC, 14.0, "#1a1a1a", true);
        }
    }
    let view_lbl = if tab_global { app.t("viewlocal") } else { app.t("viewglobal") };
    if button(&ctx, app, (188.0, 501.0, 158.0, 51.0), &view_lbl, BtnKind::PurpleLong, 24.0, FONT_SCRIPT, "#000000") {
        tab_global = !tab_global;
        app.hiscore_page = 0;
    }
    if button(&ctx, app, (350.0, 553.0, 100.0, 44.0), &app.t("back"), BtnKind::GoldLong, 24.0, FONT_SCRIPT, "#000000") {
        app.screen = Screen::MainMenu;
        return;
    }
    if let Screen::HighScores { tab_global: t } = &mut app.screen {
        *t = tab_global;
    }
}

/// game_over.lua: dialog bg (400,400 center), mainText (400,0) w300
/// Monotype24 black flags18, back/ok button (400,375) -> PopModal (album).
pub fn draw_game_over(app: &mut App) {
    let ctx = app.ctx.clone();
    draw_dialog_frame(&ctx, app, "dialog");
    rich_text_box(&ctx, &app.t("game_over"), 400.0, 0.0, 300.0, 600.0, FONT_SCRIPT, 24.0, "#000000", true, true);
    if script_button(&ctx, app, (400.0, 375.0, 100.0, 44.0), &app.t("ok"), BtnKind::GoldLong) {
        app.screen = Screen::Metamap { venue: 5, selected: 10 };
    }
}

pub fn draw_goodbye(app: &mut App) {
    let ctx = app.ctx.clone();
    draw_image_rect(&ctx, app, "bitmaps/ui/backgrounds/menu_main.jpg", 0.0, 0.0, 800.0, 600.0);
    draw_dialog_frame(&ctx, app, "dialog");
    let title = app.t("game.title");
    draw_centered_text(&ctx, &title, 400.0, 300.0, &format!("44px {}", FONT_SCRIPT), BURGUNDY);
    let cp = app.t("copyright");
    draw_centered_text(&ctx, &cp, 400.0, 340.0, &format!("15px {}", FONT_COMIC), "#1a1a1a");
    if script_button(&ctx, app, (320.0, 380.0, 160.0, 46.0), &app.t("common.play.label"), BtnKind::PurpleLong) {
        app.screen = Screen::MainMenu;
        app.music("audio/music/cannon_in_d.ogg");
    }
}

pub fn is_name_screen(app: &App) -> bool {
    matches!(app.screen, Screen::EnterName { .. })
}

pub fn canvas_css_point(app: &App, client_x: f64, client_y: f64) -> (f64, f64) {
    let rect = app.canvas.get_bounding_client_rect();
    let scale = rect.width() / 800.0;
    ((client_x - rect.left()) / scale, (client_y - rect.top()) / scale)
}
