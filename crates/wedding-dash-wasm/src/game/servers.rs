//! Server task queue, pathing, animation and task arrival.

use super::*;

impl Game {
    /// FUN_0043cfd0(dest, count±1): the destination sprite's red
    /// checkmark anim plays whenever a task is enqueued to / completes
    /// at it. Spawn the checkmark FX at the destination's bottom-right.
    pub(super) fn spawn_checkmark(&mut self, dest: &TaskDest) {
        // checkmark reg point just inside the destination sprite's
        // bottom-right corner (FUN_0043cfd0: child at bounds (w,h)) —
        // at the item's level, not on the person's face
        let (x, y) = match dest {
            TaskDest::Guest(gi) => {
                let p = self.guests[*gi].pos;
                (p.0 + 7.0, p.1 - 10.0)
            }
            TaskDest::Station(kind) => match kind {
                StationKind::ChefTable => (785.0, 219.0),
                StationKind::DrinkTable => (77.0, 517.0),
                StationKind::ChampagneTable => (79.0, 496.0),
                StationKind::WineTable => (785.0, 329.0),
                StationKind::CoupleTable => (428.0, 170.0),
                StationKind::MusicTable => (800.0, 593.0),
                StationKind::DishBin => (773.0, 424.0),
            },
            TaskDest::Plate(_, (cx, cy)) => (SERVING.0 + cx + 10.0, SERVING.1 + cy - 11.0),
            TaskDest::Alert(uid) => {
                let p = self.alerts.iter().find(|a| a.uid == *uid).map(|a| a.pos).unwrap_or((400.0, 300.0));
                (p.0 + 75.0, p.1 + 79.0)
            }
        };
        self.checkmarks.push((x, y, self.time_ms));
    }

    // server task enqueue (FUN_00430820 guest / FUN_00430950 station)
    pub fn enqueue_guest_task(&mut self, si: usize, gi: usize) -> bool {
        // FUN_00430820: guards mirror the original (type/pause/dedup/maxqueue)
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        let srv = &self.servers[si];
        if srv.server_type == 0 && self.tut_pause_waitress() {
            return false;
        }
        if let Some(TaskDest::Guest(last)) = srv.queue.back()
            && *last == gi
        {
            return false;
        }
        let current_is_same = matches!(srv.current, Some(TaskDest::Guest(g)) if g == gi);
        if current_is_same && srv.queue.is_empty() {
            return false;
        }
        if srv.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        self.servers[si].queue.push_back(TaskDest::Guest(gi));
        self.spawn_checkmark(&TaskDest::Guest(gi));
        true
    }
    pub fn enqueue_guest_task_quinn(&mut self, gi: usize) -> bool {
        // FUN_00430820 called on the Quinn object (game+0xb70)
        let srv = &mut self.quinn;
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        if let Some(TaskDest::Guest(last)) = srv.queue.back()
            && *last == gi
        {
            return false;
        }
        let current_is_same = matches!(srv.current, Some(TaskDest::Guest(g)) if g == gi);
        if current_is_same && srv.queue.is_empty() {
            return false;
        }
        if srv.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        self.quinn.queue.push_back(TaskDest::Guest(gi));
        self.spawn_checkmark(&TaskDest::Guest(gi));
        true
    }
    pub fn enqueue_station_task(&mut self, si: usize, dest: TaskDest) -> bool {
        // FUN_00430950
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        let srv = &self.servers[si];
        if srv.server_type == 0 && self.tut_pause_waitress() {
            return false;
        }
        // FUN_00430950 dedup vs queue back / current (queue empty),
        // EXCEPT wine (id 1308) which always enqueues
        if dest != TaskDest::Station(StationKind::WineTable) {
            if let Some(last) = srv.queue.back()
                && *last == dest
            {
                return false;
            }
            if srv.current == Some(dest) && srv.queue.is_empty() {
                return false;
            }
        }
        if srv.queue.len() + usize::from(srv.current.is_some()) >= maxq.max(1)
            && srv.current.is_some()
            && srv.queue.len() >= maxq.saturating_sub(1)
        {
            // original: queueCount < maxQueue-1 required (see 30950 line 103)
            if srv.queue.len() >= maxq.saturating_sub(1).max(1) {
                return false;
            }
        }
        if srv.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        self.servers[si].queue.push_back(dest);
        self.spawn_checkmark(&dest);
        true
    }
    pub fn enqueue_alert_task_quinn(&mut self, uid: i32) -> bool {
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        if self.quinn.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        // one trip fixes the alert: a second click on it adds nothing
        let task = TaskDest::Alert(uid);
        if self.quinn.current == Some(task) || self.quinn.queue.contains(&task) {
            return false;
        }
        self.quinn.queue.push_back(TaskDest::Alert(uid));
        self.spawn_checkmark(&TaskDest::Alert(uid));
        true
    }
    /// Forget Quinn's trips to alerts that no longer exist (fixed or over
    /// meanwhile): there is no place left to walk to, she goes on with her
    /// next task or straight home.
    fn drop_gone_alert_tasks(&mut self) {
        let alerts = &self.alerts;
        let gone = |d: &TaskDest| matches!(d, TaskDest::Alert(uid) if !alerts.iter().any(|a| a.uid == *uid));
        self.quinn.queue.retain(|d| !gone(d));
        if self.quinn.current.as_ref().is_some_and(gone) {
            self.quinn.current = None;
            self.quinn.cur_dest = None;
            self.quinn.path.clear();
        }
    }
    /// FUN_0044b360 alert click: FUN_00430950(*(game+0xb70)=Quinn, item).
    /// FUN_0043e740 station enqueue: FUN_00430950(*(game+0xb6c)=active
    /// waitress, item). See enqueue_station_active/enqueue_quinn_station.
    pub fn enqueue_station_active(&mut self, dest: TaskDest) -> bool {
        // FUN_0043e740: stations go to the active WAITRESS
        // (*(game+0xb6c)); Quinn is only enqueued for alerts, the
        // drink station, the bridezilla couple fix and tissue/coffee
        // guests (all via the fixed Quinn pointer *(game+0xb70)).
        let si = self.active_server();
        self.enqueue_station_task(si, dest)
    }
    pub fn enqueue_alert_task_active(&mut self, uid: i32) -> bool {
        // FUN_0044b360: alert clicks enqueue Quinn (*(game+0xb70)) only
        self.enqueue_alert_task_quinn(uid)
    }
    pub fn enqueue_quinn_station(&mut self, dest: TaskDest) -> bool {
        // FUN_00430950(*(game+0xb70)=Quinn, item): dedup + queue cap
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        if self.quinn.queue.back() == Some(&dest) || self.quinn.current == Some(dest) {
            return false;
        }
        if self.quinn.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        self.quinn.queue.push_back(dest);
        self.spawn_checkmark(&dest);
        true
    }
    /// FUN_0042d5c0: Quinn plays happy anim 19 once (goal celebrations,
    /// hint click while selected). Does NOT set the +0x10c just-fixed
    /// byte — that is set only by FUN_00430440 on Quinn task arrival.
    pub(super) fn quinn_happy(&mut self) {
        let j = self.next_anim_jitter();
        self.quinn.anim_jitter = j;
        self.quinn.anim_logical = 19;
        self.quinn.anim_loop = false;
        self.quinn.anim_t0 = self.time_ms;
    }

    /// Current-frame dims (w,h,regx,regy) of an anim at time t (draw_anim
    /// frame selection). Used for bounds-based destinations.
    /// `delay_override` > 0 applies the DoAnim jittered delay.
    pub(super) fn frame_dims_at(app: &App, anim_name: &str, t_ms: f64, delay_override: f64) -> (f64, f64, f64, f64) {
        if let Some(a) = app.assets.anim(anim_name)
            && !a.frames.is_empty()
            && !a.seq.is_empty()
        {
            let delay = if delay_override > 0.0 { delay_override } else { a.delay.max(1) as f64 };
            let step = ((t_ms / delay) as i64).rem_euclid(a.seq.len() as i64) as usize;
            let idx = (a.seq[step] - 1).clamp(0, a.frames.len() as i64 - 1) as usize;
            let f = &a.frames[idx];
            return (f.w as f64, f.h as f64, f.regx as f64, f.regy as f64);
        }
        (0.0, 0.0, 0.0, 0.0)
    }

    /// World bounds (x1,y1,x2,y2) of a guest sprite at its current frame.
    pub(super) fn guest_bounds(&self, app: &App, gi: usize) -> (f64, f64, f64, f64) {
        let g = &self.guests[gi];
        let name = self.char_anim(app, g);
        let gd = (app.assets.anim(&name).map(|a| a.delay).unwrap_or(60) + g.anim_jitter as i64).max(1) as f64;
        let (w, h, regx, regy) = Self::frame_dims_at(app, &name, app.time_ms + g.anim_off, gd);
        let x1 = g.pos.0 - regx;
        let y1 = g.pos.1 - regy;
        (x1, y1, x1 + w, y1 + h)
    }

    /// Current server anim frame size (slot11/12 for case 1304).
    pub(super) fn server_frame_wh(&self, app: &App, srv: &Server) -> (i32, i32) {
        let name = self.server_anim(srv);
        let sd = (app.assets.anim(&name).map(|a| a.delay).unwrap_or(60) + srv.anim_jitter as i64).max(1) as f64;
        let (w, h, _, _) = Self::frame_dims_at(app, &name, app.time_ms - srv.anim_t0, sd);
        (w as i32, h as i32)
    }

    /// Destination point for a task, computed once at dequeue exactly as
    /// FUN_004300f0 does (guest branch: (centerX, bottom+5), done-phase
    /// guests: the guest pos itself; station branch per item id 1301-1308
    /// and the default case for alerts/other items: (centerX, bottom)).
    /// Integer math mirrors the original (C++ int division).
    pub(super) fn task_target(&self, app: &App, dest: TaskDest, srv_w: i32, srv_h: i32) -> (f64, f64) {
        match dest {
            TaskDest::Guest(gi) => {
                let g = &self.guests[gi];
                if g.phase == PHASE_DONE {
                    return g.pos;
                }
                let (x1, _y1, x2, y2) = self.guest_bounds(app, gi);
                let cx = x1 + (((x2 - x1) as i32) / 2) as f64;
                (cx, y2 + 5.0)
            }
            TaskDest::Alert(uid) => {
                let Some(a) = self.alerts.iter().find(|a| a.uid == uid) else {
                    return (400.0, 300.0);
                };
                // default case: (centerX, bottom) of the problem sprite rect
                let rect_of = |anim: &str, pos: (f64, f64)| -> (f64, f64) {
                    let (w, h, regx, regy) = Self::frame_dims_at(app, anim, app.time_ms, 0.0);
                    let x1 = pos.0 - regx;
                    (x1 + ((w as i32) / 2) as f64, pos.1 - regy + h)
                };
                match a.kind {
                    AlertKind::Bridesmaids => rect_of("images/Problems/Fight/fight1", a.pos),
                    AlertKind::Dog => rect_of("images/Problems/dog/dogbarkloop", a.pos),
                    AlertKind::SpeakerWire => rect_of("images/speakerwire", SPEAKER_WIRE_POS),
                    AlertKind::CakeTip => rect_of(&self.cake_tipped_img, (CAKE_TABLE.0 + 45.0, CAKE_TABLE.1 + 46.0)),
                    AlertKind::Tissue | AlertKind::Coffee => match a.guest {
                        Some(gi) => {
                            let (x1, _y1, x2, y2) = self.guest_bounds(app, gi);
                            (x1 + (((x2 - x1) as i32) / 2) as f64, y2)
                        }
                        None => (a.pos.0, a.pos.1),
                    },
                    // dynamic (2000) + mood items: problem sprite has no
                    // raster bounds (fx emitter sprite) -> default formula
                    // on the degenerate rect at pos gives (pos.x, pos.y)
                    _ => (a.pos.0, a.pos.1),
                }
            }
            TaskDest::Station(StationKind::MusicTable) => {
                // 1302 DJ item: (centerX, bottom+10-itemH/2)
                let band_tier = self.tier_of(&[11, 12]);
                let name = if band_tier > 0 { "images/band" } else { "images/character/dj" };
                let (w, h, regx, regy) = Self::frame_dims_at(app, name, app.time_ms, 0.0);
                let x1 = DJ_POS.0 - regx;
                let y2 = DJ_POS.1 - regy + h;
                (x1 + ((w as i32) / 2) as f64, y2 + 10.0 - ((h as i32) / 2) as f64)
            }
            TaskDest::Station(kind) => kind.arrive_point(self, srv_w, srv_h),
            // 1304 plate item: (plateX1 + serverW/2, plateBottom + serverH/2)
            TaskDest::Plate(_, c) => {
                let x1 = SERVING.0 + c.0 - 25.0;
                let y2 = SERVING.1 + c.1 - 40.0 + 40.0;
                (x1 + (srv_w / 2) as f64, y2 + (srv_h / 2) as f64)
            }
        }
    }

    /// Dequeue helper mirroring FUN_004300f0: freeze the destination point
    /// (computed from the item/guest bounds at task start) on the server.
    pub(super) fn begin_task(&mut self, app: &App, is_quinn: bool, si: usize, dest: TaskDest) {
        let (sw, sh) = {
            let srv = if is_quinn { &self.quinn } else { &self.servers[si] };
            self.server_frame_wh(app, srv)
        };
        let pt = self.task_target(app, dest, sw, sh);
        let guest_pos = match dest {
            TaskDest::Guest(gi) => Some(self.guests[gi].pos),
            _ => None,
        };
        let srv = if is_quinn { &mut self.quinn } else { &mut self.servers[si] };
        srv.current = Some(dest);
        srv.cur_dest = Some(pt);
        srv.cur_guest_pos = guest_pos;
        srv.idle_wait = false;
    }

    /// FUN_004226b0: cell of a world point — column = px/20, row = py/20
    /// (unsigned division), then scan DOWNWARD while the current cell is
    /// blocked (flag byte 0 = inside a table rect), stopping at the last row.
    pub(super) fn find_cell(&self, pos: (f64, f64)) -> (usize, usize) {
        let cx = ((pos.0 / 20.0).floor() as i32).clamp(0, 39) as usize;
        let mut cy = ((pos.1 / 20.0).floor() as i32).clamp(0, 29) as usize;
        while self.grid_blocked[cy * 40 + cx] && cy + 1 < 30 {
            cy += 1;
        }
        (cx, cy)
    }

    /// Grid search (FUN_00427e60): FIFO breadth-first search. The open list
    /// (path deque at mgr+0x18) is popped from the FRONT; the closed map
    /// (mgr+0x2c, keyed by cell pair) is inserted at expansion time; the
    /// goal test happens when a node is popped (before the closed test);
    /// neighbors are generated by FUN_004279f0 in static-table order
    /// N,W,E,S,NW,NE,SW,SE and only free cells (flag byte 1) are queued —
    /// duplicates are queued freely and discarded when popped if already
    /// closed. g/h costs are computed (FUN_004227b0) but never used for
    /// ordering. The returned path is the popped node's own cell list
    /// (start..goal cell top-lefts, FUN_00427bd0); empty when the queue
    /// runs dry (FUN_00430440 then reports arrival at the current pos).
    pub fn compute_path(&self, from: (f64, f64), to: (f64, f64)) -> Vec<(f64, f64)> {
        let start = self.find_cell(from);
        let goal = self.find_cell(to);
        let idx = |c: (usize, usize)| c.1 * 40 + c.0;
        let cell_xy = |c: (usize, usize)| (c.0 as f64 * 20.0, c.1 as f64 * 20.0);
        const NEIGHBORS: [(i32, i32); 8] = [(0, -1), (-1, 0), (1, 0), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        let mut closed = vec![false; 1200];
        let mut queue: VecDeque<Vec<usize>> = VecDeque::new();
        queue.push_back(vec![idx(start)]);
        while let Some(path) = queue.pop_front() {
            let cur_i = *path.last().unwrap();
            if cur_i == idx(goal) {
                return path.iter().map(|&i| cell_xy((i % 40, i / 40))).collect();
            }
            if closed[cur_i] {
                continue;
            }
            closed[cur_i] = true;
            let cur = (cur_i % 40, cur_i / 40);
            for (dx, dy) in NEIGHBORS {
                let nx = cur.0 as i32 + dx;
                let ny = cur.1 as i32 + dy;
                if nx < 0 || ny < 0 || nx > 39 || ny > 29 {
                    continue;
                }
                let ni = ny as usize * 40 + nx as usize;
                if self.grid_blocked[ni] || closed[ni] {
                    continue;
                }
                let mut child = path.clone();
                child.push(ni);
                queue.push_back(child);
            }
        }
        Vec::new()
    }

    /// Walk along srv.path toward target (recomputing when the target
    /// moved). Returns true on arrival at the final waypoint.
    pub(super) fn walk_path(&mut self, is_quinn: bool, si: usize, target: (f64, f64), speed: f64, dt_ms: f64) -> bool {
        let (mut pos, mut path, mut path_target) = if is_quinn {
            (self.quinn.pos, std::mem::take(&mut self.quinn.path), self.quinn.path_target)
        } else {
            (self.servers[si].pos, std::mem::take(&mut self.servers[si].path), self.servers[si].path_target)
        };
        let dtg = (target.0 - path_target.0).powi(2) + (target.1 - path_target.1).powi(2);
        if path.is_empty() && pos != target || dtg > 4.0 {
            path = self.compute_path(pos, target);
            path_target = target;
        }
        // FUN_00430440: distance = speed * (dt / _DAT_00531c10) with the
        // binary constant 1024.0 (not 1000) — same for waitress & Quinn.
        let mut budget = speed * dt_ms / 1024.0;
        while budget > 0.0 {
            let Some(wp) = path.first().copied() else { break };
            let dx = wp.0 - pos.0;
            let dy = wp.1 - pos.1;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= budget {
                pos = wp;
                budget -= d;
                path.remove(0);
            } else {
                pos = (pos.0 + dx / d * budget, pos.1 + dy / d * budget);
                budget = 0.0;
            }
        }
        let arrived = path.is_empty();
        if is_quinn {
            self.quinn.pos = pos;
            self.quinn.path = path;
            self.quinn.path_target = path_target;
            pos
        } else {
            self.servers[si].pos = pos;
            self.servers[si].path = path;
            self.servers[si].path_target = path_target;
            pos
        };
        arrived
    }

    /// FUN_00453010 waitresses + Quinn update.
    pub fn servers_update(&mut self, app: &mut App, dt_ms: f64) {
        for si in 0..self.servers.len() {
            self.update_one_server(app, si, dt_ms, false);
            self.refresh_server_anim(app, si, false, dt_ms);
        }
        self.update_one_server(app, usize::MAX, dt_ms, true);
        self.refresh_server_anim(app, usize::MAX, true, dt_ms);
    }

    /// FUN_00462790 DoAnim delay jitter: global counter +=5 per anim build,
    /// wrapping to -10 above 10 (sequence 5,10,-10,-5,0,...).
    pub(super) fn next_anim_jitter(&mut self) -> i32 {
        self.anim_jitter_counter += 5;
        if self.anim_jitter_counter > 10 {
            self.anim_jitter_counter = -10;
        }
        self.anim_jitter_counter
    }

    /// Full cycle length (ms) of the server's current sprite anim.
    pub fn anim_cycle_ms(&self, app: &App, srv: &Server) -> f64 {
        let name = self.server_anim(srv);
        app.assets
            .anim(&name)
            .map(|a| ((a.delay + srv.anim_jitter as i64).max(1) as f64) * a.seq.len().max(1) as f64)
            .unwrap_or(2000.0)
    }

    /// FUN_00462040: play-once anims (slot14, byte+0x98=0) report finished
    /// once their cycle elapsed; looping anims (slot13) never finish.
    pub fn anim_finished(&self, app: &App, srv: &Server) -> bool {
        !srv.anim_loop && (self.time_ms - srv.anim_t0) >= self.anim_cycle_ms(app, srv)
    }

    /// FUN_0042fcb0 (called at the tail of FUN_00430440): pick the logical
    /// animation (+0x110) and direction code (+0x108) from the remaining
    /// waypoint path. Directionals: dx<0 -> 3 (west), dx==0 -> dy<1 ? 9
    /// (north) : 6 (south), dx>0 -> 12 (east), where (dx,dy) is the front
    /// waypoint minus the integer-truncated position. Path empty stops the
    /// walk anim to idle (slot16(0,1)) and (re)arms the ambient timer
    /// rand%4501+500; waitresses then trigger ambient 15 (slot16(15,1),
    /// FUN_0042f750) when the timer expires and the current anim is not a
    /// still-playing ambient. Quinn fixing -> 18 (slot16, play-once);
    /// Quinn ambient/happy (15/16/17/19, play-once, FUN_0042c8e0/
    /// FUN_0042d5c0) fall back to looping idle 0 (slot15) once finished.
    pub(super) fn refresh_server_anim(&mut self, app: &mut App, si: usize, is_quinn: bool, dt_ms: f64) {
        let srv = if is_quinn { &self.quinn } else { &self.servers[si] };
        let (pos, front, stype, logical, work_active, finished, amb_timer, amb_playing, just_fixed) = (
            srv.pos,
            srv.path.first().copied(),
            srv.server_type,
            srv.anim_logical,
            srv.work_until > self.time_ms,
            self.anim_finished(app, srv),
            srv.amb_timer,
            srv.amb_playing,
            srv.just_fixed,
        );
        let dir_of = |wp: (f64, f64)| -> (i32, i32) {
            let dx = wp.0 as i32 - pos.0 as i32;
            let dy = wp.1 as i32 - pos.1 as i32;
            if dx < 0 {
                (3, 0) // west
            } else if dx == 0 {
                if dy < 1 {
                    (9, 2) // north
                } else {
                    (6, 1) // south
                }
            } else {
                (12, 3) // east
            }
        };
        let mut new_logical = logical;
        let mut new_loop: Option<bool> = None;
        let mut new_dir: Option<i32> = None;
        let mut force_restart = false;
        let mut amb_action: Option<f64> = None; // Some(new timer) = (re)trigger ambient
        if stype == 1 {
            // Quinn (FUN_0042fcb0): just_fixed byte (+0x10c) -> fix anim 18
            // play-once; path empty after walking -> slot16(0,1) idle
            // play-once (walking-flag transition at FUN_0042fcb0 head).
            if just_fixed || work_active {
                if logical != 18 {
                    new_logical = 18;
                    new_loop = Some(false);
                }
            } else if let Some(wp) = front {
                let (d, code) = dir_of(wp);
                new_logical = d;
                new_loop = Some(true);
                new_dir = Some(code);
            } else if matches!(logical, 3 | 6 | 9 | 12) {
                new_logical = 0;
                new_loop = Some(false);
            } else if matches!(logical, 15 | 16 | 17 | 19) && finished {
                // play-once ambient/happy done: fall through to slot15(0)
                new_logical = 0;
                new_loop = Some(true);
            } else if logical == 0 && finished {
                // play-once idle done: slot15(0) restarts it as looping
                new_loop = Some(true);
                force_restart = true;
            }
        } else if let Some(wp) = front {
            let (d, code) = dir_of(wp);
            new_logical = d;
            new_loop = Some(true);
            new_dir = Some(code);
        } else if matches!(logical, 3 | 6 | 9 | 12) {
            // walk finished this frame: slot16(0,1), ambient timer re-armed
            new_logical = 0;
            new_loop = Some(false);
            amb_action = Some(app.rand_range(500, 5000) as f64);
        } else {
            // idle waitress: ambient timer (FUN_0042f750 gate)
            let new_timer = amb_timer - dt_ms;
            let gate_open = !amb_playing || finished;
            if gate_open && new_timer < 1.0 {
                // slot16(15,1) (re)trigger: restart the play-once anim even
                // when 15 is already the current logical anim
                new_logical = 15;
                new_loop = Some(false);
                force_restart = true;
                amb_action = Some(app.rand_range(500, 5000) as f64);
            }
        }
        let new_jitter = if new_logical != logical || force_restart { Some(self.next_anim_jitter()) } else { None };
        let srv = if is_quinn { &mut self.quinn } else { &mut self.servers[si] };
        if stype != 1 {
            if front.is_some() {
                srv.amb_playing = false;
            } else if let Some(t) = amb_action {
                srv.amb_timer = t;
                srv.amb_playing = new_logical == 15;
            } else {
                srv.amb_timer -= dt_ms;
            }
        }
        if new_logical != logical || force_restart {
            srv.anim_logical = new_logical;
            srv.anim_t0 = self.time_ms;
            if let Some(j) = new_jitter {
                srv.anim_jitter = j;
            }
        }
        if let Some(l) = new_loop {
            srv.anim_loop = l;
        }
        if let Some(code) = new_dir {
            srv.dir_code = code;
        }
    }

    /// Drop the frozen destination point of a guest task when that guest has
    /// moved since (dragged to another chair): the walk then re-aims at it.
    fn refresh_guest_target(&mut self, app: &App, is_quinn: bool, si: usize, dest: TaskDest) {
        let TaskDest::Guest(gi) = dest else { return };
        let now = self.guests[gi].pos;
        let srv = if is_quinn { &self.quinn } else { &self.servers[si] };
        if srv.cur_guest_pos.is_none_or(|p| p == now) {
            return;
        }
        let (sw, sh) = self.server_frame_wh(app, srv);
        let pt = self.task_target(app, dest, sw, sh);
        let srv = if is_quinn { &mut self.quinn } else { &mut self.servers[si] };
        srv.cur_dest = Some(pt);
        srv.cur_guest_pos = Some(now);
    }

    pub(super) fn update_one_server(&mut self, app: &mut App, si: usize, dt_ms: f64, is_quinn: bool) {
        // Quinn talk-bubble timer runs inside Quinn branch (FUN_00444ed0)
        if is_quinn {
            self.note_bubble_timer += dt_ms;
            if self.note_bubble_open && self.note_bubble_timer > 12000.0 {
                self.close_note_bubble(app);
            }
            // FUN_00453010 Quinn branch head: idle-ambient timer (+0xdd8)
            self.quinn_idle_ms -= dt_ms;
            if self.quinn_idle_ms < 1.0 {
                self.quinn_idle_ms = app.rand_range(5000, 7000) as f64;
                // FUN_0042c8e0: only from idle logical 0; rand%5 ->
                // 0:15, 1:16, 2:17, 3/4:0 (all slot16, play-once)
                if self.quinn.anim_logical == 0 {
                    let r = app.rand_range(0, 4);
                    self.quinn.anim_logical = match r {
                        0 => 15,
                        1 => 16,
                        2 => 17,
                        _ => 0,
                    };
                    self.quinn.anim_loop = false;
                    self.quinn.anim_t0 = self.time_ms;
                    let j = self.next_anim_jitter();
                    self.quinn.anim_jitter = j;
                }
            }
            if self.quinn.work_until > self.time_ms {
                return;
            }
            if self.quinn.work_until > 0.0 && self.quinn.work_until <= self.time_ms {
                self.quinn.work_until = 0.0;
            }
            // FUN_00430440 just_fixed dwell: byte +0x10c gates the movement
            // loop; anim 18 plays in place; when finished and the path is
            // empty the byte clears (dest becomes home if no next task,
            // handled by the idle branch below).
            if self.quinn.just_fixed {
                if self.anim_finished(app, &self.quinn) && self.quinn.path.is_empty() {
                    self.quinn.just_fixed = false;
                } else {
                    return;
                }
            }
            self.drop_gone_alert_tasks();
            if self.quinn.current.is_none() {
                if let Some(dest) = self.quinn.queue.pop_front() {
                    self.begin_task(app, true, 0, dest);
                } else {
                    let (pos, home, speed) = (self.quinn.pos, self.quinn.home, self.quinn.speed);
                    let arrived = self.walk_path(true, 0, home, speed, dt_ms);
                    self.quinn.walking = !arrived;
                    self.quinn.flip = home.0 < pos.0;
                    return;
                }
            }
            let dest = self.quinn.current.unwrap();
            self.refresh_guest_target(app, true, 0, dest);
            let target = match self.quinn.cur_dest {
                Some(p) => p,
                None => {
                    let (sw, sh) = self.server_frame_wh(app, &self.quinn);
                    self.task_target(app, dest, sw, sh)
                }
            };
            let (pos, speed) = (self.quinn.pos, self.quinn.speed);
            let arrived = self.walk_path(true, 0, target, speed, dt_ms);
            self.quinn.walking = !arrived;
            self.quinn.flip = target.0 < pos.0 - 1.0;
            if target.0 > pos.0 + 1.0 {
                self.quinn.flip = false;
            }
            self.quinn.target = target;
            if arrived {
                self.quinn.current = None;
                self.quinn.cur_dest = None;
                // FUN_00430440 tail: Quinn arrival sets byte +0x10c
                self.quinn.just_fixed = true;
                self.on_task_arrive_quinn(app, dest);
                self.drop_gone_alert_tasks();
                if let Some(next) = self.quinn.queue.pop_front() {
                    self.begin_task(app, true, 0, next);
                }
            }
            return;
        }
        // waitress
        if self.servers[si].work_until > self.time_ms {
            return;
        }
        if self.servers[si].work_until > 0.0 && self.servers[si].work_until <= self.time_ms {
            self.servers[si].work_until = 0.0;
            if let Some(_pid) = self.servers[si].work_alert.take() {}
        }
        if self.tut_pause_waitress() {
            return;
        }
        if self.servers[si].current.is_none() {
            if let Some(dest) = self.servers[si].queue.pop_front() {
                self.begin_task(app, false, si, dest);
            } else {
                // FUN_004307c0: wait 500ms idle before walking home
                if self.servers[si].idle_wait {
                    self.servers[si].idle_timer += dt_ms;
                    if self.servers[si].idle_timer <= 500.0 {
                        self.servers[si].walking = false;
                        return;
                    }
                    self.servers[si].idle_wait = false;
                }
                let (pos, home) = (self.servers[si].pos, self.servers[si].idle_home);
                if pos != home {
                    let sp = self.servers[si].speed;
                    let arrived = self.walk_path(false, si, home, sp, dt_ms);
                    let srv = &mut self.servers[si];
                    srv.flip = home.0 < pos.0;
                    srv.walking = !arrived;
                } else {
                    self.servers[si].walking = false;
                }
                return;
            }
        }
        let dest = self.servers[si].current.unwrap();
        self.refresh_guest_target(app, false, si, dest);
        let arrived = {
            let target = match self.servers[si].cur_dest {
                Some(p) => p,
                None => {
                    let (sw, sh) = self.server_frame_wh(app, &self.servers[si]);
                    self.task_target(app, dest, sw, sh)
                }
            };
            let (pos, speed) = (self.servers[si].pos, self.servers[si].speed);
            let arr = self.walk_path(false, si, target, speed, dt_ms);
            let srv = &mut self.servers[si];
            srv.walking = !arr;
            if target.0 > pos.0 + 1.0 {
                srv.flip = false;
            } else if target.0 < pos.0 - 1.0 {
                srv.flip = true;
            }
            srv.target = target;
            arr
        };
        if arrived {
            self.servers[si].current = None;
            self.servers[si].cur_dest = None;
            self.on_task_arrive(app, si, dest);
            // FUN_004300f0: start next task unless hands full & queue empty
            if self.servers[si].current.is_none() {
                if self.servers[si].hands_full() && self.servers[si].queue.is_empty() {
                    // FUN_004300f0 carrying branch: dir code +0x108 = 4
                    // (default) + idle via slot16(0,1) (refresh handles it)
                    self.servers[si].dir_code = 4;
                } else if let Some(next) = self.servers[si].queue.pop_front() {
                    self.begin_task(app, false, si, next);
                }
            }
            if self.servers[si].current.is_none() {
                self.servers[si].idle_wait = true;
                self.servers[si].idle_timer = 0.0;
            }
        }
    }

    pub(super) fn on_task_arrive_quinn(&mut self, app: &mut App, dest: TaskDest) {
        self.spawn_checkmark(&dest);
        match dest {
            TaskDest::Guest(gi) => self.quinn_deliver_guest(app, gi),
            TaskDest::Alert(uid) => self.fix_alert(app, uid, None),
            TaskDest::Station(kind) => match kind {
                StationKind::ChampagneTable | StationKind::DrinkTable => self.champagne_arrive_quinn(app),
                StationKind::CoupleTable => {
                    self.mood_reset();
                }
                _ => {
                    self.quinn.queue.clear();
                }
            },
            TaskDest::Plate(_, _) => {
                self.quinn.queue.clear();
            }
        }
    }

    pub(super) fn on_task_arrive(&mut self, app: &mut App, si: usize, dest: TaskDest) {
        self.spawn_checkmark(&dest);
        match dest {
            TaskDest::Guest(gi) => {
                self.deliver_to_guest(app, si, gi);
                // FUN_0042d1c0: idle-home east of the guest's table
                if let Some(ti) = self.guests[gi].table {
                    let t = &self.tables[ti];
                    let ih = (t.def.x + 15.0 + t.w, t.def.y + 5.0);
                    self.servers[si].idle_home = ih;
                }
            }
            TaskDest::Alert(uid) => {
                // FUN_00450580 dest 1000-1003/2000: active server fixes it
                self.fix_alert(app, uid, Some(si));
            }
            TaskDest::Plate(course, _) => self.pickup_plate_specific(app, si, course),
            TaskDest::Station(kind) => match kind {
                StationKind::ChefTable => self.pickup_plate_table(app, si),
                // FUN_00448410 waitress branch: abort (FUN_0042db40 clears
                // the task queue); drink pickup is the wine table's job
                StationKind::DrinkTable => {
                    self.servers[si].queue.clear();
                }
                StationKind::WineTable => self.pickup_drink(app, si, true),
                StationKind::CoupleTable => self.gift_to_couple(app, si),
                StationKind::MusicTable => self.music_to_dj(app, si),
                StationKind::DishBin => self.dispose_items(app, si),
                StationKind::ChampagneTable => {
                    // waitress at champagne table: queue cancelled (original 448410 else)
                    self.servers[si].queue.clear();
                }
            },
        }
        let _ = si;
    }
}
