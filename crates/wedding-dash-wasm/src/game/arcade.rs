//! Endless Reception guest spawning (FUN_0045c4a0).

use super::*;

impl Game {
    pub(super) fn arcade_spawn(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_0045c4a0: accumulator +904 vs interval +8f4
        self.arcade_spawn_at += dt_ms;
        if self.arcade_spawn_at <= self.arcade_spawn_interval {
            return;
        }
        self.arcade_spawn_at -= self.arcade_spawn_interval;
        let extra = self.def.extra.clone();
        let min_n = extra.min_guests_to_create.unwrap_or(2.0) as i64;
        let max_n = extra.max_guests_to_create.unwrap_or(3.0) as i64;
        let count = app.rand_range(min_n, max_n).max(0) as usize;
        for _ in 0..count {
            self.make_arcade_guest(app);
        }
    }

    pub(super) fn make_arcade_guest(&mut self, app: &mut App) {
        let ls1 = self.def.extra.level_setting1.clone().unwrap_or(serde_json::Value::Null);
        let perc = ls1.get("guestListPercentage").cloned().unwrap_or(serde_json::Value::Null);
        let type_names = [
            "female01Percent",
            "female02Percent",
            "female03Percent",
            "female04Percent",
            "male01Percent",
            "male02Percent",
            "male03Percent",
            "male04Percent",
            "unclePercent",
            "auntPercent",
        ];
        let mut weights = Vec::new();
        for (i, name) in type_names.iter().enumerate() {
            let w = perc.get(*name).and_then(|v| v.as_f64()).unwrap_or(if i == 0 { 10.0 } else { 0.0 });
            weights.push(w);
        }
        let mut roll = app.next_f64() * 100.0;
        let mut gtype = 0usize;
        for (i, w) in weights.iter().enumerate() {
            if roll < *w {
                gtype = i;
                break;
            }
            roll -= w;
        }
        let mut gd = self.def.guests.iter().find(|g| g.guest_type as usize == gtype).cloned().unwrap_or(GuestDef {
            guest_type: gtype as i64,
            match_type: None,
            tolerance: 60000.0,
            wait_before_sit: 1000.0,
            wait_before_gift: 1000.0,
            wait_before_appetizer: 1000.0,
            wait_before_dinner: 8000.0,
            wait_before_cake: 12000.0,
            percent_request_drink: 0.0,
            percent_request_music: 0.0,
            percent_request_resit: 0.0,
            percent_request_coffee: 0.0,
            percent_request_tissue: 0.0,
            likes: vec![],
            dislikes: vec![],
        });
        if let Some(attrs) = ls1.get("guestAttributes") {
            let range = |key: &str, app: &mut App| -> Option<f64> {
                let v = attrs.get(key)?;
                let arr = v.as_array()?;
                if arr.len() >= 2 {
                    Some(app.rand_f64_range(arr[0].as_f64()?, arr[1].as_f64()?))
                } else {
                    arr.first().and_then(|x| x.as_f64())
                }
            };
            if let Some(v) = range("tolerance", app) {
                gd.tolerance = v;
            }
            if let Some(v) = range("waitBeforeGift", app) {
                gd.wait_before_gift = v;
            }
            if let Some(v) = range("waitBeforeAppetizer", app) {
                gd.wait_before_appetizer = v;
            }
            if let Some(v) = range("waitBeforeDinner", app) {
                gd.wait_before_dinner = v;
            }
            if let Some(v) = range("waitBeforeCake", app) {
                gd.wait_before_cake = v;
            }
            if let Some(v) = range("percentRequestDrink", app) {
                gd.percent_request_drink = v;
            }
            if let Some(v) = range("percentRequestMusic", app) {
                gd.percent_request_music = v;
            }
            if let Some(v) = range("percentRequestResit", app) {
                gd.percent_request_resit = v;
            }
            if let Some(v) = range("percentRequestCoffee", app) {
                gd.percent_request_coffee = v;
            }
            if let Some(v) = range("percentRequestTissue", app) {
                gd.percent_request_tissue = v;
            }
        }
        // match request by difficulty (FUN_0045c4a0 tail + guestRequestTablePercent)
        let difficulty = self.def.settings.f("seatingDifficultyLevel", 0.0) as usize;
        let table_pct = app.data.basic.guest_request_table_percent.get(difficulty).copied().unwrap_or(20.0);
        let (stored_mt, _icon): (i32, Option<String>) = if app.chance(table_pct) && !self.tables.is_empty() {
            let idx = app.rand_range(0, self.tables.len() as i64 - 1) as usize;
            (100 + self.tables[idx].def.table_id as i32, None)
        } else {
            (app.rand_range(0, 9) as i32, None)
        };
        let chair_bonus = 4000.0 * Game::tier_of(app, &[5, 19]) as f64;
        let tol = gd.tolerance + chair_bonus;
        let id = self.guests.len();
        let p = (32.0, -500.0);
        self.guests.push(Guest {
            id,
            guest_type: gd.guest_type,
            match_type: stored_mt,
            match_icon: None,
            def: gd.clone(),
            desire: DESIRE_SIT,
            phase: PHASE_BETWEEN,
            course_idx: 0,
            wait_ms: gd.wait_before_sit,
            waits: [
                gd.wait_before_sit,
                gd.wait_before_gift,
                gd.wait_before_appetizer,
                gd.wait_before_dinner,
                gd.wait_before_cake,
            ],
            patience: tol,
            patience_max: tol,
            special_threshold: 0.0,
            patience_bonus: self.def.settings.f("patienceBonusTime", 5000.0),
            patience_penalty: self.def.settings.f("patiencePenaltyTime", 5000.0),
            coffee_time: self.def.settings.f("coffeeRequestTime", 5000.0),
            tissue_time: self.def.settings.f("tissueRequestTime", 5000.0),
            music_time: self.def.settings.f("musicRequestTime", 5000.0),
            drink_time: self.def.settings.f("drinkRequestTime", 5000.0),
            match_time: self.def.settings.f("matchRequestTime", 5000.0),
            pct_drink: gd.percent_request_drink,
            pct_music: gd.percent_request_music,
            pct_resit: gd.percent_request_resit,
            pct_coffee: gd.percent_request_coffee,
            pct_tissue: gd.percent_request_tissue,
            gift_wait: 0.0,
            dance_timer: 0.0,
            table: None,
            chair: None,
            orig_table: None,
            orig_chair: -1,
            dance_partner: None,
            dance_spot: None,
            pos: (p.0, -500.0),
            saved_pos: p,
            anim: 0,
            prev_stage: -1,
            prev_anim: -1,
            highlight: false,
            angry_cd: 0.0,
            pushed: None,
            reseat_scheduled: false,
            reseat_pending: false,
            reseat_blocked: false,
            dance_fx_shown: false,
            refresh_desire_fx: false,
            special_uid: -1,
            food_images: self.food_images.clone(),
            eat_until: 0.0,
            visible: false,
            spawned: false,
            queue_slot: None,
            delivered_flags: [false; 10],
            anim_off: app.next_f64() * 1000.0,
            anim_jitter: 0,
            last_anim_name: String::new(),
            seated_once: false,
        });
        self.queue_assign(id);
        app.sfx("audio/sfx/ready_to_be_seated.ogg");
        self.tut_emit(app, "REQUEST_DESIRE", DESIRE_SIT);
    }
}
