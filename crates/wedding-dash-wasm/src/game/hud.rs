//! HUD, tutorial text box and drag indicators.

use super::*;

impl Game {
    pub(super) fn draw_textbox(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d, x: f64, y: f64, text: &str) {
        // THintBox (FUN_004200d0 ctor): hintbg.png 300x200, Arial15 text
        // child rel (68,45) size 175x118 align center+middle
        // (FUN_004373c0), positioned by FUN_0041e6c0 setPos(x,y)
        let dest_x = x.clamp(0.0, 800.0 - 300.0);
        let dest_y = y.clamp(0.0, 600.0 - 200.0);
        self.textbox_click = Some((dest_x + 150.0, dest_y + 100.0));
        draw_image(ctx, app, "backgrounds/hintbg.png", dest_x, dest_y);
        rich_text_box(ctx, text, dest_x + 68.0, dest_y + 45.0, 175.0, 118.0, FONT_ARIAL, 15.0, "#1a1a1a", true, true);
    }

    pub(super) fn draw_drag_highlight(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let Some(gi) = self.dragged else { return };
        // highlight/heart show exactly on the stored hovered chair
        // (+0xb90) — the same chair the drop will seat on
        if let Some((ti, ci)) = self.hovered_chair {
            // (the chair glow itself is drawn behind the guest in draw_guest)
            let cp = self.tables[ti].chair_pos(ci);
            let mt = self.guests[gi].match_type;
            let tid = self.tables[ti].def.table_id as i32;
            let (l, r) = (self.guest_at_chair(ti, ci as i32 - 1), self.guest_at_chair(ti, ci as i32 + 1));
            let ok = if mt == -1 {
                true
            } else if mt < 100 {
                // 0..9 wants a neighbour type, 20..99 avoids one
                // (match_eval: >0 wish met, <0 violated)
                let (lv, rv) = (self.match_eval(gi, l), self.match_eval(gi, r));
                if mt < 20 { lv > 0 || rv > 0 } else { lv >= 0 && rv >= 0 }
            } else if mt < 150 {
                mt - 100 == tid
            } else {
                mt - 150 != tid
            };
            if ok {
                draw_image_rect(ctx, app, "images/heart.png", cp.0 - 14.0, cp.1 - 96.0, 28.0, 26.0);
            }
        }
    }

    pub(super) fn draw_hud(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // TStatusWidget (FUN_0043aa10 + Lua StatusWidget table):
        // bg (0,0), goal (23,5), score (24,48), level (28,76), meter (133,54)
        draw_image(ctx, app, "images/UI/UI_BG.png", 0.0, 0.0);
        // TStatusWidget texts are Arial (FUN_00436ab0/368f0/43aa10):
        // goal arial15 align4 (center) box 120x25 at (23,5); score arial20
        // align5 box 80x20 at (24,48); level arial15 align5 box 76x15 at (28,76)
        // FUN_0043abf0: "goal"+pass below PASS, "expertgoal"+high above
        let goal_txt = if self.score < self.pass_score() {
            format!("{}{}", app.t("goal"), self.pass_score())
        } else {
            format!("{}{}", app.t("expertgoal"), self.def.settings.f("highScore", 0.0) as i64)
        };
        draw_centered_text(ctx, &goal_txt, 23.0 + 60.0, 5.0 + 11.0, &format!("15px {}", FONT_ARIAL), "#3a2a12");
        let score_txt = app.t_fmt("scoreDisplay", self.score);
        draw_centered_text(ctx, &score_txt, 24.0 + 40.0, 48.0 + 17.0, &format!("20px {}", FONT_ARIAL), "#3a2a12");
        let lvl_txt = format!("Level: {}.{}", self.venue, self.level.unwrap_or(1));
        draw_centered_text(ctx, &lvl_txt, 28.0 + 38.0, 76.0 + 13.0, &format!("15px {}", FONT_ARIAL), "#3a2a12");
        // FUN_00436610: flute frame from score/passScore thresholds
        // 0.08/0.16/0.25/0.33/0.41/0.5/0.58/0.66/0.75/0.83/0.91/1.0 (+1 at >=1)
        let pass = self.pass_score().max(1) as f64;
        let ratio = self.score as f64 / pass;
        let mut frame = 0i64;
        for t in [0.08, 0.16, 0.25, 0.33, 0.41, 0.5, 0.58, 0.66, 0.75, 0.83, 0.91, 1.0] {
            if ratio >= t {
                frame += 1;
            }
        }
        if ratio >= 1.0 {
            frame += 1;
        }
        let frame = frame.min(13);
        let flute = format!("images/UI/UI_Flute/ui_flute_{:02}", frame);
        // TScoreMeter uses plain setPos (FUN_00462000): (133,54) is the
        // frame REGISTRATION point, so draw_anim takes it directly
        // (TL = 133-regx, 54-regy; frame 13 reg differs -> stays put)
        draw_anim(ctx, app, &flute, 133.0, 54.0, app.time_ms, false);
        // no countdown text in the original HUD (no timer sprite/format
        // string in the binary or Lua recordings; career ends when the
        // guest schedule completes, FUN_0045ca90 tail)
        // Quinn boost meter (hint sprite +0x14f4): boostmeter anim at
        // setPos(140,470), frame = idle seconds/10 stages 0..5, then
        // flash 6/7 every 500ms after 60s (FUN_0045ca90 hint block)
        if self.hint_enabled {
            let stage = if self.hint_timer < 60000.0 {
                ((self.hint_timer / 10000.0) as i64).min(5)
            } else if self.hint_flash < 500.0 {
                6
            } else {
                7
            };
            let delay = app.assets.anim("images/boostmeter").map(|a| a.delay.max(1) as f64).unwrap_or(60.0);
            draw_anim_ex(ctx, app, "images/boostmeter", 162.0, 515.0, stage as f64 * delay, false, 0.0);
        }
        if self.chain_count >= 2
            && let Some(kind) = self.chain_kind
        {
            let key = match kind {
                ITEM_APPETIZER => Some("appetizerCombo"),
                ITEM_DINNER => Some("dinnerCombo"),
                ITEM_CAKE => Some("cakeCombo"),
                ITEM_GIFT => Some("giftCombo"),
                ITEM_DRINK => None,
                _ => None,
            };
            if let Some(key) = key {
                let txt = app.t_args(key, &[&self.chain_count.to_string()]);
                draw_text_left(ctx, FONT_COMIC, 15.0, "#a0206a", 10.0, 130.0, &txt);
            }
        }
        if script_button(ctx, app, (20.0, 550.0, 86.0, 36.0), &app.t("ui.dialog.pause.title"), BtnKind::GoldLong) {
            self.toggle_pause(app);
        }
        // arcade "upgrade" button: hidden until the first goal
        // (FUN_00440310 shows it at (140,550) while goals+upgrades < 8)
        if self.arcade
            && self.arcade_level_counter > 0
            && self.arcade_level_counter + self.arcade_upgrades_taken < 8
            && script_button(ctx, app, (140.0, 550.0, 130.0, 44.0), &app.t("upgrade_available"), BtnKind::GoldLong)
        {
            self.overlay = Some(Overlay::Shop { from_pause: false });
        }
    }
}
