//! Pointer/keyboard handling, pause, music selection, hit-testing.

use super::*;

impl Game {
    /// Slot18 debug keys (FUN_00445f20), gated by user setting "cheatmode".
    pub fn debug_key(&mut self, app: &mut App, ch: char) {
        if !app.save.cheatmode {
            return;
        }
        match ch {
            // FUN_00445f20: '1'/'2' = FUN_00443560(game,1000/50,400,400,2,NULL)
            '1' => self.add_score("bonus", 1000, 400.0, 400.0, app),
            '2' => self.add_score("bonus", 50, 400.0, 400.0, app),
            'w' => {
                self.end_of_level_fx(app);
                self.state = LevelState::Win;
            }
            'l' => {
                self.state = LevelState::Lose;
            }
            'm' => {
                // FUN_00445f20 'm': FUN_0041e6c0(tut,300) winText3.8
                if let Some(tut) = &mut self.tut {
                    tut.textbox = Some((300.0, 150.0, app.t("winText3.8"), 0.0, 300.0));
                }
                app.sfx("audio/sfx/tutorial_window.ogg");
            }
            'j' => {
                if let Some(tut) = &mut self.tut {
                    tut.arrow = Some((320.0, 220.0));
                }
            }
            'k' => {
                if let Some(tut) = &mut self.tut {
                    tut.arrow = None;
                }
            }
            'q' => {
                if self.arcade {
                    app.screen = Screen::ArcadeSelect { selected: self.venue };
                } else {
                    app.screen = Screen::Metamap { venue: self.venue, selected: self.level.unwrap_or(1) };
                }
            }
            'd' => {
                // FUN_00445f20 'd': FUN_004387e0 scoreboard celebration
                // (bg_genericdance at (490,520), couple sprites hidden)
                // + celebration sounds (+0xef4/+0xf0c)
                self.debug_dance_until = self.time_ms + 10000.0;
                app.sfx("audio/sfx/bride_groom_to_dancefloor.ogg");
                app.sfx("audio/sfx/crowd_cheer.ogg");
            }
            'c' => {
                // FUN_004447c0(this,1): bring the empty TMovingParticle
                // sprite (+0xac0) to the root front — no visible content
            }
            'a' => {
                if let Some(p) = app.player_mut() {
                    p.upgrades.clear();
                }
                app.store_save();
            }
            's' => self.add_score("bonus", 100, 400.0, 300.0, app),
            'n' => {
                let v = self.pass_score();
                self.add_score("bonus", v, 400.0, 300.0, app);
            }
            'e' => {
                let v = self.high_score();
                self.add_score("bonus", v, 400.0, 300.0, app);
            }
            '7' => {
                if let Some(p) = app.player_mut() {
                    for v in 1..=5u32 {
                        let m = p.completed.entry(v.to_string()).or_default();
                        for l in 1..=10u32 {
                            m.entry(l.to_string()).or_insert(1000);
                        }
                    }
                }
                app.store_save();
            }
            _ => {}
        }
    }

    pub fn toggle_pause(&mut self, app: &mut App) {
        // FUN_0044a450
        if self.state == LevelState::Playing || self.state == LevelState::Celebrate {
            self.saved_state = self.state;
            self.state = LevelState::Paused;
            self.overlay = Some(Overlay::Pause);
            app.audio.stop_music();
        } else if self.state == LevelState::Paused {
            self.state = self.saved_state;
            self.overlay = None;
            self.resume_music(app);
        }
    }

    /// The page went to the background: a level in play pauses itself.
    pub fn pause_if_playing(&mut self, app: &mut App) {
        if self.overlay.is_none() && (self.state == LevelState::Playing || self.state == LevelState::Celebrate) {
            self.toggle_pause(app);
        }
    }

    pub fn resume_music(&mut self, app: &App) {
        let track = self.current_music_track();
        if !track.is_empty() {
            app.music(&track);
        }
    }

    pub fn current_music_track(&self) -> String {
        let dancing = self.guests.iter().any(|g| g.anim == ANIM_DANCE && g.phase == PHASE_DONE);
        let speaker_down = self.alerts.iter().any(|a| a.category == ALERT_SPEAKER && a.active);
        if speaker_down {
            return String::new();
        }
        if dancing {
            let fast = self.def.settings.s("fastMusic", "");
            let fast2 = self.def.settings.s("fastMusic2", "");
            if (self.time_ms / 45000.0) as i64 % 2 == 0 && !fast2.is_empty() { fast2 } else { fast }
        } else {
            self.def.settings.s("slowMusic", "")
        }
    }

    pub fn switch_server(&mut self, app: &mut App) {
        if self.servers.len() > 1 && self.state == LevelState::Playing && self.overlay.is_none() {
            self.active_server = (self.active_server + 1) % self.servers.len();
            app.sfx("audio/sfx/switch_waitress.ogg");
            self.tut_emit(app, "WAITRESS_SELECTED", 0);
        }
    }
    pub fn active_server(&self) -> usize {
        self.active_server.min(self.servers.len().saturating_sub(1))
    }

    pub(super) fn guest_at_point(&self, app: &App, pos: (f64, f64)) -> Option<usize> {
        // sprite-accurate hit (original slot11 hit = current frame bounds):
        // the old generous 88x124 box hijacked clicks meant for the
        // couple table / stations behind seated guests
        let mut best: Option<(usize, f64)> = None;
        for g in &self.guests {
            if !g.visible {
                // invisible (not yet entered) guests are never hit:
                // the original slot11 hit-tests visible sprites only.
                // (Previously BETWEEN-phase pre-enter guests could be
                // grabbed and seated while invisible/unclickable.)
                continue;
            }
            if g.phase == PHASE_DONE {
                continue;
            }
            let anim = self.char_anim(app, g);
            if anim.is_empty() {
                continue;
            }
            let (w, h, regx, regy) = Self::frame_dims_at(app, &anim, app.time_ms, 0.0);
            let x1 = g.pos.0 - regx;
            let y1 = g.pos.1 - regy;
            if pos.0 >= x1 && pos.0 <= x1 + w && pos.1 >= y1 && pos.1 <= y1 + h {
                let dx = pos.0 - (x1 + w / 2.0);
                let dy = pos.1 - (y1 + h / 2.0);
                let d = dx * dx + dy * dy;
                if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((g.id, d));
                }
            }
        }
        best.map(|(id, _)| id)
    }

    pub fn chair_at(&self, pos: (f64, f64)) -> Option<(usize, usize)> {
        // slot14 hover: first chair (table order, chair order) whose expanded
        // rect contains the point and which tutorial seating restriction allows.
        for (ti, t) in self.tables.iter().enumerate() {
            for ci in 0..t.occupied.len() {
                if let Some(tut) = &self.tut
                    && !tut.chair_allowed(ci as i32)
                {
                    continue;
                }
                let (cp, _) = (t.chair_pos(ci), ());
                // slot14 chair rect (FUN_0044ae30 disasm): chair bounds
                // (x1,y1,x2,y2) expanded x[-10,+10], y[-15,+70], inclusive
                // (JL/JG compares). Chair bounds are 35x30 at cp.
                let (x0, x1) = (cp.0 - 10.0, cp.0 + 35.0 + 10.0);
                let (y0, y1) = (cp.1 - 15.0, cp.1 + 30.0 + 70.0);
                if pos.0 >= x0 && pos.0 <= x1 && pos.1 >= y0 && pos.1 <= y1 {
                    return Some((ti, ci));
                }
            }
        }
        None
    }

    pub fn slot_centers(tier: i64) -> &'static [(usize, (f64, f64))] {
        // FUN_00432910 plate slot centers relative to serving table origin.
        // indices: 0 appetizer, 1 dinner, 2 cake
        match tier {
            // capacity 7: the plate the first table upgrade adds is a
            // dinner one (chef caps 2/3/2, FUN_00432d20)
            1 => &[
                (0, (40.0, 85.0)),
                (0, (40.0, 115.0)),
                (1, (80.0, 129.0)),
                (1, (125.0, 138.0)),
                (1, (170.0, 138.0)),
                (2, (215.0, 138.0)),
                (2, (260.0, 138.0)),
            ],
            t if t >= 2 => &[
                (0, (40.0, 73.0)),
                (0, (40.0, 94.0)),
                (0, (40.0, 115.0)),
                (1, (80.0, 129.0)),
                (1, (125.0, 138.0)),
                (1, (170.0, 138.0)),
                (2, (215.0, 138.0)),
                (2, (260.0, 138.0)),
            ],
            _ => &[
                (0, (40.0, 115.0)),
                (0, (80.0, 129.0)),
                (1, (125.0, 138.0)),
                (1, (170.0, 138.0)),
                (2, (215.0, 138.0)),
                (2, (260.0, 138.0)),
            ],
        }
    }

    /// Drink/champagne station rect (+0xad0): champagnetable sprite when the
    /// level has mood boosts, QuinnsTable otherwise (ctor stage 8).
    pub fn drink_station_rect(&self) -> (f64, f64, f64, f64) {
        if self.mood_boosts_initial >= 1 { CHAMPAGNE_TABLE_RECT } else { QUINN_TABLE_RECT }
    }

    pub(super) fn plate_at(&self, pos: (f64, f64)) -> Option<(usize, (f64, f64))> {
        // slot rects overlap by 10px; the original hit-tests sprites
        // topmost-first (last created = cake slots on top), so check
        // in reverse creation order or boundary clicks pick the
        // previous course's plate
        let slots = Self::slot_centers(self.chef_table_tier);
        // Match ANY slot sprite (filled or empty): in the original the
        // empty plate sprite is hit-tested too, so clicking an empty
        // dinner/cake plate must target that course (pickup then
        // no-ops) instead of falling through to the generic serving
        // table click, which grabs the first available (appetizer).
        for (course, (cx, cy)) in slots.iter().rev() {
            // expanded by 6px for touch: a near-miss on a plate must
            // target that plate, never fall through to the generic
            // serving-table pickup (which grabs an appetizer instead)
            let rx = SERVING.0 + cx - 25.0 - 6.0;
            let ry = SERVING.1 + cy - 40.0 - 6.0;
            if pos.0 >= rx && pos.0 < rx + 62.0 && pos.1 >= ry && pos.1 < ry + 52.0 {
                return Some((*course, (*cx, *cy)));
            }
        }
        None
    }

    /// Plate a click on the serving table was aimed at when it missed every
    /// plate: the closest one, sideways distance counting most (a tap that
    /// lands on the skirt under a plate means that plate). None above the
    /// plates (counter top, chef), where the click stays a generic one.
    pub(super) fn plate_near(&self, pos: (f64, f64)) -> Option<(usize, (f64, f64))> {
        let mut best: Option<((usize, (f64, f64)), f64)> = None;
        // topmost sprite first, as in plate_at: it wins ties
        for (course, (cx, cy)) in Self::slot_centers(self.chef_table_tier).iter().rev() {
            let (x0, y0) = (SERVING.0 + cx - 25.0, SERVING.1 + cy - 40.0);
            if y0 - pos.1 > 14.0 {
                continue;
            }
            let dx = (x0 - pos.0).max(pos.0 - (x0 + 50.0)).max(0.0);
            let dy = (y0 - pos.1).max(pos.1 - (y0 + 40.0)).max(0.0);
            let d = 4.0 * dx + dy;
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some(((*course, (*cx, *cy)), d));
            }
        }
        best.map(|(slot, _)| slot)
    }

    /// Seated guest whose request bubble or place at the table is under
    /// the point. Their sprite is only head and shoulders (and its size
    /// depends on the character): a tap on the bubble, or on the table in
    /// front of them, is still meant for them. Guests waiting to be moved
    /// are left out: those are dragged by their sprite.
    pub(super) fn guest_near_point(&self, app: &App, pos: (f64, f64)) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for g in &self.guests {
            if !g.visible || g.table.is_none() || g.phase == PHASE_DONE || self.dragged == Some(g.id) {
                continue;
            }
            if g.desire == DESIRE_RESEAT || g.desire == DESIRE_MATCH {
                continue;
            }
            let anim = self.char_anim(app, g);
            if anim.is_empty() {
                continue;
            }
            let (w, h, regx, regy) = Self::frame_dims_at(app, &anim, app.time_ms, 0.0);
            let (x1, y1) = (g.pos.0 - regx, g.pos.1 - regy);
            // sprite column down to the plate in front of the guest
            let place = Self::in_rect(pos, g.pos.0 - 21.0, y1, 42.0, (g.pos.1 + 30.0 - y1).max(h));
            // request bubble (draw_balloons: 42x42 at frame top-left
            // (-6,-37), shifted right for some characters)
            let bubble = g.phase == PHASE_ACTIVE
                && matches!(g.desire, DESIRE_APPETIZER..=DESIRE_DRINK | DESIRE_TISSUE | DESIRE_COFFEE)
                && Self::in_rect(pos, x1 - 8.0, y1 - 39.0, w.max(54.0) + 10.0, 39.0);
            if !place && !bubble {
                continue;
            }
            let d = (pos.0 - g.pos.0).abs();
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((g.id, d));
            }
        }
        best.map(|(id, _)| id)
    }

    pub(super) fn in_rect(pos: (f64, f64), x: f64, y: f64, w: f64, h: f64) -> bool {
        pos.0 >= x && pos.0 <= x + w && pos.1 >= y && pos.1 <= y + h
    }

    /// slot11 mouse-down (FUN_0044b360).
    pub fn on_mouse_down(&mut self, app: &mut App, pos: (f64, f64)) {
        if self.overlay.is_some() {
            return;
        }
        if self.state != LevelState::Playing && self.state != LevelState::Celebrate {
            return;
        }
        // Quinn note bubble consumes the click
        if self.note_bubble_open {
            self.close_note_bubble(app);
            return;
        }
        // tutorial textbox (THintBox 300x200 at its step position):
        // clicking it dismisses it ("click to continue" steps)
        if let Some(t) = &self.tut
            && let Some((tx, ty, _, _, _)) = t.textbox
        {
            let dx = tx.clamp(0.0, 500.0);
            let dy = ty.clamp(0.0, 400.0);
            if Self::in_rect(pos, dx, dy, 300.0, 200.0) {
                if let Some(t2) = &mut self.tut {
                    t2.textbox = None;
                }
                return;
            }
        }
        // hint icon (after 60s idle)
        if self.hint_enabled && self.hint_timer > 59999.0 && Self::in_rect(pos, 140.0, 470.0, 45.0, 90.0) {
            self.show_hint(app);
            return;
        }
        // Quinn alerts (registry items by category / sprite bounds)
        if self.alert_click(app, pos) {
            return;
        }
        // Table gifts / music sheets: hit the item sprite itself
        // (topmost, last guest wins — as in the original sprite hit
        // test), with a small touch margin. The guest frame bounds
        // alone miss the lower half of the gift box on the table.
        for gi in (0..self.guests.len()).rev() {
            let g = &self.guests[gi];
            if g.table.is_none() || g.phase != PHASE_ACTIVE {
                continue;
            }
            let (rx, ry, w, h) = match g.desire {
                DESIRE_GIFT => (g.pos.0 - 11.0, g.pos.1 - 13.0, 26.0, 28.0),
                DESIRE_MUSIC => (g.pos.0 - 8.0, g.pos.1 - 13.0, 20.0, 20.0),
                _ => continue,
            };
            if Self::in_rect(pos, rx - 6.0, ry - 6.0, w + 12.0, h + 12.0) {
                if self.guest_click(app, gi) {
                    return;
                }
                break;
            }
        }
        // guests
        if let Some(gi) = self.guest_at_point(app, pos)
            && self.guest_click(app, gi)
        {
            return;
        }
        // plates and menu icons: before the servers, whose click area
        // covers the bottom of the plates they stand in front of
        if self.plate_click(pos) {
            return;
        }
        // server sprites. Clicking the waitress who is already the active
        // one changes nothing: outside the tutorial (which waits for that
        // click) it goes to what she stands in front of instead.
        let active_hit = self.server_at(pos) == Some(self.active_server());
        let no_op = active_hit && !self.quinn_selected && self.tut.is_none();
        if !no_op && self.server_click(app, pos) {
            return;
        }
        // near-miss on a seated guest (bubble, place at the table)
        if let Some(gi) = self.guest_near_point(app, pos)
            && self.guest_click(app, gi)
        {
            return;
        }
        // stations
        self.station_click(app, pos);
    }

    /// Server whose click area is under the point (FUN_00442e30 hit).
    pub(super) fn server_at(&self, pos: (f64, f64)) -> Option<usize> {
        self.servers.iter().position(|srv| {
            (pos.0 - srv.pos.0).abs() < 36.0 && (pos.1 - srv.pos.1).abs() < 62.0 && pos.1 <= srv.pos.1 + 8.0
        })
    }

    /// Server sprite click (switch / Quinn emit): FUN_00442e30 via slot24
    /// id1900. True when a waitress or Quinn took the click.
    pub(super) fn server_click(&mut self, app: &mut App, pos: (f64, f64)) -> bool {
        if let Some(i) = self.server_at(pos) {
            if i != self.active_server() {
                self.active_server = i;
                app.sfx("audio/sfx/switch_waitress.ogg");
            }
            self.quinn_selected = false;
            self.tut_emit(app, "WAITRESS_SELECTED", 0);
            return true;
        }
        if (pos.0 - self.quinn.pos.0).abs() < 36.0
            && (pos.1 - self.quinn.pos.1).abs() < 62.0
            && pos.1 <= self.quinn.pos.1 + 8.0
        {
            self.quinn_selected = true;
            // FUN_00442e30 Quinn-select FX: heart effects at the couple
            if self.bride.is_some() && self.groom.is_some() {
                self.particles_burst(ParticleKind::Heart, 340.0, 105.0, 8, app);
            }
            self.tut_emit(app, "WAITRESS_SELECTED", 1);
            return true;
        }
        false
    }

    /// Menu course icons and the plates themselves: enqueue the walk to
    /// that course's plate. True when the click was on one of them.
    pub(super) fn plate_click(&mut self, pos: (f64, f64)) -> bool {
        // menu icons (topmost sprites over the serving counter): each one
        // enqueues its course's first plate
        let icon = (0..3usize).find(|&i| {
            let (ix, iy) = [(33.0, 12.0), (33.0, 45.0), (33.0, 78.0)][i];
            Self::in_rect(pos, MENU_POS.0 + ix, MENU_POS.1 + iy, 32.0, 23.0)
        });
        let slot = match icon {
            Some(i) => match Self::slot_centers(self.chef_table_tier).iter().find(|(c, _)| *c == i) {
                Some(&slot) => slot,
                None => return true,
            },
            // plates on the chef table (specific plate pickup)
            None => match self.plate_at(pos) {
                Some(slot) => slot,
                None => return false,
            },
        };
        self.enqueue_plate(slot);
        true
    }

    fn enqueue_plate(&mut self, (course, center): (usize, (f64, f64))) {
        let item = match course {
            0 => ITEM_APPETIZER,
            1 => ITEM_DINNER,
            _ => ITEM_CAKE,
        };
        if self.tut_pickup_allowed(item) {
            self.enqueue_station_active(TaskDest::Plate(course, center));
        }
    }

    pub(super) fn alert_click(&mut self, app: &mut App, pos: (f64, f64)) -> bool {
        // slot11 (FUN_0044b360): hit = problem-sprite bounds (FUN_004142b0
        // on +b3c/+b64/+b34 sprite rect) OR balloon bounds
        // (FUN_00414d90 by category); dynamic via FUN_00415080 expanded rect.
        let in_rect = |x: f64, y: f64, w: f64, h: f64| pos.0 >= x && pos.0 <= x + w && pos.1 >= y && pos.1 <= y + h;
        let hit = self.alerts.iter().find(|a| {
            if !a.active {
                return false;
            }
            let (x, y) = a.pos;
            let balloon = in_rect(x, y, 90.0, 90.0);
            match a.category {
                ALERT_DYNAMIC => {
                    let in_balloon = pos.0 >= x - 45.0 && pos.0 <= x + 45.0 && pos.1 >= y - 45.0 && pos.1 <= y + 45.0;
                    let in_expanded = (pos.0 - x).abs() <= 50.0 && pos.1 >= y - 150.0 && pos.1 <= y - 50.0;
                    in_balloon || in_expanded
                }
                ALERT_BRIDESMAIDS => {
                    let (fw, fh, frx, fry) = crate::ui::anim_frame_size(app, "images/Problems/Fight/fight1");
                    balloon || (fw > 0.0 && in_rect(x - frx, y - fry, fw, fh))
                }
                ALERT_DOG => {
                    let (fw, fh, frx, fry) = crate::ui::anim_frame_size(app, "images/Problems/dog/dogbarkloop");
                    let (bcx, bcy) = (x - frx + fw / 2.0, y - fry + fh / 2.0);
                    in_rect(bcx - 45.0, bcy - 45.0, 90.0, 90.0) || (fw > 0.0 && in_rect(x - frx, y - fry, fw, fh))
                }
                ALERT_CAKE_TIP => balloon || in_rect(CAKE_TABLE.0, CAKE_TABLE.1, 90.0, 81.0),
                ALERT_SPEAKER => {
                    balloon
                        || in_rect(SPEAKER_WIRE_POS.0 - 52.0, SPEAKER_WIRE_POS.1 - 10.0, 105.0, 21.0)
                        || in_rect(SPEAKER_POS.0 - 21.0, SPEAKER_POS.1 - 50.0, 42.0, 100.0)
                }
                _ => balloon,
            }
        });
        let Some(alert) = hit else { return false };
        let (cat, uid, guest) = (alert.category, alert.uid, alert.guest);
        match cat {
            ALERT_BRIDESMAIDS | ALERT_DOG => {
                if self.enqueue_alert_task_active(uid) {
                    self.tut_emit(app, "QUINN_EVENT_STARTED", -1);
                    app.sfx("audio/sfx/quinn_problem.ogg");
                }
                true
            }
            ALERT_CAKE_TIP | ALERT_SPEAKER | ALERT_DYNAMIC => {
                if self.enqueue_alert_task_active(uid) {
                    app.sfx("audio/sfx/quinn_problem.ogg");
                }
                true
            }
            ALERT_TISSUE | ALERT_COFFEE => {
                let _ = guest;
                false
            }
            _ => false,
        }
    }

    /// FUN_00429820: patience += max/2 (clamped), stage field reset;
    /// seated guests at full patience switch to happy anim 4.
    /// Skipped entirely for anim-7 (tissue/coffee) guests.
    pub(super) fn patience_boost(&mut self, gi: usize) {
        if self.guests[gi].anim == ANIM_SPECIAL {
            return;
        }
        let (p, max) = (self.guests[gi].patience, self.guests[gi].patience_max);
        self.guests[gi].patience = (p + max / 2.0).min(max);
        self.guests[gi].refresh_desire_fx = true;
        if self.guests[gi].anim_seated_range() && self.guests[gi].patience >= max && self.guests[gi].anim != ANIM_EAT {
            self.guests[gi].anim = ANIM_SEATED_ANGRY;
        }
    }

    pub(super) fn show_hint(&mut self, app: &mut App) {
        // FUN_00448b40 hint-icon click: confetti_blaster.ogg (+0xe14),
        // active-server anim tick, hint timer reset, fx_quinn_boost_meter
        // at the hint sprite, patience boost for seated-range guests
        app.sfx("audio/sfx/confetti_blaster.ogg");
        self.hint_timer = 0.0;
        if self.quinn_selected {
            self.quinn_happy();
        }
        self.hint_flash = 0.0;
        self.confetti_blaster_burst(app);
        for gi in 0..self.guests.len() {
            if self.guests[gi].anim_seated_range() {
                self.patience_boost(gi);
                self.guest_happier_burst(app, gi);
            }
        }
    }

    /// FUN_004293a0 + slot24(1500/1501) -> FUN_00440110/FUN_004400b0.
    pub fn guest_click(&mut self, app: &mut App, gi: usize) -> bool {
        if self.dragged.is_some() {
            return false;
        }
        let anim_ok = self.guests[gi].anim_seated_range();
        let desire = self.guests[gi].desire;
        let p3 = self.special_guest.is_some();
        let si = self.active_server();
        let p2 = self.servers[si].carrying.iter().any(|c| c.is_some());
        if anim_ok || desire == DESIRE_SIT || desire == DESIRE_RESEAT || desire == DESIRE_MATCH || p3 {
            self.slot24_guest_pickup(app, gi);
            return true;
        }
        if p2 {
            // FUN_004400b0 secondary path
            if self.guests[gi].phase != PHASE_DONE && anim_ok {
                self.detach_guest(gi);
                self.slot24_guest_pickup(app, gi);
                return true;
            }
        }
        false
    }

    pub(super) fn detach_guest(&mut self, gi: usize) {
        // FUN_0042a4e0(guest, 0, -1)
        if let Some((ti, ci)) = self.guests[gi].chair {
            self.tables[ti].occupied[ci] = None;
        }
        if self.guests[gi].table.is_some() {
            self.guests[gi].table = None;
            self.guests[gi].chair = None;
        }
    }

    pub(super) fn slot24_guest_pickup(&mut self, app: &mut App, gi: usize) {
        // FUN_00440110
        if self.dragged.is_some() {
            return;
        }
        let si = self.active_server();
        let desire = self.guests[gi].desire;
        let has_table = self.guests[gi].table.is_some();
        if has_table && desire != DESIRE_RESEAT && desire != DESIRE_MATCH {
            // anim==7 special (tissue/coffee): summon Quinn
            if self.guests[gi].anim == ANIM_SPECIAL {
                let uid = self.guests[gi].special_uid;
                if self.alerts.iter().any(|a| a.active && a.uid == uid) {
                    for a in self.alerts.iter_mut() {
                        if a.uid == uid {
                            a.active = false;
                        }
                    }
                    self.enqueue_guest_task_quinn(gi);
                    return;
                }
            }
            if self.servers[si].server_type == 0 && !self.tut_pause_waitress() {
                if desire == DESIRE_GIFT && !self.tut_pickup_allowed(ITEM_GIFT) {
                    app.sfx("audio/sfx/planning_wrong_choice.ogg");
                    return;
                }
                self.enqueue_guest_task(si, gi);
                return;
            }
            app.sfx("audio/sfx/planning_wrong_choice.ogg");
            return;
        }
        // start drag
        self.drag_orig_chair = self.guests[gi].chair;
        self.drag_orig_pos = self.guests[gi].pos;
        self.detach_guest(gi);
        self.dragged = Some(gi);
        app.sfx("audio/sfx/pickup_guest.ogg");
        self.tut_emit(app, "GUEST_CLICKED", 0);
    }

    pub(super) fn station_click(&mut self, app: &mut App, pos: (f64, f64)) {
        // menu panel: the card itself takes the click (its icons and the
        // plates were handled by plate_click). The bottom 20px of the
        // sprite are only its shadow, over the cake plates.
        if Self::in_rect(pos, MENU_POS.0, MENU_POS.1, 99.0, 110.0) {
            return;
        }
        // chef serving table body: a click that just missed a plate (on
        // the skirt under it, between two) takes that plate, not the first
        // one available (an appetizer whatever was aimed at); the rest of
        // the table keeps the original generic pickup
        if Self::in_rect(pos, SERVING.0, SERVING.1, 282.0, 200.0) {
            match self.plate_near(pos) {
                Some(slot) => self.enqueue_plate(slot),
                None => {
                    self.enqueue_station_active(TaskDest::Station(StationKind::ChefTable));
                }
            }
            return;
        }
        // couple head table (slot24 1303): gift delivery; if the
        // bridezilla-mood latch (+0x18c, stage 3) is set, remove item
        // 1004 now and send the active server (FUN_00458070 case1303);
        // the mood only resets when Quinn herself arrives (FUN_0044a8d0
        // tail: FUN_00439bb0 gated on server type 1)
        if Self::in_rect(pos, HEADTABLE_RECT.0, HEADTABLE_RECT.1, HEADTABLE_RECT.2, HEADTABLE_RECT.3) {
            let mood_active = !self.arcade && self.mood == 3;
            if mood_active {
                // FUN_00458070 case 1303 (latch set): enqueue QUINN
                // (*(game+0xb70)) and START item 1004 (FUN_004154f0);
                // the item is only removed on Quinn's arrival
                // (FUN_00439bb0 via FUN_0044a8d0 type-1 tail).
                for a in self.alerts.iter_mut() {
                    if a.category == ALERT_BRIDEZILLA_MOOD {
                        a.active = true;
                    }
                }
                self.mood_fix_pending = true;
                self.enqueue_quinn_station(TaskDest::Station(StationKind::CoupleTable));
                return;
            }
            // FUN_0043e740: active server walks to the couple table
            // (arrival delivers a carried gift if any, else nothing)
            self.enqueue_station_active(TaskDest::Station(StationKind::CoupleTable));
            return;
        }
        // wine table (only when level uses it)
        let use_wine = self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5;
        if use_wine && Self::in_rect(pos, WINE_TABLE.0, WINE_TABLE.1, 84.0, 90.0) {
            self.enqueue_station_active(TaskDest::Station(StationKind::WineTable));
            return;
        }
        // drink/champagne station (+0xad0, item 1306): enqueues to the
        // active server — Quinn gets a mood boost, waitress a drink pickup;
        // invalid when the level has no mood boosts (slot24 case 5).
        {
            let (x, y, w, h) = self.drink_station_rect();
            if Self::in_rect(pos, x, y, w, h) {
                // FUN_00458070 case 1306: gate is the CURRENT boost count
                // (*(game+0xaf0) < 1 -> wrong-choice sound), enqueue Quinn
                if self.mood_boosts >= 1 {
                    if self.enqueue_alert_task_quinn_station_champagne() {}
                } else {
                    app.sfx("audio/sfx/planning_wrong_choice.ogg");
                }
                return;
            }
        }
        // music table / DJ
        if Self::in_rect(pos, MUSIC_TABLE_RECT.0, MUSIC_TABLE_RECT.1, MUSIC_TABLE_RECT.2, MUSIC_TABLE_RECT.3) {
            self.enqueue_station_active(TaskDest::Station(StationKind::MusicTable));
            return;
        }
        // dish bin
        if Self::in_rect(pos, DISHBIN.0 - 6.0, DISHBIN.1 - 4.0, 62.0, 92.0) && !self.tut_pause_dishbin() {
            self.enqueue_station_active(TaskDest::Station(StationKind::DishBin));
        }
    }

    pub(super) fn enqueue_alert_task_quinn_station_champagne(&mut self) -> bool {
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        if self.quinn.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        self.quinn.queue.push_back(TaskDest::Station(StationKind::ChampagneTable));
        true
    }

    /// slot14 mouse-move (FUN_0044ae30).
    pub fn on_mouse_move(&mut self, app: &mut App, pos: (f64, f64)) {
        if self.overlay.is_some() {
            return;
        }
        if self.state != LevelState::Playing && self.state != LevelState::Celebrate {
            return;
        }
        if let Some(gi) = self.dragged {
            // FUN_0044ae30 drag move: follow the mouse, but when the point
            // is over a free chair (rect hit + occupant clears hover), the
            // guest SNAPS onto that chair (FUN_0043b4d0 bounds -> setPos).
            self.guests[gi].pos = (pos.0, pos.1 + 31.0);
            let chair = self.chair_at(pos).filter(|(ti, ci)| {
                let occupied_by_other = self.tables[*ti].occupied[*ci].map(|o| o != gi).unwrap_or(false);
                !occupied_by_other
            });
            self.hovered_chair = chair;
            if let Some((ti, ci)) = chair {
                self.guests[gi].pos = self.tables[ti].guest_anchor(ci);
                self.tut_emit(app, "GUEST_OVER_CHAIR", 0);
            }
        } else {
            self.hovered_chair = None;
            let hover = self.guest_at_point(app, pos).filter(|&gi| {
                let g = &self.guests[gi];
                g.anim_seated_range() || g.desire == DESIRE_SIT
            });
            if hover != self.hovered_guest {
                if let Some(old) = self.hovered_guest {
                    self.guests[old].highlight = false;
                }
                self.hovered_guest = hover;
                if let Some(h) = hover {
                    self.guests[h].highlight = true;
                }
            }
        }
    }

    /// slot13 mouse-up (FUN_0043ef70 -> slot24 id1502 drop FUN_00457cb0).
    pub fn on_mouse_up(&mut self, app: &mut App, pos: (f64, f64)) {
        if self.overlay.is_some() {
            return;
        }
        if self.state != LevelState::Playing && self.state != LevelState::Celebrate {
            return;
        }
        let Some(gi) = self.dragged else { return };
        self.drop_guest(app, gi, pos);
        self.dragged = None;
        self.hovered_chair = None;
    }

    pub(super) fn drop_guest(&mut self, app: &mut App, gi: usize, _pos: (f64, f64)) {
        // FUN_00457cb0: seats only on the STORED hovered chair (+0xb90,
        // set by the last slot14 move, occupant already cleared there).
        // The release point itself is never consulted in the binary, and
        // there is no nearest-chair fallback. The guest visible on a
        // chair (snapped during the move) is exactly the hovered one.
        let hovered = self.hovered_chair;
        let orig = self.drag_orig_chair;
        let valid_new = matches!(hovered, Some(h) if Some(h) != orig);
        if let Some((ti, ci)) = hovered.filter(|_| valid_new) {
            // swap: displaced guest moves to the dragged guest's original
            // chair first (FUN_00457cb0 order), then the dragged guest
            // attaches to the target chair
            let other = self.guest_at_chair(ti, ci as i32);
            if let (Some(o), Some((oti, oci))) = (other, orig)
                && o != gi
            {
                self.guest_push(o);
                self.attach_guest(o, oti, oci);
                self.guests[o].pos = self.tables[oti].guest_anchor(oci);
                self.guest_pop(o);
                match self.guests[o].desire {
                    DESIRE_RESEAT => self.reseat_eval(app, Some(o), true),
                    DESIRE_MATCH => self.match_couple_eval(app, o),
                    _ => {}
                }
            }
            self.attach_guest(gi, ti, ci);
            self.drag_orig_chair = None;
            match self.guests[gi].desire {
                DESIRE_RESEAT => self.reseat_eval(app, Some(gi), true),
                DESIRE_MATCH => self.match_couple_eval(app, gi),
                _ => self.seat_evaluate(app, gi, ti, ci),
            }
            return;
        }
        // return to original chair/queue
        if let Some((oti, oci)) = orig {
            self.attach_guest(gi, oti, oci);
            let p = self.tables[oti].guest_anchor(oci);
            self.guests[gi].pos = p;
            self.guests[gi].saved_pos = p;
            self.guest_pop(gi);
        } else {
            self.guests[gi].pos = self.guests[gi].saved_pos;
        }
        self.drag_orig_chair = None;
    }

    pub fn attach_guest(&mut self, gi: usize, ti: usize, ci: usize) {
        self.guests[gi].visible = true;
        self.guests[gi].spawned = true;
        // FUN_0042a4e0 attach branch (clear old slot only if still ours:
        // during swaps the occupant of the target chair is moved first,
        // FUN_00457cb0 order, so its slot must not be wiped here)
        if let Some((oti, oci)) = self.guests[gi].chair
            && (oti != ti || oci != ci)
            && self.tables[oti].occupied[oci] == Some(gi)
        {
            self.tables[oti].occupied[oci] = None;
        }
        self.guests[gi].orig_table = Some(ti);
        self.guests[gi].orig_chair = ci as i32;
        self.tables[ti].occupied[ci] = Some(gi);
        self.guests[gi].table = Some(ti);
        self.guests[gi].chair = Some((ti, ci));
        let p = self.tables[ti].guest_anchor(ci);
        self.guests[gi].pos = p;
        self.guests[gi].saved_pos = p;
        self.queue_clear(gi);
    }

    /// Seating evaluation after attach (FUN_004539d0 body without the
    /// chair-occupancy bookkeeping, which attach_guest already did).
    pub fn seat_evaluate(&mut self, app: &mut App, gi: usize, ti: usize, ci: usize) {
        // reuse seat_guest's evaluation (attach already done by drop path;
        // seat_guest re-attaches idempotently and runs the full evaluation)
        self.seat_guest(app, gi, ti, ci);
    }
}
