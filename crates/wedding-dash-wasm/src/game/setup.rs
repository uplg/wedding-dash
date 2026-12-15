//! Level construction (Game::new), score and FX helpers.

use super::*;

impl Game {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app: &mut App,
        def: LevelDef,
        arcade: bool,
        planning_correct: usize,
        planning_choices: [Option<usize>; 3],
    ) -> Game {
        let venue = def.venue;
        let level = def.level;
        // owned upgrades (+0xcd8): career "levelUpgrade%d" or, in Endless,
        // the separate "arcadeUpgradeFlag" list (FUN_00454f00)
        let upgrades: Vec<i64> = app
            .player()
            .map(|p| if arcade { p.arcade_upgrades.clone() } else { p.upgrades.clone() })
            .unwrap_or_default();
        let fx = UpgradeEffects::of(&upgrades);
        let (score_fields, chef_delay_ms, chef_table_tier, chef_caps) =
            (fx.score_fields, fx.chef_delay_ms, fx.chef_table_tier, fx.chef_caps);
        let chair_bonus = fx.chair_bonus;
        let tier = |ids: &[i64]| ids.iter().filter(|id| upgrades.contains(id)).count() as i64;
        // tables (FUN_00450960)
        let mut tables = Vec::new();
        for td in &def.tables {
            let (w, h) = table_dims_from_anim(app, &td.table_image, td.num_chairs);
            tables.push(TableState {
                occupied: vec![None; td.num_chairs.max(0) as usize],
                def: td.clone(),
                w,
                h,
                coffee_count: 0,
                tissue_count: 0,
            });
        }
        // servers (FUN_00450df0 loop) + Quinn (FUN_0042d380)
        let waitress_speeds =
            [app.data.basic.setting.waitress1, app.data.basic.setting.waitress2, app.data.basic.setting.waitress3];
        let quinn_speeds =
            [app.data.basic.setting.quinn1, app.data.basic.setting.quinn2, app.data.basic.setting.quinn3];
        let wspeed = waitress_speeds[tier(&[24, 25]).clamp(0, 2) as usize];
        let qspeed = quinn_speeds[tier(&[31, 32]).clamp(0, 2) as usize];
        let use_flo = def.extra.use_flo_as_server.unwrap_or(0.0) > 0.5;
        let extra_servers = tier(&[27, 28, 29]);
        let base_servers = def.extra.num_servers.unwrap_or(1.0) as i64;
        let total_servers = (base_servers.max(1) + extra_servers).clamp(1, 3);
        let mk_server = |kind: ServerKind, tag: &str, color: char, home: (f64, f64), speed: f64, stype: i32| Server {
            kind,
            server_type: stype,
            tag: tag.to_string(),
            color,
            pos: home,
            home,
            speed,
            queue: VecDeque::new(),
            current: None,
            carrying: [None, None],
            target: home,
            walking: false,
            flip: false,
            anim: 0,
            just_fixed: false,
            idle_wait: false,
            idle_timer: 0.0,
            idle_home: home,
            work_until: 0.0,
            work_alert: None,
            active_tasks_for_guest: 0,
            path: Vec::new(),
            path_target: home,
            cur_dest: None,
            cur_guest_pos: None,
            anim_logical: 0,
            dir_code: 4,
            amb_timer: 0.0,
            amb_playing: false,
            anim_t0: 0.0,
            anim_loop: true,
            anim_jitter: 0,
        };
        let server_home = |i: usize| (630.0 + 50.0 * i as f64, 270.0);
        let mut servers: Vec<Server> = Vec::new();
        if use_flo {
            servers.push(mk_server(ServerKind::Flo, "images/character/flo/flo", 'R', server_home(0), wspeed, 0));
        } else {
            servers.push(mk_server(
                ServerKind::WaitressRed,
                "images/character/Red/waitress_red",
                'R',
                server_home(0),
                wspeed,
                0,
            ));
        }
        let mut extra_kinds = [
            (ServerKind::WaitressBlue, "images/character/Blue/waitress_blue", 'B'),
            (ServerKind::Flo, "images/character/flo/flo", 'R'),
        ]
        .into_iter();
        while (servers.len() as i64) < total_servers {
            let (kind, tag, color) = extra_kinds.next().unwrap();
            let home = server_home(servers.len());
            servers.push(mk_server(kind, tag, color, home, wspeed, 0));
        }
        let quinn = mk_server(ServerKind::QuinnKind, "images/character/Quinn/quinn", 'R', (116.0, 535.0), qspeed, 1);
        // planning food images (FUN_00451470 defaults + category setters)
        let mut food_images: [String; 9] = [
            "assets/images/food/app3full".into(),
            "assets/images/food/App3Empty".into(),
            "assets/images/food/item_app3".into(),
            "assets/images/food/Dinner1Full".into(),
            "assets/images/food/Dinner1Empty".into(),
            "assets/images/food/item_dinner1".into(),
            "assets/images/food/Cake1Full".into(),
            "assets/images/food/Cake1Empty".into(),
            "assets/images/food/item_cake".into(),
        ];
        let mut cake_normal = "assets/images/Wedding Panning/cake6.xml".to_string();
        let mut cake_tipped = "assets/images/Problems/cake6_tipped.xml".to_string();
        let mut flowers_img = "assets/images/Wedding Panning/small_PLANNER_Flowers04".to_string();
        if !arcade && let Some(sel) = app.data.selection.iter().find(|s| s.venue == venue && Some(s.level) == level) {
            for (ci, cat) in sel.categories.iter().enumerate() {
                let Some(choice_idx) = planning_choices.get(ci).copied().flatten() else { continue };
                let Some(opt) = cat.options.get(choice_idx) else { continue };
                let serial = opt.serial;
                match cat.cat_type {
                    0 => {
                        food_images[0] = format!("assets/images/food/app{}full", serial + 1);
                        food_images[1] = format!("assets/images/food/App{}Empty", serial + 1);
                        food_images[2] = format!("assets/images/food/item_app{}", serial + 1);
                    }
                    1 => {
                        food_images[3] = format!("assets/images/food/Dinner{}Full", serial + 1);
                        food_images[4] = format!("assets/images/food/Dinner{}Empty", serial + 1);
                        food_images[5] = format!("assets/images/food/item_dinner{}", serial + 1);
                    }
                    2 => {
                        let (n, t) = cake_images(serial);
                        cake_normal = n;
                        cake_tipped = t;
                        food_images[6] = "assets/images/food/Cake1Full".into();
                        food_images[7] = "assets/images/food/Cake1Empty".into();
                        food_images[8] = "assets/images/food/item_cake".into();
                    }
                    3 => {
                        flowers_img = format!("assets/images/Wedding Panning/small_PLANNER_Flowers0{}", serial + 1);
                    }
                    _ => {}
                }
            }
        }
        // guests (FUN_00457070)
        let s = &def.settings;
        let patience_bonus = s.f("patienceBonusTime", 5000.0);
        let patience_penalty = s.f("patiencePenaltyTime", 5000.0);
        let music_time = s.f("musicRequestTime", 5000.0);
        let drink_time = s.f("drinkRequestTime", 5000.0);
        let match_time = s.f("matchRequestTime", 5000.0);
        let coffee_time = s.f("coffeeRequestTime", 5000.0);
        let tissue_time = s.f("tissueRequestTime", 5000.0);
        let mut guests: Vec<Guest> = Vec::new();
        if !arcade {
            for (i, gd) in def.guests.iter().enumerate() {
                let tol = gd.tolerance + chair_bonus;
                let (stored_mt, table_icon) = transform_match_type(gd.match_type.unwrap_or(-1), &def.tables);
                let match_icon: Option<String> = if let Some(icon) = table_icon {
                    Some(icon)
                } else if (0..10).contains(&stored_mt) {
                    app.data.basic.char_img.get(stored_mt as usize).and_then(|v| v.first()).cloned()
                } else if (20..100).contains(&stored_mt) {
                    app.data.basic.char_img.get((stored_mt - 20) as usize).and_then(|v| v.first()).cloned()
                } else if stored_mt == -1 {
                    Some("assets/images/iconAlone".to_string())
                } else {
                    None
                };
                guests.push(Guest {
                    id: i,
                    guest_type: gd.guest_type,
                    def: gd.clone(),
                    match_type: stored_mt,
                    match_icon,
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
                    patience_bonus,
                    patience_penalty,
                    coffee_time,
                    tissue_time,
                    music_time,
                    drink_time,
                    match_time,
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
                    pos: (0.0, -500.0),
                    saved_pos: (0.0, -500.0),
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
                    food_images: food_images.clone(),
                    eat_until: 0.0,
                    visible: false,
                    spawned: false,
                    queue_slot: None,
                    delivered_flags: [false; 10],
                    anim_off: (i as f64) * 61.0,
                    anim_jitter: 0,
                    last_anim_name: String::new(),
                    seated_once: false,
                });
            }
        }
        // queue slot assignment (FUN_00440ec0 at creation: scan from slot 0,
        // take the last empty slot before the first occupied one — guests
        // therefore fill (13,3), (13,2), ... backwards)
        let mut queue_slots: [Option<usize>; 56] = [None; 56];
        for (i, g) in guests.iter_mut().enumerate() {
            let mut cand: Option<usize> = None;
            for s in 0..56 {
                if queue_slots[s].is_some() {
                    break;
                }
                cand = Some(s);
            }
            if let Some(slot) = cand {
                queue_slots[slot] = Some(i);
                g.queue_slot = Some(slot);
                let p = queue_slot_pos(slot);
                g.pos = p;
                g.saved_pos = p;
            }
        }
        // Quinn alerts from Lua quinnEvents (FUN_0043d750, category 2000)
        let mut alerts: Vec<Alert> = Vec::new();
        let mut next_uid = 2000;
        for ev in &def.quinn_events {
            let kind = if ev.effects_path.contains("bee") { AlertKind::Bees } else { AlertKind::ChefFire };
            alerts.push(Alert {
                category: ALERT_DYNAMIC,
                uid: next_uid,
                pos: (ev.x, ev.y),
                active: false,
                delay_left: ev.delay,
                penalty_acc: 0.0,
                guest: None,
                kind,
                active_since: -1.0,
            });
            next_uid += 1;
        }
        // tutorial (FUN_004200d0 mgr at game+0x40)
        let tut = def.tutorial.clone().map(|steps| {
            let current = if steps.contains_key("start") {
                "start".to_string()
            } else {
                steps.keys().next().cloned().unwrap_or_default()
            };
            TutMgr {
                steps,
                current,
                done: false,
                pause_requests: false,
                pause_seating: false,
                seating_delay_pending: false,
                seating_delay_ms: 0.0,
                pause_cook: false,
                pause_waitress: false,
                pause_dishbin: false,
                pause_server_pickup: false,
                restrict_chair: -1,
                restrict_pickup: -1,
                textbox: None,
                arrow: None,
            }
        });
        let never = 9_999_000.0;
        let d_never = |v: f64| if v >= never { f64::INFINITY } else { v };
        let happiness_max = def.extra.max_couple_happiness.unwrap_or(500.0);
        let mut game = Game {
            venue,
            level,
            arcade,
            def: def.clone(),
            state: LevelState::Playing,
            // both are written before being read (pause / end check)
            saved_state: LevelState::Playing,
            pending_end_state: LevelState::Playing,
            celebrate_timer: 0.0,
            time_ms: 0.0,
            guests,
            queue_slots,
            grid_blocked: {
                // FUN_00429000: cell (cx,cy) blocked iff its top-left point
                // (cx*20, cy*20) lies in a registered rect (FUN_00422630,
                // inclusive). Registrations (FUN_004506f0 into the list at
                // game+0x14b0, copied to the grid mgr at init):
                //  - guest tables (FUN_00450960): (x+10, y, x+w, y+h)
                //  - headtable (ctor): bounds (237,57,443,181) with
                //    y1 -= (2*h)/3  -> (237,-25,443,181)
                //  - serving table (ctor): bounds shifted +20 x
                //    -> (538,30,820,230)
                //  - drink station (ctor): (8, y0, 8+w, 437+h) — note the
                //    original adds 437 for y2 in BOTH branches (QuinnsTable
                //    y0=412,h=116 -> y2=553; preserved bug)
                let mut g = [false; 1200];
                let block = |g: &mut [bool; 1200], x1: f64, y1: f64, x2: f64, y2: f64| {
                    for cy in 0..30 {
                        for cx in 0..40 {
                            let (px, py) = (cx as f64 * 20.0, cy as f64 * 20.0);
                            if px >= x1 && px <= x2 && py >= y1 && py <= y2 {
                                g[cy * 40 + cx] = true;
                            }
                        }
                    }
                };
                for t in &tables {
                    block(&mut g, t.def.x + 10.0, t.def.y, t.def.x + t.w, t.def.y + t.h);
                }
                block(&mut g, 237.0, -25.0, 443.0, 181.0);
                block(&mut g, 538.0, 30.0, 820.0, 230.0);
                if def.extra.num_mood_boosts.unwrap_or(0.0) >= 1.0 {
                    block(&mut g, 8.0, 437.0, 94.0, 437.0 + 70.0);
                } else {
                    block(&mut g, 8.0, 412.0, 92.0, 437.0 + 116.0);
                }
                g
            },
            tables,
            servers,
            quinn,
            active_server: 0,
            score: 0,
            breakdown: BTreeMap::new(),
            happiness: happiness_max,
            happiness_target: happiness_max,
            happy_accum: 0.0,
            mood_kiss_count: 0,
            debug_dance_until: 0.0,
            mood_steam_shown: false,
            arcade_upgrades_taken: 0,
            happiness_max,
            mood: 0,
            mood_timer: 0.0,
            chain_kind: None,
            chain_count: 0,
            seating_chain: 0,
            total_created: 0,
            last_request_done: 0,
            dance_counter: 0,
            dance_occupied: vec![None; 16],
            guests_remaining: 0,
            level_end_shown: false,
            expert_shown: false,
            chef_ready: [0, 0, 0],
            chef_caps,
            chef_table_tier,
            chef_refills: VecDeque::new(),
            chef_delay_ms,
            chef_anim: 0,
            last_chef_pickup_ms: -10_000.0,
            alerts,
            next_alert_uid: next_uid,
            bridesmaids_delay: d_never(s.f("bridesmaidsDelay", never)),
            bridesmaids_chance: s.f("bridesmaidsChance", 0.0),
            bridesmaids_elapsed: 0.0,
            bridesmaids_use_dog: s.f("bridesmaidsUseDog", 0.0) > 0.5,
            cake_delay: d_never(s.f("cakeTipDelay", never)),
            cake_chance: s.f("cakeTipChance", 0.0),
            cake_elapsed: 0.0,
            speaker_chance: s.f("speakerChance", 0.0),
            music_level: 640,
            music_step: 64,
            music_counter: 640,
            music_armed: false,
            music_init: false,
            bridezilla_timer: 0.0,
            mood_fix_pending: false,
            bride: None,
            groom: None,
            couple_timer1: 0.0,
            couple_timer2: 0.0,
            couple_limit1: 9_999_000.0,
            couple_limit2: 9_999_000.0,
            couple_held: false,
            mood_boosts: def.extra.num_mood_boosts.unwrap_or(0.0) as i64,
            mood_boosts_initial: def.extra.num_mood_boosts.unwrap_or(0.0) as i64,
            quinn_selected: false,
            quinn_idle_ms: 0.0,
            anim_jitter_counter: 0,
            dragged: None,
            drag_orig_chair: None,
            drag_orig_pos: (0.0, 0.0),
            hovered_chair: None,
            hovered_guest: None,
            special_guest: None,
            overlay: None,
            end_saved: false,
            tut,
            note_bubble_open: true,
            textbox_click: None,
            note_bubble_timer: 0.0,
            note_text: app.t(&format!("noteText{}.{}", venue, level.unwrap_or(1))),
            hint_enabled: def.settings.f("blaster", 0.0) > 0.5,
            hint_timer: 0.0,
            hint_flash: 0.0,
            last_guest_fx: false,
            planning_reward_pending: false,
            planning_bonus_points: 0,
            food_images: food_images.clone(),
            couple_speech: None,
            last_couple_speech_at: -10_000.0,
            scheduled: def.reseating.iter().map(|r| (r[0], r[1] as i64)).collect(),
            particles: Vec::new(),
            floaters: Vec::new(),
            checkmarks: Vec::new(),
            started: false,
            gb_icons_visible: true,
            gb_welcome_visible: true,
            gift_giver: VecDeque::new(),
            score_fields,
            upgrades,
            ambient_timer: 0.0,
            ambient_timer2: 0.0,
            arcade_spawn_at: 1500.0,
            arcade_spawn_interval: def.extra.guest_creation_delay.unwrap_or(30000.0),
            arcade_spawn_speedup: def.extra.guest_creation_speed_increase.unwrap_or(0.0),
            arcade_level_counter: 0,
            cake_normal_img: cake_normal,
            cake_tipped_img: cake_tipped,
            flowers_img,
        };
        game.total_created = game.guests.len() as i32;
        game.guests_remaining = game.total_created;
        // initial chef plates via serial refill queue (FUN_004504a0 registrations)
        for (idx, code) in [(0usize, 2i32), (1, 3), (2, 4)] {
            for _ in 0..game.chef_caps[idx] {
                game.chef_refills.push_back((code, game.chef_delay_ms));
            }
        }
        // planning bonus (FUN_00451470: +100 per correct, FX at level start)
        if !arcade && planning_correct > 0 {
            let pts = 100 * planning_correct as i64;
            game.planning_bonus_points = pts;
            game.add_score("bonus", pts, 400.0, 90.0, app);
            game.planning_reward_pending = true;
        }
        // tutorial initial step actions (FUN_0041f890 via FUN_004200d0 tail)
        if game.tut.is_some() {
            let step = game.tut.as_ref().unwrap().current.clone();
            game.tut_enter(app, &step);
        }
        game.started = true;
        game
    }

    /// How many of `ids` (an upgrade line) this level owns.
    pub fn tier_of(&self, ids: &[i64]) -> i64 {
        ids.iter().filter(|id| self.upgrades.contains(id)).count() as i64
    }

    /// FUN_0044c570: an Endless upgrade picked in the in-game shop applies
    /// at once (FUN_0044c170) and consumes one reached goal.
    pub fn take_arcade_upgrade(&mut self, app: &App, id: i64) {
        if !self.upgrades.contains(&id) {
            self.upgrades.push(id);
        }
        let fx = UpgradeEffects::of(&self.upgrades);
        self.score_fields = fx.score_fields;
        self.chef_delay_ms = fx.chef_delay_ms;
        self.chef_table_tier = fx.chef_table_tier;
        self.chef_caps = fx.chef_caps;
        // shoe upgrades: walking speed of the waitresses / Quinn
        let set = &app.data.basic.setting;
        let wspeed = [set.waitress1, set.waitress2, set.waitress3][self.tier_of(&[24, 25]).clamp(0, 2) as usize];
        let qspeed = [set.quinn1, set.quinn2, set.quinn3][self.tier_of(&[31, 32]).clamp(0, 2) as usize];
        for s in &mut self.servers {
            s.speed = wspeed;
        }
        self.quinn.speed = qspeed;
        self.arcade_upgrades_taken += 1;
        self.arcade_level_counter -= 1;
    }

    pub fn pass_score(&self) -> i64 {
        self.def.settings.f("passScore", 1000.0) as i64
    }
    pub fn high_score(&self) -> i64 {
        self.def.settings.f("highScore", 2000.0) as i64
    }
    pub fn last_request(&self) -> i32 {
        self.def.settings.f("lastRequest", 4.0) as i32
    }

    /// FUN_004143a0 = FUN_00437810 (scoreboard) + FUN_0043abb0 (happiness).
    pub fn add_score(&mut self, category: &str, points: i64, x: f64, y: f64, app: &mut App) {
        self.add_score_labeled(category, points, x, y, app, None);
    }

    /// Score floater with category label line ("Entrée" over "+20"),
    /// per FUN_00443560 effect 2 (label string + points).
    pub fn add_score_labeled(
        &mut self,
        category: &str,
        points: i64,
        x: f64,
        y: f64,
        app: &mut App,
        label: Option<&str>,
    ) {
        if points == 0 {
            return;
        }
        self.score = (self.score + points).max(0);
        *self.breakdown.entry(category.to_string()).or_insert(0) += points;
        // happiness target (FUN_0043abb0): clamped [0, max]; displayed
        // value lerps toward it in FUN_00436d50 (called from mood tick)
        self.happiness_target = (self.happiness_target + points as f64).clamp(0.0, self.happiness_max);
        let col = if points >= 0 { "#0a6a0a" } else { "#a02020" };
        let pts = if points >= 0 { format!("+{}", points) } else { format!("{}", points) };
        let label = match label {
            Some(key) => format!("{}\n{}", crate::screens::strip_tags(&app.t(key)).trim(), pts),
            None => pts,
        };
        self.floaters.push(Floater { x, y, text: label, born: self.time_ms, color: col.to_string() });
        let _ = app;
    }
    pub fn couple_say(&mut self, app: &App, key: &str) {
        // bubble hides after 8000ms (FUN_00438de0 timer)
        self.couple_speech = Some((app.t(key), self.time_ms + 8000.0));
        self.last_couple_speech_at = self.time_ms;
    }
    /// FUN_00436f10: random entry from a bg* speech list
    /// (bgHappy30 / bgNeutral20 / bgMad20 / bgMadToNeutral5).
    pub fn couple_say_random(&mut self, app: &mut App, prefix: &str, count: i64) {
        let n = (app.next_f64() * count as f64) as i64 + 1;
        let key = format!("{}{:02}", prefix, n.min(count).max(1));
        self.couple_say(app, &key);
    }
    pub fn particles_burst(&mut self, kind: ParticleKind, x: f64, y: f64, n: usize, app: &mut App) {
        for _ in 0..n {
            let a = app.next_f64() * std::f64::consts::TAU;
            let sp = 20.0 + app.next_f64() * 70.0;
            let (color, life, size): (&'static str, f64, f64) = match kind {
                ParticleKind::Confetti => (
                    ["#e23b3b", "#3b7fe2", "#e2c93b", "#3be28a", "#b03be2"][(app.next_f64() * 5.0) as usize % 5],
                    900.0 + app.next_f64() * 700.0,
                    5.0,
                ),
                ParticleKind::Heart => ("#e23b7a", 800.0, 7.0),
                ParticleKind::Sparkle => ("#ffd94a", 500.0, 5.0),
                ParticleKind::Star => ("#ffe97a", 700.0, 8.0),
                ParticleKind::Flame => ("#ff7a2a", 400.0, 9.0),
                ParticleKind::Bee => ("#222222", 900.0, 4.0),
                ParticleKind::Note => ("#6a3be2", 900.0, 7.0),
            };
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * sp,
                vy: a.sin() * sp - 30.0,
                life,
                max_life: life,
                kind,
                size,
                color,
                grav: if kind == ParticleKind::Confetti { 60.0 } else { 0.0 },
                rot: 0.0,
                vr: 0.0,
            });
        }
    }

    /// fx_quinn_boost_meter (pfx_confetti_blaster): 100 confetti fountain
    /// from the boostmeter muzzle (FUN_00448b40 emitter at sprite pos +
    /// width = (185,470)); PPS 200 x 500ms, vx -500..500, vy -1000..-450,
    /// gravity 1000, scale 0.5..1.0, spin.
    pub fn confetti_blaster_burst(&mut self, app: &mut App) {
        for _ in 0..100 {
            let life = 1500.0 + app.next_f64() * 600.0;
            self.particles.push(Particle {
                x: 183.0 + (app.next_f64() * 16.0 - 8.0),
                y: 472.0 + (app.next_f64() * 10.0 - 5.0),
                vx: app.next_f64() * 1000.0 - 500.0,
                vy: -(450.0 + app.next_f64() * 550.0),
                life,
                max_life: life,
                kind: ParticleKind::Confetti,
                size: 0.5 + app.next_f64() * 0.5,
                color: "#ffffff",
                grav: 1000.0,
                rot: app.next_f64() * std::f64::consts::TAU,
                vr: (app.next_f64() * 2.0 - 1.0) * 3.0,
            });
        }
    }

    /// fx_guest_is_happier (pfx_sparkle_medium): sparkle2 twinkles around
    /// the guest head (FUN_00448b40: sprite top-center at y-10), +/-40px,
    /// gentle drift, fade + shrink over ~2s.
    pub fn guest_happier_burst(&mut self, app: &mut App, gi: usize) {
        let (cx, top) = {
            let g = &self.guests[gi];
            let name = self.char_anim(app, g);
            let (w, _h, regx, regy) = crate::ui::anim_frame_size(app, &name);
            (g.pos.0 - regx + w / 2.0, g.pos.1 - regy - 10.0)
        };
        for _ in 0..12 {
            let life = 1400.0 + app.next_f64() * 600.0;
            self.particles.push(Particle {
                x: cx + (app.next_f64() * 80.0 - 40.0),
                y: top + (app.next_f64() * 12.0 - 6.0),
                vx: app.next_f64() * 30.0 - 15.0,
                vy: app.next_f64() * 40.0 - 35.0,
                life,
                max_life: life,
                kind: ParticleKind::Sparkle,
                size: 0.5 + app.next_f64() * 0.5,
                color: "#ffd94a",
                grav: 140.0,
                rot: 0.0,
                vr: 0.0,
            });
        }
    }
}
