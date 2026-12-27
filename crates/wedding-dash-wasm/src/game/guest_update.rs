//! Per-guest update (FUN_0042aeb0), desire activation, particles, end of level.

use super::*;

impl Game {
    pub fn guest_update(&mut self, app: &mut App, gi: usize, dt_ms: f64) -> i32 {
        let g = &mut self.guests[gi];
        if g.patience < 1.0 {
            g.angry_cd -= dt_ms;
        }
        let phase = g.phase;
        if phase == PHASE_DONE {
            return UPD_NONE;
        }
        if phase == PHASE_MATCH_HELD || phase == PHASE_MATCH {
            return phase;
        }
        if g.reseat_pending {
            g.reseat_pending = false;
            if !self.roll_reseat_wish(app, gi) {
                // nobody else to sit next to: the guest stays put
                self.guest_pop(gi);
                return UPD_NONE;
            }
            app.sfx("audio/sfx/ready_to_switch_seats.ogg");
            let g = &mut self.guests[gi];
            g.special_threshold = g.match_time;
            g.desire = DESIRE_RESEAT;
            return DESIRE_RESEAT;
        }
        if g.wait_ms > 0.0 && phase != PHASE_ACTIVE {
            g.wait_ms -= dt_ms;
            if let Some(ti) = g.table
                && (self.tables[ti].coffee_count > 0 || self.tables[ti].tissue_count > 0)
            {
                self.guests[gi].patience -= dt_ms / 10.0;
            }
            return UPD_NONE;
        }
        if phase == PHASE_BETWEEN {
            let course = g.course_idx;
            if course == 0 {
                g.desire = DESIRE_SIT;
            } else if course == -1 {
                g.gift_wait -= dt_ms;
                let empty_adj = match g.table {
                    Some(ti) => {
                        let ci = g.chair.map(|c| c.1 as i32).unwrap_or(-1);
                        self.tables[ti].empty_neighbors(ci)
                    }
                    None => 0,
                };
                if empty_adj == 0 || g.gift_wait < 0.0 {
                    self.guest_patience_bonus(gi);
                    self.guests[gi].desire = DESIRE_GIFT;
                    self.guests[gi].course_idx = 1;
                    let nd = self.guest_advance_desire(gi);
                    self.desire_activated(app, nd, gi);
                    if self.guests[gi].gift_wait < 0.0 {
                        self.guest_patience_penalty_third(gi);
                        self.guest_mark_angry(gi);
                        self.seating_chain = 0;
                    }
                    return UPD_NONE;
                }
                // fall through to shared tail with desire=-1
            } else if g.desire == DESIRE_DANCE || (g.desire == DESIRE_RESEAT && course == 10) {
                g.course_idx = 10;
                if g.dance_partner.is_some() {
                    g.wait_ms = 0.0;
                    g.desire = DESIRE_DANCE;
                } else if g.desire == DESIRE_DANCE {
                    // LAB_b499: desire stays 10 (uVar4=10)
                    g.desire = DESIRE_DANCE;
                } else {
                    g.desire = DESIRE_RESEAT;
                    g.wait_ms = 5000.0;
                }
            } else if g.reseat_scheduled {
                g.reseat_scheduled = false;
                self.guest_push(gi);
                self.guests[gi].reseat_pending = true;
                self.guests[gi].pct_resit = 0.0;
                self.guests[gi].desire = course;
            } else {
                // random special rolls
                let roll = |app: &mut App, pct: f64| pct > 0.0 && app.next_f64() * 101.0 < pct;
                let (desire_pick, patio) = {
                    let g = &self.guests[gi];
                    (g.desire, g.patience)
                };
                let _ = desire_pick;
                if roll(app, self.guests[gi].pct_music) {
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_MUSIC;
                    g.special_threshold = patio - g.music_time;
                    g.pct_music = 0.0;
                } else if roll(app, self.guests[gi].pct_drink) {
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_DRINK;
                    g.special_threshold = patio - g.drink_time;
                    g.pct_drink = 0.0;
                } else if roll(app, self.guests[gi].pct_coffee) {
                    let pos = self.guests[gi].pos;
                    let uid = self.create_alert(ALERT_COFFEE, AlertKind::Coffee, pos, Some(gi), false);
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_COFFEE;
                    g.special_uid = uid;
                    g.special_threshold = patio - g.coffee_time;
                    let ci = g.course_idx.clamp(0, 4) as usize;
                    g.wait_ms = g.waits[ci];
                    // special anim (drunk uncle / crying aunt): it is what
                    // makes a click on the guest call Quinn, so it must not
                    // depend on the guest still chewing at this moment
                    g.anim = ANIM_SPECIAL;
                    g.pct_coffee = 0.0;
                } else if roll(app, self.guests[gi].pct_tissue) {
                    let pos = self.guests[gi].pos;
                    let uid = self.create_alert(ALERT_TISSUE, AlertKind::Tissue, pos, Some(gi), false);
                    app.sfx("audio/sfx/aunt_sobs.ogg");
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_TISSUE;
                    g.special_uid = uid;
                    g.special_threshold = patio - g.tissue_time;
                    let ci = g.course_idx.clamp(0, 4) as usize;
                    g.wait_ms = g.waits[ci];
                    // special anim (drunk uncle / crying aunt): it is what
                    // makes a click on the guest call Quinn, so it must not
                    // depend on the guest still chewing at this moment
                    g.anim = ANIM_SPECIAL;
                    g.pct_tissue = 0.0;
                } else if self.arcade
                    && self.guests[gi].table.is_some()
                    && roll(app, self.guests[gi].pct_resit)
                    && !self.guests[gi].reseat_blocked
                {
                    self.guest_push(gi);
                    self.guests[gi].reseat_pending = true;
                    self.guests[gi].pct_resit = 0.0;
                    self.guests[gi].desire = course;
                } else {
                    self.guests[gi].desire = course;
                }
            }
            // shared tail (line 258+)
            let idx_before = self.guests[gi].course_idx;
            self.guests[gi].phase = PHASE_ACTIVE;
            if idx_before < 10 {
                let desire = self.guests[gi].desire;
                match desire {
                    DESIRE_MUSIC | DESIRE_DRINK => {
                        self.guests[gi].wait_ms = 1000.0;
                    }
                    DESIRE_TISSUE | DESIRE_COFFEE => {
                        if idx_before >= 0 {
                            let ci = idx_before.min(4) as usize;
                            self.guests[gi].wait_ms = self.guests[gi].waits[ci];
                        }
                    }
                    _ => {
                        if desire != DESIRE_RESEAT && desire != DESIRE_MATCH {
                            if desire < DESIRE_MUSIC {
                                self.desire_effect(app, desire, gi);
                            }
                            if desire < DESIRE_CAKE {
                                self.guests[gi].course_idx += 1;
                            }
                            if self.guests[gi].course_idx < 0 {
                                self.guests[gi].wait_ms = 0.0;
                            } else {
                                let ci = self.guests[gi].course_idx.min(4) as usize;
                                self.guests[gi].wait_ms = self.guests[gi].waits[ci];
                            }
                        }
                    }
                }
            }
            // bubble icon refresh is handled at draw time from desire
            return self.guests[gi].desire;
        }
        if phase != PHASE_ACTIVE {
            return UPD_NONE;
        }
        // phase ACTIVE
        if self.guests[gi].desire == DESIRE_PREGIFT {
            self.guests[gi].gift_wait -= dt_ms;
            let (empty_adj, ti_opt, ci_opt) = match self.guests[gi].table {
                Some(ti) => {
                    let ci = self.guests[gi].chair.map(|c| c.1 as i32).unwrap_or(-1);
                    (self.tables[ti].empty_neighbors(ci), Some(ti), Some(ci))
                }
                None => (0, None, None),
            };
            if empty_adj == 0 || self.guests[gi].gift_wait < 0.0 {
                self.guest_patience_bonus(gi);
                self.guests[gi].desire = DESIRE_GIFT;
                self.guests[gi].course_idx = 1;
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
                if self.guests[gi].gift_wait < 0.0 {
                    let mt = self.guests[gi].match_type;
                    let mut bonus_done = false;
                    if (19..100).contains(&mt)
                        && let (Some(ti), Some(ci)) = (ti_opt, ci_opt)
                    {
                        let left = self.guest_at_chair(ti, ci - 1);
                        let right = self.guest_at_chair(ti, ci + 1);
                        let lv = self.match_eval(gi, left);
                        let rv = self.match_eval(gi, right);
                        let edge = self.tables[ti].edge_count(ci as usize);
                        if lv + rv == edge - empty_adj {
                            self.seating_bonus(app, gi);
                            bonus_done = true;
                        }
                    }
                    if !bonus_done {
                        self.guest_patience_penalty_third(gi);
                        self.guest_mark_angry(gi);
                        self.seating_chain = 0;
                    }
                }
                return UPD_NONE;
            }
            // fall through to patience drain below
        }
        let stage_before = self.guests[gi].patience_stage();
        self.guests[gi].patience -= dt_ms;
        let stage_after = self.guests[gi].patience_stage();
        if stage_before != stage_after || self.guests[gi].refresh_desire_fx {
            self.guests[gi].refresh_desire_fx = false;
            let d = self.guests[gi].desire;
            self.desire_effect(app, d, gi);
        }
        if self.guests[gi].patience < 1.0 {
            self.guests[gi].patience = 0.0;
            return UPD_ANGRY;
        }
        let desire = self.guests[gi].desire;
        if !matches!(desire, DESIRE_MUSIC | DESIRE_DRINK | DESIRE_RESEAT | DESIRE_TISSUE | DESIRE_COFFEE | DESIRE_MATCH)
            || self.guests[gi].special_threshold < self.guests[gi].patience
        {
            return UPD_NONE;
        }
        // special expiry: patience has dropped to the threshold stamped
        // when the request appeared (patience then, minus its request time)
        if desire == DESIRE_COFFEE {
            let uid = self.guests[gi].special_uid;
            self.alerts.retain(|a| !(a.category == ALERT_COFFEE && a.uid == uid));
            self.guests[gi].refresh_desire_fx = true;
        } else if desire == DESIRE_TISSUE {
            let uid = self.guests[gi].special_uid;
            self.alerts.retain(|a| !(a.category == ALERT_TISSUE && a.uid == uid));
            self.guests[gi].refresh_desire_fx = true;
        }
        self.guests[gi].patience -= self.guests[gi].patience_penalty;
        if self.guests[gi].patience > 0.0 {
            if desire != DESIRE_RESEAT {
                return UPD_SPECIAL_EXPIRED;
            }
            self.guest_pop(gi);
            return self.guests[gi].desire;
        }
        self.guests[gi].patience = 0.0;
        14
    }

    /// FUN_00444950: floating desire effect (points=0 text/sprite effect).
    pub fn desire_effect(&mut self, app: &mut App, desire: i32, _gi: usize) {
        // FUN_00443560 cases 0xe/0xf: coffee/tissue activations trigger
        // couple speech (couple3/couple4)
        match desire {
            DESIRE_COFFEE => self.couple_say(app, "couple3"),
            DESIRE_TISSUE => self.couple_say(app, "couple4"),
            _ => {}
        }
    }

    /// FUN_00450580 dispatcher.
    pub fn desire_activated(&mut self, app: &mut App, code: i32, gi: usize) {
        match code {
            2..=4 => {
                self.handle_desire_code(app, code, gi);
            }
            PHASE_MATCH | PHASE_MATCH_HELD | DESIRE_PREGIFT => {}
            8 | 9 => {
                // the original also stamps special_threshold with the clock
                // here; the port keeps the current value
                self.desire_effect(app, code, gi);
            }
            0 => {
                self.guests[gi].visible = true;
                self.guests[gi].spawned = true;
                app.sfx("audio/sfx/ready_to_be_seated.ogg");
                let slot = self.guests[gi].queue_slot.unwrap_or(0);
                let p = queue_slot_pos(slot);
                self.guests[gi].pos = (p.0, p.1);
                self.guests[gi].saved_pos = p;
            }
            _ => {
                self.handle_desire_code(app, code, gi);
            }
        }
    }

    /// FUN_00444a60: desire activated/expired handling.
    pub fn handle_desire_code(&mut self, app: &mut App, code: i32, gi: usize) {
        match code {
            1 => {
                app.sfx("audio/sfx/main_click.ogg");
                self.tut_emit(app, "ITEM_CREATED", ITEM_GIFT);
            }
            5 => {
                app.sfx("audio/sfx/main_click.ogg");
                self.tut_emit(app, "ITEM_CREATED", ITEM_MUSIC);
            }
            6 => {
                app.sfx("audio/sfx/main_click.ogg");
            }
            8 => {
                if let Some(ti) = self.guests[gi].table {
                    self.tables[ti].tissue_count += 1;
                }
                app.sfx("audio/sfx/main_click.ogg");
            }
            9 => {
                if let Some(ti) = self.guests[gi].table {
                    self.tables[ti].coffee_count += 1;
                }
                app.sfx("audio/sfx/main_click.ogg");
            }
            UPD_ANGRY => {
                // angry expiry: table special counts decay, -50 penalty (cooldown +274)
                let desire = self.guests[gi].desire;
                if let Some(ti) = self.guests[gi].table {
                    if desire == DESIRE_COFFEE {
                        if self.tables[ti].coffee_count > 0 {
                            self.tables[ti].coffee_count -= 1;
                        }
                    } else if desire == DESIRE_TISSUE && self.tables[ti].tissue_count > 0 {
                        self.tables[ti].tissue_count -= 1;
                    }
                }
                if self.guests[gi].angry_cd < 1.0 {
                    self.guests[gi].angry_cd = 8000.0;
                    let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1);
                    self.add_score("bonus", -50, gx, gy - 80.0, app);
                    app.sfx("audio/sfx/lost_points.ogg");
                    if desire == DESIRE_RESEAT {
                        let nd = self.guest_advance_desire(gi);
                        self.desire_activated(app, nd, gi);
                        if self.special_guest == Some(gi) {
                            self.special_guest = None;
                        }
                    }
                }
            }
            UPD_SPECIAL_EXPIRED => {
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
            }
            _ => {}
        }
    }

    /// FUN_00458540 guests update.
    pub fn guests_update(&mut self, app: &mut App, dt_ms: f64) {
        let mut all_visible = true;
        for gi in 0..self.guests.len() {
            if !self.guests[gi].visible && self.guests[gi].phase != PHASE_DONE {
                all_visible = false;
            }
            let desire = self.guests[gi].desire;
            if desire == DESIRE_POSTCAKE {
                if self.guests[gi].dance_timer < 1.0 {
                    let gi2 = gi;
                    self.guest_set_desire(gi2, DESIRE_DANCE);
                    self.guests[gi2].dance_timer = 5000.0;
                } else {
                    if self.guests[gi].dance_timer < 1000.0 && !self.guests[gi].dance_fx_shown {
                        self.guests[gi].dance_fx_shown = true;
                        self.particles_burst(
                            ParticleKind::Heart,
                            self.guests[gi].pos.0,
                            self.guests[gi].pos.1 - 60.0,
                            3,
                            app,
                        );
                    }
                    self.guests[gi].dance_timer -= dt_ms;
                }
                continue;
            }
            if self.dragged == Some(gi) || self.guests[gi].phase == PHASE_DONE {
                continue;
            }
            if self.guests[gi].desire == DESIRE_DANCE {
                let partner_ok = match self.guests[gi].dance_partner {
                    None => true,
                    Some(p) => {
                        self.guests[p].desire == DESIRE_DANCE
                            || (self.guests[p].guest_type == 7 && self.guests[p].course_idx == 10)
                    }
                };
                if partner_ok {
                    self.send_to_dance(app, gi);
                }
                continue;
            }
            // FUN_00458540 gate: (seated-range || !pauseSeating) &&
            // (!seated-range || !pauseRequests)
            let seated_range = self.guests[gi].anim_seated_range();
            let pause_seating = self.tut.as_ref().map(|t| t.pause_seating).unwrap_or(false);
            let pause_requests = self.tut.as_ref().map(|t| t.pause_requests).unwrap_or(false);
            let anim_ok = seated_range || !pause_seating;
            let req_ok = !seated_range || !pause_requests;
            let mut ret = -1;
            if anim_ok && req_ok {
                ret = self.guest_update(app, gi, dt_ms);
                if ret >= 0 {
                    self.tut_emit(app, "REQUEST_DESIRE", ret);
                }
            }
            // seated/queue anim states (FUN_00429440 / FUN_00429b10)
            self.guest_anim_tick(gi);
            if ret == DESIRE_RESEAT && self.guests[gi].pushed.is_none() {
                ret = self.guest_advance_desire(gi);
            }
            if ret >= 0 || !self.guests[gi].spawned {
                self.desire_activated(app, ret, gi);
            }
            // FUN_00462790 jitter assigned at anim set time during the
            // guest update (global counter order: servers, then guests)
            {
                let anim = self.char_anim(app, &self.guests[gi]);
                if !anim.is_empty() && self.guests[gi].last_anim_name != anim {
                    let j = self.next_anim_jitter();
                    self.guests[gi].anim_jitter = j;
                    self.guests[gi].last_anim_name = anim;
                }
            }
            if !self.guests[gi].visible && self.guests[gi].phase != PHASE_DONE {
                all_visible = false;
            }
        }
        if !self.arcade && all_visible && !self.last_guest_fx && !self.guests.is_empty() {
            self.last_guest_fx = true;
            self.particles_burst(ParticleKind::Confetti, 400.0, 120.0, 40, app);
        }
    }

    pub(super) fn guest_anim_tick(&mut self, gi: usize) {
        let g = &self.guests[gi];
        if g.anim == ANIM_DANCE || g.anim < ANIM_EAT || g.anim > ANIM_SPECIAL {
            // FUN_00429440 queue anims: patience > max/3 -> 0 else 1
            let a = if g.patience_max / 3.0 < g.patience { 0 } else { 1 };
            self.guests[gi].anim = a;
        } else {
            // Eating (anim 2, play-once): maintenance must not overwrite
            // it until the meal finishes (eat_until).
            if g.anim == ANIM_EAT && self.time_ms < g.eat_until {
                return;
            }
            // FUN_00429b10 seated anims by patience stage (codedesire 8/9 excluded)
            if g.course_idx != 0 && !matches!(g.desire, 0 | 8 | 9) {
                let stage = g.patience_stage();
                let target = match stage {
                    0 => 6,
                    1 => 5,
                    _ => 4,
                };
                self.guests[gi].anim = target;
                self.guests[gi].prev_stage = stage;
                self.guests[gi].prev_anim = target;
            }
        }
    }

    pub(super) fn update_particles(&mut self, dt_ms: f64) {
        let dt = dt_ms / 1000.0;
        for p in &mut self.particles {
            p.life -= dt_ms;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += p.grav * dt;
            p.rot += p.vr * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for f in &mut self.floaters {
            f.y -= 22.0 * dt;
        }
        self.floaters.retain(|f| self.time_ms - f.born < 1300.0);
    }

    pub(super) fn celebrate_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_004534d0
        self.time_ms += dt_ms;
        self.celebrate_timer -= dt_ms;
        self.servers_update(app, dt_ms);
        for gi in 0..self.guests.len() {
            if self.guests[gi].desire == DESIRE_POSTCAKE && self.guests[gi].phase != PHASE_DONE {
                if self.guests[gi].dance_timer < 1.0 {
                    self.guest_set_desire(gi, DESIRE_DANCE);
                    self.guests[gi].dance_timer = 10000.0;
                } else {
                    self.guests[gi].dance_timer -= dt_ms;
                }
            } else if self.guests[gi].desire == DESIRE_DANCE && self.guests[gi].phase != PHASE_DONE {
                let partner_ok = match self.guests[gi].dance_partner {
                    None => true,
                    Some(p) => {
                        self.guests[p].desire == DESIRE_DANCE
                            || (self.guests[p].guest_type == 7 && self.guests[p].course_idx == 10)
                    }
                };
                if partner_ok {
                    self.send_to_dance(app, gi);
                }
            }
        }
        self.update_particles(dt_ms);
        if self.celebrate_timer < 1.0 {
            self.state = self.pending_end_state;
            if self.pass_score() < self.score {
                self.state = LevelState::Win;
            }
            self.goal_tick(app);
            if self.state == LevelState::Win {
                self.save_score_career(app, true);
            } else {
                self.save_score_career(app, false);
            }
        }
    }

    pub fn save_score_career(&mut self, app: &mut App, _win: bool) {
        // FUN_00440f60/FUN_00440650: best score + expert flags, lifetime earned
        if self.arcade || self.end_saved {
            return;
        }
        self.end_saved = true;
        if self.state == LevelState::Win
            && let Some(level) = self.level
        {
            let venue = self.venue;
            let score = self.score;
            if let Some(p) = app.player_mut() {
                let entry = p.completed.entry(venue.to_string()).or_default();
                let best = entry.entry(level.to_string()).or_insert(0);
                let gained = (score - *best).max(0);
                *best = (*best).max(score);
                p.lifetime_earned += gained;
            }
            app.store_save();
        }
    }
}
