//! Local high scores, game over and goodbye screens.

use super::*;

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
    // hiscore.lua: the tab title and the 10 rows are children of
    // "leftpanel" (70,140, w 302), so their recorded positions are relative
    // to it: title (120,0) centred over the rest of the panel; rank right in
    // (13,y,75), icon (89,y+2), name left (110,y,220), score right-aligned
    // on the panel edge; rows y = 62 + 25 i (Mono20 / Arial17, burgundy)
    const PX: f64 = 70.0;
    const PY: f64 = 140.0;
    const PW: f64 = 302.0;
    let title_key = if tab_global { "globalhighscores" } else { "localhighscores" };
    draw_centered_text(
        &ctx,
        &app.t(title_key),
        PX + 120.0 + (PW - 120.0) / 2.0,
        PY + 28.0,
        &format!("30px {}", FONT_SCRIPT),
        BURGUNDY,
    );
    for i in 0..10usize {
        let idx = page * 10 + i;
        let Some((name, score)) = entries.get(idx) else { continue };
        let y = PY + 62.0 + i as f64 * 25.0;
        draw_text_right(&ctx, FONT_SCRIPT, 20.0, BURGUNDY, PX + 88.0, y + 15.0, &format!("{}.", idx + 1));
        draw_image_rect(&ctx, app, "hiscore/p1icon.png", PX + 89.0, y + 2.0, 16.0, 16.0);
        draw_text_left(&ctx, FONT_SCRIPT, 20.0, BURGUNDY, PX + 110.0, y + 15.0, name);
        draw_text_right(&ctx, FONT_ARIAL, 17.0, BURGUNDY, PX + PW, y + 12.0, &score.to_string());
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
        // "yourrank" (10,15) and "congratulations" (10,50) are children of
        // the right panel (470,150), Mono26 burgundy, centred
        if let Some(rank) = my_rank {
            let w = 250.0;
            rich_text_box(
                &ctx,
                &app.t_args("yourrank", &[&rank.to_string()]),
                480.0,
                165.0,
                w,
                30.0,
                FONT_SCRIPT,
                26.0,
                BURGUNDY,
                true,
                false,
            );
            rich_text_box(
                &ctx,
                &app.t("congratshighscore"),
                480.0,
                200.0,
                w,
                120.0,
                FONT_SCRIPT,
                26.0,
                BURGUNDY,
                true,
                false,
            );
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
    // game_over.lua positions are centre-anchored (x 400 = screen centre):
    // the 300-wide text box and the OK button are centred on x = 400
    rich_text_box(&ctx, &app.t("game_over"), 250.0, 0.0, 300.0, 600.0, FONT_SCRIPT, 24.0, "#000000", true, true);
    if script_button(&ctx, app, (350.0, 375.0, 100.0, 44.0), &app.t("ok"), BtnKind::GoldLong) {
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
