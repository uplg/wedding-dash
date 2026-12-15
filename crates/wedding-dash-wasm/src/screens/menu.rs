//! Main menu, quit confirmation, player selection and name entry.

use super::*;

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
        open_code_dialog(app, false);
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
    ) {
        open_code_dialog(app, true);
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
pub(super) fn draw_yesno_quit(app: &mut App, ctx: &CanvasRenderingContext2d) {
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
pub fn is_name_screen(app: &App) -> bool {
    matches!(app.screen, Screen::EnterName { .. })
}

/// Save-code dialog: shows the code to copy, or asks for one to restore.
/// It is an HTML overlay (index.html, `wdCodeDialog`) rather than the
/// browser's prompt(), which an installed iOS app cannot type into.
fn open_code_dialog(app: &App, restore: bool) {
    use wasm_bindgen::{JsCast, JsValue};
    let opts = js_sys::Object::new();
    let set = |key: &str, value: JsValue| {
        let _ = js_sys::Reflect::set(&opts, &key.into(), &value);
    };
    set("restore", restore.into());
    set("title", app.t(if restore { "restorestate_prompt" } else { "savestate_code" }).into());
    set("value", if restore { String::new() } else { app.export_save_code() }.into());
    set("aux", app.t(if restore { "restorestate_paste" } else { "savestate_copy" }).into());
    set("auxDone", app.t("savestate_copied").into());
    set("invalid", app.t("restorestate_invalid").into());
    set("ok", app.t("common.ok.label").into());
    set("cancel", app.t("common.cancel.label").into());
    let window = app.window.clone();
    let Some(open) =
        js_sys::Reflect::get(&window, &"wdCodeDialog".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok())
    else {
        return;
    };
    let Some(answer) = open.call1(&JsValue::NULL, &opts).ok().and_then(|p| p.dyn_into::<js_sys::Promise>().ok()) else {
        return;
    };
    if !restore {
        return;
    }
    // resolves with the code once it is valid and confirmed (null: cancelled)
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(code) = wasm_bindgen_futures::JsFuture::from(answer).await
            && let Some(code) = code.as_string()
            && crate::state::import_save_code(&window, &code)
        {
            let loc = window.location();
            let _ = loc.set_search("");
            let _ = loc.reload();
        }
    });
}
