//! Full game-state dump (JSON) for the cheatmode debug slot and the
//! playtest bot (`bot_api::wd_state`, `tools/bot/brain.js`). Keys are part
//! of the bot's contract: rename them in both places.

use super::*;
use serde_json::{Value, json};

/// Same rounding as the former `format!("{:.0}")` dump (ties to even), so
/// bot runs stay reproducible across the rewrite.
fn r(v: f64) -> i64 {
    v.round_ties_even() as i64
}

fn carry_name(c: Option<CarryKind>) -> Value {
    match c {
        Some(CarryKind::Appetizer) => "app".into(),
        Some(CarryKind::Dinner) => "din".into(),
        Some(CarryKind::Cake) => "cake".into(),
        Some(CarryKind::Gift) => "gift".into(),
        Some(CarryKind::MusicSheet) => "sheet".into(),
        Some(CarryKind::Drink) => "drink".into(),
        None => Value::Null,
    }
}

impl Game {
    /// Cheatmode-gated state dump for automated playthrough testing
    /// (written to localStorage by lib.rs, read by the bot API).
    pub fn debug_json(&self, app: &App) -> String {
        let guests: Vec<Value> = self
            .guests
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let anim = self.char_anim(app, g);
                let (bx1, by1, bx2, by2) = self.guest_bounds(app, i);
                let (hw, hh, hrx, hry) = Self::frame_dims_at(app, &anim, app.time_ms, 0.0);
                let (hx1, hy1) = (g.pos.0 - hrx, g.pos.1 - hry);
                json!({
                    "id": i, "x": g.pos.0 as i64, "y": g.pos.1 as i64,
                    "desire": g.desire, "phase": g.phase, "anim": g.anim, "course": g.course_idx,
                    "table": g.table.map(|t| t as i64).unwrap_or(-1),
                    "chair": g.chair.map(|c| c.1 as i64).unwrap_or(-1),
                    "type": g.guest_type, "match": g.match_type,
                    "pat": r(g.patience), "patmax": r(g.patience_max),
                    "click": [g.pos.0 as i64, (g.pos.1 - 40.0) as i64],
                    "b": [r(bx1), r(by1), r(bx2), r(by2)],
                    "hb": [r(hx1), r(hy1), r(hx1 + hw), r(hy1 + hh)],
                    "an": anim,
                    "vis": g.visible as i32, "spn": g.spawned as i32,
                })
            })
            .collect();
        let server = |srv: &Server| {
            json!({
                "carry": [carry_name(srv.carrying[0]), carry_name(srv.carrying[1])],
                "q": srv.queue.len(),
                "busy": srv.current.is_some() || srv.work_until > self.time_ms,
                "x": srv.pos.0 as i64, "y": srv.pos.1 as i64,
            })
        };
        let servers: Vec<Value> = self.servers.iter().chain(std::iter::once(&self.quinn)).map(server).collect();
        let alerts: Vec<Value> = self
            .alerts
            .iter()
            .map(|a| {
                // tissue/coffee: Quinn is called by clicking the guest
                let (cx, cy) = match a.guest {
                    Some(gi) => (self.guests[gi].pos.0, self.guests[gi].pos.1 - 40.0),
                    None if a.category == ALERT_DYNAMIC => a.pos,
                    None => (a.pos.0 + 45.0, a.pos.1 + 45.0),
                };
                json!({ "cat": a.category, "active": a.active as i32, "click": [r(cx), r(cy)] })
            })
            .collect();
        let slots: Vec<Value> = Self::slot_centers(self.chef_table_tier)
            .iter()
            .map(|(c, (cx, cy))| json!({ "c": c, "x": r(518.0 + cx), "y": r(30.0 + cy - 20.0) }))
            .collect();
        let mut chairs = Vec::new();
        for (ti, t) in self.tables.iter().enumerate() {
            for ci in 0..t.occupied.len() {
                let (ax, ay) = t.guest_anchor(ci);
                // drop point: centre of the chair_at() hit rect
                let cp = t.chair_pos(ci);
                chairs.push(json!({
                    "ti": ti, "ci": ci, "ax": r(ax), "ay": r(ay),
                    "dx": r(cp.0 + 17.0), "dy": r(cp.1 + 30.0),
                    "tid": t.def.table_id,
                    "occ": t.occupied[ci].map(|g| g as i64).unwrap_or(-1),
                }));
            }
        }
        let textbox = self
            .textbox_click
            .or(if self.note_bubble_open { Some((325.0, 500.0)) } else { None })
            .map(|(x, y)| json!([r(x), r(y)]));
        let tut = self.tut.as_ref().map(|t| {
            json!({
                "cur": t.current,
                "rp": t.restrict_pickup, "rc": t.restrict_chair,
                "pause_pickup": t.pause_server_pickup as i32,
                "pause_seating": t.pause_seating as i32,
                "done": t.done as i32,
            })
        });
        let wine = (self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5).then(|| json!([758, 295]));
        let cannon = self.hint_enabled.then(|| json!([162, 515]));
        json!({
            "time": self.time_ms as i64,
            "score": self.score,
            "state": self.state as i32,
            "chain": self.chain_count,
            "chain_kind": self.chain_kind.unwrap_or(-1),
            "mood_boosts": self.mood_boosts,
            "hint_ready": self.hint_timer > 59999.0,
            "paused": self.overlay.is_some(),
            "active": self.active_server,
            "quinn_sel": self.quinn_selected as i32,
            // Endless: goals reached and not yet spent on an upgrade, picks
            // taken, upgrade dialog open
            "arcade": {
                "goals": self.arcade_level_counter,
                "taken": self.arcade_upgrades_taken,
                "shop": matches!(self.overlay, Some(Overlay::Shop { .. })),
            },
            "guests": guests,
            "servers": servers,
            "alerts": alerts,
            "slots": slots,
            "chairs": chairs,
            "ready": self.chef_ready,
            "textbox": textbox,
            "tut": tut,
            "stations": {
                "wine": wine, "dj": [745, 552], "couple": [340, 150],
                "dishbin": [769, 396], "champagne": [50, 470], "cannon": cannon,
            },
        })
        .to_string()
    }

    /// Force a level overlay for screenshots (bot API `wd_goto`).
    pub fn debug_overlay(&mut self, app: &mut App, name: &str) -> bool {
        match name {
            "pause" => {
                if self.state != LevelState::Paused {
                    self.toggle_pause(app);
                }
            }
            "expert" => {
                self.score = self.score.max(self.high_score());
                self.state = LevelState::Win;
                self.end_saved = true;
            }
            "win" | "lose" => {
                self.state = if name == "win" { LevelState::Win } else { LevelState::Lose };
                self.end_saved = true; // a forced end must not touch the save
            }
            "arcadeshop" => self.overlay = Some(Overlay::Shop { from_pause: false }),
            _ => return false,
        }
        true
    }
}
