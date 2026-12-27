//! Tutorial event dispatch and step actions.

use super::*;

/// Name of a guest type, taken from its help page entry ("<b>Name</b><br>…").
fn guest_name(app: &App, guest_type: i64) -> String {
    const HELP: [&str; 10] =
        ["allison", "betty", "chloe", "diane", "al", "bob", "chuck", "derek", "uncleernie", "auntethel"];
    let Some(who) = usize::try_from(guest_type).ok().and_then(|i| HELP.get(i)) else { return String::new() };
    let entry = app.t(&format!("help_guest_{who}"));
    entry.split("</b>").next().unwrap_or("").replace("<b>", "")
}

impl Game {
    pub fn tut_emit(&mut self, app: &mut App, cond: &str, code: i32) {
        // FUN_0041fb80 dispatcher (current step triggers only)
        let Some(tut) = &mut self.tut else { return };
        if tut.done {
            return;
        }
        let current = tut.current.clone();
        let Some(step) = tut.steps.get(&current) else { return };
        let next = step
            .triggers
            .iter()
            .find(|tr| tr.condition == cond && tutorial_match(&tr.condition, &tr.parameter, cond, code))
            .map(|tr| tr.next.clone());
        if let Some(next) = next {
            self.tut_enter(app, &next);
        }
    }
    pub fn tut_enter(&mut self, app: &mut App, name: &str) {
        // FUN_0041f890: execute step action calls
        let step = match &mut self.tut {
            Some(t) => {
                t.current = name.to_string();
                match t.steps.get(name) {
                    Some(s) => s.clone(),
                    None => {
                        t.done = true;
                        return;
                    }
                }
            }
            None => return,
        };
        if let Some(t) = &mut self.tut {
            t.textbox = None;
            t.arrow = None;
        }
        for call in &step.action_calls {
            self.apply_tut_call(app, call);
        }
        if step.triggers.is_empty()
            && let Some(t) = &mut self.tut
        {
            t.done = true;
        }
    }
    pub(super) fn apply_tut_call(&mut self, app: &mut App, call: &TutCall) {
        let a = &call.args;
        let num = |i: usize| a.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let s = |i: usize| a.get(i).and_then(|v| v.as_str()).unwrap_or("").to_string();
        // %1% / %2%: who asks to change seats, and to sit with whom
        let names = self.reseat_asker.map(|gi| {
            let g = &self.guests[gi];
            [guest_name(app, g.guest_type), guest_name(app, i64::from(g.match_type))]
        });
        let Some(tut) = &mut self.tut else { return };
        match call.name.as_str() {
            "PauseCook" => tut.pause_cook = true,
            "UnpauseCook" => tut.pause_cook = false,
            "PauseWaitress" => tut.pause_waitress = true,
            "UnpauseWaitress" => tut.pause_waitress = false,
            "PauseDishBin" => tut.pause_dishbin = true,
            "UnpauseDishBin" => tut.pause_dishbin = false,
            "PauseSeating" => tut.pause_seating = true,
            "UnpauseSeating" => tut.pause_seating = false,
            "PauseSeatingAfterDelay" => {
                tut.seating_delay_pending = true;
                tut.seating_delay_ms = num(0);
            }
            "PauseRequests" => tut.pause_requests = true,
            "UnpauseRequests" => tut.pause_requests = false,
            "PauseServerPickup" => tut.pause_server_pickup = true,
            "ServerCanPickUpAnything" => tut.restrict_pickup = -1,
            "RestrictServerPickUpToGiftsOnly" => {
                tut.pause_server_pickup = false;
                tut.restrict_pickup = ITEM_GIFT;
            }
            "RestrictServerPickUpToAppetizersOnly" => {
                tut.pause_server_pickup = false;
                tut.restrict_pickup = ITEM_APPETIZER;
            }
            "RestrictServerPickUpToDinnersOnly" => {
                tut.pause_server_pickup = false;
                tut.restrict_pickup = ITEM_DINNER;
            }
            "RestrictServerPickUpToCakeOnly" => {
                tut.pause_server_pickup = false;
                tut.restrict_pickup = ITEM_CAKE;
            }
            "RestrictSeatingToSpecificChairNumber" => tut.restrict_chair = num(0) as i32,
            "TurnOffRestrictedSeating" => tut.restrict_chair = -1,
            "TextBox" => {
                // FUN_0041e6c0: show + tutorial_window.ogg (tut+100)
                let dur = num(3);
                let text = match &names {
                    Some([who, with]) => app.t_args(&s(2), &[who, with]),
                    None => app.t(&s(2)),
                };
                tut.textbox = Some((num(0), num(1), text, 0.0, dur));
                app.sfx("audio/sfx/tutorial_window.ogg");
            }
            "HideTextBox" => tut.textbox = None,
            "PlaceArrow" => tut.arrow = Some((num(0), num(1))),
            "PlaceArrowEntity" => {
                // FUN_0041fda0: arrow at entity bounds (pointleft 106x60
                // placed left of the entity sprite bounds)
                let (gx, gy) = self.guests.first().map(|g| (g.pos.0 - 130.0, g.pos.1 - 60.0)).unwrap_or((290.0, 240.0));
                tut.arrow = Some((gx, gy));
            }
            "HideArrows" => tut.arrow = None,
            "StartBridesMaids" => {
                self.bridesmaids_elapsed = self.bridesmaids_delay;
                self.bridesmaids_chance = 100.0;
            }
            _ => {}
        }
    }
    pub fn tut_pickup_allowed(&self, item_type: i32) -> bool {
        match &self.tut {
            Some(t) => t.pickup_allowed(item_type),
            None => true,
        }
    }
    pub fn tut_pause_cook(&self) -> bool {
        self.tut.as_ref().map(|t| t.pause_cook).unwrap_or(false)
    }
    pub fn tut_pause_waitress(&self) -> bool {
        self.tut.as_ref().map(|t| t.pause_waitress).unwrap_or(false)
    }
    pub fn tut_pause_dishbin(&self) -> bool {
        self.tut.as_ref().map(|t| t.pause_dishbin).unwrap_or(false)
    }
}
