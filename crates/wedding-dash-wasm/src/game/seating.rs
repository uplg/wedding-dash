//! Seating, reseating, queue slots, matches and dancing.

use super::*;

impl Game {
    pub fn seating_bonus(&mut self, app: &mut App, gi: usize) {
        // FUN_00448d50
        self.seating_chain += 1;
        let base = self.score_fields.seating;
        let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1 - 84.0);
        if self.seating_chain < 2 {
            self.add_score_labeled("seating", base, gx, gy, app, Some("scoreSeating"));
        } else {
            self.seating_combo(app, base, gi);
        }
    }
    pub fn seating_combo(&mut self, app: &mut App, base: i64, gi: usize) {
        // FUN_00444850: text effect with chain count, amount = min(chain,10)*base
        let chain = self.seating_chain.min(10) as i64;
        let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1 - 84.0);
        let txt = app.t_args("seatingCombo", &[&self.seating_chain.to_string()]);
        self.floaters.push(Floater { x: gx, y: gy - 18.0, text: txt, born: self.time_ms, color: "#a0206a".into() });
        self.add_score("seating", base * chain, gx, gy, app);
    }

    pub fn seat_guest(&mut self, app: &mut App, gi: usize, ti: usize, ci: usize) {
        // detach from old chair (only clear if we still own the slot —
        // during a swap the slot may already belong to the other guest)
        if let Some((oti, oci)) = self.guests[gi].chair
            && (oti != ti || oci != ci)
            && self.tables[oti].occupied[oci] == Some(gi)
        {
            self.tables[oti].occupied[oci] = None;
        }
        let was_seated = self.guests[gi].table.is_some();
        let left = if ci > 0 { self.guest_at_chair(ti, ci as i32 - 1) } else { None };
        let right = self.guest_at_chair(ti, ci as i32 + 1);
        let match_type = self.guests[gi].match_type;
        self.guest_set_phase(gi, PHASE_BETWEEN);
        self.tables[ti].occupied[ci] = Some(gi);
        let cpos = self.tables[ti].guest_anchor(ci);
        self.guests[gi].table = Some(ti);
        self.guests[gi].chair = Some((ti, ci));
        self.guests[gi].orig_table = Some(ti);
        self.guests[gi].orig_chair = ci as i32;
        self.guests[gi].pos = cpos;
        self.guests[gi].saved_pos = cpos;
        self.guests[gi].anim = ANIM_SEATED; // seated normal (FUN_00429b10 maintainance from here)
        self.queue_clear(gi);
        // queue slot array clear (FUN_00440ec0 occupancy): handled by slot reuse scan
        self.guests[gi].seated_once = true;
        // match evaluation (FUN_004539d0 uVar9)
        let (match_score, b_not_type) = if match_type < 100 {
            let b = (19..100).contains(&match_type);
            let s = self.match_eval(gi, right) + self.match_eval(gi, left);
            (s, b)
        } else {
            let tid = self.tables[ti].def.table_id as i32;
            let v =
                if match_type < 150 { i32::from(match_type - 100 == tid) } else { i32::from(match_type - 150 != tid) };
            (v, false)
        };
        let empty_adj = self.tables[ti].empty_neighbors(ci as i32);
        if match_score < 1 && (empty_adj == 0 || match_type > 99) || (b_not_type && match_score < 0) {
            self.guest_patience_penalty_third(gi);
            self.guest_mark_angry(gi);
        }
        let nb_eval = |game: &Game, nb: Option<usize>| -> i32 {
            match nb {
                None => 0,
                Some(n) => {
                    let nmt = game.guests[n].match_type;
                    let gt = game.guests[gi].guest_type as i32;
                    if nmt == -1 || nmt == gt {
                        1
                    } else if (20..100).contains(&nmt) {
                        if nmt - 20 != gt { 1 } else { -1 }
                    } else {
                        0
                    }
                }
            }
        };
        let left_eval = nb_eval(self, left);
        let right_eval = nb_eval(self, right);
        if match_score > 0 {
            self.guest_patience_bonus(gi);
        }
        let edge = self.tables[ti].edge_count(ci);
        let activate = (b_not_type && (match_score == edge || match_score < 0))
            || (match_score > 0 && !b_not_type)
            || empty_adj == 0
            || match_type > 99;
        if activate {
            self.guest_set_course(gi, 1);
            let nd = self.guest_advance_desire(gi);
            self.desire_activated(app, nd, gi);
            let (gx, gy) = (cpos.0, cpos.1 - 84.0);
            if match_score < 1 {
                self.seating_chain = 0;
            } else {
                self.seating_chain += 1;
                if self.seating_chain < 2 {
                    self.add_score_labeled("seating", self.score_fields.seating, gx, gy, app, Some("scoreSeating"));
                } else {
                    self.seating_combo(app, self.score_fields.seating, gi);
                }
            }
        } else {
            self.guest_set_course(gi, -1);
            self.guests[gi].gift_wait = 5000.0;
            let nd = self.guest_advance_desire(gi);
            self.desire_activated(app, nd, gi);
        }
        // neighbors in pre-gift wait whose evaluation changed (FUN_004539d0 blocks)
        self.seat_neighbor_recheck(app, gi, left, left_eval);
        self.seat_neighbor_recheck(app, gi, right, right_eval);
        self.reseat_eval(app, left, false);
        self.reseat_eval(app, right, false);
        // tutorial events
        if match_score < 1 {
            self.tut_emit(app, "IS_SEATED_INCORRECTLY", 0);
            app.sfx("audio/sfx/seating_puzzel_ok.ogg");
        } else {
            self.tut_emit(app, "IS_SEATED_CORRECTLY", 0);
            app.sfx("audio/sfx/seating_puzzel_perfect.ogg");
            self.particles_burst(ParticleKind::Heart, cpos.0, cpos.1 - 90.0, 5, app);
        }
        self.tut_emit(app, "IS_SEATED", 0);
        let _ = was_seated;
        self.shuffle_queue();
    }

    /// FUN_00440ec0: assign the first empty slot before the first occupied
    /// one (linear scan over the 56 slots) and teleport the guest there.
    pub fn queue_assign(&mut self, gi: usize) {
        let mut cand: Option<usize> = None;
        for s in 0..56 {
            if self.queue_slots[s].is_some() {
                break;
            }
            cand = Some(s);
        }
        if let Some(s) = cand {
            self.queue_slots[s] = Some(gi);
            self.guests[gi].queue_slot = Some(s);
            let p = queue_slot_pos(s);
            if self.guests[gi].spawned {
                self.guests[gi].pos = p;
            }
            self.guests[gi].saved_pos = p;
        }
    }

    /// FUN_00440f20 slot clear + FUN_00440e30 row compaction.
    pub fn queue_clear(&mut self, gi: usize) {
        for s in 0..56 {
            if self.queue_slots[s] == Some(gi) {
                self.queue_slots[s] = None;
            }
        }
        self.guests[gi].queue_slot = None;
        self.queue_compact_rows();
    }

    /// FUN_00440e30: while a row is completely empty, copy the row above
    /// it down (from group 13 up to the first occupied group), repositioning
    /// the moved guests (FUN_0043f0f0).
    pub fn queue_compact_rows(&mut self) {
        let first_occ = (0..14usize).find(|&g| (0..4).any(|i| self.queue_slots[g * 4 + i].is_some()));
        let Some(fg) = first_occ else { return };
        for g in (fg..=13usize).rev() {
            if g == 0 || (0..4).any(|i| self.queue_slots[g * 4 + i].is_some()) {
                continue;
            }
            for i in 0..4 {
                let guest = self.queue_slots[(g - 1) * 4 + i];
                self.queue_slots[g * 4 + i] = guest;
                self.queue_slots[(g - 1) * 4 + i] = None;
                if let Some(gi) = guest {
                    self.guests[gi].queue_slot = Some(g * 4 + i);
                    let p = queue_slot_pos(g * 4 + i);
                    if self.guests[gi].spawned {
                        self.guests[gi].pos = p;
                    }
                    self.guests[gi].saved_pos = p;
                }
            }
        }
    }

    /// FUN_00454770: unseated, not-done guests (reverse list order) that
    /// hold no slot get one assigned.
    pub fn shuffle_queue(&mut self) {
        let list: Vec<usize> = (0..self.guests.len())
            .filter(|&gi| self.guests[gi].table.is_none() && self.guests[gi].phase != PHASE_DONE)
            .collect();
        for &gi in list.iter().rev() {
            if !self.queue_slots.contains(&Some(gi)) {
                self.queue_assign(gi);
            }
        }
    }

    pub(super) fn seat_neighbor_recheck(&mut self, app: &mut App, _gi: usize, nb: Option<usize>, eval: i32) {
        let Some(n) = nb else { return };
        if self.guests[n].desire != DESIRE_PREGIFT {
            return;
        }
        let (ti, ci) = match self.guests[n].chair {
            Some(v) => v,
            None => return,
        };
        let nmt = self.guests[n].match_type;
        let b_not = (19..100).contains(&nmt);
        let empty_adj = self.tables[ti].empty_neighbors(ci as i32);
        if (!b_not && eval > 0) || empty_adj == 0 || eval < 0 {
            self.guest_set_course(n, 1);
            let nd = self.guest_advance_desire(n);
            self.desire_activated(app, nd, n);
            let (gx, gy) = (self.guests[n].pos.0, self.guests[n].pos.1 - 84.0);
            if eval < 1 {
                self.guest_patience_penalty_third(n);
                self.guest_mark_angry(n);
                self.seating_chain = 0;
            } else {
                let amt = self.score_fields.seating * eval as i64;
                self.seating_chain += eval;
                if self.seating_chain == 1 {
                    self.add_score_labeled("seating", amt, gx, gy, app, Some("scoreSeating"));
                } else if self.seating_chain > 1 {
                    self.seating_combo(app, amt, n);
                }
            }
        }
    }

    /// New wish of a guest who asks to change seats: someone seated who is
    /// not already beside them and has a free chair next to them. (Their
    /// queue wish is usually met by now, it would ask for nothing.)
    /// Returns false when there is no such person.
    pub(super) fn roll_reseat_wish(&mut self, app: &mut App, gi: usize) -> bool {
        let Some((ti, ci)) = self.guests[gi].chair else { return false };
        let beside =
            [ci as i32 - 1, ci as i32 + 1].map(|c| self.guest_at_chair(ti, c).map(|n| self.guests[n].guest_type));
        let free = |t: usize, c: i32| c >= 0 && matches!(self.tables[t].occupied.get(c as usize), Some(None));
        let picks: Vec<i64> = self
            .guests
            .iter()
            .enumerate()
            .filter(|&(i, g)| {
                i != gi
                    && !matches!(g.desire, DESIRE_POSTCAKE | DESIRE_DANCE)
                    && !beside.contains(&Some(g.guest_type))
                    && g.chair.is_some_and(|(t, c)| free(t, c as i32 - 1) || free(t, c as i32 + 1))
            })
            .map(|(_, g)| g.guest_type)
            .collect();
        if picks.is_empty() {
            return false;
        }
        let wish = picks[app.rand_range(0, picks.len() as i64 - 1) as usize];
        self.guests[gi].match_type = wish as i32;
        self.guests[gi].match_icon = None; // the face follows from match_type
        self.reseat_asker = Some(gi);
        true
    }

    /// FUN_0044a630 reseat evaluation (desire 7 guests). `primary` = the dropped guest.
    pub fn reseat_eval(&mut self, app: &mut App, gi_opt: Option<usize>, primary: bool) {
        let Some(gi) = gi_opt else { return };
        if self.guests[gi].desire != DESIRE_RESEAT {
            return;
        }
        let (ti, ci) = match self.guests[gi].chair {
            Some(v) => v,
            None => return,
        };
        let left = self.guest_at_chair(ti, ci as i32 - 1);
        let right = self.guest_at_chair(ti, ci as i32 + 1);
        if primary {
            if let Some(l) = left {
                self.reseat_eval(app, Some(l), false);
            }
            if let Some(r) = right {
                self.reseat_eval(app, Some(r), false);
            }
        }
        let mt = self.guests[gi].match_type;
        let lt = left.map(|n| self.guests[n].guest_type as i32);
        let rt = right.map(|n| self.guests[n].guest_type as i32);
        // same table rules as seat_guest: 100+id = at table id, 150+id = any
        // table but id (the 150 form was previously always "incorrect")
        let tid = self.tables[ti].def.table_id as i32;
        let correct = mt == -1
            || Some(mt) == lt
            || Some(mt) == rt
            || ((20..100).contains(&mt) && Some(mt - 20) != lt && Some(mt - 20) != rt)
            || ((100..150).contains(&mt) && mt - 100 == tid)
            || (mt >= 150 && mt - 150 != tid);
        if primary || correct {
            self.guest_pop(gi);
            if correct {
                let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1 - 84.0);
                self.add_score_labeled("reseat", self.score_fields.reseat, gx, gy, app, Some("scoreReseat"));
                self.guest_patience_bonus(gi);
                self.tut_emit(app, "IS_RESEATED_CORRECTLY", 0);
            } else {
                self.guest_mark_angry(gi);
                self.tut_emit(app, "IS_RESEATED_INCORRECTLY", 0);
            }
            self.tut_emit(app, "IS_RESEATED", 0);
        }
    }

    /// FUN_004526c0 match-the-couple (desire 16 guests / bride+groom at +b84/+b88).
    pub fn match_couple_eval(&mut self, app: &mut App, gi: usize) {
        let is_couple = self.bride == Some(gi) || self.groom == Some(gi);
        if !is_couple {
            return;
        }
        let Some((ti, ci)) = self.guests[gi].chair else { return };
        let left = self.guest_at_chair(ti, ci as i32 - 1);
        let right = self.guest_at_chair(ti, ci as i32 + 1);
        let partner = if self.bride == Some(gi) { self.groom } else { self.bride };
        if left == partner || right == partner {
            app.sfx("audio/sfx/special_request.ogg");
            self.tut_emit(app, "QUINN_EVENT_SOLVED", 5);
            let (bx, by) = match (self.bride, self.groom) {
                (Some(b), Some(g)) => (
                    (self.guests[b].pos.0 + self.guests[g].pos.0) / 2.0,
                    (self.guests[b].pos.1 + self.guests[g].pos.1) / 2.0,
                ),
                _ => (400.0, 200.0),
            };
            self.add_score_labeled("match", 200, bx, by - 84.0, app, Some("scoreMatch"));
            self.particles_burst(ParticleKind::Heart, bx, by - 70.0, 10, app);
            for m in [self.bride, self.groom].into_iter().flatten() {
                self.guest_patience_bonus(m);
                let nd = self.guest_advance_desire(m);
                self.desire_activated(app, nd, m);
            }
            self.bride = None;
            self.groom = None;
            self.couple_limit1 = 9_999_000.0;
            self.couple_limit2 = 9_999_000.0;
        }
    }

    /// FUN_00446490 send guest (and partner) to dance floor.
    pub fn send_to_dance(&mut self, app: &mut App, gi: usize) {
        self.tut_emit(app, "REQUEST_DESIRE", DESIRE_DANCE);
        self.dance_one(app, gi, false);
        if let Some(p) = self.guests[gi].dance_partner
            && self.guests[p].phase != PHASE_DONE
        {
            // partner takes the next dance counter (FUN_00446490)
            self.dance_one(app, p, true);
        }
        // FUN_00446490: guest_elated.ogg (+0xedc) once per send
        app.sfx("audio/sfx/guest_elated.ogg");
        // all-done check (FUN_00446490 tail): celebration sounds
        // (+0xef4/+0xf0c/+0xdfc), end FX only if score >= pass
        let all_done =
            !self.guests.is_empty() && self.guests.iter().all(|g| g.phase == PHASE_DONE || g.desire == DESIRE_DANCE);
        if all_done && !self.arcade {
            app.sfx("audio/sfx/bride_groom_to_dancefloor.ogg");
            app.sfx("audio/sfx/crowd_cheer.ogg");
            app.sfx("audio/music/wedding_march_sting.ogg");
            if self.score >= self.pass_score() {
                self.end_of_level_fx(app);
            }
        }
        // music init + bridezilla meter arm on first dance (FUN_00446490 tail)
        if !self.music_init {
            self.music_init = true;
            self.music_level = self.def.settings.f("musiclevel", 640.0) as i64;
            self.music_counter = self.music_level;
            self.music_step = if self.music_level > 0 { self.music_level / 10 } else { 64 };
            // +14a0 pending until meter ticks armed (next frames)
            self.music_armed = false;
        } else if self.music_armed && self.speaker_chance > 0.0 {
            // speaker-wire roll per dance (FUN_00446490 tail, +dd4 = speakerChance)
            if app.chance(self.speaker_chance) {
                self.speaker_chance = 0.0;
                // FUN_00415da0(registry,1003,633,583,695,480,633,538);
                // speakerwire sprite setPos(633,538,-1)
                self.create_alert(ALERT_SPEAKER, AlertKind::SpeakerWire, SPEAKER_WIRE_POS, None, true);
                self.couple_say(app, "couple20");
                // FUN_004463d0: dancing guests switch to stand-angry (anim 1)
                for g in self.guests.iter_mut() {
                    if g.phase == PHASE_DONE {
                        g.anim = ANIM_STAND_ANGRY;
                    }
                }
                app.sfx("audio/sfx/speakerwire_flap.ogg");
                app.audio.stop_music();
                self.particles_burst(ParticleKind::Sparkle, SPEAKER_WIRE_POS.0, SPEAKER_WIRE_POS.1, 6, app);
            }
        }
    }

    pub(super) fn dance_one(&mut self, app: &mut App, gi: usize, is_partner: bool) {
        // FUN_00446490: detach, score, spot from dance floor (+0xaf4) point.
        if let Some((ti, ci)) = self.guests[gi].chair {
            self.tables[ti].occupied[ci] = None;
        }
        self.guests[gi].table = None;
        self.guests[gi].chair = None;
        self.guest_set_phase(gi, PHASE_DONE);
        self.guests_remaining -= 1;
        let counter = if self.arcade {
            // FUN_0043d6b0: first free slot in +0xc60 array (0 if full)
            self.dance_occupied.iter().position(|o| o.is_none()).unwrap_or(0) as i32
        } else {
            self.dance_counter
        };
        self.dance_counter += 1;
        let col = (counter % 4) as f64;
        let row = counter / 4;
        let (fx, fy) = DANCE_FLOOR;
        let pos = if is_partner {
            // x = fx-15+col*40, y = fy+80+row*40
            (fx - 15.0 + col * 40.0, fy + 80.0 + row as f64 * 40.0)
        } else {
            // x = fx-10+rand%6+col*40, y = fy+130+row*40
            let r = (app.next_f64() * 6.0).floor().min(5.0);
            (fx - 10.0 + r + col * 40.0, fy + 130.0 + row as f64 * 40.0)
        };
        let spot_idx = (counter.rem_euclid(16)) as usize;
        if spot_idx < self.dance_occupied.len() {
            self.dance_occupied[spot_idx] = Some(gi);
            self.guests[gi].dance_spot = Some(spot_idx);
        }
        self.guests[gi].pos = pos;
        self.guests[gi].saved_pos = pos;
        // FUN_00446490: speaker item present -> anim 1 (stand angry), else 3 (dance)
        self.guests[gi].anim = if self.alerts.iter().any(|a| a.active && a.category == ALERT_SPEAKER) {
            ANIM_STAND_ANGRY
        } else {
            ANIM_DANCE
        };
        // first dancer hidden when row>=4; partner always shown
        self.guests[gi].visible = is_partner || row < 4;
        let (gx, gy) = (pos.0, pos.1 - 84.0);
        self.add_score("bonus", self.score_fields.dance, gx, gy, app);
        self.particles_burst(ParticleKind::Heart, gx, gy - 10.0, 3, app);
    }

    pub(super) fn end_of_level_fx(&mut self, app: &mut App) {
        // FUN_00443290: fx_end_of_level_{venue} bursts (or end_of_game for 5.10)
        let (bx, by) = if self.venue == 5 && self.level == Some(10) {
            // fx_end_of_game.lua effect (no end_of_game.ogg in the pack;
            // the end-of-level jingle is the shipped file)
            app.sfx("audio/sfx/end_of_level.ogg");
            (400.0, 200.0)
        } else {
            app.sfx("audio/sfx/end_of_level.ogg");
            (400.0, 150.0)
        };
        self.particles_burst(ParticleKind::Confetti, bx, by, 30, app);
        self.particles_burst(ParticleKind::Sparkle, bx, by + 40.0, 12, app);
    }
}
