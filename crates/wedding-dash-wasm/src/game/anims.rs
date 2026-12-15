//! Sprite animation names for guests and servers by logical state.

use super::*;

impl Game {
    pub(super) fn char_anim(&self, app: &App, g: &Guest) -> String {
        self.char_anim_state(app, g, g.anim, true)
    }

    pub(super) fn char_anim_state(&self, app: &App, g: &Guest, state: i32, allow_special: bool) -> String {
        let t = g.guest_type.max(0) as usize;
        let imgs = app.data.basic.char_img.get(t);
        let pick = |i: usize| imgs.and_then(|v| v.get(i)).cloned().unwrap_or_default();
        if allow_special {
            // special tissue/coffee anims for aunt/uncle
            if g.desire == DESIRE_TISSUE && g.guest_type == 9 {
                return "images/character/char/aunt_cry".to_string();
            }
            if g.desire == DESIRE_COFFEE && g.guest_type == 8 {
                return "images/character/char/uncle_drunk".to_string();
            }
        }
        // charImg order: headicon, stand_normal, stand_angry, eat, dance,
        // happy, normal, angry
        match state {
            ANIM_STAND => pick(1),
            ANIM_STAND_ANGRY => pick(2),
            ANIM_EAT => pick(3),
            ANIM_DANCE => pick(4),
            ANIM_SEATED_ANGRY => pick(7),
            ANIM_SEATED_HAPPY => pick(5),
            ANIM_SEATED => pick(6),
            _ => pick(7),
        }
    }

    /// Logical anim (+0x110) -> sprite anim name. Waitress slot15/16
    /// (FUN_0042f7e0/FUN_0042f8b0): the animatable-map index (+0x1ac,
    /// FUN_0042f990) has the carried-item count ADDED for type != 1 when
    /// the logical anim is nonzero (Quinn never offsets). The sprite lists
    /// (FUN_0042c950 / Quinn ctor) are: 0 idle, 3/6/9/12 + carry =
    /// west/south/north/east{0,1,2}, 15 + carry = ambient variants.
    pub(super) fn server_anim(&self, srv: &Server) -> String {
        let carry = if srv.server_type == 1 { 0 } else { srv.carrying.iter().filter(|c| c.is_some()).count() };
        match srv.kind {
            ServerKind::QuinnKind => match srv.anim_logical {
                18 => "images/character/Quinn/quinn_fix".to_string(),
                19 => "images/character/Quinn/quinn_happy".to_string(),
                15 => "images/character/Quinn/quinn_amb0".to_string(),
                16 => "images/character/Quinn/quinn_amb1".to_string(),
                17 => "images/character/Quinn/quinn_amb2".to_string(),
                3 => "images/character/Quinn/quinn_west".to_string(),
                6 => "images/character/Quinn/quinn_south".to_string(),
                9 => "images/character/Quinn/quinn_north".to_string(),
                12 => "images/character/Quinn/quinn_east".to_string(),
                _ => "images/character/Quinn/quinn_idle".to_string(),
            },
            _ => {
                if srv.anim_logical == 15 {
                    // ambient variants by carried count (FUN_0042c950 lists)
                    return match srv.kind {
                        ServerKind::WaitressRed => match carry {
                            1 => "images/character/Red/waitress_red_1amb1".to_string(),
                            2 => "images/character/Red/waitress_red_2amb1".to_string(),
                            _ => "images/character/Red/waitress_red_amb1".to_string(),
                        },
                        ServerKind::WaitressBlue => match carry {
                            // FUN_0042c950 names these waitress_blue_ambient*
                            // but the pack only contains the amb1 variants.
                            1 => "images/character/Blue/waitress_blue_1amb1".to_string(),
                            2 => "images/character/Blue/waitress_blue_2amb1".to_string(),
                            _ => "images/character/Blue/waitress_blue_amb1".to_string(),
                        },
                        _ => match carry {
                            1 => "images/character/flo/flo_idle1".to_string(),
                            2 => "images/character/flo/flo_idle2".to_string(),
                            _ => "images/character/flo/flo_idle".to_string(),
                        },
                    };
                }
                let dir = match srv.anim_logical {
                    3 => Some("west"),
                    6 => Some("south"),
                    9 => Some("north"),
                    12 => Some("east"),
                    _ => None,
                };
                match dir {
                    Some(d) => format!("{}_{}{}", srv.tag, d, carry),
                    None => {
                        // idle with items carried: idle{carry} variants
                        // (arms holding plates, not hands-in-pockets idle)
                        if carry > 0 {
                            return format!("{}_idle{}", srv.tag, carry);
                        }
                        format!("{}_idle", srv.tag)
                    }
                }
            }
        }
    }
}
