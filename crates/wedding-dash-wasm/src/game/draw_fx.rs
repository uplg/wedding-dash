//! Rendering of request balloons, particles and score floaters.

use super::*;

impl Game {
    pub(super) fn draw_balloons(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        for gi in 0..self.guests.len() {
            let g = &self.guests[gi];
            if !g.visible || g.phase == PHASE_DONE {
                continue;
            }
            if self.dragged == Some(gi) {
                continue;
            }
            // Desire bubbles are STATIC in the original (no rising FX):
            // the persistent bubble simply appears at activation.
            let (gx, gy) = g.pos;
            // FUN_0042a7d0 bubble position: frame bounds + type/state offsets
            let anim_name = self.char_anim(app, g);
            let (_fw, _fh, regx, regy) = crate::ui::anim_frame_size(app, &anim_name);
            let seated_range = g.anim_seated_range();
            let (mut bx, by) =
                if seated_range { (gx - regx - 6.0, gy - regy - 37.0) } else { (gx - regx - 2.0, gy - regy - 42.0) };
            let seated = g.table.is_some();
            let stage0 = g.patience_max > 0.0 && g.patience < g.patience_max / 3.0;
            bx += match g.guest_type {
                2 => {
                    if seated {
                        0.0
                    } else {
                        6.0
                    }
                }
                5 => {
                    if seated {
                        1.0
                    } else if stage0 {
                        13.0
                    } else {
                        1.0
                    }
                }
                7 => {
                    if seated {
                        0.0
                    } else {
                        2.0
                    }
                }
                8 => {
                    if seated {
                        18.0
                    } else {
                        6.0
                    }
                }
                9 if seated => 1.0,
                _ => 0.0,
            };
            let lift = 0.0;
            let _ = lift;
            // FUN_0042a7d0 tail: patience stage 0 (patience < max/3)
            // jitters the bubble by rand()%2-1 px on both axes
            let (bx, by) = if stage0 {
                let t = app.time_ms;
                let seed = ((t / 400.0) as i64).wrapping_add(gi as i64 * 7919);
                let jx = (seed.wrapping_mul(2654435761) >> 8).rem_euclid(2) - 1;
                let jy = (seed.wrapping_mul(40503) >> 8).rem_euclid(2) - 1;
                (bx + jx as f64, by + jy as f64)
            } else {
                (bx, by)
            };
            if g.table.is_some() {
                // seated: stage bubble bg (FUN_00429680 guestbubble_* by
                // patience stage, same as queue) at frameTL+(-10,-45)
                // (FUN_00429ec0); desire icon = item_* sprite at the
                // FUN_0042a7d0 position (bx,by), rel bg = (+4,+8)+type
                // offsets, natural size (32x23 items center in 42x42)
                let icon_opt: Option<String> = match g.desire {
                    // seated gift desire has NO bubble: the gift box
                    // rests on the table (table item sprite above)
                    DESIRE_GIFT => None,
                    DESIRE_APPETIZER => Some(g.food_images[2].clone()),
                    DESIRE_DINNER => Some(g.food_images[5].clone()),
                    DESIRE_CAKE => Some(g.food_images[8].clone()),
                    DESIRE_MUSIC => Some("images/food/item_list.png".into()),
                    DESIRE_DRINK => Some("images/food/wineglass_icon.png".into()),
                    DESIRE_RESEAT => Some("images/guestbubble_alert_reseat.png".into()),
                    DESIRE_TISSUE => Some("images/tissuesIcon.png".into()),
                    DESIRE_COFFEE => Some("images/coffeeIcon.png".into()),
                    DESIRE_MATCH => Some("images/guestbubble_alert_reseat.png".into()),
                    _ => None,
                };
                if let Some(icon) = icon_opt
                    && g.phase == PHASE_ACTIVE
                {
                    // The bubble is only shown once its icon can
                    // actually be drawn (never an empty white bubble),
                    // and the icon is centered inside the balloon
                    // (scaled to fit: tissue/coffee icons are bigger
                    // than the 42x42 balloon at natural size).
                    let icon_anim = app.assets.anim(&icon).is_some();
                    let icon_img = if icon_anim { None } else { app.assets.image(&icon) };
                    let icon_ready = if icon_anim {
                        app.assets
                            .anim(&icon)
                            .and_then(|a| a.sheet.as_deref().map(|s| app.assets.image(s).is_some()))
                            .unwrap_or(false)
                    } else {
                        icon_img.is_some()
                    };
                    if !icon_ready {
                        app.assets.request(&icon);
                    } else {
                        let frac =
                            if g.patience_max > 0.0 { (g.patience / g.patience_max).clamp(0.0, 1.0) } else { 1.0 };
                        let reseat = matches!(g.desire, DESIRE_MUSIC | DESIRE_DRINK | DESIRE_RESEAT);
                        let balloon = if frac < 1.0 / 3.0 {
                            if reseat {
                                "images/guestbubble_alert_reseat.png"
                            } else {
                                "images/guestbubble_alert0003.png"
                            }
                        } else if frac < 2.0 / 3.0 {
                            if reseat {
                                "images/guestbubble_warning_reseat.png"
                            } else {
                                "images/guestbubble_warning.png"
                            }
                        } else if reseat {
                            "images/guestbubble_normal_reseat.png"
                        } else {
                            "images/guestbubble_normal.png"
                        };
                        let (ball_x, ball_y) = (gx - regx - 10.0, gy - regy - 45.0);
                        draw_image(ctx, app, balloon, ball_x, ball_y);
                        let (bcx, bcy) = (ball_x + 21.0, ball_y + 21.0);
                        if icon_anim {
                            draw_anim(ctx, app, &icon, bcx, bcy, app.time_ms + g.anim_off, false);
                        } else if let Some(img) = icon_img {
                            let (iw, ih) = (img.width() as f64, img.height() as f64);
                            let scale = (36.0 / iw).min(36.0 / ih).min(1.0);
                            draw_image_rect(
                                ctx,
                                app,
                                &icon,
                                bcx - iw * scale / 2.0,
                                bcy - ih * scale / 2.0,
                                iw * scale,
                                ih * scale,
                            );
                        }
                    }
                }
            } else if g.spawned {
                // queue balloon (FUN_00429680): stage = patience/(max/3)
                // 0 alert / 1 warning / 2 normal; reseat variants when the
                // desire is music(5)/drink(6)/reseat(7)
                let frac = if g.patience_max > 0.0 { (g.patience / g.patience_max).clamp(0.0, 1.0) } else { 1.0 };
                let reseat = matches!(g.desire, DESIRE_MUSIC | DESIRE_DRINK | DESIRE_RESEAT);
                let balloon = if frac < 1.0 / 3.0 {
                    if reseat { "images/guestbubble_alert_reseat.png" } else { "images/guestbubble_alert0003.png" }
                } else if frac < 2.0 / 3.0 {
                    if reseat { "images/guestbubble_warning_reseat.png" } else { "images/guestbubble_warning.png" }
                } else if reseat {
                    "images/guestbubble_normal_reseat.png"
                } else {
                    "images/guestbubble_normal.png"
                };
                // Only show the balloon once its icon can be drawn
                // (never an empty white bubble); icons are centered.
                let draw_balloon = |ctx: &CanvasRenderingContext2d, app: &App| {
                    draw_image_rect(ctx, app, balloon, bx, by, 42.0, 42.0);
                };
                let mut icon_drawn = false;
                if let Some(icon) = &g.match_icon {
                    if let Some(anim) = app.assets.anim(icon) {
                        let sheet_ready = anim.sheet.as_deref().map(|s| app.assets.image(s).is_some()).unwrap_or(false);
                        if sheet_ready {
                            draw_balloon(ctx, app);
                            draw_anim(ctx, app, icon, bx + 21.0, by + 21.0, app.time_ms + g.anim_off, false);
                            icon_drawn = true;
                        } else if let Some(s) = anim.sheet.as_deref() {
                            app.assets.request(s);
                        }
                    } else if let Some(img) = app.assets.image(icon) {
                        // static table-mark logos (item_mark*.png) are not anims
                        draw_balloon(ctx, app);
                        let (iw, ih) = (img.width() as f64, img.height() as f64);
                        draw_image_rect(ctx, app, icon, bx + 21.0 - iw / 2.0, by + 21.0 - ih / 2.0, iw, ih);
                        icon_drawn = true;
                    } else {
                        app.assets.request(icon);
                    }
                } else if let Some(mt) = Some(g.match_type) {
                    if (0..=9).contains(&mt) {
                        if let Some(icon) = app.data.basic.char_img.get(mt as usize).and_then(|v| v.first())
                            && let Some(anim) = app.assets.anim(icon)
                        {
                            let sheet_ready =
                                anim.sheet.as_deref().map(|s| app.assets.image(s).is_some()).unwrap_or(false);
                            if sheet_ready {
                                draw_balloon(ctx, app);
                                draw_anim(ctx, app, icon, bx + 21.0, by + 21.0, app.time_ms + g.anim_off, false);
                            }
                        }
                    } else if app.assets.image("images/heart.png").is_some() {
                        draw_balloon(ctx, app);
                        draw_image_rect(ctx, app, "images/heart.png", bx + 21.0 - 15.0, by + 21.0 - 15.0, 30.0, 30.0);
                        icon_drawn = true;
                    } else {
                        app.assets.request("images/heart.png");
                    }
                }
                // Anti-companion guests (stored matchType 20..99) carry
                // the forbidden symbol over their face icon for as long
                // as the bubble shows (the spawn FX shows it too, but it
                // must persist — FUN_00443560 cases 5/0xd cross child).
                if icon_drawn && (20..100).contains(&g.match_type) {
                    if app.assets.image("images/cross.png").is_some() {
                        draw_image_rect(ctx, app, "images/cross.png", bx + 21.0 - 18.0, by + 21.0 - 18.0, 36.0, 36.0);
                    } else {
                        app.assets.request("images/cross.png");
                    }
                }
            }
        }
    }

    pub(super) fn draw_particles_floaters(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // Desire bubbles are STATIC in the original (verified): no
        // rising/fading FX above heads — the persistent bubble in
        // draw_balloons is the whole effect.
        let now = self.time_ms;
        ctx.set_global_alpha(1.0);
        for p in &self.particles {
            let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
            ctx.set_global_alpha(alpha);
            match p.kind {
                ParticleKind::Heart => {
                    draw_image_rect(
                        ctx,
                        app,
                        "images/heart.png",
                        p.x - p.size,
                        p.y - p.size,
                        p.size * 2.0,
                        p.size * 2.0,
                    );
                }
                ParticleKind::Bee => {
                    draw_image_rect(ctx, app, "fx/bee.png", p.x - 8.0, p.y - 8.0, 16.0, 16.0);
                }
                ParticleKind::Confetti => {
                    // confetti texture (pfx_confetti_*), rotated; size<=1.5
                    // is the Lua InitScale range of the blaster burst
                    let side = if p.size <= 1.5 { 44.0 * p.size } else { 26.0 };
                    ctx.save();
                    let _ = ctx.translate(p.x, p.y);
                    let _ = ctx.rotate(p.rot);
                    draw_image_rect(ctx, app, "fx/confetti.png", -side / 2.0, -side / 2.0, side, side);
                    ctx.restore();
                }
                ParticleKind::Sparkle if p.size <= 1.5 => {
                    // fx_guest_is_happier (pfx_sparkle_medium): sparkle2
                    // texture, scale 0.5..1.0 shrinking/fading over life
                    let side = 34.0 * p.size * (0.35 + 0.65 * alpha);
                    draw_image_rect(ctx, app, "fx/sparkle2.png", p.x - side / 2.0, p.y - side / 2.0, side, side);
                }
                ParticleKind::Sparkle | ParticleKind::Star => {
                    ctx.set_fill_style_str(p.color);
                    ctx.fill_rect(p.x - 1.5, p.y - p.size, 3.0, p.size * 2.0);
                    ctx.fill_rect(p.x - p.size, p.y - 1.5, p.size * 2.0, 3.0);
                }
                ParticleKind::Flame => {
                    ctx.set_fill_style_str(p.color);
                    ctx.begin_path();
                    let _ = ctx.ellipse(p.x, p.y, p.size * 0.7, p.size, 0.0, 0.0, std::f64::consts::TAU);
                    ctx.fill();
                }
                ParticleKind::Note => {
                    if !draw_text_mvec_left(ctx, FONT_COMIC, 16.0, p.color, p.x, p.y, "♪") {
                        ctx.set_font("16px serif");
                        ctx.set_fill_style_str(p.color);
                        let _ = ctx.fill_text("♪", p.x, p.y);
                    }
                }
            }
            ctx.set_global_alpha(1.0);
        }
        // red checkmark anims (FUN_0043cfd0): play once at the
        // destination's bottom-right corner on select / put-down
        self.checkmarks.retain(|&(_, _, born)| now - born < 400.0);
        let checks: Vec<(f64, f64, f64)> = self.checkmarks.clone();
        for (cx_, cy_, born) in checks {
            let age = now - born;
            let _ = draw_anim_ex(ctx, app, "images/checkmark", cx_, cy_, age, false, 60.0);
        }
        for f in &self.floaters {
            let age = (self.time_ms - f.born) / 1300.0;
            ctx.set_global_alpha((1.0 - age).clamp(0.0, 1.0));
            // score floaters may be two-line ("Entrée\n+20"); keep them on
            // screen (guests dancing or queueing at the edges score there)
            let font = format!("700 17px {}", FONT_COMIC);
            ctx.set_font(&font);
            let lines: Vec<&str> = f.text.split('\n').collect();
            let half = lines.iter().map(|l| text_w(ctx, l)).fold(0.0, f64::max) / 2.0 + 4.0;
            let fx = f.x.clamp(half, 800.0 - half);
            let fy = f.y.clamp(18.0, 594.0 - (lines.len() as f64 - 1.0) * 19.0);
            for (li, line) in lines.iter().enumerate() {
                draw_centered_text(ctx, line, fx, fy + li as f64 * 19.0, &format!("700 17px {}", FONT_COMIC), &f.color);
            }
            ctx.set_global_alpha(1.0);
        }
    }
}
