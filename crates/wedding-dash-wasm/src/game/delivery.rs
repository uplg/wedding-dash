//! Deliveries and pickups at guests and stations (FUN_00446a40).

use super::*;

impl Game {
    pub fn deliver_to_guest(&mut self, app: &mut App, si: usize, gi: usize) {
        let mut delivered = false;
        // main loop over hand slots 0,1
        for slot in 0..2 {
            if delivered {
                break;
            }
            let Some(item) = self.servers[si].carrying[slot] else { continue };
            if item == CarryKind::Gift {
                continue;
            }
            if self.guests[gi].phase == PHASE_MATCH_HELD {
                continue;
            }
            let desire = self.guests[gi].desire;
            if !item.matches_desire(desire) {
                continue;
            }
            if self.guests[gi].anim == ANIM_EAT {
                continue;
            }
            // deliver it
            self.servers[si].carrying[slot] = None;
            delivered = true;
            if item == CarryKind::Drink {
                app.sfx("audio/sfx/bring_drink.ogg");
            } else {
                app.sfx("audio/sfx/deliver_food.ogg");
            }
            self.guest_patience_bonus(gi);
            if matches!(item.item_type(), 0..=3) {
                self.guests[gi].anim = ANIM_EAT; // eat anim (vslot13)
            }
            self.guests[gi].eat_until = self.time_ms
                + match item {
                    CarryKind::Appetizer => self.guests[gi].def.wait_before_dinner,
                    CarryKind::Dinner => self.guests[gi].def.wait_before_cake,
                    CarryKind::Cake => 3500.0,
                    _ => 0.0,
                };
            // last-request bookkeeping (before desire changes)
            if desire == self.last_request() {
                self.guest_set_phase(gi, PHASE_LAST_SERVED);
                self.guests[gi].dance_timer = 5000.0;
                self.guest_set_desire(gi, DESIRE_POSTCAKE);
                self.last_request_done += 1;
            }
            let it = item.item_type();
            if (0..=4).contains(&it) {
                let idx = (it as usize).min(9);
                self.guests[gi].delivered_flags[idx] = true;
            }
            // chain + score
            let (category, base, combo_key, score_key) = match item {
                CarryKind::Appetizer => ("appetizer", self.score_fields.appetizer, "appetizerCombo", "scoreAppetizer"),
                CarryKind::Dinner => ("dinner", self.score_fields.dinner, "dinnerCombo", "scoreDinner"),
                CarryKind::Cake => ("cake", self.score_fields.dinner, "cakeCombo", "scoreCake"),
                CarryKind::Drink => ("drink", self.score_fields.drink, "drinkCombo", "scoreDrink"),
                CarryKind::MusicSheet => ("song", self.score_fields.music, "songRequestCombo", "scoreRequest"),
                CarryKind::Gift => ("gift", self.score_fields.gift, "giftCombo", "scoreGift"),
            };
            let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1 - 84.0);
            if item == CarryKind::Drink {
                // drink: chain count still advances (breaks other chains)
                // but amount never multiplies (FUN_00446a40 itemType==7)
                let _ = self.chain_amount(it, base);
                self.add_score_labeled(category, base, gx, gy, app, Some(score_key));
            } else {
                let (count, amount) = self.chain_amount(it, base);
                self.add_score_labeled(category, amount, gx, gy, app, Some(score_key));
                if count >= 2 {
                    self.combo_mood_boost();
                    let txt = app.t_args(combo_key, &[&count.to_string()]);
                    self.floaters.push(Floater {
                        x: gx,
                        y: gy - 18.0,
                        text: txt,
                        born: self.time_ms,
                        color: "#a0206a".into(),
                    });
                }
                let _ = score_key;
            }
            self.tut_emit(app, "ITEM_DELIVERED", it);
        }
        if delivered {
            // FUN_00446a40 tail: FUN_00432010(guestbook, guestbook+0x94).
            // +0x94 is never assigned a guest anywhere in the original, so
            // this always takes the NULL branch: text cleared, icons hidden.
            self.gb_icons_visible = false;
            self.gb_welcome_visible = false;
        }
        if !delivered && self.tut_pickup_allowed(ITEM_GIFT) {
            // gift pickup (FUN_0043f670: desire==1 && bubble visible)
            if self.guests[gi].desire == DESIRE_GIFT
                && self.guests[gi].phase == PHASE_ACTIVE
                && self.servers[si].add_item(CarryKind::Gift)
            {
                app.sfx("audio/sfx/pickup_up_gift.ogg");
                self.tut_emit(app, "ITEM_PICKEDUP", ITEM_GIFT);
                self.gift_giver.push_back(gi);
                self.guest_patience_bonus(gi);
                delivered = true;
            }
            if !delivered
                && self.guests[gi].desire == DESIRE_MUSIC
                && self.guests[gi].phase == PHASE_ACTIVE
                && self.servers[si].add_item(CarryKind::MusicSheet)
            {
                self.tut_emit(app, "ITEM_PICKEDUP", ITEM_MUSIC);
                self.guest_patience_bonus(gi);
                delivered = true;
            }
        }
        if !delivered {
            self.servers[si].queue.clear();
            self.servers[si].current = None;
        }
    }

    pub fn chain_amount(&mut self, item_type: i32, base: i64) -> (i32, i64) {
        // FUN_00446a40: count increments first; multiply only when
        // count>=2 and item type != 7 (drink never multiplies)
        if self.chain_kind == Some(item_type) {
            self.chain_count += 1;
        } else {
            self.chain_kind = Some(item_type);
            self.chain_count = 1;
        }
        let amount =
            if self.chain_count >= 2 && item_type != ITEM_DRINK { base * self.chain_count as i64 } else { base };
        (self.chain_count, amount)
    }

    /// FUN_00443560 effect 0x12: combo hit also boosts couple mood float +20.
    pub fn combo_mood_boost(&mut self) {
        self.happiness_target = (self.happiness_target + 20.0).min(self.happiness_max);
    }

    pub(super) fn pickup_plate_table(&mut self, app: &mut App, si: usize) {
        // FUN_00452bb0 via FUN_00433da0: first available plate (app, dinner, cake)
        if self.servers[si].hands_full() {
            return;
        }
        for (idx, code, item) in
            [(0usize, 2i32, CarryKind::Appetizer), (1, 3, CarryKind::Dinner), (2, 4, CarryKind::Cake)]
        {
            if self.chef_ready[idx] > 0 && self.tut_pickup_allowed(item.item_type()) {
                self.chef_ready[idx] -= 1;
                self.servers[si].add_item(item);
                app.sfx("audio/sfx/pickup_food.ogg");
                self.last_chef_pickup_ms = self.time_ms;
                self.chef_schedule_refill(code);
                return;
            }
        }
    }

    pub fn pickup_plate_specific(&mut self, app: &mut App, si: usize, course_idx: usize) {
        // FUN_00452dc0 specific plate click
        if self.servers[si].hands_full() {
            return;
        }
        let (item, code) = match course_idx {
            0 => (CarryKind::Appetizer, 2),
            1 => (CarryKind::Dinner, 3),
            _ => (CarryKind::Cake, 4),
        };
        if self.chef_ready[course_idx] <= 0 {
            return;
        }
        if !self.tut_pickup_allowed(item.item_type()) {
            return;
        }
        self.chef_ready[course_idx] -= 1;
        self.servers[si].add_item(item);
        app.sfx("audio/sfx/pickup_food.ogg");
        self.last_chef_pickup_ms = self.time_ms;
        self.tut_emit(app, "ITEM_PICKEDUP", item.item_type());
        self.chef_schedule_refill(code);
    }

    pub(super) fn pickup_drink(&mut self, app: &mut App, si: usize, _wine: bool) {
        // FUN_00440480 (wine) / generic drink glass pickup: create Drink item7
        if self.servers[si].hands_full() {
            return;
        }
        if !self.tut_pickup_allowed(ITEM_DRINK) {
            return;
        }
        if self.servers[si].add_item(CarryKind::Drink) {
            app.sfx("audio/sfx/bring_drink.ogg");
            self.tut_emit(app, "ITEM_PICKEDUP", ITEM_DRINK);
        }
    }

    /// FUN_00439bb0: clear bridezilla-mood state (happiness reset).
    pub(super) fn mood_reset(&mut self) {
        // FUN_00439bb0 (scoreboard): remove alert 1004, clear jitter flags
        // +0x18c/+0x18d, mood timer +0x188 = 0, happiness fields reset,
        // FUN_00438de0(0) recomputes the stage (ratio 1.0 -> stage 0).
        if self.mood_fix_pending {
            self.mood_fix_pending = false;
            self.alerts.retain(|a| a.category != ALERT_BRIDEZILLA_MOOD);
            self.happiness = self.happiness_max;
            self.happiness_target = self.happiness_max;
            self.mood_timer = 0.0;
            self.mood_steam_shown = false;
        }
    }

    pub(super) fn gift_to_couple(&mut self, app: &mut App, si: usize) {
        // FUN_0044a8d0 (waitress gift delivery; the bridezilla reset
        // FUN_00439bb0 at its tail is gated on Quinn (FUN_0042cec0==1),
        // handled in on_task_arrive_quinn — never reset for a waitress)
        // + FUN_0042c890(w,420,190) idle-home after delivery.
        // The original loops over BOTH hand slots in one arrival: two
        // carried gifts are deposited together (score popups offset
        // -30/+30 when both slots hold gifts), no second click needed.
        let n_gifts = self.servers[si].carrying.iter().filter(|c| **c == Some(CarryKind::Gift)).count();
        if n_gifts == 0 {
            self.servers[si].queue.clear();
            return;
        }
        self.servers[si].idle_home = (420.0, 190.0);
        for idx in 0..n_gifts {
            if !self.servers[si].take(CarryKind::Gift) {
                break;
            }
            let gx = if n_gifts == 2 { if idx == 0 { 310.0 } else { 370.0 } } else { 340.0 };
            let (count, amount) = self.chain_amount(ITEM_GIFT, self.score_fields.gift);
            self.add_score_labeled("gift", amount, gx, 150.0, app, Some("scoreGift"));
            if count >= 2 {
                self.combo_mood_boost();
                let txt = app.t_args("giftCombo", &[&count.to_string()]);
                self.floaters.push(Floater { x: gx, y: 132.0, text: txt, born: self.time_ms, color: "#a0206a".into() });
            }
            app.sfx("audio/sfx/deliver_gift.ogg");
            self.tut_emit(app, "ITEM_DELIVERED", ITEM_GIFT);
            self.gift_giver.pop_front();
        }
    }

    pub(super) fn music_to_dj(&mut self, app: &mut App, si: usize) {
        // FUN_00447af0: flat scoreRequest, no chain
        if !self.servers[si].take(CarryKind::MusicSheet) {
            self.servers[si].queue.clear();
            return;
        }
        let amt = self.score_fields.music;
        self.add_score_labeled("song", amt, 745.0, 490.0, app, Some("scoreRequest"));
        app.sfx("audio/sfx/special_request.ogg");
        self.particles_burst(ParticleKind::Note, 745.0, 500.0, 4, app);
        self.tut_emit(app, "ITEM_DELIVERED", ITEM_MUSIC);
    }

    pub(super) fn dispose_items(&mut self, app: &mut App, si: usize) {
        // FUN_004484d0: -$50 per wasted item, chain untouched
        let mut wasted = 0;
        for slot in self.servers[si].carrying.iter_mut() {
            if slot.is_some() {
                *slot = None;
                wasted += 1;
            }
        }
        if wasted > 0 {
            self.add_score("bonus", -50 * wasted, DISHBIN.0 + 25.0, DISHBIN.1 - 10.0, app);
            app.sfx("audio/sfx/wasted_item.ogg");
        }
    }

    pub(super) fn champagne_arrive_quinn(&mut self, app: &mut App) {
        // FUN_00448410 Quinn branch + FUN_00448280 mood boost
        if self.mood_boosts <= 0 {
            return;
        }
        self.mood_boosts -= 1;
        self.quinn.work_until = self.time_ms + 1400.0;
        app.sfx("audio/sfx/champagne_mood_boost.ogg");
        self.particles_burst(ParticleKind::Sparkle, 51.0, 470.0, 10, app);
        self.tut_emit(app, "MOOD_BOOST", 0);
        // FUN_00448280: patience reset + fx_guest_is_happier for guests
        // outside the seated anim range whose desire is not dance (0xb)
        for gi in 0..self.guests.len() {
            if !self.guests[gi].anim_seated_range() && self.guests[gi].desire != DESIRE_DANCE {
                self.patience_boost(gi);
                self.guest_happier_burst(app, gi);
            }
        }
    }

    pub(super) fn quinn_deliver_guest(&mut self, app: &mut App, gi: usize) {
        // FUN_00451440 -> FUN_004512a0: tissue/coffee fixes only
        // FUN_00429f10 (guest counter--) is cosmetic and not ported
        let desire = self.guests[gi].desire;
        if desire != DESIRE_TISSUE && desire != DESIRE_COFFEE {
            return;
        }
        app.sfx("audio/sfx/bonus_points.ogg");
        // by request, not by character: in Endless any guest can ask
        // (aunt 9 / uncle 8 only in the career data)
        let uid = self.guests[gi].special_uid;
        if desire == DESIRE_TISSUE {
            self.alerts.retain(|a| !(a.category == ALERT_TISSUE && a.uid == uid));
            self.tut_emit(app, "QUINN_EVENT_SOLVED", 0);
        } else {
            self.alerts.retain(|a| !(a.category == ALERT_COFFEE && a.uid == uid));
            self.tut_emit(app, "QUINN_EVENT_SOLVED", 1);
        }
        let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1 - 84.0);
        self.particles_burst(ParticleKind::Sparkle, gx, gy, 6, app);
        self.guests[gi].anim = ANIM_SEATED;
        self.guest_patience_bonus(gi);
        let nd = self.guest_advance_desire(gi);
        self.add_score_labeled("disaster", 200, gx, gy, app, Some("scoreFix"));
        self.guests[gi].refresh_desire_fx = true;
        self.desire_activated(app, nd, gi);
    }

    pub(super) fn fix_alert(&mut self, app: &mut App, uid: i32, _who: Option<usize>) {
        let Some(idx) = self.alerts.iter().position(|a| a.uid == uid) else { return };
        let alert = &self.alerts[idx];
        let (cat, pos) = (alert.category, alert.pos);
        match cat {
            ALERT_BRIDESMAIDS | ALERT_DOG => {
                // FUN_00448090 + FUN_00401c90
                self.alerts.remove(idx);

                self.add_score_labeled("disaster", 200, pos.0, pos.1 - 30.0, app, Some("scoreFix"));
                app.sfx("audio/sfx/bonus_points.ogg");
                self.tut_emit(app, "QUINN_EVENT_SOLVED", 3);
            }
            ALERT_CAKE_TIP => {
                // FUN_00447fa0
                self.alerts.remove(idx);

                self.add_score_labeled("disaster", 200, pos.0, pos.1 - 30.0, app, Some("scoreFix"));
                app.sfx("audio/sfx/bonus_points.ogg");
                self.tut_emit(app, "QUINN_EVENT_SOLVED", 2);
            }
            ALERT_SPEAKER => {
                // FUN_00448150
                self.alerts.remove(idx);

                self.add_score_labeled("disaster", 200, pos.0, pos.1 - 30.0, app, Some("scoreFix"));
                app.sfx("audio/sfx/bonus_points.ogg");
                self.tut_emit(app, "QUINN_EVENT_SOLVED", 4);
                // dancers resume dance anim (3)
                for g in self.guests.iter_mut() {
                    if g.phase == PHASE_DONE {
                        g.anim = ANIM_DANCE;
                    }
                }
            }
            ALERT_DYNAMIC => {
                // FUN_00415560: +200 scoreFix at alert pos, remove
                self.alerts.remove(idx);

                self.add_score_labeled("disaster", 200, pos.0, pos.1 - 30.0, app, Some("scoreFix"));
                app.sfx("audio/sfx/bonus_points.ogg");
            }
            _ => {
                self.alerts.remove(idx);
            }
        }
    }
}
