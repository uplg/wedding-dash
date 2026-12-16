//! Wedding Dash — WASM remake entry point.
//! Canvas 800x600 logical resolution (the original), responsive letterboxed
//! scaling, pointer input (mouse + touch), localStorage saves.

// Ported routines mirror the original's signatures and index-based loops
// (slot arrays, chair indices), so these lints are noise here.
#![allow(clippy::too_many_arguments, clippy::type_complexity, clippy::needless_range_loop)]

mod assets;
mod audio;
mod bot_api;
mod data;
mod game;
mod screens;
mod state;
#[cfg(test)]
mod tests;
mod ui;

use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlCanvasElement, HtmlInputElement, KeyboardEvent, PointerEvent};

use state::{App, H, Lang, Screen, W};

thread_local! {
    /// handle for the cheatmode-only bot API (bot_api.rs)
    static BOT_APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) };
}

struct Shared {
    app: Rc<RefCell<App>>,
    raf_closure: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>,
    last_ts: Rc<RefCell<f64>>,
    last_dump: Rc<RefCell<f64>>,
}

fn schedule(shared: Rc<Shared>) {
    let slot = shared.clone();
    let closure = Closure::wrap(Box::new(move |ts: f64| {
        let _taken = slot.raf_closure.borrow_mut().take();
        step(&slot, ts);
        schedule(slot.clone());
    }) as Box<dyn FnMut(f64)>);
    let app = shared.app.borrow();
    let _ = app.window.request_animation_frame(closure.as_ref().unchecked_ref());
    *shared.raf_closure.borrow_mut() = Some(closure);
}

fn schedule_frame(shared: &Rc<Shared>) {
    schedule(shared.clone());
}

fn resize(app: &mut App) {
    let win = &app.window;
    // #wrap is the viewport minus the safe-area insets (status bar, home
    // indicator, notch): the game must not sit under them
    let wrap = win.document().and_then(|d| d.get_element_by_id("wrap"));
    let (mut iw, mut ih) = wrap.map(|w| (w.client_width() as f64, w.client_height() as f64)).unwrap_or((0.0, 0.0));
    if iw < 1.0 || ih < 1.0 {
        iw = win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(800.0);
        ih = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(600.0);
    }
    let scale = (iw / W).min(ih / H);
    app.scale = scale;
    app.dpr = win.device_pixel_ratio().min(2.0);
    let css_w = (W * scale).round();
    let css_h = (H * scale).round();
    // called every frame (see step): only touch the canvas when its size
    // changes, as setting width/height clears it
    let (pw, ph) = ((css_w * app.dpr) as u32, (css_h * app.dpr) as u32);
    if app.canvas.width() == pw && app.canvas.height() == ph {
        return;
    }
    app.canvas.set_width(pw);
    app.canvas.set_height(ph);
    let _ = app.canvas.style().set_property("width", &format!("{css_w}px"));
    let _ = app.canvas.style().set_property("height", &format!("{css_h}px"));
}

/// End of the active press at `p`. After a touch nothing is hovered any
/// more (there is no pointer left on screen), unlike a mouse: the hover
/// goes away at the end of the frame that handles the release.
fn release_pointer(app: &mut App, p: (f64, f64), touch: bool) {
    app.active_pointer = None;
    app.mouse = p;
    app.hover = p;
    app.mouse_down = false;
    app.release = Some(p);
    if !app.options_open {
        with_game(app, |app, g| g.on_mouse_up(app, p));
    }
    // not right away: this frame's buttons still need the pointer over
    // them to take the click (step() clears the hover once they have)
    app.hover_ends = touch;
}

/// Nothing under the pointer: buttons and guests lose their highlight.
/// `app.release` keeps its point, so this frame's click still lands.
fn clear_hover(app: &mut App) {
    const NOWHERE: (f64, f64) = (-1000.0, -1000.0);
    app.hover = NOWHERE;
    if !app.options_open {
        with_game(app, |app, g| g.on_mouse_move(app, NOWHERE));
    }
}

pub(crate) fn with_game<F: FnOnce(&mut App, &mut crate::game::Game)>(app: &mut App, f: F) {
    if !matches!(app.screen, Screen::Game(_)) {
        return;
    }
    let taken = std::mem::replace(&mut app.screen, Screen::Taken);
    if let Screen::Game(mut g) = taken {
        f(app, &mut g);
        if matches!(app.screen, Screen::Taken) {
            app.screen = Screen::Game(g);
        }
    }
}

fn step(shared: &Shared, ts: f64) {
    let mut last = shared.last_ts.borrow_mut();
    let dt = if *last == 0.0 { 16.0 } else { (ts - *last).clamp(0.0, 100.0) };
    *last = ts;
    drop(last);
    let mut app = shared.app.borrow_mut();
    // the game area can change size without a `resize` event: an installed
    // iOS app settles its safe-area insets after the first layout, and the
    // canvas kept the first, taller size (its bottom cut off the screen)
    resize(&mut app);
    // a bot-driven level owns the clock (wd_advance), so runs are reproducible
    if !app.bot_frozen {
        app.time_ms += dt;
    }
    // transform: logical 800x600 -> backing store
    let bw = app.canvas.width() as f64;
    let bh = app.canvas.height() as f64;
    let ctx = app.ctx.clone();
    let _ = ctx.set_transform(bw / W, 0.0, 0.0, bh / H, 0.0, 0.0);
    ctx.set_global_alpha(1.0);
    ctx.set_fill_style_str("#1a0b26");
    ctx.fill_rect(0.0, 0.0, W, H);

    // While the options dialog is open, the underlying screen must not
    // react to this frame's press/release (buttons under the dialog would
    // otherwise fire on the same click). Stash them, restore for options.
    let saved_press = app.press.take();
    let saved_release = app.release.take();
    let options_was_open = app.options_open;
    if options_was_open {
        // press/release stay cleared during the screen draw below
    } else {
        app.press = saved_press;
        app.release = saved_release;
    }
    // dispatch screen (by kind copy, then take Game out to split borrows)
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Splash,
        MainMenu,
        ChoosePlayer,
        EnterName,
        Comic,
        Metamap,
        ArcadeSelect,
        LevelIntro,
        Shop,
        Help,
        Credits,
        HighScores,
        GameOver,
        Loading,
        Goodbye,
        Game,
        Taken,
    }
    let kind = match &app.screen {
        Screen::Splash { .. } => Kind::Splash,
        Screen::MainMenu => Kind::MainMenu,
        Screen::ChoosePlayer { .. } => Kind::ChoosePlayer,
        Screen::EnterName { .. } => Kind::EnterName,
        Screen::Comic { .. } => Kind::Comic,
        Screen::Metamap { .. } => Kind::Metamap,
        Screen::ArcadeSelect { .. } => Kind::ArcadeSelect,
        Screen::LevelIntro { .. } => Kind::LevelIntro,
        Screen::Shop { .. } => Kind::Shop,
        Screen::Help { .. } => Kind::Help,
        Screen::Credits { .. } => Kind::Credits,
        Screen::HighScores { .. } => Kind::HighScores,
        Screen::GameOver => Kind::GameOver,
        Screen::Loading { .. } => Kind::Loading,
        Screen::Goodbye => Kind::Goodbye,
        Screen::Game(_) => Kind::Game,
        Screen::Taken => Kind::Taken,
    };
    match kind {
        Kind::Splash => screens::draw_splash(&mut app, dt),
        Kind::MainMenu => screens::draw_main_menu(&mut app),
        Kind::ChoosePlayer => screens::draw_choose_player(&mut app),
        Kind::EnterName => screens::draw_enter_name(&mut app),
        Kind::Comic => screens::draw_comic(&mut app, dt),
        Kind::Metamap => screens::draw_metamap(&mut app),
        Kind::ArcadeSelect => screens::draw_arcade_select(&mut app),
        Kind::LevelIntro => screens::draw_level_intro(&mut app),
        Kind::Shop => screens::draw_shop_screen(&mut app),
        Kind::Help => screens::draw_help_screen(&mut app),
        Kind::Credits => screens::draw_credits(&mut app, dt),
        Kind::HighScores => screens::draw_highscores_screen(&mut app),
        Kind::GameOver => screens::draw_game_over(&mut app),
        Kind::Loading => screens::draw_loading(&mut app),
        Kind::Goodbye => screens::draw_goodbye(&mut app),
        Kind::Game => {
            let taken = std::mem::replace(&mut app.screen, Screen::Taken);
            if let Screen::Game(mut g) = taken {
                if !app.options_open && !app.bot_frozen {
                    g.update(&mut app, dt);
                }
                g.draw(&mut app);
                if matches!(app.screen, Screen::Taken) {
                    app.screen = Screen::Game(g);
                }
            }
        }
        Kind::Taken => {}
    }
    if options_was_open {
        app.press = saved_press;
        app.release = saved_release;
    }
    if app.options_open && ui::draw_options(&app.ctx.clone(), &mut app) {
        app.options_open = false;
    }
    // overflow sweep (cheatmode, bot API): texts of this frame; overlaps
    // only outside live play, where score floaters overlap on purpose
    let live_play =
        matches!(&app.screen, Screen::Game(g) if g.overlay.is_none() && g.state == game::LevelState::Playing);
    ui::check_frame_texts(!live_play);
    if !screens::is_name_screen(&app) {
        screens::hide_name_input(&app);
    }
    app.audio.tick(&app.assets);
    // Cheatmode-gated debug state dump for automated playthrough tests.
    if app.save.cheatmode {
        let due = {
            let mut ld = shared.last_dump.borrow_mut();
            if ts - *ld > 200.0 {
                *ld = ts;
                true
            } else {
                false
            }
        };
        if due && let Screen::Game(g) = &app.screen {
            let json = g.debug_json(&app);
            if let Some(ls) = app.window.local_storage().ok().flatten() {
                let _ = ls.set_item("wedding-dash-debug", &json);
            }
        }
    }
    app.press = None;
    app.release = None;
    if std::mem::take(&mut app.hover_ends) && !app.mouse_down {
        clear_hover(&mut app);
    }
    if !app.mouse_down {
        app.down_pos = None;
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    spawn_local(async {
        let window = web_sys::window().expect("window");
        let document = window.document().expect("document");
        let canvas_el = document.get_element_by_id("game").expect("canvas#game");
        let canvas: HtmlCanvasElement = canvas_el.dyn_into().expect("canvas");
        let ctx = canvas.get_context("2d").ok().flatten().and_then(|v| v.dyn_into().ok()).expect("2d context");

        // fetch asset index
        let index_json = assets::fetch_text(&window, "assets/index.json").await.unwrap_or_else(|| "{}".to_string());
        let anims: std::collections::HashMap<String, crate::data::AnimDef> =
            serde_json::from_str(crate::data::ANIMS_JSON).unwrap_or_default();
        let mut assets = assets::Assets::new(window.clone(), &index_json, anims);
        // .mvec font metrics for exact text layout (FUN_004b05d0 records)
        for name in ["monotype_corsiva", "arial", "comic_book"] {
            if let Some(arr) = assets::fetch_bytes(&window, &format!("assets/fonts/{name}.mvec")).await
                && let Some(fm) = assets::FontMetrics::parse(&arr.to_vec())
            {
                assets.fonts.insert(name.to_string(), fm);
            }
        }
        ui::set_font_metrics(assets.fonts.clone());
        // eager asset loading like the original: without this, lazily
        // requested anim sheets make walking characters pop out of
        // existence until their sheet arrives
        assets.preload_sheets();
        assets.preload_all_images();
        let levels_data: crate::data::LevelsFile = serde_json::from_str(crate::data::LEVELS_JSON).expect("levels.json");
        let nav_lang = window.navigator().language().unwrap_or_default();
        let mut app = App {
            window: window.clone(),
            canvas: canvas.clone(),
            ctx,
            assets,
            audio: audio::AudioEngine::new(),
            data: levels_data,
            i18n: state::I18n::new(nav_lang.to_lowercase().starts_with("fr")),
            save: state::SaveData::default(),
            screen: Screen::Splash { t: 0.0 },
            scale: 1.0,
            dpr: 1.0,
            mouse: (0.0, 0.0),
            mouse_down: false,
            hover: (-100.0, -100.0),
            active_pointer: None,
            hover_ends: false,
            press: None,
            down_pos: None,
            release: None,
            time_ms: 0.0,
            rng: 0x9E3779B97F4A7C15 ^ (js_sys::Date::now() as u64),
            name_input: None,
            options_open: false,
            quit_confirm: false,
            hiscore_page: 0,
            hiscore_venue: 1,
            hiscore_arcade: false,
            started: false,
            bot_frozen: false,
            planning_reveal_at: -1.0,
            credits_text: None,
        };
        let save = app.load_save();
        if let Some(lang) = &save.lang {
            app.i18n.lang = if lang == "fr" { Lang::Fr } else { Lang::En };
        }
        app.save = save;
        app.apply_audio_settings();
        resize(&mut app);

        // name input element (hidden unless EnterName screen)
        let input_el = document.create_element("input").ok();
        let name_input: Option<HtmlInputElement> = input_el.and_then(|e| e.dyn_into().ok());
        if let Some(input) = &name_input {
            let _ = input.style().set_property("position", "fixed");
            let _ = input.style().set_property("z-index", "10");
            let _ = input.style().set_property("display", "none");
            let _ = input.style().set_property("border", "2px solid #8a7a5a");
            let _ = input.style().set_property("border-radius", "6px");
            let _ = input.style().set_property("padding", "4px 8px");
            let _ = input.style().set_property("background", "rgba(255,255,255,0.92)");
            // the page disables text selection; on iOS that can make an
            // input refuse typing unless it opts back in
            let _ = input.style().set_property("-webkit-user-select", "text");
            let _ = input.style().set_property("user-select", "text");
            let _ = document.body().map(|b| b.append_child(input));
        }
        app.name_input = name_input;
        app.started = true;

        let shared = Rc::new(Shared {
            app: Rc::new(RefCell::new(app)),
            raf_closure: Rc::new(RefCell::new(None)),
            last_ts: Rc::new(RefCell::new(0.0)),
            last_dump: Rc::new(RefCell::new(0.0)),
        });
        BOT_APP.with(|b| *b.borrow_mut() = Some(shared.app.clone()));

        // save-code check for the restore dialog (index.html)
        {
            let closure = Closure::wrap(
                Box::new(|code: String| state::decode_save_code(&code).is_some()) as Box<dyn Fn(String) -> bool>
            );
            let _ = js_sys::Reflect::set(&window, &"wdValidSaveCode".into(), closure.as_ref());
            closure.forget();
        }

        // credits text preload
        {
            let shared2 = shared.clone();
            let win = shared.app.borrow().window.clone();
            spawn_local(async move {
                if let Some(text) = assets::fetch_text(&win, "assets/credits/credits.txt").await {
                    shared2.app.borrow_mut().credits_text = Some(text);
                }
            });
        }

        // pointer events: one pointer drives the game at a time. Every
        // other pointer (second finger, resting palm) is ignored from its
        // press to its release, so it can neither move nor drop a drag.
        {
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move |ev: PointerEvent| {
                ev.prevent_default();
                let mouse = ev.pointer_type() == "mouse";
                if mouse && ev.button() != 0 {
                    return;
                }
                let mut app = s.app.borrow_mut();
                // while a pointer is pressing, further fingers are ignored.
                // A mouse press or a first finger (primary: no other touch
                // on screen) always takes over, so a release the browser
                // never delivered cannot leave the game deaf.
                if app.active_pointer.is_some() && !mouse && !ev.is_primary() {
                    return;
                }
                app.active_pointer = Some(ev.pointer_id());
                app.audio.ensure();
                app.audio.preload_sfx(&app.assets);
                let p = screens::canvas_css_point(&app, ev.client_x() as f64, ev.client_y() as f64);
                app.mouse = p;
                app.hover = p;
                app.mouse_down = true;
                app.press = Some(p);
                app.down_pos = Some(p);
                if !app.options_open {
                    with_game(&mut app, |app, g| g.on_mouse_down(app, p));
                }
            }) as Box<dyn FnMut(PointerEvent)>);
            let _ = canvas.add_event_listener_with_callback("pointerdown", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        {
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move |ev: PointerEvent| {
                let mut app = s.app.borrow_mut();
                if app.active_pointer.is_some_and(|id| id != ev.pointer_id()) {
                    return;
                }
                let p = screens::canvas_css_point(&app, ev.client_x() as f64, ev.client_y() as f64);
                app.mouse = p;
                app.hover = p;
                // always forwarded: besides dragging, the move handler drives
                // the guest hover highlight (slot14), which needs no button
                if !app.options_open {
                    with_game(&mut app, |app2, g| g.on_mouse_move(app2, p));
                }
            }) as Box<dyn FnMut(PointerEvent)>);
            let _ = canvas.add_event_listener_with_callback("pointermove", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        {
            // release, on the canvas or anywhere in the page (a release
            // outside the canvas must still drop a dragged guest), and
            // pointercancel (the system took the touch over): same handling
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move |ev: PointerEvent| {
                let mut app = s.app.borrow_mut();
                if app.active_pointer != Some(ev.pointer_id()) {
                    return;
                }
                let p = screens::canvas_css_point(&app, ev.client_x() as f64, ev.client_y() as f64);
                release_pointer(&mut app, p, ev.pointer_type() != "mouse");
            }) as Box<dyn FnMut(PointerEvent)>);
            let win = web_sys::window().expect("window");
            let _ = win.add_event_listener_with_callback("pointerup", closure.as_ref().unchecked_ref());
            let _ = win.add_event_listener_with_callback("pointercancel", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        {
            // the pointer left the canvas: nothing is hovered any more.
            // A lifted finger "leaves" too, right after its release: like
            // there, the hover only ends with the frame (the click first)
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move |_ev: PointerEvent| {
                let mut app = s.app.borrow_mut();
                if !app.mouse_down {
                    app.hover_ends = true;
                }
            }) as Box<dyn FnMut(PointerEvent)>);
            let _ = canvas.add_event_listener_with_callback("pointerleave", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        {
            // no browser menu over the game (right click, long press)
            let closure = Closure::wrap(Box::new(move |ev: web_sys::Event| ev.prevent_default()) as Box<dyn FnMut(_)>);
            let _ = canvas.add_event_listener_with_callback("contextmenu", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        {
            // page hidden (app switch, tab change, screen lock): drop any
            // press, pause a running level and silence the audio; the
            // audio resumes when the page is back
            let s = shared.clone();
            let doc = document.clone();
            let closure = Closure::wrap(Box::new(move || {
                let mut app = s.app.borrow_mut();
                if doc.hidden() {
                    if app.active_pointer.is_some() || app.mouse_down {
                        let p = app.mouse;
                        release_pointer(&mut app, p, true);
                    }
                    if !app.bot_frozen {
                        with_game(&mut app, |app2, g| g.pause_if_playing(app2));
                    }
                    app.audio.suspend();
                } else {
                    app.audio.resume();
                }
            }) as Box<dyn FnMut()>);
            let _ = document.add_event_listener_with_callback("visibilitychange", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        // keyboard
        {
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
                let mut app = s.app.borrow_mut();
                // typing in a text field (player name, save code) is not a shortcut
                let typing = ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|e| matches!(e.tag_name().as_str(), "INPUT" | "TEXTAREA"));
                if typing || screens::is_name_screen(&app) {
                    return;
                }
                // slot18 debug keys (FUN_00445f20) when cheatmode is on
                if app.save.cheatmode
                    && let Some(ch) = ev.key().chars().next()
                {
                    let lc = ch.to_ascii_lowercase();
                    if matches!(
                        lc,
                        '1' | '2' | 'w' | 'l' | 'm' | 'j' | 'k' | 'q' | 'c' | 'd' | 'a' | 's' | 'n' | 'e' | '7'
                    ) {
                        with_game(&mut app, |app2, g| g.debug_key(app2, lc));
                        return;
                    }
                }
                match ev.code().as_str() {
                    "Space" => {
                        ev.prevent_default();
                        if ev.repeat() {
                            return;
                        }
                        with_game(&mut app, |app, g| g.switch_server(app));
                    }
                    "Escape" | "KeyP" => {
                        if app.options_open {
                            app.options_open = false;
                        } else {
                            // with_game() already checked we are in a level
                            // (app.screen is Screen::Taken inside the closure)
                            with_game(&mut app, |app2, g| g.toggle_pause(app2));
                        }
                    }
                    "KeyM" => {
                        app.save.muted = !app.save.muted;
                        app.audio.muted = app.save.muted;
                        app.audio.sync_gains();
                        app.store_save();
                    }
                    _ => {}
                }
            }) as Box<dyn FnMut(KeyboardEvent)>);
            let _ = window.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        // resize
        {
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move || {
                let mut app = s.app.borrow_mut();
                resize(&mut app);
            }) as Box<dyn FnMut()>);
            let _ = window.add_event_listener_with_callback("resize", closure.as_ref().unchecked_ref());
            closure.forget();
        }
        // name input Enter
        if let Some(input) = shared.app.borrow().name_input.clone() {
            let s = shared.clone();
            let closure = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
                if ev.key() == "Enter" {
                    let mut app = s.app.borrow_mut();
                    if screens::is_name_screen(&app)
                        && let Some(inp) = app.name_input.clone()
                    {
                        let v = inp.value();
                        screens::submit_name(&mut app, &v);
                    }
                }
            }) as Box<dyn FnMut(KeyboardEvent)>);
            let _ = input.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());
            closure.forget();
        }

        if let Some(loading) = document.get_element_by_id("loading") {
            let _ = loading.set_attribute("style", "display:none");
        }
        schedule_frame(&shared);
    });
}
