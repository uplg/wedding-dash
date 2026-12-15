//! Shared dialogs: frame, upgrade shop, options and help pages.

use super::*;

pub fn draw_dialog_frame(ctx: &CanvasRenderingContext2d, app: &App, kind: &str) {
    let path = match kind {
        "long" => "backgrounds/longdialog.png",
        "tall" => "backgrounds/talldialog.png",
        "short" => "backgrounds/shortdialog.png",
        _ => "backgrounds/dialog.png",
    };
    // soft dim, then the ornate frame image
    ctx.set_fill_style_str("rgba(24,4,36,0.45)");
    ctx.fill_rect(0.0, 0.0, W, H);
    draw_image_rect(ctx, app, path, 0.0, 0.0, W, H);
}
pub fn upgrade_cost(_id: i64, _items: &[crate::data::UpgradeItem]) -> i64 {
    // Original (`TUpgradeDialog`, `FUN_00421440`): upgrades are a free
    // choice of 1 among up to 3 offered items (priority list, prereq owned).
    // No cost exists anywhere in the binary or the Lua upgrade tables.
    0
}
/// The upgrades the shop offers now (FUN_00421440): the first three of the
/// priority list that are not owned yet and whose prerequisite is owned.
/// Career uses UpgradePriorityVenue%d, Endless ArcadeUpgradePriorityVenue%d.
/// The career lists hold 17 upgrades for 24 shops: it ends up empty.
pub fn shop_offers(app: &App, venue: u32, arcade: bool) -> Vec<i64> {
    let priority: Vec<i64> = if arcade {
        app.data.upgrades.priority_arcade.clone().unwrap_or_default()
    } else {
        app.data.upgrades.priority_career.get(&venue.to_string()).cloned().unwrap_or_default()
    };
    let owned: Vec<i64> =
        app.player().map(|p| if arcade { p.arcade_upgrades.clone() } else { p.upgrades.clone() }).unwrap_or_default();
    let items = &app.data.upgrades.items;
    priority
        .into_iter()
        .filter(|id| !owned.contains(id))
        .filter(|id| {
            items
                .iter()
                .find(|i| i.description == format!("upgrade_{}", id))
                .is_some_and(|item| item.prereq <= 0 || owned.contains(&item.prereq))
        })
        .take(3)
        .collect()
}
/// Returns Some(id) if an upgrade was bought this frame.
/// upgrade1.lua: longdialog bg, title (0,120), 3 row buttons
/// (185,150/256/362, 425x100 item frames), click grants (UpgradeIt+SaveUpgrade).
pub fn draw_shop(ctx: &CanvasRenderingContext2d, app: &mut App, venue: u32, in_game: bool) -> Option<i64> {
    draw_dialog_frame(ctx, app, "long");
    let title = app.t("selectupgrade");
    // upgrade1 recording: Monotype30 black at y120 (baseline ~139)
    draw_centered_text(ctx, &title, 400.0, 139.0, &format!("30px {}", FONT_SCRIPT), "#000000");
    // FUN_00421440: career uses UpgradePriorityVenue%d, arcade uses
    // ArcadeUpgradePriorityVenue%d; the in-game overlay only opens from
    // the arcade HUD button (FUN_00440310), so in_game means arcade here.
    let offers = shop_offers(app, venue, in_game);
    let items = app.data.upgrades.items.clone();
    let mut bought: Option<i64> = None;
    for (shown, id) in offers.iter().enumerate() {
        let Some(item) = items.iter().find(|i| i.description == format!("upgrade_{}", id)) else {
            continue;
        };
        let y = 150.0 + shown as f64 * 106.0;
        draw_image_rect(ctx, app, &item.icon, 185.0, y, 425.0, 100.0);
        let desc = app.t(&item.description);
        rich_text(ctx, &desc, 198.0, y + 34.0, 265.0, FONT_COMIC, 15.0, "#1a1a1a", false);
        if app.release.map(|p| in_rect(p, 185.0, y, 425.0, 100.0)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, 185.0, y, 425.0, 100.0)).unwrap_or(false)
        {
            bought = Some(*id);
        }
    }
    // No center text when the list is exhausted: upgrade1.lua has only
    // the title + 3 buttons (hidden when offered id < 1, FUN_00421440)
    // + OK, so an exhausted shop is just the empty dialog.
    let _ = in_game;
    bought
}
/// Grant upgrade `id` to the profile: the Endless list when `arcade`.
pub fn buy_upgrade(app: &mut App, id: i64, arcade: bool) -> bool {
    let items = app.data.upgrades.items.clone();
    let cost = upgrade_cost(id, &items);
    let ok = match app.player_mut() {
        Some(p) if p.balance() >= cost => {
            let list = if arcade { &mut p.arcade_upgrades } else { &mut p.upgrades };
            if list.contains(&id) {
                false
            } else {
                p.spent += cost;
                list.push(id);
                true
            }
        }
        _ => false,
    };
    if ok {
        app.sfx("audio/sfx/wedding_planning_bonus.ogg");
        app.store_save();
    } else {
        app.sfx("audio/sfx/planning_lose.ogg");
    }
    ok
}
pub fn draw_options(ctx: &CanvasRenderingContext2d, app: &mut App) -> bool {
    // options.lua layout: sfx slider (290,170) label (220,175); music
    // slider (290,240) label (220,245); fullscreen checkbox (250,310)
    // label (300,320); mutebox (425,310) label (475,320);
    // back (260,370), credits (425,370). Returns true when closing.
    draw_dialog_frame(ctx, app, "dialog");
    let mut close = false;
    // sliders: sfx (290,170), music (290,240); rail 260 wide, knob 26
    for (i, (key, y)) in [("ui.dialog.options.sfxlevel.label", 170.0), ("ui.dialog.options.musiclevel.label", 240.0)]
        .into_iter()
        .enumerate()
    {
        draw_text_left(ctx, FONT_COMIC, 19.0, "#1a1a1a", 220.0, y + 22.0, &app.t(key));
        draw_image_rect(ctx, app, "buttons/sliderrail.png", 290.0, y, 260.0, 60.0);
        let val = if i == 0 { app.save.sfx_volume } else { app.save.music_volume };
        let kx = 290.0 + val * (260.0 - 26.0);
        draw_image_rect(ctx, app, "buttons/sliderknob.png", kx, y, 26.0, 60.0);
        if app.mouse_down && in_rect(app.hover, 288.0, y, 264.0, 60.0) {
            let v = ((app.hover.0 - 290.0) / (260.0 - 26.0)).clamp(0.0, 1.0);
            if i == 0 {
                app.save.sfx_volume = v;
                app.audio.sfx_volume = v;
            } else {
                app.save.music_volume = v;
                app.audio.music_volume = v;
            }
            app.audio.sync_gains();
            app.store_save();
        }
    }
    // checkboxes: fullscreen (250,310), mute (425,310), 43x43
    for (i, (key, x)) in [("ui.dialog.options.fullscreen.label", 250.0), ("ui.dialog.options.mutesound.label", 425.0)]
        .into_iter()
        .enumerate()
    {
        let on = if i == 0 { is_fullscreen(app) } else { app.save.muted };
        let img = if on { "buttons/checkdown.png" } else { "buttons/checkup.png" };
        draw_image_rect(ctx, app, img, x, 310.0, 43.0, 43.0);
        draw_text_left(ctx, FONT_COMIC, 19.0, "#1a1a1a", x + 50.0, 332.0, &app.t(key));
        if app.release.is_some_and(|p| in_rect(p, x, 310.0, 175.0, 43.0)) {
            if i == 0 {
                toggle_fullscreen(app);
            } else {
                app.save.muted = !app.save.muted;
                app.audio.muted = app.save.muted;
                app.audio.sync_gains();
                app.store_save();
            }
            app.sfx("audio/sfx/main_click.ogg");
        }
    }
    if script_button(ctx, app, (260.0, 370.0, 130.0, 44.0), &app.t("common.ok.label"), BtnKind::GoldLong) {
        close = true;
    }
    if script_button(ctx, app, (425.0, 370.0, 130.0, 44.0), &app.t("credits"), BtnKind::GoldLong) {
        app.options_open = false;
        app.screen = Screen::Credits { scroll: 0.0 };
    }
    // port additions (language toggle, save/restore) live in the main
    // menu instead: the original options layout ends at the OK/Credits row
    close
}
pub(super) fn is_fullscreen(app: &App) -> bool {
    app.window.document().map(|d| d.fullscreen_element().is_some()).unwrap_or(false)
}
pub(super) fn toggle_fullscreen(app: &App) {
    if let Some(doc) = app.window.document() {
        if doc.fullscreen_element().is_some() {
            doc.exit_fullscreen();
        } else if let Some(el) = doc.document_element() {
            let _ = el.request_fullscreen();
        }
    }
}
/// 4-page help book. Returns Some(true) for back-arrow handled by caller via `page` mut.
pub fn draw_help(ctx: &CanvasRenderingContext2d, app: &mut App, page: &mut usize) -> bool {
    // helpmenu1-4.lua layouts: helppage bg, title (0,8) w100000,
    // prev (330,497) / next (470,497) arrows 84x66, paginate (400,457),
    // close (650,501) 100x44. Returns true when Close clicked.
    draw_image_rect(ctx, app, "backgrounds/helppage.jpg", 0.0, 0.0, W, H);
    let pg = *page;
    // helpmenu1 recording: title Monotype36 black at y8; headers
    // Monotype20 black; body Arial14 black. Plaque in helppage.jpg
    // spans y0..59 (center ~29.5): baseline 38 centers the ink in it.
    draw_centered_text(ctx, &app.t("ui.dialog.help.title"), 400.0, 38.0, &format!("36px {}", FONT_SCRIPT), "#000000");
    let txt = |ctx: &CanvasRenderingContext2d, app: &App, key: &str, x: f64, y: f64, w: f64| {
        if key.contains("header") {
            rich_text(ctx, &app.t(key), x, y + 12.0, w, FONT_SCRIPT, 20.0, "#000000", false);
        } else {
            rich_text(ctx, &app.t(key), x, y + 9.0, w, FONT_ARIAL, 14.0, "#000000", false);
        }
    };
    let bmp = |ctx: &CanvasRenderingContext2d, app: &App, path: &str, x: f64, y: f64| {
        draw_image(ctx, app, path, x, y);
    };
    match pg {
        0 => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 105.0, 95.0);
            txt(ctx, app, "help_header_goal", 115.0, 99.0, 400.0);
            bmp(ctx, app, "images/helpscreen/help_1_image01.png", 105.0, 175.0);
            txt(ctx, app, "help_goal_text_1", 105.0, 135.0, 150.0);
            bmp(ctx, app, "images/helpscreen/help_1_image02.png", 325.0, 180.0);
            txt(ctx, app, "help_goal_text_2", 325.0, 135.0, 150.0);
            txt(ctx, app, "help_goal_text_4", 350.0, 190.0, 150.0);
            txt(ctx, app, "help_goal_text_5", 365.0, 230.0, 150.0);
            txt(ctx, app, "help_goal_text_6", 355.0, 256.0, 150.0);
            bmp(ctx, app, "images/helpscreen/help_1_image03.png", 525.0, 195.0);
            txt(ctx, app, "help_goal_text_3", 525.0, 135.0, 150.0);
            bmp(ctx, app, "images/helpscreen/headerbg.png", 105.0, 315.0);
            txt(ctx, app, "help_header_seating", 115.0, 319.0, 400.0);
            bmp(ctx, app, "images/helpscreen/help_1_image04.png", 365.0, 335.0);
            txt(ctx, app, "help_seating_text_1", 105.0, 360.0, 200.0);
            txt(ctx, app, "help_seating_text_2", 105.0, 400.0, 200.0);
        }
        1 => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 110.0, 95.0);
            txt(ctx, app, "help_header_serving", 120.0, 99.0, 400.0);
            bmp(ctx, app, "images/helpscreen/help_2_image01.png", 110.0, 205.0);
            txt(ctx, app, "help_serving_text_1", 110.0, 140.0, 175.0);
            bmp(ctx, app, "images/helpscreen/help_2_image02.png", 330.0, 220.0);
            txt(ctx, app, "help_serving_text_2", 315.0, 140.0, 170.0);
            bmp(ctx, app, "images/helpscreen/help_2_image03.png", 635.0, 160.0);
            txt(ctx, app, "help_serving_text_3", 505.0, 140.0, 130.0);
            txt(ctx, app, "help_serving_text_4", 505.0, 285.0, 120.0);
            // recording: Arial17 black, box (0,450) w100000 flags10;
            // rich tags (<b>) must not render literally
            let cap = app
                .t("help_serving_text_5")
                .replace("<b>", "")
                .replace("</b>", "")
                .replace("<i>", "")
                .replace("</i>", "");
            draw_centered_text(ctx, &cap, 400.0, 461.0, &format!("17px {}", FONT_ARIAL), "#000000");
        }
        2 => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 125.0, 90.0);
            txt(ctx, app, "help_header_disasters", 135.0, 94.0, 400.0);
            txt(ctx, app, "help_disaster_description", 135.0, 124.0, 500.0);
            let right_texts = [
                "help_disaster_bridezilla",
                "help_disaster_speakerwire",
                "help_disaster_cheftablefire",
                "help_disaster_bees",
                "help_disaster_drunkuncle",
            ];
            let right_imgs = ["bridezilla", "speakerwire", "smoke", "bees", "uncledrunk"];
            let left_imgs = ["dog", "bridesmaids", "cake", "auntcry", "uncledrunk"];
            let left_texts = [
                "help_disaster_dog",
                "help_disaster_bridesmaids",
                "help_disaster_tippingcake",
                "help_disaster_auntcrying",
                "help_disaster_drunkuncle",
            ];
            for i in 0..5 {
                let y = 165.0 + i as f64 * 65.0;
                bmp(ctx, app, &format!("images/helpscreen/{}.png", left_imgs[i]), 125.0, y);
                txt(ctx, app, left_texts[i], 195.0, y, 150.0);
                if i < 4 {
                    bmp(ctx, app, &format!("images/helpscreen/{}.png", right_imgs[i]), 425.0, y);
                    txt(ctx, app, right_texts[i], 495.0, y, 150.0);
                }
            }
        }
        _ => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 100.0, 90.0);
            txt(ctx, app, "help_header_guests", 110.0, 94.0, 400.0);
            txt(ctx, app, "help_guests_description", 110.0, 124.0, 300.0);
            let guests: [(&str, &str); 12] = [
                ("allison", "help_guest_allison"),
                ("al", "help_guest_al"),
                ("derek", "help_guest_derek"),
                ("aunt", "help_guest_auntethel"),
                ("diane", "help_guest_diane"),
                ("uncle", "help_guest_uncleernie"),
                ("bob", "help_guest_bob"),
                ("chuck", "help_guest_chuck"),
                ("chloe", "help_guest_chloe"),
                ("betty", "help_guest_betty"),
                ("allison", "help_guest_allison"),
                ("allison", "help_guest_allison"),
            ];
            for (i, (img, key)) in guests.iter().take(10).enumerate() {
                let x = 100.0 + (i % 4) as f64 * 160.0;
                let y = 155.0 + (i / 4) as f64 * 115.0;
                bmp(ctx, app, &format!("images/helpscreen/{img}.png"), x, y);
                txt(ctx, app, key, x + 55.0, y, 80.0);
            }
        }
    }
    // paginate recording: box (400,457) w100000 h100000 flags18
    // (center+middle) -> clamped to the window (400..800, 457..600),
    // center (600, 528.5): the text sits right beside the next arrow
    // (470,497) 84x66, not between the arrows
    draw_centered_text(
        ctx,
        &app.t(&format!("help_paginate_{}", pg + 1)),
        600.0,
        533.0,
        &format!("20px {}", FONT_SCRIPT),
        "#000000",
    );
    let arrow = |ctx: &CanvasRenderingContext2d, app: &App, x: f64, kind: &str| -> bool {
        let (up, down, over) = if kind == "l" {
            ("buttons/arrowleft_up.png", "buttons/arrowleft_down.png", "buttons/arrowleft_over.png")
        } else {
            ("buttons/arrowright_up.png", "buttons/arrowright_down.png", "buttons/arrowright_over.png")
        };
        let hover = in_rect(app.hover, x, 497.0, 84.0, 66.0);
        let pressed =
            hover && app.mouse_down && app.down_pos.map(|p| in_rect(p, x, 497.0, 84.0, 66.0)).unwrap_or(false);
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
            497.0,
            84.0,
            66.0,
        );
        app.release.map(|p| in_rect(p, x, 497.0, 84.0, 66.0)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, x, 497.0, 84.0, 66.0)).unwrap_or(false)
    };
    if pg > 0 && arrow(ctx, app, 330.0, "l") {
        *page -= 1;
    }
    if pg < 3 && arrow(ctx, app, 470.0, "r") {
        *page += 1;
    }
    script_button(ctx, app, (650.0, 501.0, 100.0, 44.0), &app.t("close"), BtnKind::GoldLong)
}
