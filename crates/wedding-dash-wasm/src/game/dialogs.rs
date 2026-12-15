//! Pause and end-of-level dialogs, and what follows a level.

use super::*;

impl Game {
    pub(super) fn draw_pause(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        draw_dialog_frame(ctx, app, "dialog");
        // pausemenu recording: Monotype48 black at y150 (baseline ~180)
        draw_centered_text(
            ctx,
            &app.t("ui.dialog.pause.title"),
            400.0,
            180.0,
            &format!("48px {}", FONT_SCRIPT),
            "#000000",
        );
        // pausemenu recording: buttons at (280,210)/(410,210)/(280,288)/
        // (410,288)/(280,365)/(410,365) with StandardButtonGraphics
        // natural size 100x44 (150-wide rects overlapped by 20px)
        if script_button(
            ctx,
            app,
            (280.0, 210.0, 100.0, 44.0),
            &app.t("ui.dialog.pause.resume.label"),
            BtnKind::GoldLong,
        ) {
            self.toggle_pause(app);
        }
        if script_button(ctx, app, (410.0, 210.0, 100.0, 44.0), &app.t("ui.dialog.options.label"), BtnKind::GoldLong) {
            app.options_open = true;
        }
        if script_button(ctx, app, (280.0, 288.0, 100.0, 44.0), &app.t("ui.dialog.help.title"), BtnKind::GoldLong) {
            self.overlay = Some(Overlay::Help { page: 0 });
        }
        if script_button(
            ctx,
            app,
            (410.0, 288.0, 100.0, 44.0),
            &app.t("ui.dialog.restartlevel.title"),
            BtnKind::GoldLong,
        ) {
            // slot9 restartlevel: pop and reload game script -> LevelIntro
            // (career) / reload arcade level (arcade)
            let (v, l) = (self.venue, self.level.unwrap_or(1));
            if self.arcade {
                self.restart_arcade(app);
            } else {
                app.screen = Screen::LevelIntro {
                    venue: v,
                    level: l,
                    planning: false,
                    choices: [None; 3],
                    revealed: false,
                    tip: v == 1 && l == 1,
                };
            }
            return;
        }
        if script_button(ctx, app, (280.0, 365.0, 100.0, 44.0), &app.t("common.metamap.label"), BtnKind::GoldLong) {
            app.sfx("audio/sfx/meta_map_click.ogg");
            let venue = self.venue;
            if self.arcade {
                self.arcade_record(app);
                app.screen = Screen::ArcadeSelect { selected: venue };
            } else {
                let level = self.level.unwrap_or(1);
                app.screen = Screen::Metamap { venue, selected: level };
            }
            return;
        }
        if script_button(ctx, app, (410.0, 365.0, 100.0, 44.0), &app.t("common.quit.label"), BtnKind::GoldLong) {
            if self.arcade {
                self.arcade_record(app);
                app.screen = Screen::ArcadeSelect { selected: self.venue };
            } else {
                app.screen = Screen::MainMenu;
            }
            app.music("audio/music/wedding_march_sting.ogg");
        }
    }

    pub(super) fn draw_complete(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // End dialog (builder FUN_0040b040 + modes FUN_0040bb50, texts set by
        // FUN_00409fb0): bg sprite = the level's introBG image (same dialog
        // object as the intro), portrait Quinn at (45,0), speech sprite
        // +0x104, and ONLY the four score lines (yourscore/passscore/
        // masterscore/totalscore on sprites +0x19c/+0x1e8/+0x234/+0x280,
        // 180x20 arial). Modes 1/2 (FUN_0040bb50 tail): speech bounds
        // 230x130, rows from 130+160=290 (+20 each), Continue at (350,400).
        // Mode 4: speech bounds 400x95, Flo bounds 400x100, rows from
        // 95+240=335, Continue at (375,430), badge/text. Placement X is
        // user-verified against the original: speech/scores sit in the
        // gold sheet at the LEFT (x=120/160 like the intro pass/master
        // lines), NOT at the tail-block bounds origins (282/310/330),
        // which render centered over the portrait and unreadable.
        // All Continue buttons keep
        // the builder GoldLong images (100x44): the btn_*_long vector in
        // the tail block is built but never assigned (disasm-verified:
        // pushes then setPos, no FUN_0040a680 call).
        // Creation-size semantics: FUN_0046b4a0 resize changes only sprite
        // bounds; the text object wrap width/box height stay at their
        // FUN_0047e120 creation values (speech 230x120, Flo 250x150,
        // scores 180x20) and setText relayout uses those, so wrap below
        // uses creation sizes with the mode bounds origins.
        let bg = self.def.settings.s("introBG", "assets/images/intro/intro_bg02");
        draw_image_rect(ctx, app, &bg, 0.0, 0.0, 800.0, 600.0);
        let win = self.state == LevelState::Win;
        let expert = win && self.score >= self.high_score();
        let (venue, level) = (self.venue, self.level.unwrap_or(1));
        let speech_key: String = if self.arcade {
            if win { format!("arcadeWinText{}", venue) } else { format!("arcadeLoseText{}", venue) }
        } else if win {
            format!("winText{}.{}", venue, level)
        } else {
            format!("loseText{}.{}", venue, level)
        };
        let portrait = if expert {
            "images/Quinn_expert.png"
        } else if win {
            "images/Quinn_normal.png"
        } else {
            "images/Quinn_poor.png"
        };
        // Portrait sprite (+0x84) is added LAST in FUN_0040bb50's show
        // sequence; addChild inserts at the head of the child list and
        // drawing walks head->tail, so the portrait ends up BEHIND the
        // speech/score texts (words stay readable over Quinn). The bg
        // sprite is drawn before the children loop.
        draw_image(ctx, app, portrait, 45.0, 0.0);
        let speech = app.t(&speech_key);
        let score_line = |ctx: &CanvasRenderingContext2d, app: &App, key: &str, val: i64, x: f64, y: f64| {
            let txt = format!("{}{}", app.t(key), val);
            if !draw_text_mvec_left(ctx, FONT_ARIAL, 20.0, "#1a1a1a", x, y + 15.0, &txt) {
                ctx.set_font(&format!("20px {}", FONT_ARIAL));
                ctx.set_fill_style_str("#1a1a1a");
                let _ = ctx.fill_text(&txt, x, y + 15.0);
            }
        };
        if expert {
            rich_text_box(ctx, &speech, 120.0, 87.0, 230.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
            let flo_key = if self.arcade {
                format!("arcadeWinTextFlo{}", venue)
            } else {
                format!("winTextFlo{}.{}", venue, level)
            };
            let flo = app.t(&flo_key);
            if !flo.is_empty() && flo != flo_key && flo != "#####" {
                rich_text_box(ctx, &flo, 140.0, 232.0, 250.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
            }
            // rows from 315 (the binary's 335 puts the 4th line under the
            // expert badge drawn at y 390)
            score_line(ctx, app, "yourscore", self.score, 160.0, 315.0);
            score_line(ctx, app, "passscore", self.pass_score(), 160.0, 335.0);
            score_line(ctx, app, "masterscore", self.high_score(), 160.0, 355.0);
            score_line(ctx, app, "totalscore", self.score, 160.0, 375.0);
            // expert badge (208,390) + expert text sprite (141,339) 215x150
            draw_image(ctx, app, "images/expertbadge.png", 208.0, 390.0);
            rich_text_box(ctx, &app.t("expert"), 141.0, 339.0, 230.0, 150.0, FONT_SCRIPT, 20.0, BURGUNDY, true, true);
            if script_button(ctx, app, (375.0, 430.0, 100.0, 44.0), &app.t("continue"), BtnKind::GoldLong) {
                if self.arcade {
                    self.arcade_record(app);
                    app.screen = Screen::ArcadeSelect { selected: venue };
                } else {
                    self.advance_after_win(app);
                }
                return;
            }
            return;
        }
        rich_text_box(ctx, &speech, 120.0, 172.0, 230.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
        if win {
            // mode 1: yourscore (160,290) + totalscore (160,350) + Continue long (350,400)
            score_line(ctx, app, "yourscore", self.score, 160.0, 290.0);
            score_line(ctx, app, "totalscore", self.score, 160.0, 350.0);
            if script_button(ctx, app, (350.0, 400.0, 100.0, 44.0), &app.t("continue"), BtnKind::GoldLong) {
                if self.arcade {
                    self.arcade_record(app);
                    app.screen = Screen::ArcadeSelect { selected: venue };
                } else {
                    self.advance_after_win(app);
                }
            }
        } else {
            // mode 2: yourscore (160,290) + passscore (160,310) + Restart (350,351) + LevelMap (350,400)
            score_line(ctx, app, "yourscore", self.score, 160.0, 290.0);
            score_line(ctx, app, "passscore", self.pass_score(), 160.0, 310.0);
            if script_button(
                ctx,
                app,
                (350.0, 351.0, 100.0, 44.0),
                &app.t("ui.dialog.restartlevel.title"),
                BtnKind::GoldLong,
            ) {
                if self.arcade {
                    self.restart_arcade(app);
                } else {
                    app.screen = Screen::LevelIntro {
                        venue,
                        level,
                        planning: false,
                        choices: [None; 3],
                        revealed: false,
                        tip: venue == 1 && level == 1,
                    };
                }
                return;
            }
            if script_button(
                ctx,
                app,
                (350.0, 400.0, 100.0, 44.0),
                &app.t("ui.dialog.metamap.title"),
                BtnKind::GoldLong,
            ) {
                if self.arcade {
                    self.arcade_record(app);
                    app.screen = Screen::ArcadeSelect { selected: venue };
                } else {
                    app.screen = Screen::Metamap { venue, selected: level };
                }
            }
        }
    }

    pub(super) fn advance_after_win(&mut self, app: &mut App) {
        // TGameLevel slot9 state3 branch (FUN_00451e20):
        // odd level (except 1.1) -> upgrade window first; level 10 of venue1
        // -> comic2, venue5 level10 -> comic3 (ending); else next level/album.
        let (venue, level) = (self.venue, self.level.unwrap_or(1));
        if level < 10 {
            let odd_beyond_first = !(venue == 1 && level == 1) && level % 2 == 1;
            // nothing left to offer (the lists run out in venue 3): no
            // empty upgrade window, straight to the next wedding
            if odd_beyond_first && !crate::ui::shop_offers(app, venue, false).is_empty() {
                app.screen = Screen::Shop { venue, after: crate::state::ShopAfter::ToLevel(venue, level) };
            } else {
                app.screen = Screen::LevelIntro {
                    venue,
                    level: level + 1,
                    planning: false,
                    choices: [None; 3],
                    revealed: false,
                    tip: venue == 1 && level + 1 == 1,
                };
            }
        } else if venue == 1 {
            // slot9: old venue1/level10 -> comic2.lua (Done pops to album)
            app.screen =
                Screen::Comic { page: 2, caption: 0, caption_t: 0.0, after: crate::state::ComicAfter::ToVenue(2) };
        } else if venue >= 5 {
            // old venue5/level10 -> comic3.lua -> game_over.lua -> album
            app.screen = Screen::Comic { page: 3, caption: 0, caption_t: 0.0, after: crate::state::ComicAfter::Ending };
        } else {
            // venues 2-4 level10: straight to next venue album (no comic)
            app.screen = Screen::Metamap { venue: venue + 1, selected: 1 };
        }
    }

    pub(super) fn restart_arcade(&mut self, app: &mut App) {
        // Restart from the pristine level data: self.def has been mutated
        // during play (arcade_goal_check doubles passScore at each goal).
        let venue = self.venue;
        let def = app.data.arcade.iter().find(|l| l.venue == venue).cloned().unwrap_or_else(|| self.def.clone());
        *self = Game::new(app, def, true, 0, [None; 3]);
    }
}
