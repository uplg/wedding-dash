//! Rendering of the level scene: background, stations, tables and guests, servers, problems, couple.

use super::*;

impl Game {
    pub fn draw(&mut self, app: &mut App) {
        self.textbox_click = None;
        let ctx = app.ctx.clone();
        let bg = self.def.background.clone().unwrap_or_else(|| "images/bg_backyard.jpg".into());
        draw_image_rect(&ctx, app, &bg, 0.0, 0.0, 800.0, 600.0);
        self.draw_stations(app, &ctx);
        self.draw_tables_and_guests(app, &ctx);
        self.draw_guestbook(app, &ctx);
        self.draw_servers(app, &ctx);
        self.draw_problems(app, &ctx);
        self.draw_couple(app, &ctx);
        self.draw_balloons(app, &ctx);
        self.draw_particles_floaters(app, &ctx);
        self.draw_hud(app, &ctx);
        self.draw_drag_highlight(app, &ctx);
        // tutorial textbox / arrow
        if let Some((tx, ty, text, _, _)) = self.tut.as_ref().and_then(|t| t.textbox.clone()) {
            self.draw_textbox(app, &ctx, tx, ty, &text);
        }
        if let Some((ax, ay)) = self.tut.as_ref().and_then(|t| t.arrow) {
            // FUN_0041fca0: pointleft sprite (106x60) setPos(x,y,anchor0), static
            draw_image_rect(&ctx, app, "images/pointleft.png", ax, ay, 106.0, 60.0);
        }
        // Quinn note bubble (FUN_004548d0: quinnbubble sprite setPos(140,
        // 580-h) with noteText child at rel (75,15); freezes sim until clicked)
        if self.note_bubble_open {
            // FUN_004548d0: quinnbubble 370x160 at (140,420), noteText
            // Arial16 child rel (75,15), specialIntroImage sprite at
            // rel (bubbleW-introW-10, 0)
            draw_image(&ctx, app, "images/quinnbubble.png", 140.0, 420.0);
            let intro_key = format!("specialIntroImage{}.{}", self.venue, self.level.unwrap_or(1));
            let intro = app.t(&intro_key);
            // FUN_004548d0: special image at rel (bubbleW-introW-10, 0);
            // text child width = bubbleW-90-local_40 where local_40 is
            // that x offset (0 when no image) -> 280 without image,
            // introW-80 with image. Height = bubbleH-30 = 130.
            let (text_w, has_intro) = if !intro.is_empty() && intro != "#####" && intro != intro_key {
                let (iw, _, irx, iry) = crate::ui::anim_frame_size(app, &intro);
                draw_anim(&ctx, app, &intro, 140.0 + (370.0 - iw - 10.0) + irx, 420.0 + iry, app.time_ms, false);
                // binary formula imgW-80 goes negative for the small
                // special portraits (FG4 30px -> -50: one word per line
                // spilling out of the bubble); floor at 200 so the text
                // stays readable inside the bubble
                ((iw - 80.0).max(200.0), true)
            } else {
                (280.0, false)
            };
            let _ = has_intro;
            rich_text_box(
                &ctx,
                &self.note_text.clone(),
                215.0,
                435.0,
                text_w,
                130.0,
                FONT_ARIAL,
                16.0,
                "#1a1a1a",
                true,
                true,
            );
        }
        // a modal dialog hides the scene: its texts are not on screen
        if self.overlay.is_some() {
            crate::ui::forget_frame_texts();
        }
        match self.overlay {
            Some(Overlay::Pause) => self.draw_pause(app, &ctx),
            Some(Overlay::Shop { from_pause }) => {
                let venue = self.venue;
                // One click buys and closes the shop (original flow)
                let picked = draw_shop(&ctx, app, venue, true).filter(|&id| buy_upgrade(app, id, true));
                // applied here: buy_upgrade cannot reach the game through
                // app.screen (it is Screen::Taken while the game draws)
                if let Some(id) = picked {
                    self.take_arcade_upgrade(app, id);
                }
                let bought = picked.is_some();
                // upgrade1.lua chooseok button at (800,600) BR anchor
                if bought
                    || script_button(
                        &ctx,
                        app,
                        (700.0, 556.0, 100.0, 44.0),
                        &app.t("common.ok.label"),
                        BtnKind::GoldLong,
                    )
                {
                    self.overlay = if from_pause { Some(Overlay::Pause) } else { None };
                }
            }
            Some(Overlay::Help { .. }) => {
                let page = match &mut self.overlay {
                    Some(Overlay::Help { page }) => page,
                    _ => unreachable!(),
                };
                if draw_help(&ctx, app, page) {
                    self.overlay = Some(Overlay::Pause);
                }
            }
            None => {
                if self.state == LevelState::Win || self.state == LevelState::Lose {
                    self.draw_complete(app, &ctx);
                }
            }
        }
    }

    pub(super) fn draw_stations(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // couple head table (TScoreTable setPos(340,180,7)) + cake display table
        draw_image_rect(
            ctx,
            app,
            "images/table/headtable1.png",
            HEADTABLE_RECT.0,
            HEADTABLE_RECT.1,
            HEADTABLE_RECT.2,
            HEADTABLE_RECT.3,
        );
        // (cake display table is drawn after the serving counter
        // below — TCakeTable is created after it in the ctor, so the
        // cake draws on top of the counter's left edge)
        // chef behind serving table
        let chef_anim = if self.time_ms - self.last_chef_pickup_ms < 900.0 {
            "images/character/chef_spin"
        } else if !self.chef_refills.is_empty() {
            "images/character/chef_fast_work"
        } else {
            "images/character/chef_normal"
        };
        draw_anim(ctx, app, chef_anim, CHEF_POS.0, CHEF_POS.1, app.time_ms, false);
        let serving_img = if self.chef_table_tier < 1 {
            "images/table/servingtable_large.png"
        } else {
            "images/table/servingtable_extend.png"
        };
        draw_image_rect(ctx, app, serving_img, SERVING.0, SERVING.1, 282.0, 200.0);
        let mut per_course = [0i32; 3];
        for (course, (cx, cy)) in Self::slot_centers(self.chef_table_tier) {
            let slot = per_course[*course];
            per_course[*course] += 1;
            // TItemTable slot sprites carry the planning-chosen images
            // (game +0x1458 full/empty strings copied to +0xa6c+0xc0 in
            // FUN_00451470; items created by FUN_00434700 use the full)
            let (full, empty) = match course {
                0 => (self.food_images[0].as_str(), self.food_images[1].as_str()),
                1 => (self.food_images[3].as_str(), self.food_images[4].as_str()),
                _ => (self.food_images[6].as_str(), self.food_images[7].as_str()),
            };
            let filled = slot < self.chef_ready[*course];
            draw_image_rect(
                ctx,
                app,
                if filled { full } else { empty },
                SERVING.0 + cx - 25.0,
                SERVING.1 + cy - 40.0,
                50.0,
                40.0,
            );
            // plate hover highlight (TItemTable slot7 FUN_00432e90)
            if filled && Self::in_rect(app.hover, SERVING.0 + cx - 25.0, SERVING.1 + cy - 40.0, 50.0, 40.0) {
                ctx.set_stroke_style_str("#ffd94a");
                ctx.set_line_width(2.5);
                ctx.stroke_rect(SERVING.0 + cx - 25.0, SERVING.1 + cy - 40.0, 50.0, 40.0);
                ctx.set_line_width(1.0);
            }
        }
        // cake display table + TCakeTable cake child sprite (+0xc0,
        // FUN_00402770): planning-chosen cake design (tipped variant
        // while the cake-tip alert is active), reg point at the table
        // surface center; drawn after the serving counter.
        let cake_tip = self.alerts.iter().any(|a| a.category == ALERT_CAKE_TIP && a.active);
        let shake = if cake_tip { ((self.time_ms / 90.0) as i64).rem_euclid(3) as f64 - 1.0 } else { 0.0 };
        draw_image_rect(ctx, app, "images/cake_table.png", CAKE_TABLE.0 + shake, CAKE_TABLE.1, 90.0, 81.0);
        let cake_img = if cake_tip { self.cake_tipped_img.as_str() } else { self.cake_normal_img.as_str() };
        draw_anim(ctx, app, cake_img, CAKE_TABLE.0 + shake + 45.0, CAKE_TABLE.1 + 46.0, app.time_ms, false);
        // menu panel (+0xa98) with chosen course icons; created after the
        // serving/item tables in the ctor, so it draws ON TOP of them.
        // Icons flash for the first 3000ms at 250ms intervals
        // (FUN_00434da0 timers 3000/250 set at planning end).
        draw_image_rect(ctx, app, "images/food/menu.png", MENU_POS.0, MENU_POS.1, 99.0, 130.0);
        let menu_flash = self.time_ms > 3000.0 || ((self.time_ms / 250.0) as i64).rem_euclid(2) == 0;
        if menu_flash {
            let icons = [self.food_images[2].clone(), self.food_images[5].clone(), self.food_images[8].clone()];
            for (i, icon) in icons.iter().enumerate() {
                // Original capture: icons centered horizontally on the
                // 99px panel (centers x≈749), stacked at y≈33/66/99.
                let (ix, iy) = [(33.0, 12.0), (33.0, 45.0), (33.0, 78.0)][i];
                draw_image_rect(ctx, app, icon, MENU_POS.0 + ix, MENU_POS.1 + iy, 32.0, 23.0);
            }
        }
        let use_wine = self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5;
        if use_wine {
            draw_image_rect(ctx, app, "images/table/winetable.png", WINE_TABLE.0, WINE_TABLE.1, 84.0, 90.0);
        }
        // drink/champagne station (+0xad0): one sprite, chosen by the
        // level's numMoodBoosts at load; glasses at (28+i*15, 407+8i),
        // visible for i < numMoodBoosts (ctor loop, max 3 sprites)
        if self.mood_boosts_initial >= 1 {
            draw_image_rect(
                ctx,
                app,
                "images/table/champagnetable.png",
                CHAMPAGNE_TABLE_RECT.0,
                CHAMPAGNE_TABLE_RECT.1,
                CHAMPAGNE_TABLE_RECT.2,
                CHAMPAGNE_TABLE_RECT.3,
            );
            let n = self.mood_boosts.min(3);
            for i in 0..n {
                draw_image_rect(
                    ctx,
                    app,
                    "images/food/champagneglass.png",
                    28.0 + i as f64 * 15.0,
                    407.0 + i as f64 * 8.0,
                    20.0,
                    50.0,
                );
            }
        } else {
            draw_image_rect(
                ctx,
                app,
                "images/table/QuinnsTable.png",
                QUINN_TABLE_RECT.0,
                QUINN_TABLE_RECT.1,
                QUINN_TABLE_RECT.2,
                QUINN_TABLE_RECT.3,
            );
        }
        // speaker idle sprite (+0xb2c) setPos(780,490,-1)
        draw_anim(ctx, app, "images/speaker_idle", SPEAKER_POS.0, SPEAKER_POS.1, app.time_ms, false);
        // music table (+0xa64) anchor3 (814,603)
        draw_image_rect(
            ctx,
            app,
            "images/table/musicTable.png",
            MUSIC_TABLE_RECT.0,
            MUSIC_TABLE_RECT.1,
            MUSIC_TABLE_RECT.2,
            MUSIC_TABLE_RECT.3,
        );
        // DJ/band sprite (+0xb24) setPos(805,605,-1)
        let band_tier = self.tier_of(&[11, 12]);
        if band_tier > 0 {
            draw_anim(ctx, app, "images/band", DJ_POS.0, DJ_POS.1, app.time_ms, false);
        } else {
            draw_anim(ctx, app, "images/character/dj", DJ_POS.0, DJ_POS.1, app.time_ms, false);
        }
        // speaker wire (+0xb34): visible at (633,538) while the alert is up
        let speaker_down = self.alerts.iter().any(|a| a.category == ALERT_SPEAKER && a.active);
        if speaker_down {
            draw_anim(ctx, app, "images/speakerwire", SPEAKER_WIRE_POS.0, SPEAKER_WIRE_POS.1, app.time_ms, false);
        }
        draw_image_rect(ctx, app, "images/table/dishbin.png", DISHBIN.0, DISHBIN.1, 50.0, 85.0);
        // Planning-chosen flower vases (FUN_00451470 tail loop over
        // DAT_0057f760 count=9, positions DAT_0057f764/DAT_0057f788):
        // along the serving counter top edge, the dance-disc corners
        // and one on Quinn's table. Career only.
        if !self.arcade {
            const FLOWER_X: [f64; 9] = [765.0, 708.0, 651.0, 594.0, -24.0, 33.0, 90.0, 147.0, 30.0];
            const FLOWER_Y: [f64; 9] = [175.0, 177.0, 179.0, 175.0, 535.0, 539.0, 543.0, 539.0, 490.0];
            for i in 0..9 {
                draw_image(ctx, app, &self.flowers_img, FLOWER_X[i], FLOWER_Y[i]);
            }
        }
    }

    pub(super) fn draw_tables_and_guests(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let dragging = self.dragged;
        let chair_img = if self.tier_of(&[5, 19]) > 0 {
            "images/table/chair06".to_string()
        } else {
            self.def.settings.s("chair_image", "images/table/chair")
        };
        // chairs (back row behind tables in original draw order)
        for t in &self.tables {
            for ci in 0..t.occupied.len() {
                let (cx, cy) = t.chair_pos(ci);
                draw_image_rect(ctx, app, &chair_img, cx, cy, 35.0, 30.0);
            }
        }
        // tables + marks (mark child of the table sprite, drawn ON TOP;
        // measured on the original 4.10 capture: the 24x24 mark sits at
        // table rel (floor(w/2)-12, floor(h/2)+3) — centered in the
        // garland oval, NOT at the bitmap center)
        for t in &self.tables {
            draw_image_rect(ctx, app, &t.def.table_image, t.def.x, t.def.y, t.w, t.h);
            draw_image_rect(
                ctx,
                app,
                &t.def.mark_image,
                t.def.x + (t.w / 2.0).floor() - 12.0,
                t.def.y + (t.h / 2.0).floor() + 3.0,
                24.0,
                24.0,
            );
        }
        self.draw_last_guest_sign(app, ctx);
        // seated guests drawn AFTER tables (guests are game-root children
        // added at creation, after the tables from the ctor): anchor
        // Y = boundsY1 + chairH/2 + 9 puts the seated frame's head above
        // the chair back, sitting on the chair at the table edge.
        for gi in 0..self.guests.len() {
            if Some(gi) == dragging {
                continue;
            }
            if self.guests[gi].table.is_some() && self.guests[gi].visible {
                self.draw_guest(app, ctx, gi, 0.0);
                // Table item sprite (guest +0x1bc, FUN_0042a350): gift
                // rests on the table from its desire activation until
                // pickup; a served dish sits on its plate on the table
                // only while the guest is eating it (anim 2) — food
                // does NOT appear at desire time, only in the bubble.
                // the last course moves the guest straight to POSTCAKE at
                // delivery: its plate stays on the table while they eat
                let last_request = self.last_request();
                let (desire, anim, phase, pos, food) = {
                    let g = &self.guests[gi];
                    (
                        if g.desire == DESIRE_POSTCAKE { last_request } else { g.desire },
                        g.anim,
                        g.phase,
                        g.pos,
                        [g.food_images[0].clone(), g.food_images[3].clone(), g.food_images[6].clone()],
                    )
                };
                let table_item_visible = match desire {
                    DESIRE_GIFT | DESIRE_MUSIC => phase == PHASE_ACTIVE,
                    DESIRE_APPETIZER | DESIRE_DINNER | DESIRE_CAKE => anim == ANIM_EAT,
                    _ => false,
                };
                if table_item_visible {
                    // food items sit ON their plate on the table
                    // (full plate images); gift/music have no plate
                    let img: Option<String> = match desire {
                        DESIRE_GIFT => Some("images/food/item_gift.png".into()),
                        DESIRE_APPETIZER => Some(food[0].clone()),
                        DESIRE_DINNER => Some(food[1].clone()),
                        DESIRE_CAKE => Some(food[2].clone()),
                        DESIRE_MUSIC => Some("images/food/item_list.png".into()),
                        _ => None,
                    };
                    if let Some(img) = img {
                        let iw = app.assets.image(&img).map(|im| im.width() as f64).unwrap_or(match desire {
                            DESIRE_GIFT => 26.0,
                            DESIRE_MUSIC => 20.0,
                            _ => 32.0,
                        });
                        draw_image_rect(
                            ctx,
                            app,
                            &img,
                            pos.0 - iw / 2.0 + 2.0,
                            pos.1 - 13.0,
                            iw,
                            app.assets.image(&img).map(|im| im.height() as f64).unwrap_or(28.0),
                        );
                    }
                }
            }
        }
        // standing/queue/dancing/dragged guests sorted by y
        let mut others: Vec<usize> = (0..self.guests.len())
            .filter(|&gi| Some(gi) != dragging && self.guests[gi].visible && self.guests[gi].table.is_none())
            .collect();
        others.sort_by(|a, b| {
            self.guests[*a].pos.1.partial_cmp(&self.guests[*b].pos.1).unwrap_or(std::cmp::Ordering::Equal)
        });
        for gi in others {
            self.draw_guest(app, ctx, gi, 0.0);
        }
        if let Some(gi) = dragging {
            self.draw_guest(app, ctx, gi, 0.0);
        }
    }

    /// "Last Guest" sign beside the queue, from the moment the level's last
    /// guest has arrived (career only: Endless has no last guest). Queueing
    /// guests stand in front of it.
    fn draw_last_guest_sign(&self, app: &App, ctx: &CanvasRenderingContext2d) {
        if !self.last_guest_fx {
            return;
        }
        let (x, y) = LAST_GUEST_SIGN;
        draw_image(ctx, app, "images/lastguest.png", x, y);
        // text inside the board's ornaments (image (6,12) 61x36)
        let text = app.t("lastGuestSign");
        let size = fit_font_size(ctx, &text, 61.0, 36.0, FONT_ARIAL, 14.0);
        rich_text_box(ctx, &text, x + 6.0, y + 12.0, 61.0, 36.0, FONT_ARIAL, size, "#1a1a1a", true, true);
    }

    pub(super) fn draw_guest(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d, gi: usize, lift: f64) {
        let (vis, anim) = {
            let g = &self.guests[gi];
            if !g.visible {
                return;
            }
            // while snapped onto a free chair during drag, preview the
            // seated pose (anim 6) the guest will have after the drop,
            // instead of towering standing between seated guests
            let snapped = self.dragged == Some(gi) && self.hovered_chair.is_some();
            let anim = if snapped { self.char_anim_state(app, g, ANIM_SEATED, false) } else { self.char_anim(app, g) };
            (true, anim)
        };
        let _ = vis;
        if anim.is_empty() {
            return;
        }
        // hover outline (+0x214 highlight byte, FUN_00429f60): the
        // character's own *_highlight(_sit) glow, behind the sprite,
        // centred on the current frame
        if self.dragged.is_none() && self.guests[gi].highlight {
            let sit = self.guests[gi].table.is_some();
            self.draw_guest_highlight(app, ctx, gi, &anim, sit);
        } else if self.dragged == Some(gi) && self.hovered_chair.is_some() {
            // over a free chair (+0xafc indicator): glow around the seated preview
            self.draw_guest_highlight(app, ctx, gi, &anim, true);
        }
        // FUN_00462790 DoAnim build on anim change: advance jitter cycle
        if self.guests[gi].last_anim_name != anim {
            let j = self.next_anim_jitter();
            self.guests[gi].anim_jitter = j;
            self.guests[gi].last_anim_name = anim.clone();
        }
        let g = &self.guests[gi];
        let base_delay = app.assets.anim(&anim).map(|a| a.delay).unwrap_or(60);
        let delay = (base_delay + g.anim_jitter as i64).max(1) as f64;
        let t = app.time_ms + g.anim_off;
        draw_anim_ex(ctx, app, &anim, g.pos.0, g.pos.1 - lift, t, g.pos.0 < g.saved_pos.0 && g.table.is_none(), delay);
    }

    /// Guest highlight glow (images/character/char/<who>_highlight[_sit].png,
    /// plain images, not anims), centred behind the frame of `anim` drawn
    /// at the guest position.
    fn draw_guest_highlight(&self, app: &App, ctx: &CanvasRenderingContext2d, gi: usize, anim: &str, sit: bool) {
        let g = &self.guests[gi];
        let Some(base) = app.data.basic.guest_highlight_images.get(g.guest_type.max(0) as usize) else { return };
        let path = format!("{}{}.png", base.trim_start_matches("assets/"), if sit { "_sit" } else { "" });
        let Some(img) = app.assets.image(&path) else { return };
        let (fw, fh, regx, regy) = Self::frame_dims_at(app, anim, app.time_ms + g.anim_off, 0.0);
        let (cx, cy) = (g.pos.0 - regx + fw / 2.0, g.pos.1 - regy + fh / 2.0);
        draw_image(ctx, app, &path, cx - img.width() as f64 / 2.0, cy - img.height() as f64 / 2.0);
    }

    pub(super) fn draw_servers(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        {
            let q = &self.quinn;
            let anim = self.server_anim(q);
            let cycle = self.anim_cycle_ms(app, q);
            let t = if q.anim_loop {
                app.time_ms - q.anim_t0
            } else {
                (app.time_ms - q.anim_t0).min((cycle - 1.0).max(0.0))
            };
            let qdelay = (app.assets.anim(&anim).map(|a| a.delay).unwrap_or(60) + q.anim_jitter as i64).max(1) as f64;
            draw_anim_ex(ctx, app, &anim, q.pos.0, q.pos.1, t, q.flip, qdelay);
        }
        // FUN_0042d410: carried-item sprite offsets per direction code
        // (+0x108: 0 west, 1 south, 2 north, 3 east, 4 default), dumped
        // from DAT_0057e8c0 (single item) / DAT_0057e8e8 + DAT_0057e910.
        const CARRY_ONE: [(f64, f64); 5] = [(25.0, -74.0), (28.0, -74.0), (-28.0, -72.0), (30.0, -76.0), (25.0, -74.0)];
        const CARRY_TWO_A: [(f64, f64); 5] =
            [(25.0, -74.0), (28.0, -74.0), (-28.0, -72.0), (32.0, -80.0), (25.0, -74.0)];
        const CARRY_TWO_B: [(f64, f64); 5] =
            [(-26.0, -80.0), (-25.0, -74.0), (34.0, -74.0), (-20.0, -74.0), (-28.0, -74.0)];
        for (i, srv) in self.servers.iter().enumerate() {
            let anim = self.server_anim(srv);
            let (sx, sy) = srv.pos;
            let cycle = self.anim_cycle_ms(app, srv);
            let t = if srv.anim_loop {
                app.time_ms - srv.anim_t0
            } else {
                (app.time_ms - srv.anim_t0).min((cycle - 1.0).max(0.0))
            };
            let sdelay = (app.assets.anim(&anim).map(|a| a.delay).unwrap_or(60) + srv.anim_jitter as i64).max(1) as f64;
            draw_anim_ex(ctx, app, &anim, sx, sy, t, srv.flip, sdelay);
            let dc = srv.dir_code.clamp(0, 4) as usize;
            let both = srv.carrying[0].is_some() && srv.carrying[1].is_some();
            for (ci, carry) in srv.carrying.iter().enumerate() {
                if let Some(c) = carry {
                    // FUN_0042d410 only positions items when slot 0 is held;
                    // slot 0 always fills first here, so ci matches.
                    let (ox, oy) =
                        if both { if ci == 0 { CARRY_TWO_A[dc] } else { CARRY_TWO_B[dc] } } else { CARRY_ONE[dc] };
                    // carried item sprite keeps the full planning image
                    // it was created with (FUN_00434700), not a generic icon.
                    // FUN_0042d410 offsets are the item sprite's CENTER
                    // (reg point) relative to the server's reg point:
                    // plates sit right in her hands, one per hand when
                    // carrying two (no tray sprite in the original).
                    let icon = match c {
                        CarryKind::Appetizer => self.food_images[0].clone(),
                        CarryKind::Dinner => self.food_images[3].clone(),
                        CarryKind::Cake => self.food_images[6].clone(),
                        _ => c.icon().to_string(),
                    };
                    match app.assets.image(&icon) {
                        Some(im) => {
                            let (iw, ih) = (im.width() as f64, im.height() as f64);
                            draw_image_rect(ctx, app, &icon, sx + ox - iw / 2.0, sy + oy - ih / 2.0, iw, ih);
                        }
                        None => draw_image(ctx, app, &icon, sx + ox - 25.0, sy + oy - 20.0),
                    }
                }
            }
            if self.servers.len() > 1 && i == self.active_server {
                let bob = ((app.time_ms / 300.0) as i64).rem_euclid(2) as f64 * 3.0;
                draw_image_rect(ctx, app, "images/YellowArrow.png", sx - 40.0, sy - 138.0 - bob, 80.0, 25.0);
            }
        }
    }

    /// GuestBook (game +0xaa0 at (0,440), FUN_00431ab0): the "guestbk"
    /// background sprite is absent from the original pack, so the
    /// whole subtree (Welcome! text at rel (30,25), four item icons
    /// at y=67) never renders in the original.
    pub(super) fn draw_guestbook(&mut self, _app: &mut App, _ctx: &CanvasRenderingContext2d) {
        // The guestbk sprite is absent from the original pack, so the
        // whole GuestBook subtree (Welcome! text + item icons) is
        // invisible in the original — confirmed on captures (bottom
        // left shows only the champagne table, Quinn/Flo, flowers and
        // optionally the boostmeter cannon). Nothing to draw here.
    }

    pub(super) fn draw_problems(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let t = app.time_ms;
        let alerts: Vec<(i32, AlertKind, (f64, f64), i32, f64)> = self
            .alerts
            .iter()
            .filter(|a| a.active)
            .map(|a| (a.category, a.kind, a.pos, a.uid, a.active_since))
            .collect();
        let enter_dur = |app: &App, name: &str| -> f64 {
            app.assets.anim(name).map(|a| a.delay.max(1) as f64 * a.seq.len().max(1) as f64).unwrap_or(0.0)
        };
        for (cat, kind, (x, y), uid, since) in alerts {
            let age = if since >= 0.0 { t - since } else { 1e9 };
            match kind {
                AlertKind::Dog => {
                    // enter (dogenter) -> bark loop (dogbarkloop)
                    let enter = "images/Problems/dog/dogenter";
                    if age < enter_dur(app, enter) {
                        draw_anim(ctx, app, enter, x, y, age, false);
                    } else {
                        draw_anim(ctx, app, "images/Problems/dog/dogbarkloop", x, y, t, false);
                    }
                }
                AlertKind::Bridesmaids => {
                    // enter1..3 (by uid) -> fight loop
                    let enter = format!("images/Problems/Fight/enter{}", (uid.rem_euclid(3) + 1));
                    if age < enter_dur(app, &enter) {
                        draw_anim(ctx, app, &enter, x, y, age, false);
                    } else {
                        draw_anim(ctx, app, "images/Problems/Fight/fight1", x, y, t, false);
                    }
                }
                AlertKind::Bees => {
                    draw_image_rect(ctx, app, "fx/bee.png", x - 12.0, y + 8.0, 24.0, 24.0);
                }
                _ => {}
            }
            let _ = cat;
            if !matches!(kind, AlertKind::Tissue | AlertKind::Coffee) {
                // FUN_00415800: balloon sprite setPos(param6,param7) top-left
                // (speaker (633,538), cake (465,80), bridesmaids (635,324),
                // dog (20,140)); dynamic 2000: (x+120, y-30). Balloon wobbles
                // ±2px every 0.4s (FUN_00414910 accum +0x58 vs _DAT_00532250=0.4).
                let seed = ((t / 400.0) as i64).wrapping_add(uid as i64 * 7919);
                let wx = (((seed.wrapping_mul(2654435761) >> 8) % 5) - 2) as f64;
                let wy = (((seed.wrapping_mul(40503) >> 8) % 5) - 2) as f64;
                if cat == ALERT_DYNAMIC {
                    // centered on the problem itself (chef fire / bees),
                    // not offset to the right of it
                    draw_image_rect(
                        ctx,
                        app,
                        "images/quinn_alert_balloon.png",
                        x - 45.0 + wx,
                        y - 45.0 + wy,
                        90.0,
                        90.0,
                    );
                } else if kind == AlertKind::Dog {
                    // centered on the dog sprite bounds
                    let (fw, fh, frx, fry) = crate::ui::anim_frame_size(app, "images/Problems/dog/dogbarkloop");
                    let (cx, cy) = (x - frx + fw / 2.0, y - fry + fh / 2.0);
                    draw_image_rect(
                        ctx,
                        app,
                        "images/quinn_alert_balloon.png",
                        cx - 45.0 + wx,
                        cy - 45.0 + wy,
                        90.0,
                        90.0,
                    );
                } else {
                    draw_image_rect(ctx, app, "images/quinn_alert_balloon.png", x + wx, y + wy, 90.0, 90.0);
                }
            }
        }
    }

    pub(super) fn draw_couple(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let t = app.time_ms;
        let mood = match self.mood {
            0 => "happy",
            1 => "normal",
            2 => "angry",
            _ => "mad",
        };
        let v = self.venue.min(4);
        // bride/groom are TScoreTable children at relative (90,53)/(126,53);
        // bridezilla stage: bride sprite jittered randomly each tick
        // (FUN_00438de0 when +0x18c set)
        // bride jitter: stage 3 latched (FUN_00438de0 top) or stage 2 with
        // happiness ratio < 0.17 (FUN_00436e50 < _DAT_00535498)
        let ratio_now = if self.happiness_max > 0.0 { self.happiness / self.happiness_max } else { 1.0 };
        let (bjx, bjy) = if self.mood == 3 || (self.mood == 2 && ratio_now < 0.17) {
            let h = ((t / 40.0) as i64).wrapping_mul(2654435761);
            ((((h >> 8) % 5) - 2) as f64, (((h >> 16) % 5) - 2) as f64)
        } else {
            (0.0, 0.0)
        };
        // FUN_004387e0 (all-guests-dancing finale / debug 'd'): bride/
        // groom sprites hidden, bg_genericdance at (490,520). Fired from
        // FUN_00446490's tail when the LAST guest is sent to dance —
        // not at celebrate-state entry (last cake delivery), while the
        // last guest is still eating.
        let all_dancing = !self.arcade && !self.guests.is_empty() && self.guests.iter().all(|g| g.phase == PHASE_DONE);
        if all_dancing || t < self.debug_dance_until {
            draw_anim(ctx, app, "images/character/Brides and Grooms/bg_genericdance", 490.0, 520.0, t, false);
            return;
        }
        draw_anim(
            ctx,
            app,
            &format!("images/character/Brides and Grooms/bfg{v}_{mood}"),
            COUPLE_BRIDE_POS.0 + bjx,
            COUPLE_BRIDE_POS.1 + bjy,
            t,
            false,
        );
        draw_anim(
            ctx,
            app,
            &format!("images/character/Brides and Grooms/gmg{v}_{mood}"),
            COUPLE_GROOM_POS.0,
            COUPLE_GROOM_POS.1,
            t,
            false,
        );
        // couple speech THintBox (+0x118, FUN_00437c20): thoughtballoon
        // 238x82, drawn above the bride with its tail (image (75,80)) on
        // her veil, so the couple stays visible under it. Arial12 text
        // centred in the balloon's box (image (46,8) 184x57, inset 4px),
        // a little smaller when a translation needs more lines.
        if let Some((text, until)) = self.couple_speech.clone()
            && t < until
        {
            let (bx, by) = (COUPLE_BRIDE_POS.0 - 80.0, -7.0);
            draw_image(ctx, app, "backgrounds/thoughtballoon.png", bx, by);
            let (tx, ty, tw, th) = (bx + 50.0, by + 11.0, 176.0, 51.0);
            let size = fit_font_size(ctx, &text, tw, th, FONT_ARIAL, 12.0);
            rich_text_box(ctx, &text, tx, ty, tw, th, FONT_ARIAL, size, "#1a1a1a", true, true);
        }
    }
}
