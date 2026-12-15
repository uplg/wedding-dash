//! Rendering: level scene, HUD, pause and end-of-level dialogs.

use super::*;

impl Game {
    pub(super) fn char_anim(&self, app: &App, g: &Guest) -> String {
        self.char_anim_state(app, g, g.anim, true)
    }

    pub(super) fn char_anim_state(&self, app: &App, g: &Guest, state: i32, allow_special: bool) -> String {
        let t = g.guest_type.max(0) as usize;
        let imgs = app.data.basic.char_img.get(t);
        let pick = |i: usize| imgs.and_then(|v| v.get(i)).cloned().unwrap_or_default();
        if allow_special {
            // special tissue/coffee anims for aunt/uncle
            if g.desire == DESIRE_TISSUE && g.guest_type == 9 {
                return "images/character/char/aunt_cry".to_string();
            }
            if g.desire == DESIRE_COFFEE && g.guest_type == 8 {
                return "images/character/char/uncle_drunk".to_string();
            }
        }
        match state {
            0 => pick(1),
            1 => pick(2),
            2 => pick(3),
            3 => pick(4),
            4 => pick(7),
            5 => pick(5),
            6 => pick(6),
            _ => pick(7),
        }
    }

    /// Logical anim (+0x110) -> sprite anim name. Waitress slot15/16
    /// (FUN_0042f7e0/FUN_0042f8b0): the animatable-map index (+0x1ac,
    /// FUN_0042f990) has the carried-item count ADDED for type != 1 when
    /// the logical anim is nonzero (Quinn never offsets). The sprite lists
    /// (FUN_0042c950 / Quinn ctor) are: 0 idle, 3/6/9/12 + carry =
    /// west/south/north/east{0,1,2}, 15 + carry = ambient variants.
    pub(super) fn server_anim(&self, srv: &Server) -> String {
        let carry = if srv.server_type == 1 { 0 } else { srv.carrying.iter().filter(|c| c.is_some()).count() };
        match srv.kind {
            ServerKind::QuinnKind => match srv.anim_logical {
                18 => "images/character/Quinn/quinn_fix".to_string(),
                19 => "images/character/Quinn/quinn_happy".to_string(),
                15 => "images/character/Quinn/quinn_amb0".to_string(),
                16 => "images/character/Quinn/quinn_amb1".to_string(),
                17 => "images/character/Quinn/quinn_amb2".to_string(),
                3 => "images/character/Quinn/quinn_west".to_string(),
                6 => "images/character/Quinn/quinn_south".to_string(),
                9 => "images/character/Quinn/quinn_north".to_string(),
                12 => "images/character/Quinn/quinn_east".to_string(),
                _ => "images/character/Quinn/quinn_idle".to_string(),
            },
            _ => {
                if srv.anim_logical == 15 {
                    // ambient variants by carried count (FUN_0042c950 lists)
                    return match srv.kind {
                        ServerKind::WaitressRed => match carry {
                            1 => "images/character/Red/waitress_red_1amb1".to_string(),
                            2 => "images/character/Red/waitress_red_2amb1".to_string(),
                            _ => "images/character/Red/waitress_red_amb1".to_string(),
                        },
                        ServerKind::WaitressBlue => match carry {
                            // FUN_0042c950 names these waitress_blue_ambient*
                            // but the pack only contains the amb1 variants.
                            1 => "images/character/Blue/waitress_blue_1amb1".to_string(),
                            2 => "images/character/Blue/waitress_blue_2amb1".to_string(),
                            _ => "images/character/Blue/waitress_blue_amb1".to_string(),
                        },
                        _ => match carry {
                            1 => "images/character/flo/flo_idle1".to_string(),
                            2 => "images/character/flo/flo_idle2".to_string(),
                            _ => "images/character/flo/flo_idle".to_string(),
                        },
                    };
                }
                let dir = match srv.anim_logical {
                    3 => Some("west"),
                    6 => Some("south"),
                    9 => Some("north"),
                    12 => Some("east"),
                    _ => None,
                };
                match dir {
                    Some(d) => format!("{}_{}{}", srv.tag, d, carry),
                    None => {
                        // idle with items carried: idle{carry} variants
                        // (arms holding plates, not hands-in-pockets idle)
                        if carry > 0 {
                            return format!("{}_idle{}", srv.tag, carry);
                        }
                        format!("{}_idle", srv.tag)
                    }
                }
            }
        }
    }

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
        match self.overlay {
            Some(Overlay::Pause) => self.draw_pause(app, &ctx),
            Some(Overlay::Shop { from_pause }) => {
                let venue = self.venue;
                // One click buys and closes the shop (original flow)
                let bought = draw_shop(&ctx, app, venue, true).map(|id| buy_upgrade(app, id)).unwrap_or(false);
                // counted here: buy_upgrade cannot reach the game through
                // app.screen (it is Screen::Taken while the game draws)
                if bought && self.arcade {
                    self.arcade_upgrades_taken += 1;
                }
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
                if self.state == STATE_WIN || self.state == STATE_LOSE {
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
        let band_tier = Game::tier_of(app, &[11, 12]);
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
        let chair_img = if Game::tier_of(app, &[5, 19]) > 0 {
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
                let (desire, anim, phase, pos, food) = {
                    let g = &self.guests[gi];
                    (
                        g.desire,
                        g.anim,
                        g.phase,
                        g.pos,
                        [g.food_images[0].clone(), g.food_images[3].clone(), g.food_images[6].clone()],
                    )
                };
                let table_item_visible = match desire {
                    DESIRE_GIFT | DESIRE_MUSIC => phase == PHASE_ACTIVE,
                    DESIRE_APPETIZER | DESIRE_DINNER | DESIRE_CAKE => anim == 2,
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
            let anim = if snapped { self.char_anim_state(app, g, 6, false) } else { self.char_anim(app, g) };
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
        // 238x82 at scoreboard rel (-70,0) => abs (167,57); Arial12 text
        // child rel (60,-4) size 198x42 align center+middle
        if let Some((text, until)) = self.couple_speech.clone()
            && t < until
        {
            draw_image(ctx, app, "backgrounds/thoughtballoon.png", HEADTABLE_RECT.0 - 70.0, HEADTABLE_RECT.1);
            rich_text_box(
                ctx,
                &text,
                HEADTABLE_RECT.0 - 70.0 + 60.0,
                HEADTABLE_RECT.1 - 4.0,
                198.0,
                42.0,
                FONT_ARIAL,
                12.0,
                "#1a1a1a",
                true,
                true,
            );
        }
    }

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
            // score floaters may be two-line ("Entrée\n+20")
            for (li, line) in f.text.split('\n').enumerate() {
                draw_centered_text(
                    ctx,
                    line,
                    f.x,
                    f.y + li as f64 * 19.0,
                    &format!("700 17px {}", FONT_COMIC),
                    &f.color,
                );
            }
            ctx.set_global_alpha(1.0);
        }
    }

    /// Cheatmode-gated state dump for automated playthrough testing
    /// (written to localStorage by lib.rs; unused in normal play).
    pub fn debug_json(&self, app: &App) -> String {
        let carry_name = |c: Option<CarryKind>| match c {
            Some(CarryKind::Appetizer) => "\"app\"",
            Some(CarryKind::Dinner) => "\"din\"",
            Some(CarryKind::Cake) => "\"cake\"",
            Some(CarryKind::Gift) => "\"gift\"",
            Some(CarryKind::MusicSheet) => "\"sheet\"",
            Some(CarryKind::Drink) => "\"drink\"",
            None => "null",
        };
        let mut s = String::with_capacity(8192);
        s.push_str(&format!(
            "{{\"time\":{},\"score\":{},\"state\":{},\"chain\":{},\"chain_kind\":{},\"mood_boosts\":{},\"hint_ready\":{},\"paused\":{},\"active\":{},\"quinn_sel\":{},\"guests\":[",
            self.time_ms as i64, self.score, self.state, self.chain_count,
            self.chain_kind.unwrap_or(-1), self.mood_boosts,
            self.hint_timer > 59999.0, self.overlay.is_some(), self.active_server,
            self.quinn_selected as i32
        ));
        for (i, g) in self.guests.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let (bx1, by1, bx2, by2) = self.guest_bounds(app, i);
            let (hw, hh, hrx, hry) = Self::frame_dims_at(app, &self.char_anim(app, g), app.time_ms, 0.0);
            let (hx1, hy1, hx2, hy2) = (g.pos.0 - hrx, g.pos.1 - hry, g.pos.0 - hrx + hw, g.pos.1 - hry + hh);
            s.push_str(&format!(
                "{{\"id\":{},\"x\":{},\"y\":{},\"desire\":{},\"phase\":{},\"anim\":{},\"course\":{},\"table\":{},\"chair\":{},\"type\":{},\"match\":{},\"pat\":{:.0},\"patmax\":{:.0},\"click\":[{:.0},{:.0}],\"b\":[{:.0},{:.0},{:.0},{:.0}],\"hb\":[{:.0},{:.0},{:.0},{:.0}],\"an\":\"{}\",\"vis\":{},\"spn\":{}}}",
                i, g.pos.0 as i64, g.pos.1 as i64, g.desire, g.phase, g.anim, g.course_idx,
                g.table.map(|t| t as i64).unwrap_or(-1),
                g.chair.map(|c| c.1 as i64).unwrap_or(-1),
                g.guest_type, g.match_type, g.patience, g.patience_max,
                g.pos.0 as i64, (g.pos.1 - 40.0) as i64,
                bx1, by1, bx2, by2,
                hx1, hy1, hx2, hy2,
                self.char_anim(app, g).replace(['\\', '"'], ""),
                g.visible as i32, g.spawned as i32
            ));
        }
        s.push_str("],\"servers\":[");
        let mut first = true;
        let mut push_srv = |s: &mut String, srv: &Server| {
            if !first {
                s.push(',');
            }
            first = false;
            s.push_str(&format!(
                "{{\"carry\":[{},{}],\"q\":{},\"busy\":{},\"x\":{},\"y\":{}}}",
                carry_name(srv.carrying[0]),
                carry_name(srv.carrying[1]),
                srv.queue.len(),
                srv.current.is_some() || srv.work_until > self.time_ms,
                srv.pos.0 as i64,
                srv.pos.1 as i64
            ));
        };
        for srv in &self.servers {
            push_srv(&mut s, srv);
        }
        push_srv(&mut s, &self.quinn);
        s.push_str("],\"alerts\":[");
        for (i, a) in self.alerts.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let (cx, cy) = if a.category == ALERT_DYNAMIC { a.pos } else { (a.pos.0 + 45.0, a.pos.1 + 45.0) };
            s.push_str(&format!(
                "{{\"cat\":{},\"active\":{},\"click\":[{:.0},{:.0}]}}",
                a.category, a.active as i32, cx, cy
            ));
        }
        s.push_str("],\"slots\":[");
        for (i, (c, (cx, cy))) in Self::slot_centers(self.chef_table_tier).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{{\"c\":{},\"x\":{:.0},\"y\":{:.0}}}", c, 518.0 + cx, 30.0 + cy - 20.0));
        }
        let tb = self.textbox_click.or(if self.note_bubble_open { Some((325.0, 500.0)) } else { None });
        let wine = if self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5 { "[758,295]" } else { "null" };
        let cannon = if self.hint_enabled { "[162,515]" } else { "null" };
        s.push_str("],\"chairs\":[");
        {
            let mut first_ch = true;
            for (ti, t) in self.tables.iter().enumerate() {
                let _ = ti;
                for ci in 0..t.occupied.len() {
                    let (ax, ay) = t.guest_anchor(ci);
                    // drop point: centre of the chair_at() hit rect
                    let cp = t.chair_pos(ci);
                    let (dx, dy) = (cp.0 + 17.0, cp.1 + 30.0);
                    if !first_ch {
                        s.push(',');
                    }
                    first_ch = false;
                    s.push_str(&format!(
                        "{{\"ti\":{},\"ci\":{},\"ax\":{:.0},\"ay\":{:.0},\"dx\":{:.0},\"dy\":{:.0},\"tid\":{},\"occ\":{}}}",
                        ti, ci, ax, ay, dx, dy, t.def.table_id,
                        t.occupied[ci].map(|g| g as i64).unwrap_or(-1)
                    ));
                }
            }
        }
        s.push_str(&format!(
            "],\"ready\":[{},{},{}],\"textbox\":{},\"tut\":{},\"stations\":{{\"wine\":{},\"dj\":[745,552],\"couple\":[340,150],\"dishbin\":[769,396],\"champagne\":[50,470],\"cannon\":{}}}}}",
            self.chef_ready[0], self.chef_ready[1], self.chef_ready[2],
            match tb { Some((x, y)) => format!("[{:.0},{:.0}]", x, y), None => "null".to_string() },
            match &self.tut {
                Some(t) => format!(
                    "{{\"cur\":\"{}\",\"rp\":{},\"rc\":{},\"pause_pickup\":{},\"pause_seating\":{},\"done\":{}}}",
                    t.current.replace(['\\', '"'], ""), t.restrict_pickup, t.restrict_chair,
                    t.pause_server_pickup as i32, t.pause_seating as i32, t.done as i32
                ),
                None => "null".to_string(),
            },
            wine, cannon
        ));
        s
    }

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
        let win = self.state == STATE_WIN;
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
            score_line(ctx, app, "yourscore", self.score, 160.0, 335.0);
            score_line(ctx, app, "passscore", self.pass_score(), 160.0, 355.0);
            score_line(ctx, app, "masterscore", self.high_score(), 160.0, 375.0);
            score_line(ctx, app, "totalscore", self.score, 160.0, 395.0);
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
            if odd_beyond_first {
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
