//! Story comics between venues and the credits roll.

use super::*;

pub(super) const COMIC_IMAGES: [&str; 4] = [
    "images/ComicPanel1Sketch.jpg",
    "images/ComicPanel1Sketch2.jpg",
    "images/ComicPanel2Sketch.jpg",
    "images/ComicPanel3Sketch.jpg",
];
/// Static caption layouts from the Lua recordings: (x, y, w, h, size, key),
/// Comic Book black, flags 18 (h-center + v-middle in the box).
pub(super) const COMIC_CAPTIONS: [&[(f64, f64, f64, f64, f64, &str)]; 4] = [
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
        // (translations run longer than the English the bubbles were cut
        // for: shrink a little rather than spill out of the bubble)
        let size = fit_font_size(&ctx, &text, w, h, FONT_COMIC, size);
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
    // credits.lua shows the "version" string, which the extracted string
    // tables lack (it came from the exe): show the build's own version
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    draw_centered_text(&ctx, &version, 400.0, 534.0, &format!("20px {}", FONT_SCRIPT), "#1a1a1a");
    if script_button(&ctx, app, (350.0, 540.0, 100.0, 44.0), &app.t("back"), BtnKind::GoldLong) {
        app.screen = Screen::MainMenu;
        return;
    }
    if let Screen::Credits { scroll: s } = &mut app.screen {
        *s = scroll;
    }
}
