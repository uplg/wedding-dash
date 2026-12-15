//! Career cake map (album) and Endless Reception venue selection.

use super::*;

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
