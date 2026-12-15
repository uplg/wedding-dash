//! Level intro and wedding planning, loading screen, level start.

use super::*;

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
