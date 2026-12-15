//! Guest desire machinery (FUN_0042a570 / FUN_00429560 / push-pop).

use super::*;

impl Game {
    /// FUN_00429560: patience bonus, phase=-3, angry timer reset.
    pub fn guest_patience_bonus(&mut self, gi: usize) {
        let g = &mut self.guests[gi];
        g.angry_cd = 0.0;
        if g.phase != PHASE_DONE {
            g.patience = (g.patience + g.patience_bonus).min(g.patience_max);
            g.phase = PHASE_BETWEEN;
        }
    }
    /// FUN_004297d0: push current desire state (for special interruptions).
    pub fn guest_push(&mut self, gi: usize) {
        let g = &mut self.guests[gi];
        g.pushed = Some((g.desire, g.course_idx, PHASE_BETWEEN, g.wait_ms, g.anim));
        // original stores phase=-3 in the pushed slot (+0x254)
    }
    /// FUN_0042ad40: pop pushed desire state.
    pub fn guest_pop(&mut self, gi: usize) {
        if let Some((desire, course, phase, wait, anim)) = self.guests[gi].pushed.take() {
            let g = &mut self.guests[gi];
            g.desire = desire;
            g.course_idx = course;
            g.phase = phase;
            g.wait_ms = wait;
            g.anim = anim;
        }
    }
    /// FUN_00429810: set course index.
    pub fn guest_set_course(&mut self, gi: usize, v: i32) {
        self.guests[gi].course_idx = v;
    }
    /// FUN_00429ac0: set phase (17 => desire=16 match, courseIdx-- if >2).
    pub fn guest_set_phase(&mut self, gi: usize, p: i32) {
        let g = &mut self.guests[gi];
        g.phase = p;
        if p == PHASE_MATCH {
            if g.course_idx > 2 {
                g.course_idx -= 1;
            }
            g.desire = DESIRE_MATCH;
        } else if p == PHASE_MATCH_HELD && g.course_idx > 2 {
            g.course_idx -= 1;
        }
    }
    /// FUN_00429240: set desire (17/18 divert to phase; 10 => phase=-3).
    pub fn guest_set_desire(&mut self, gi: usize, d: i32) {
        let g = &mut self.guests[gi];
        if d == PHASE_MATCH_HELD {
            g.phase = PHASE_MATCH_HELD;
        } else if d == PHASE_MATCH {
            g.phase = PHASE_MATCH;
        } else {
            g.desire = d;
        }
        if g.desire == DESIRE_DANCE {
            g.phase = PHASE_BETWEEN;
        }
    }
    /// FUN_0042a570: advance to next desire from course index; returns desire.
    pub fn guest_advance_desire(&mut self, gi: usize) -> i32 {
        let g = &mut self.guests[gi];
        if g.phase == PHASE_MATCH_HELD {
            g.phase = PHASE_ACTIVE;
            return g.desire;
        }
        if g.course_idx < 5 {
            g.desire = g.course_idx;
        }
        let desire = g.desire;
        g.phase = PHASE_ACTIVE;
        if desire < DESIRE_CAKE {
            g.course_idx += 1;
        }
        if (0..10).contains(&desire) && g.course_idx >= 0 {
            let idx = g.course_idx.min(4) as usize;
            g.wait_ms = g.waits[idx];
        } else {
            g.wait_ms = 0.0;
        }
        desire
    }
    /// FUN_004298c0: patience penalty to last third boundary + refresh_desire_fx.
    pub fn guest_patience_penalty_third(&mut self, gi: usize) {
        let g = &mut self.guests[gi];
        if g.patience_max <= 0.0 {
            return;
        }
        let third = g.patience_max / 3.0;
        let mut cut = g.patience % third + 1.0;
        if g.patience >= g.patience_max {
            cut = third;
        }
        g.refresh_desire_fx = true;
        g.patience = (g.patience - cut).max(0.0);
    }
    /// FUN_00429910: angry anim flag.
    pub fn guest_mark_angry(&mut self, gi: usize) {
        let g = &mut self.guests[gi];
        g.anim = ANIM_SEATED_ANGRY; // vslot14(6,1) -> seated angry anim state via FUN_00429b10 path
    }
    /// FUN_0043f000(guestA, guestB): match evaluation of A's matchType vs B.type.
    pub fn match_eval(&self, a: usize, b: Option<usize>) -> i32 {
        let Some(b) = b else { return 0 };
        let mt = self.guests[a].match_type;
        let bt = self.guests[b].guest_type as i32;
        if mt == -1 || mt == bt {
            return 1;
        }
        if (20..100).contains(&mt) {
            return if mt - 20 != bt { 1 } else { -1 };
        }
        0
    }
    /// FUN_00448e30(game, table, chairIdx) -> guest at chair.
    pub fn guest_at_chair(&self, ti: usize, ci: i32) -> Option<usize> {
        if ci < 0 {
            return None;
        }
        self.guests.iter().find(|g| g.table == Some(ti) && g.chair == Some((ti, ci as usize))).map(|g| g.id)
    }
}
