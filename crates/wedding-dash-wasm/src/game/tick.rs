//! Per-frame level update: main tick, timers, chef, alerts, scoreboard, goals.

use super::*;

impl Game {
    /// FUN_0045cf30 dispatcher equivalent: called every frame from lib step.
    pub fn update(&mut self, app: &mut App, dt_ms: f64) {
        app.audio.tick(&app.assets);
        if self.note_bubble_open {
            // FUN_0045ca90 early-out while Quinn talk bubble is open:
            // only the bubble timer (FUN_00444ed0) advances.
            self.note_bubble_timer += dt_ms;
            if self.note_bubble_timer > 12000.0 {
                self.close_note_bubble(app);
            }
            self.update_particles(dt_ms);
            return;
        }
        // the arcade upgrade dialog is modal: the reception waits behind it
        if matches!(self.overlay, Some(Overlay::Shop { .. })) {
            self.update_particles(dt_ms);
            return;
        }
        match self.state {
            STATE_PLAYING => self.main_tick(app, dt_ms),
            STATE_CELEBRATE => self.celebrate_tick(app, dt_ms),
            STATE_WIN | STATE_LOSE => {
                self.update_particles(dt_ms);
            }
            STATE_PAUSED => {
                self.update_particles(dt_ms);
            }
            _ => {}
        }
    }

    pub fn close_note_bubble(&mut self, app: &mut App) {
        if !self.note_bubble_open {
            return;
        }
        self.note_bubble_open = false;
        self.tut_emit(app, "CLOSE_QUINN_TALK_BUBBLE", 0);
    }

    /// FUN_0045ca90 main tick (state 2).
    pub(super) fn main_tick(&mut self, app: &mut App, dt_ms: f64) {
        self.time_ms += dt_ms;
        let t = self.time_ms;
        // planning reward FX (FUN_0045ca90 +0x14e9 branch)
        if self.planning_reward_pending {
            self.planning_reward_pending = false;
            let msg = app.t_args("gotPlanningPoints", &[&self.planning_bonus_points.to_string()]);
            self.floaters.push(Floater {
                x: 400.0,
                y: 90.0,
                text: crate::screens::strip_tags(&msg),
                born: t,
                color: "#a0206a".into(),
            });
            app.sfx("audio/sfx/wedding_planning_bonus.ogg");
        }
        // bridezilla meter (FUN_00448ab0 when +0x14a0 pending)
        if !self.music_armed && self.music_init {
            self.music_meter_tick(dt_ms);
        }
        // couple timers (FUN_00458280 head)
        self.couple_timers_tick(app, dt_ms);
        // ambient dancing-guest sounds (FUN_004409e0)
        if self.music_init {
            self.ambient_timer += dt_ms;
            if self.ambient_timer > 29999.0 {
                self.ambient_timer = 0.0;
                app.sfx("audio/sfx/dancing_guest_01.ogg");
            }
            self.ambient_timer2 += dt_ms;
            if self.ambient_timer2 > 53999.0 {
                self.ambient_timer2 = 0.0;
                app.sfx("audio/sfx/dancing_guest_02.ogg");
            }
        }
        // bridesmaids/dog object (FUN_00443160 -> FUN_00401970)
        self.bridesmaids_tick(app, dt_ms);
        // cake table object (FUN_004026a0)
        self.cake_tick(app, dt_ms);
        // scheduled reseat events (list at +0xc34)
        // (not assumed sorted: level 4-8 lists 170s before 140s, which
        // used to hold the 140s event back until 170s)
        if let Some(i) = self.scheduled.iter().position(|&(time, _)| t >= time) {
            let (_, gtype) = self.scheduled.remove(i);
            self.trigger_scheduled_reseat(app, gtype);
        }
        // tutorial timers (FUN_0041eb80)
        if let Some(tut) = &mut self.tut {
            tut.tick(dt_ms);
        }
        // chef refill FIFO (FUN_0044bd90)
        self.chef_tick(app, dt_ms);
        // scoreboard/couple mood (FUN_00438de0)
        self.scoreboard_tick(app, dt_ms);
        // goal reached FX (FUN_00440a70)
        self.goal_tick(app);
        // hint timer (main tick +0x1500 block)
        if self.hint_enabled {
            self.hint_timer = (self.hint_timer + dt_ms).min(60000.0);
            if self.hint_timer >= 60000.0 {
                self.hint_flash += dt_ms;
                if self.hint_flash > 1000.0 {
                    self.hint_flash = 0.0;
                }
            }
        }
        if self.arcade {
            self.arcade_tick(app, dt_ms);
            if self.state != STATE_PLAYING {
                self.update_particles(dt_ms);
                return;
            }
        }
        // Quinn registry tick (FUN_00414910): activation + -$50/8s
        self.registry_tick(app, dt_ms);
        // waitresses + Quinn (FUN_00453010)
        self.servers_update(app, dt_ms);
        // guests (FUN_00458540)
        self.guests_update(app, dt_ms);
        // music selection: slow <-> fast by dancing, stop while speaker down
        {
            let track = self.current_music_track();
            if track.is_empty() {
                app.audio.stop_music();
            } else {
                app.music(&track);
            }
        }
        self.update_particles(dt_ms);
        // end check (FUN_0045ca90 tail): all last-requests delivered
        if !self.arcade && self.total_created <= self.last_request_done {
            self.state = STATE_CELEBRATE;
            self.celebrate_timer = 10000.0;
            self.pending_end_state = if self.score < self.pass_score() { STATE_LOSE } else { STATE_WIN };
            app.sfx("audio/sfx/preparing_food.ogg");
        }
    }

    pub(super) fn music_meter_tick(&mut self, dt_ms: f64) {
        // FUN_00448ab0: counter += step; bounce/arm at ends
        let step = self.music_step;
        self.music_counter += (step as f64 * dt_ms / 1000.0) as i64;
        if step < 0 {
            if self.music_counter < 1 {
                self.music_counter = step * 2;
                self.music_step = -step;
            }
        } else if self.music_counter >= self.music_level {
            self.music_counter = self.music_level;
            self.music_armed = true;
        }
    }

    pub(super) fn couple_timers_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00458280: bride/groom held timers (match-couple sequence)
        if self.bride.is_none() {
            self.couple_timer1 += dt_ms;
        } else {
            self.couple_timer2 += dt_ms;
        }
        if self.couple_limit1 <= self.couple_timer1 {
            self.couple_timer1 = 0.0;
            self.couple_held = false;
            if let Some(gi) = self.bride.take() {
                self.guest_pop(gi);
                self.guests[gi].reseat_blocked = false;
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
            }
            if let Some(gi) = self.groom.take() {
                self.guest_pop(gi);
                self.guests[gi].reseat_blocked = false;
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
            }
            self.couple_timer2 = 0.0;
            self.couple_limit1 = 99999.0;
            self.couple_limit2 = 99999.0;
        }
        let _ = &mut self.couple_timer2;
    }

    pub(super) fn bridesmaids_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00401970 on the b3c object
        self.bridesmaids_elapsed += dt_ms;
        if self.bridesmaids_elapsed < self.bridesmaids_delay {
            return;
        }
        self.bridesmaids_elapsed = 0.0;
        if app.chance(self.bridesmaids_chance) {
            self.bridesmaids_delay = 9_999_000.0;
            self.bridesmaids_chance = 0.0;
            // sprite (+0xb3c) setPos in FUN_00443160 when the event fires:
            // dog (20,140), bridesmaids fight (635,324)
            let (cat, kind, pos) = if self.bridesmaids_use_dog {
                (ALERT_DOG, AlertKind::Dog, (20.0, 140.0))
            } else {
                (ALERT_BRIDESMAIDS, AlertKind::Bridesmaids, (635.0, 324.0))
            };
            self.create_alert(cat, kind, pos, None, true);
            // FUN_004377b0(couple, 1|2) speech on event start
            self.couple_say(app, if self.bridesmaids_use_dog { "couple1" } else { "couple2" });
            self.tut_emit(app, "QUINN_EVENT_STARTED", 3);
            if self.bridesmaids_use_dog {
                app.sfx("audio/sfx/dog_bark.ogg");
            } else {
                app.sfx("audio/sfx/bridesmaids_fight.ogg");
            }
        }
    }

    pub(super) fn cake_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_004026a0 on the TCakeTable object
        self.cake_elapsed += dt_ms;
        if self.cake_elapsed <= self.cake_delay || self.cake_chance == 0.0 {
            return;
        }
        self.cake_elapsed = 0.0;
        if app.chance(self.cake_chance) {
            self.cake_chance = 0.0;
            app.sfx("audio/sfx/cake_teetering.ogg");
            // FUN_00415da0(registry,1002,475,h+115,455,30,465,80)
            self.create_alert(ALERT_CAKE_TIP, AlertKind::CakeTip, (465.0, 80.0), None, true);
        }
    }

    pub(super) fn create_alert(
        &mut self,
        category: i32,
        kind: AlertKind,
        pos: (f64, f64),
        guest: Option<usize>,
        active: bool,
    ) -> i32 {
        let uid = self.next_alert_uid;
        self.next_alert_uid += 1;
        self.alerts.push(Alert {
            category,
            uid,
            pos,
            active,
            delay_left: 0.0,
            penalty_acc: 0.0,
            guest,
            kind,
            active_since: if active { self.time_ms } else { -1.0 },
        });
        uid
    }

    pub(super) fn registry_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00414910
        let mut to_score: Vec<(i64, (f64, f64))> = Vec::new();
        for a in self.alerts.iter_mut() {
            if a.active {
                a.penalty_acc += dt_ms;
                if a.penalty_acc > 8000.0 {
                    a.penalty_acc = 0.0;
                    to_score.push((-50, a.pos));
                }
            } else {
                a.delay_left -= dt_ms;
                if a.delay_left < 1.0 {
                    a.active = true;
                    if a.active_since < 0.0 {
                        a.active_since = self.time_ms;
                    }
                }
            }
        }
        for (pts, (x, y)) in to_score {
            // FUN_00443560(game,-50,itemX,itemY,2,NULL)
            self.add_score("bonus", pts, x, y, app);
        }
        // dynamic alert FX (chef fire flames / bees hover while active)
        let dyn_pos: Vec<(AlertKind, (f64, f64))> =
            self.alerts.iter().filter(|a| a.active && a.category == ALERT_DYNAMIC).map(|a| (a.kind, a.pos)).collect();
        for (kind, pos) in dyn_pos {
            match kind {
                AlertKind::ChefFire => {
                    if (self.time_ms as i64) % 2 == 0 {
                        self.particles_burst(ParticleKind::Flame, pos.0, pos.1, 1, app);
                    }
                }
                AlertKind::Bees if (self.time_ms as i64) % 3 == 0 => {
                    self.particles_burst(ParticleKind::Bee, pos.0, pos.1, 1, app);
                }
                _ => {}
            }
        }
    }

    pub(super) fn chef_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_0044bd90: serial FIFO refill queue, head only
        if self.tut_pause_cook() {
            return;
        }
        self.chef_anim = if self.chef_refills.is_empty() { 0 } else { 1 };
        if let Some((code, rem)) = self.chef_refills.front_mut() {
            *rem -= dt_ms;
            if *rem < 0.0 {
                let code = *code;
                self.chef_refills.pop_front();
                self.chef_add_food(app, code);
            }
        }
    }

    pub(super) fn chef_add_food(&mut self, app: &mut App, food_code: i32) {
        // FUN_00440c40 AddFood: 2=appetizer(item1), 3=dinner(item2), 4=cake(item3)
        let (idx, item_type) = match food_code {
            2 => (0usize, ITEM_APPETIZER),
            3 => (1, ITEM_DINNER),
            4 => (2, ITEM_CAKE),
            _ => return,
        };
        if self.chef_ready[idx] < self.chef_caps[idx] {
            self.chef_ready[idx] += 1;
        }
        app.sfx("audio/sfx/preparing_food.ogg");
        self.tut_emit(app, "ITEM_CREATED", item_type);
    }

    pub fn chef_schedule_refill(&mut self, food_code: i32) {
        // FUN_004504a0
        self.chef_refills.push_back((food_code, self.chef_delay_ms));
    }

    pub(super) fn scoreboard_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00437760: FUN_00436d50 lerp displayed happiness toward target
        // (step 25 every 0.75s, snap when |delta| <= 25), then stage from
        // displayed ratio (FUN_00436e90: >0.6666->0, >0.3333->1, <=0->3, else 2)
        self.happy_accum += dt_ms / 1000.0;
        if self.happy_accum > 0.75 {
            self.happy_accum -= 0.75;
            let delta = self.happiness_target - self.happiness;
            if delta.abs() <= 25.0 {
                self.happiness = self.happiness_target;
            } else {
                self.happiness += if delta > 0.0 { 25.0 } else { -25.0 };
                if self.happiness > self.happiness_target {
                    self.happiness = self.happiness_target;
                }
            }
        }
        let ratio = if self.happiness_max > 0.0 { self.happiness / self.happiness_max } else { 1.0 };
        let new_mood = if ratio > 0.6666 {
            0
        } else if ratio > 0.3333 {
            1
        } else if ratio <= 0.0 {
            3
        } else {
            2
        };
        if new_mood == self.mood {
            self.mood_timer += dt_ms;
            // stage 0 sustained: kiss FX every 10s (FUN_004380f0), hearts
            // sprite shown every 3rd kiss for ~8s
            if new_mood == 0 && self.mood_timer > 10000.0 {
                // FUN_004380f0: kissing.ogg (+0x150), fx_kiss; every 3rd
                // kiss shows the hintbox with a random bgHappy speech
                self.mood_timer = 0.0;
                self.mood_kiss_count += 1;
                app.sfx("audio/sfx/kissing.ogg");
                self.particles_burst(ParticleKind::Heart, 340.0, 130.0, 6, app);
                if self.mood_kiss_count == 3 {
                    self.mood_kiss_count = 0;
                    self.couple_say_random(app, "bgHappy", 30);
                }
            }
        } else {
            let prev_mood = self.mood;
            self.mood_timer = 0.0;
            self.mood = new_mood;
            // stage-entry speeches (FUN_00438de0 switch on new stage,
            // random picks via FUN_00436f10 over the bg* lists)
            match new_mood {
                0 => {
                    self.mood_kiss_count = 0;
                    self.couple_say_random(app, "bgHappy", 30);
                }
                1 => {
                    if prev_mood == 0 {
                        self.couple_say_random(app, "bgNeutral", 20);
                    } else {
                        self.couple_say_random(app, "bgMadToNeutral", 5);
                    }
                }
                _ => {}
            }
            if new_mood == 2 {
                if !self.mood_steam_shown {
                    // FUN_00438de0 case2: steam FX once (byte+0x18d latch
                    // until FUN_00439bb0 mood reset)
                    self.mood_steam_shown = true;
                    self.particles_burst(ParticleKind::Sparkle, 340.0, 70.0, 10, app);
                }
                app.sfx("audio/sfx/bride_groom_sad.ogg");
                self.couple_say_random(app, "bgMad", 20);
            }
            if new_mood == 3 {
                // FUN_00438de0 case3: hide hintbox, bridezilla.ogg (+0x140),
                // fx_bridezilla, item1004 (career only)
                self.couple_speech = None;
                app.sfx("audio/sfx/bridezilla.ogg");
                self.particles_burst(ParticleKind::Sparkle, 400.0, 80.0, 8, app);
                if !self.arcade && !self.alerts.iter().any(|a| a.category == ALERT_BRIDEZILLA_MOOD && a.active) {
                    // FUN_00401060(game,1004,340,0,340,0,340,50)
                    self.create_alert(ALERT_BRIDEZILLA_MOOD, AlertKind::BridezillaMood, (340.0, 50.0), None, true);
                }
            }
        }
        if new_mood == 3 {
            self.bridezilla_timer += dt_ms;
        } else {
            self.bridezilla_timer = 0.0;
        }
    }

    pub(super) fn goal_tick(&mut self, app: &mut App) {
        // FUN_004440a70: pass reached / expert reached celebrations.
        // Both sites call FUN_0042d5c0(activeServer): Quinn (type 1) with an
        // empty path switches to happy anim 19 (slot16(19,1)).
        if !self.level_end_shown && self.score >= self.pass_score() {
            self.level_end_shown = true;
            if !self.arcade {
                app.sfx("audio/sfx/goal_completed.ogg");
                self.particles_burst(ParticleKind::Heart, 400.0, 100.0, 10, app);
            }
            if self.quinn.path.is_empty() {
                let j = self.next_anim_jitter();
                self.quinn.anim_jitter = j;
                self.quinn.anim_logical = 19;
                self.quinn.anim_loop = false;
                self.quinn.anim_t0 = self.time_ms;
            }
        }
        if !self.expert_shown && self.score >= self.high_score() {
            self.expert_shown = true;
            if !self.arcade {
                app.sfx("audio/sfx/expert_score.ogg");
                self.particles_burst(ParticleKind::Star, 400.0, 100.0, 12, app);
            }
            if self.quinn.path.is_empty() {
                let j = self.next_anim_jitter();
                self.quinn.anim_jitter = j;
                self.quinn.anim_logical = 19;
                self.quinn.anim_loop = false;
                self.quinn.anim_t0 = self.time_ms;
            }
        }
    }

    pub(super) fn arcade_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_0045ca30: bridezilla-mood lose after 6s, else spawn + goal check
        if self.mood == 3 && self.bridezilla_timer > 6000.0 {
            self.state = STATE_LOSE;
            self.pending_end_state = STATE_LOSE;
            self.arcade_record(app);
            return;
        }
        self.arcade_spawn(app, dt_ms);
        self.arcade_goal_check(app);
    }

    pub(super) fn arcade_goal_check(&mut self, app: &mut App) {
        // FUN_00440310: pass doubled each goal, spawn interval speeds up
        if self.score >= self.pass_score() && self.pass_score() > 0 {
            let interval = &mut self.arcade_spawn_interval;
            *interval = (*interval - self.arcade_spawn_speedup).max(10000.0);
            self.arcade_level_counter += 1;
            self.def.settings.0.insert("passScore".into(), serde_json::Value::from(self.pass_score() * 2));
            if self.arcade_level_counter + self.arcade_upgrades_taken < 8 {
                // FUN_00440310: fx/fx_upgrade.lua effect + show the
                // "upgrade" button at (140,550); no direct sfx file
                self.particles_burst(ParticleKind::Sparkle, 400.0, 140.0, 10, app);
            }
        }
    }

    pub(super) fn arcade_record(&mut self, app: &mut App) {
        if self.end_saved {
            return;
        }
        self.end_saved = true;
        app.sfx("audio/sfx/end_of_level_lose.ogg");
        let name = app.player().map(|p| p.name.clone()).unwrap_or_else(|| "Quinn".into());
        let score = self.score;
        let venue = self.venue;
        app.save.arcade_scores.push((name, score, venue));
        app.save.arcade_scores.sort_by_key(|e| std::cmp::Reverse(e.1));
        app.save.arcade_scores.truncate(10);
        if let Some(p) = app.player_mut() {
            p.lifetime_earned += score;
        }
        app.store_save();
    }

    pub(super) fn trigger_scheduled_reseat(&mut self, app: &mut App, gtype: i64) {
        // FUN_004510a0: random seated guest (desire 1/2/3, type filter) gets reseat_scheduled
        let candidates: Vec<usize> = self
            .guests
            .iter()
            .filter(|g| {
                g.table.is_some()
                    && (gtype < 0 || g.guest_type == gtype)
                    && matches!(g.desire, DESIRE_GIFT | DESIRE_APPETIZER | DESIRE_DINNER)
            })
            .map(|g| g.id)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let pick = candidates[app.rand_range(0, candidates.len() as i64 - 1) as usize];
        if !self.guests[pick].reseat_blocked {
            self.guests[pick].reseat_scheduled = true;
        }
    }
}
