//! Wedding Dash gameplay simulation — faithful port of `TGameLevel`,
//! `TWeddingGuest`, `TWeddingWaitress` and friends from `Wedding Dash.exe`,
//! reverse-engineered with Ghidra (see `tools/ghidra/NOTES.md` and
//! `tools/ghidra/decompiled/` for the annotated field map).
//!
//! The simulation mirrors the original C++ structure function-by-function:
//!   FUN_0045cf30  state dispatcher (2 playing, 3 win, 4 lose, 5 celebration,
//!                 6 intro, 13 pause, 17 selection-wait)
//!   FUN_0045ca90  main tick (state 2)
//!   FUN_00458540  guests update      FUN_00453010 waitress/Quinn update
//!   FUN_0042aeb0  guest update       FUN_00446a40 deliver/pickup at guest
//!   FUN_004539d0  seat guest         FUN_0044a630 reseat evaluation
//!   FUN_004526c0  match-the-couple   FUN_00446490 send guest to dance
//!   FUN_0041fb80  tutorial dispatcher + FUN_0041d930 matcher
//!   FUN_0044b360  mouse-down (slot11) FUN_0043ef70 mouse-up (slot13)
//!   FUN_0044ae30  mouse-move (slot14) FUN_00458070 item-click dispatch (slot24)
//!   FUN_00414910  Quinn-alert registry tick (-$50 / 8s per active alert)

use crate::data::{GuestDef, LevelDef, TutCall};
use crate::state::{App, Screen};
use crate::ui::*;
use std::collections::{BTreeMap, VecDeque};
use web_sys::CanvasRenderingContext2d;

mod anims;
mod arcade;
mod debug;
mod delivery;
mod desires;
mod dialogs;
mod draw;
mod draw_fx;
mod guest_update;
mod hud;
mod input;
mod seating;
mod servers;
mod setup;
mod tick;
mod tutorial;

// Emotion/desire/phase codes (guest +0x21c / +0x224 in the original)
pub const DESIRE_SIT: i32 = 0;
pub const DESIRE_GIFT: i32 = 1;
pub const DESIRE_APPETIZER: i32 = 2;
pub const DESIRE_DINNER: i32 = 3;
pub const DESIRE_CAKE: i32 = 4;
pub const DESIRE_MUSIC: i32 = 5;
pub const DESIRE_DRINK: i32 = 6;
pub const DESIRE_RESEAT: i32 = 7;
pub const DESIRE_TISSUE: i32 = 8;
pub const DESIRE_COFFEE: i32 = 9;
pub const DESIRE_DANCE: i32 = 10;
pub const DESIRE_POSTCAKE: i32 = 13;
pub const DESIRE_MATCH: i32 = 16;

pub const PHASE_BETWEEN: i32 = -3;
pub const PHASE_ACTIVE: i32 = -2;
pub const PHASE_DONE: i32 = 11;
/// last request delivered: waits (dance_timer) before heading to dance
pub const PHASE_LAST_SERVED: i32 = 12;
/// match-game phases: entering 17 sets DESIRE_MATCH, 18 freezes the guest
/// (no requests, no deliveries). Unreachable: every level disables the
/// match game (matchGameDelay 9999000).
pub const PHASE_MATCH: i32 = 17;
pub const PHASE_MATCH_HELD: i32 = 18;
/// desire before the gift request (seated, waiting waitBeforeGift)
pub const DESIRE_PREGIFT: i32 = -1;

// guest_update() results other than a newly activated desire (FUN_0042aeb0)
pub const UPD_NONE: i32 = -3;
pub const UPD_ANGRY: i32 = 14;
pub const UPD_SPECIAL_EXPIRED: i32 = 15;

// Guest anim states (+0xa0), mapped to sprites by char_anim_state()
pub const ANIM_STAND: i32 = 0;
pub const ANIM_STAND_ANGRY: i32 = 1;
pub const ANIM_EAT: i32 = 2;
pub const ANIM_DANCE: i32 = 3;
pub const ANIM_SEATED_ANGRY: i32 = 4;
pub const ANIM_SEATED_HAPPY: i32 = 5;
pub const ANIM_SEATED: i32 = 6;
/// tissue/coffee special (aunt crying, uncle drunk)
pub const ANIM_SPECIAL: i32 = 7;

// Item types (TRequestItem +0xbc)
pub const ITEM_APPETIZER: i32 = 1;
pub const ITEM_DINNER: i32 = 2;
pub const ITEM_CAKE: i32 = 3;
pub const ITEM_GIFT: i32 = 4;
pub const ITEM_MUSIC: i32 = 6;
pub const ITEM_DRINK: i32 = 7;

// Quinn alert categories (registry item +0)
pub const ALERT_BRIDESMAIDS: i32 = 1000;
pub const ALERT_DOG: i32 = 1001;
pub const ALERT_CAKE_TIP: i32 = 1002;
pub const ALERT_SPEAKER: i32 = 1003; // also bridezilla spawn alert
pub const ALERT_BRIDEZILLA_MOOD: i32 = 1004;
pub const ALERT_TISSUE: i32 = 1005;
pub const ALERT_COFFEE: i32 = 1006;
pub const ALERT_DYNAMIC: i32 = 2000; // Lua quinnEvents (chef fire / bees)

// GameLevel states (+0x968)
/// TGameLevel state (+0xa48 in the original; discriminants are the
/// original values, kept for the debug dump and the notes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum LevelState {
    Playing = 2,
    Win = 3,
    Lose = 4,
    Celebrate = 5,
    Paused = 13,
}

/// Station layout from the level constructor (FUN_00458ed0 `FUN_00401030`
/// setPos calls; anchor semantics from FUN_00461ce0/FUN_00461e70:
/// 0=top-left, 1=top-right, 2=bottom-left, 3=bottom-right, 4=mid-left,
/// 5=mid-right, 6=top-center, 7=bottom-center, 8=center; -1=stored anchor
/// (default 0 for TWeddingSprite/TWeddingAnimSprite, ctor +0x90=0)).
/// Head table (TScoreTable +0xa5c): setPos(340,180,anchor7) ->
/// top-left (340-103, 180-123) = (237,57), image 206x124.
pub const HEADTABLE_RECT: (f64, f64, f64, f64) = (237.0, 57.0, 206.0, 124.0);
/// Bride/groom children of TScoreTable: SetPos(90,53,-1) / (126,53,-1)
/// relative to headtable origin (FUN_004381a0/FUN_004384c0).
pub const COUPLE_BRIDE_POS: (f64, f64) = (327.0, 110.0);
pub const COUPLE_GROOM_POS: (f64, f64) = (363.0, 110.0);
/// Serving table (+0xa6c): setPos(800-width,30,-1), width 282.
pub const SERVING: (f64, f64) = (518.0, 30.0);
/// Chef sprite (+0xb1c): setPos(705,125,-1).
pub const CHEF_POS: (f64, f64) = (705.0, 125.0);
/// Cake display table (TCakeTable +0xb64) sprite top-left. The cake
/// child sprite's reg point sits at table+(45,46): cake centered on
/// the tabletop between head table and counter.
pub const CAKE_TABLE: (f64, f64) = (439.0, 95.0);
/// Wine table (+0xa84, only if useWineTable): setPos(800-84,250,-1).
pub const WINE_TABLE: (f64, f64) = (716.0, 250.0);
/// Drink/champagne station (+0xad0, single object): sprite is QuinnsTable
/// at (8,412) when numMoodBoosts<1, else champagnetable at (8,437).
/// Rects are (x,y,w,h).
pub const QUINN_TABLE_RECT: (f64, f64, f64, f64) = (8.0, 412.0, 84.0, 116.0);
pub const CHAMPAGNE_TABLE_RECT: (f64, f64, f64, f64) = (8.0, 437.0, 86.0, 70.0);
/// Dish bin (+0xa7c): setPos(788-width,350,-1), width 50.
pub const DISHBIN: (f64, f64) = (738.0, 350.0);
/// Music table (+0xa64): setPos(814,603,anchor3) -> top-left
/// (814-139, 603-103) = (675,500), image 140x104.
pub const MUSIC_TABLE_RECT: (f64, f64, f64, f64) = (675.0, 500.0, 140.0, 104.0);
/// DJ/band sprite (+0xb24): setPos(805,605,-1).
pub const DJ_POS: (f64, f64) = (805.0, 605.0);
/// Speaker idle sprite (+0xb2c): setPos(780,490,-1).
pub const SPEAKER_POS: (f64, f64) = (780.0, 490.0);
/// Speaker wire sprite (+0xb34): hidden at setPos(900,600,-1); on speaker
/// alert FUN_00446490 sets it to (633,538).
pub const SPEAKER_WIRE_POS: (f64, f64) = (633.0, 538.0);
/// Menu panel (+0xa98): setPos(700,10,-1), menu.png 99x130; three item
/// icons at relative (0,30),(35,26),(70,22) (FUN_00435090 loop).
pub const MENU_POS: (f64, f64) = (700.0, 10.0);
/// Dance floor anchor (+0xaf4): setPos(600,365,-1); spot bases in
/// FUN_00446490: first dancer (fx-10+rand%6+col*40, fy+130+row*40),
/// partner (fx-15+col*40, fy+80+row*40).
pub const DANCE_FLOOR: (f64, f64) = (600.0, 365.0);
/// Queue slots (game +0x1524, 14 groups x 4): FUN_0043f0f0 —
/// x = 32 + idx*40, y = group<11 ? -500 : group*78 - 612 (visible groups
/// 11..13 at y = 246, 324, 402). Assignment (FUN_00440ec0) fills linearly
/// from the LAST slot backwards: first guest gets (13,3), then (13,2)...
pub fn queue_slot_pos(slot: usize) -> (f64, f64) {
    let group = (slot / 4) as f64;
    let idx = (slot % 4) as f64;
    let y = if group < 11.0 { -500.0 } else { group * 78.0 - 612.0 };
    (32.0 + idx * 40.0, y)
}

// Guest (TWeddingGuest)
#[derive(Clone)]
pub struct Guest {
    pub id: usize,
    pub def: GuestDef,
    pub guest_type: i64,        // +0x22c Lua "type"
    pub match_type: i32,        // +0x228 transformed (see creation)
    pub desire: i32,            // +0x21c
    pub phase: i32,             // +0x224
    pub course_idx: i32,        // +0x220
    pub wait_ms: f64,           // +0x230
    pub waits: [f64; 5],        // +0x238 waitBeforeSit/Gift/Appetizer/Dinner/Cake
    pub patience: f64,          // +0x10c
    pub patience_max: f64,      // +0x110
    pub special_threshold: f64, // +0x134
    pub patience_bonus: f64,    // +0x138 (level patienceBonusTime)
    pub patience_penalty: f64,  // +0x13c (level patiencePenaltyTime)
    pub coffee_time: f64,       // +0x140
    pub tissue_time: f64,       // +0x144
    pub music_time: f64,        // +0x148
    pub drink_time: f64,        // +0x14c
    pub match_time: f64,        // +0x150
    pub pct_drink: f64,         // +0x11c
    pub pct_music: f64,         // +0x120
    pub pct_resit: f64,         // +0x124
    pub pct_coffee: f64,        // +0x128
    pub pct_tissue: f64,        // +0x12c
    pub gift_wait: f64,         // +0x218 (pre-gift timer / reseat 5000)
    pub dance_timer: f64,       // +0x154 post-cake wait before dancing, then dance length
    pub table: Option<usize>,
    pub chair: Option<(usize, usize)>,
    pub match_icon: Option<String>,
    pub orig_table: Option<usize>,    // +0x160
    pub orig_chair: i32,              // +0x118
    pub dance_partner: Option<usize>, // +0x164
    pub dance_spot: Option<usize>,
    pub pos: (f64, f64),
    pub saved_pos: (f64, f64),                     // +0xc0/+0xc4
    pub anim: i32, // +0xa0 (0 stand,1 stand_angry,2 eat,3 dance,4 seated_angry,5 seated_happy,6 seated,7 special)
    pub prev_stage: i32, // +0x1e4
    pub prev_anim: i32, // +0x1e8
    pub highlight: bool, // +0x214
    pub angry_cd: f64, // +0x274
    pub pushed: Option<(i32, i32, i32, f64, i32)>, // +0x24c..+0x25c stack
    pub reseat_scheduled: bool, // +0x158 a level-scheduled reseat fires at the next course
    pub reseat_pending: bool, // +0x159 next update switches the guest to DESIRE_RESEAT
    pub reseat_blocked: bool, // +0x15a reseat-special done; only reset by the match game, which every level disables
    pub dance_fx_shown: bool, // +0x260 hearts burst shown before going to dance
    pub refresh_desire_fx: bool, // +0x268 replay the desire effect on the next patience tick
    pub special_uid: i32, // +0x264 registry uid (-1 none)
    pub food_images: [String; 9], // +0xd4.. bubble icon strings (planning variants)
    pub eat_until: f64,
    pub visible: bool, // +0x10 byte (SetVisible)
    pub spawned: bool, // SIT activated (450580 code 0)
    pub queue_slot: Option<usize>,
    pub delivered_flags: [bool; 10], // bytes at +0xc8+itemType (FUN_00429380)
    pub anim_off: f64,
    pub anim_jitter: i32,
    pub last_anim_name: String,
    pub seated_once: bool,
}

impl Guest {
    pub fn patience_stage(&self) -> i32 {
        // FUN_00429650: stage by patience thirds
        if self.patience_max <= 0.0 {
            return 0;
        }
        let third = self.patience_max / 3.0;
        if self.patience > 2.0 * third {
            0
        } else if self.patience > third {
            1
        } else {
            2
        }
    }

    /// FUN_00429790: seated-range anim check (anim in {2,4,5,6,7}).
    pub fn anim_seated_range(&self) -> bool {
        matches!(self.anim, ANIM_EAT | ANIM_SEATED_ANGRY | ANIM_SEATED_HAPPY | ANIM_SEATED | ANIM_SPECIAL)
    }
}

pub fn transform_match_type(raw: i64, tables: &[crate::data::TableDef]) -> (i32, Option<String>) {
    // FUN_00457070 lines 295-345. Returns (stored +0x228, icon string path
    // suffix descriptor handled by caller via match_icon field instead).
    let raw = raw as i32;
    let (mt2, bvar2) = if (20..100).contains(&raw) {
        (raw - 20, true)
    } else if raw > 149 {
        (raw - 50, true)
    } else {
        (raw, false)
    };
    let _ = bvar2;
    if mt2 >= 100 {
        let idx = (mt2 - 100) as usize;
        if let Some(t) = tables.get(idx) {
            let stored = t.table_id as i32 + if bvar2 { 150 } else { 100 };
            return (stored, Some(t.mark_image.clone()));
        }
        (raw, None)
    } else {
        (raw, None)
    }
}

// Items carried by servers (TRequestItem, type at +0xbc)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarryKind {
    Appetizer,
    Dinner,
    Cake,
    Gift,
    MusicSheet,
    Drink,
}
impl CarryKind {
    pub fn item_type(&self) -> i32 {
        match self {
            CarryKind::Appetizer => ITEM_APPETIZER,
            CarryKind::Dinner => ITEM_DINNER,
            CarryKind::Cake => ITEM_CAKE,
            CarryKind::Gift => ITEM_GIFT,
            CarryKind::MusicSheet => ITEM_MUSIC,
            CarryKind::Drink => ITEM_DRINK,
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            CarryKind::Gift => "images/food/item_gift.png",
            CarryKind::Appetizer => "images/food/item_appetizer.png",
            CarryKind::Dinner => "images/food/item_dinner.png",
            CarryKind::Cake => "images/food/item_cake.png",
            CarryKind::Drink => "images/food/item_drink.png",
            CarryKind::MusicSheet => "images/food/item_list.png",
        }
    }
    /// FUN_0043e2b0(itemType, desire) == 1
    pub fn matches_desire(&self, desire: i32) -> bool {
        let it = self.item_type();
        match desire {
            DESIRE_APPETIZER => it == ITEM_APPETIZER,
            DESIRE_DINNER => it == ITEM_DINNER,
            DESIRE_CAKE => it == ITEM_CAKE,
            DESIRE_DRINK => it == ITEM_DRINK,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TaskDest {
    Station(StationKind),
    Guest(usize),
    Alert(i32),               // registry uid (Quinn fix tasks)
    Plate(usize, (f64, f64)), // course + slot center (rel. serving origin)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// DrinkTable mirrors the original's station id 1305 (Quinn's table); the
// port never targets it but the arrive/abort branches are kept for parity.
#[allow(dead_code)]
pub enum StationKind {
    ChefTable,
    DrinkTable,
    WineTable,
    CoupleTable,
    ChampagneTable,
    MusicTable,
    DishBin,
}
impl StationKind {
    /// Destination point per FUN_004300f0 station-branch switch on the
    /// item id (+0x94), from the item sprite rect (x1,y1,x2,y2):
    /// 1301/1303 (ChefTable handled as 1304 below): (centerX, bottom+5)
    /// 1302 DJ: (centerX, bottom+10-itemH/2)
    /// 1304 serving/plate: (x1+serverW/2, bottom+serverH/2)
    /// 1305 default (wine, QuinnsTable drink): (centerX, bottom)
    /// 1306 champagne glass: (centerX, bottom+5+itemH/4)
    /// 1307/1308 dishbin: (x1+5, bottom+5)
    pub fn arrive_point(&self, game: &Game, srv_w: i32, srv_h: i32) -> (f64, f64) {
        let center = |x1: f64, w: f64| x1 + (w as i32 / 2) as f64;
        match self {
            // 1304: serving table rect (518,30,282x200)
            StationKind::ChefTable => (518.0 + (srv_w / 2) as f64, 230.0 + (srv_h / 2) as f64),
            // 1305 default: QuinnsTable rect (8,412,84x116) -> (centerX, bottom)
            StationKind::DrinkTable => (center(8.0, 84.0), 412.0 + 116.0),
            // 1306: first champagne glass rect (28,407,20x50)
            StationKind::ChampagneTable => (center(28.0, 20.0), 457.0 + 5.0 + (50 / 4) as f64),
            // 1308: wine table rect (716,250,84x90) -> (x1+5, bottom+5)
            StationKind::WineTable => (WINE_TABLE.0 + 5.0, WINE_TABLE.1 + 90.0 + 5.0),
            // 1303: headtable rect (237,57,206x124) -> (centerX, bottom+5)
            StationKind::CoupleTable => {
                (center(HEADTABLE_RECT.0, HEADTABLE_RECT.2), HEADTABLE_RECT.1 + HEADTABLE_RECT.3 + 5.0)
            }
            // 1302 DJ: handled in task_target (needs App for the band tier);
            // unreachable through arrive_point.
            StationKind::MusicTable => {
                let _ = game;
                (748.0, 551.0)
            }
            // 1307/1308: dishbin rect (738,350,50x85) -> (x1+5, bottom+5)
            StationKind::DishBin => (DISHBIN.0 + 5.0, DISHBIN.1 + 85.0 + 5.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServerKind {
    WaitressRed,
    WaitressBlue,
    Flo,
    QuinnKind,
}

// color/anim/active_tasks_for_guest mirror original object fields (+offsets)
#[allow(dead_code)]
pub struct Server {
    pub kind: ServerKind,
    pub server_type: i32, // +0x100: 0 waitress, 1 Quinn
    pub tag: String,
    pub color: char,
    pub pos: (f64, f64),
    pub home: (f64, f64),
    pub speed: f64, // +0xf0 px/s
    pub queue: VecDeque<TaskDest>,
    pub current: Option<TaskDest>,
    pub carrying: [Option<CarryKind>; 2], // +0xc0 / +0xc8 slots
    pub target: (f64, f64),
    pub walking: bool,
    pub flip: bool,
    pub anim: i32,             // +0x108
    pub just_fixed: bool,      // byte +0x10c
    pub idle_wait: bool,       // byte +0x1cc
    pub idle_timer: f64,       // +0x1c0
    pub idle_home: (f64, f64), // +0x1c4/+0x1c8
    pub work_until: f64,       // Quinn fix timer (waitress update work)
    pub work_alert: Option<i32>,
    pub active_tasks_for_guest: i32, // not used (guest+0x200 counter instead)
    pub path: Vec<(f64, f64)>,       // FUN_00430440 waypoint deque
    pub path_target: (f64, f64),
    pub cur_dest: Option<(f64, f64)>, // dest point frozen at dequeue (FUN_004300f0)
    /// guest position when cur_dest was computed for a guest task: if the
    /// guest is moved (reseated) meanwhile, the point is recomputed
    pub cur_guest_pos: Option<(f64, f64)>,
    // FUN_0042fcb0 anim state: +0x110 logical anim, +0x108 direction code
    // (0 west, 1 south, 2 north, 3 east, 4 default), +0x1d0 ambient timer.
    pub anim_logical: i32, // base logical anim (0,3,6,9,12,15,18,19)
    pub dir_code: i32,     // +0x108 (init 4)
    pub amb_timer: f64,    // +0x1d0
    pub amb_playing: bool, // ambient anim (15) currently triggered
    pub anim_t0: f64,      // time current logical anim was set
    // sprite slot13 (FUN_00462f30, byte+0x98=1) loops; slot14
    // (FUN_00462f60, byte+0x98=0) plays once then holds the last frame
    // (FUN_00462040 "finished" = !FUN_0045e0d0-subtree-playing).
    pub anim_loop: bool,
    pub anim_jitter: i32, // DoAnim delay jitter (FUN_00462790 global cycle)
}

impl Server {
    pub fn hands_full(&self) -> bool {
        self.carrying[0].is_some() && self.carrying[1].is_some()
    }

    pub fn take(&mut self, k: CarryKind) -> bool {
        for i in 0..2 {
            if self.carrying[i] == Some(k) {
                self.carrying[i] = None;
                return true;
            }
        }
        false
    }
    pub fn add_item(&mut self, k: CarryKind) -> bool {
        for i in 0..2 {
            if self.carrying[i].is_none() {
                self.carrying[i] = Some(k);
                return true;
            }
        }
        false
    }
}

// Tables (TWeddingTable + chairs TWeddingChair)
pub struct TableState {
    pub def: crate::data::TableDef,
    pub occupied: Vec<Option<usize>>,
    pub w: f64,
    pub h: f64,
    pub coffee_count: i32, // +0xd0
    pub tissue_count: i32, // +0xd4
}
impl TableState {
    /// FUN_0043cc00: spacing = (width - 22) / numChairs - 1 (int division).
    pub fn spacing(&self) -> f64 {
        let n = self.def.num_chairs.max(1);
        (((self.w as i64 - 22) / n) - 1).max(0) as f64
    }
    /// Chair anchor (guest feet) — FUN_0043ca40: chair i SetPos
    /// (22 + i*spacing, 4.0) with stored anchor 2 (bottom-left, chair
    /// sprite 35x30) => sprite origin rel. table (22+i*sp, 4-29=-25).
    /// Seated guest pos = chair sprite pos (FUN_004539d0 via FUN_0043bc40).
    pub fn chair_pos(&self, idx: usize) -> (f64, f64) {
        let cx = self.def.x + 22.0 + idx as f64 * self.spacing();
        (cx, self.def.y - 25.0)
    }
    /// Seated guest anchor (FUN_00457cb0 disasm): X = chair bounds
    /// center ((x2-x1)/2 + x1, chair 35 wide -> +17); Y = boundsY1 +
    /// chairH/2 + 9. Chair bounds are world (FUN_0043b4d0): chair sprite
    /// anchor BL at rel (22+i*sp, 4) => bounds (cx, def.y-25, +35, +30),
    /// Y = (def.y-25) + 15 + 9 = def.y-1. (The y2 reading put the seated
    /// frame's head BELOW the chair back, sunk into the table.)
    pub fn guest_anchor(&self, idx: usize) -> (f64, f64) {
        let (cx, _cy) = self.chair_pos(idx);
        (cx + 17.0, self.def.y - 1.0)
    }

    /// FUN_0043b570: count of adjacent EMPTY chairs (in range).
    pub fn empty_neighbors(&self, idx: i32) -> i32 {
        let n = self.def.num_chairs;
        let mut c = 0;
        for cand in [idx - 1, idx + 1] {
            if cand >= 0 && (cand as i64) < n && self.occupied[cand as usize].is_none() {
                c += 1;
            }
        }
        c
    }
    /// FUN_0043b5c0: 1 at either end chair, else 2.
    pub fn edge_count(&self, idx: usize) -> i32 {
        if idx == 0 || idx as i32 == self.def.num_chairs as i32 - 1 { 1 } else { 2 }
    }
}

// Quinn alert registry (game +0x148c, FUN_00415da0/FUN_00414910/...)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlertKind {
    Bridesmaids,
    Dog,
    CakeTip,
    SpeakerWire,
    BridezillaMood,
    Tissue,
    Coffee,
    ChefFire,
    Bees,
}
pub struct Alert {
    pub category: i32,
    pub uid: i32,
    pub pos: (f64, f64),
    pub active: bool,     // byte +8 (1 after activation delay)
    pub delay_left: f64,  // +0xc countdown to activation
    pub penalty_acc: f64, // +0x38
    pub guest: Option<usize>,
    pub kind: AlertKind,
    pub active_since: f64, // activation time (enter-anim phase)
}

// Tutorial manager (game +0x40, FUN_004200d0 registrations)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Pause,
    Help { page: usize },
    Shop { from_pause: bool },
}

pub struct TutMgr {
    pub steps: BTreeMap<String, crate::data::TutStep>,
    pub current: String,
    pub done: bool,
    pub pause_requests: bool,                          // +0x10
    pub pause_seating: bool,                           // +0x11
    pub seating_delay_pending: bool,                   // +0x12
    pub seating_delay_ms: f64,                         // +0x14
    pub pause_cook: bool,                              // +0x18
    pub pause_waitress: bool,                          // +0x19
    pub pause_dishbin: bool,                           // +0x1a
    pub pause_server_pickup: bool,                     // +0x1b
    pub restrict_chair: i32,                           // +0x1c (-1 off)
    pub restrict_pickup: i32,                          // +0x20 item type (-1 any)
    pub textbox: Option<(f64, f64, String, f64, f64)>, // x,y,text,elapsed,dur
    pub arrow: Option<(f64, f64)>,
}

impl TutMgr {
    pub fn pickup_allowed(&self, item_type: i32) -> bool {
        // FUN_0041e470
        if self.pause_server_pickup {
            return false;
        }
        self.restrict_pickup == -1 || self.restrict_pickup == item_type
    }
    pub fn chair_allowed(&self, local_chair_idx: i32) -> bool {
        // FUN_0041e440
        self.restrict_chair == -1 || self.restrict_chair == local_chair_idx
    }
    pub fn tick(&mut self, dt_ms: f64) {
        // FUN_0041eb80
        if let Some(t) = &mut self.textbox
            && t.4 > 0.0
        {
            t.3 += dt_ms;
            if t.3 > t.4 {
                self.textbox = None;
                return;
            }
        }
        if self.seating_delay_pending {
            self.seating_delay_ms -= dt_ms;
            if self.seating_delay_ms <= 0.0 {
                self.seating_delay_pending = false;
                self.pause_seating = true;
            }
        }
    }
}

/// FUN_0041d930 matcher. `trigger` is (condition, parameter) of the current
/// step's trigger; `event_cond`/`event_code` describe the fired event.
/// Caller (FUN_0041fb80) already verified trigger.condition == event_cond
/// for the step being tested via node iteration in the original; here we
/// replicate the full decision tree including fallthrough-to-true cases.
pub fn tutorial_match(trigger_cond: &str, trigger_param: &str, event_cond: &str, event_code: i32) -> bool {
    // A = trigger condition (== event condition for matched nodes; the
    // original compares A against literals regardless).
    let a = trigger_cond;
    if a == "REQUEST_DESIRE" && event_cond == "REQUEST_DESIRE" {
        let want = match event_code {
            0 => "WANT_SIT",
            1 => "WANT_GIFT",
            2 => "WANT_APPETIZER",
            3 => "WANT_DINNER",
            4 => "WANT_CAKE",
            5 => "WANT_MUSIC",
            6 => "WANT_DRINK",
            7 => {
                return trigger_param == "WANT_MATCH" || trigger_param == "WANT_RESIT";
            }
            8 => "WANT_TISSUE",
            9 => "WANT_COFFEE",
            10 => "WANT_DANCE",
            _ => return true, // unknown code -> fallthrough true (original)
        };
        return trigger_param == want;
    }
    if a == "ITEM_CREATED" || a == "ITEM_PICKEDUP" {
        if event_cond != a {
            return true;
        }
        let bonus = match event_code {
            0 => "BONUS_SIT",
            1 => "BONUS_APPETIZER",
            2 => "BONUS_DINNER",
            3 => "BONUS_CAKE",
            4 => "BONUS_GIFT",
            5 => "BONUS_MATCH",
            6 => "BONUS_MUSIC",
            7 => "BONUS_DRINK",
            8 => "BONUS_DANCE",
            _ => return true,
        };
        return trigger_param == bonus;
    }
    if a == "ITEM_DELIVERED" && event_cond == "ITEM_DELIVERED" {
        let bonus = match event_code {
            1 => "BONUS_APPETIZER",
            2 => "BONUS_DINNER",
            3 => "BONUS_CAKE",
            4 => "BONUS_GIFT",
            6 => "BONUS_MUSIC",
            7 => "BONUS_DRINK",
            _ => return true, // 0/5/8 fall through WAITRESS/QUINN checks -> true
        };
        return trigger_param == bonus;
    }
    if a == "WAITRESS_SELECTED" && event_cond == "WAITRESS_SELECTED" {
        return match event_code {
            0 => trigger_param == "SERVER",
            1 => trigger_param == "PLANNER",
            _ => true,
        };
    }
    if a == "QUINN_EVENT_STARTED" || a == "QUINN_EVENT_SOLVED" {
        if event_cond != a {
            return true;
        }
        let what = match event_code {
            0 => "AUNT_CRYING",
            1 => "UNCLE_DRUNK",
            2 => "CAKE_TIPPING",
            3 => "BRIDESMAIDS_FIGHTING",
            4 => "SPEAKER_UNPLUGGED",
            5 => "LOVESICK_PAIR",
            -1 => "QUINN_ON_HER_WAY",
            _ => return true,
        };
        return trigger_param == what;
    }
    true
}

// GameLevel
pub struct Game {
    pub venue: u32,
    pub level: Option<u32>,
    pub arcade: bool,
    pub def: LevelDef,
    pub state: LevelState,
    pub saved_state: LevelState,       // +0xa4c
    pub pending_end_state: LevelState, // +0xa50 (3/4)
    pub celebrate_timer: f64,          // +0x1438
    pub time_ms: f64,
    pub guests: Vec<Guest>,
    pub queue_slots: [Option<usize>; 56], // +0x1524 slot array (guest indices)
    pub grid_blocked: [bool; 1200],       // pathfinding grid 40x30 @20px (FUN_00429000)
    pub tables: Vec<TableState>,
    pub servers: Vec<Server>,
    pub quinn: Server,
    pub active_server: usize,
    pub score: i64, // scoreboard +0xbc
    pub breakdown: BTreeMap<String, i64>,
    pub happiness: f64,                     // displayed value (+0x170), lerps toward target
    pub happiness_target: f64,              // +0x174 (score adds land here)
    pub happy_accum: f64,                   // +0x17c step accumulator (seconds)
    pub mood_kiss_count: i32,               // +0x194 (stage-0 kiss counter)
    pub debug_dance_until: f64,             // debug 'd' genericdance celebration FX
    pub mood_steam_shown: bool,             // +0x18d latch (cleared by FUN_00439bb0)
    pub arcade_upgrades_taken: i32,         // +0x94c (arcade upgrade gate)
    pub happiness_max: f64,                 // maxCoupleHappiness
    pub mood: i32,                          // scoreboard +0x180 (0..3)
    pub mood_timer: f64,                    // +0x188
    pub chain_kind: Option<i32>,            // +0x1424 item type
    pub chain_count: i32,                   // +0x1428
    pub seating_chain: i32,                 // +0x142c
    pub total_created: i32,                 // +0xc90
    pub last_request_done: i32,             // +0xc94
    pub dance_counter: i32,                 // +0xc5c
    pub dance_occupied: Vec<Option<usize>>, // +0xc60
    pub guests_remaining: i32,              // +0x938
    pub level_end_shown: bool,              // +0x14e0 goal / +0x96e expert flags in goal tick
    pub expert_shown: bool,
    // chef
    pub chef_ready: [i32; 3], // appetizer, dinner, cake plate counts
    /// owned upgrade ids (+0xcd8), see UpgradeEffects
    pub upgrades: Vec<i64>,
    pub chef_caps: [i32; 3], // by chef table tier (FUN_00432d20)
    pub chef_table_tier: i64,
    pub chef_refills: VecDeque<(i32, f64)>, // FIFO (foodCode, remainingMs) serial
    pub chef_delay_ms: f64,
    pub chef_anim: i32,
    pub last_chef_pickup_ms: f64,
    // problems
    pub alerts: Vec<Alert>,
    pub next_alert_uid: i32,
    pub bridesmaids_delay: f64,
    pub bridesmaids_chance: f64,
    pub bridesmaids_elapsed: f64,
    pub bridesmaids_use_dog: bool,
    pub cake_delay: f64,
    pub cake_chance: f64,
    pub cake_elapsed: f64,
    pub speaker_chance: f64,    // +0xdd4 (also gates bridezilla roll at dance)
    pub music_level: i64,       // +0x14a4 musiclevel global
    pub music_step: i64,        // +0x14a8
    pub music_counter: i64,     // +0x14ac
    pub music_armed: bool,      // +0x14a0 == 0 means armed (inverted storage below)
    pub music_init: bool,       // +0x1484
    pub bridezilla_timer: f64,  // +0x14e4 arcade lose timer
    pub mood_fix_pending: bool, // bridezilla-mood fix task en route
    // couple (bride/groom match items)
    pub bride: Option<usize>,     // +0xb84
    pub groom: Option<usize>,     // +0xb88
    pub couple_timer1: f64,       // +0xdbc
    pub couple_timer2: f64,       // +0xdc0
    pub couple_limit1: f64,       // +0xdb8
    pub couple_limit2: f64,       // +0xdc4
    pub couple_held: bool,        // +0xdd0
    pub mood_boosts: i64,         // +0xaf0
    pub mood_boosts_initial: i64, // level numMoodBoosts (station sprite choice)
    pub quinn_selected: bool,     // active server is Quinn (game +0xb6c)
    pub quinn_idle_ms: f64,       // game +0xdd8 (FUN_0042c8e0 idle-ambient timer)
    pub anim_jitter_counter: i32, // DAT_00580b4c (FUN_00462790 delay jitter cycle)
    // interaction
    pub dragged: Option<usize>,                  // +0xb78
    pub drag_orig_chair: Option<(usize, usize)>, // +0xb8c
    pub drag_orig_pos: (f64, f64),
    pub hovered_chair: Option<(usize, usize)>, // +0xb90
    pub hovered_guest: Option<usize>,          // +0xb7c
    pub special_guest: Option<usize>,          // +0xb80
    pub overlay: Option<Overlay>,
    pub end_saved: bool,
    // tutorial / note bubble
    pub tut: Option<TutMgr>,
    pub note_bubble_open: bool,            // +0x1520
    pub textbox_click: Option<(f64, f64)>, // debug dump: tutorial textbox center
    pub note_bubble_timer: f64,            // +0x151c
    pub note_text: String,
    pub hint_enabled: bool,            // +0x1500
    pub hint_timer: f64,               // +0x14f0
    pub hint_flash: f64,               // +0x14fc
    pub last_guest_fx: bool,           // +0x1509
    pub planning_reward_pending: bool, // +0x14e9
    pub planning_bonus_points: i64,    // +0x14ec
    pub food_images: [String; 9],      // game +0x1458 planning food images
    pub couple_speech: Option<(String, f64)>,
    pub last_couple_speech_at: f64,
    pub scheduled: Vec<(f64, i64)>, // reseat schedule (time, guestType)
    pub particles: Vec<Particle>,
    pub floaters: Vec<Floater>,
    pub checkmarks: Vec<(f64, f64, f64)>, // (x, y, born) FUN_0043cfd0 FX
    pub started: bool,
    // GuestBook (game +0xaa0, FUN_00431ab0/FUN_00432010): icons + "Welcome!"
    // text are visible from level start; the first delivery calls
    // FUN_00432010(book, +0x94) with +0x94==0 (never set to a guest in the
    // original), which hides icons and clears the text permanently.
    pub gb_icons_visible: bool,
    pub gb_welcome_visible: bool,
    pub gift_giver: VecDeque<usize>, // guests whose gift is in hand (for couple FX owner)
    pub score_fields: ScoreFields,
    pub ambient_timer: f64,
    pub ambient_timer2: f64,
    pub arcade_spawn_at: f64,
    pub arcade_spawn_interval: f64,
    pub arcade_spawn_speedup: f64,
    pub arcade_level_counter: i32,
    pub cake_normal_img: String,
    pub cake_tipped_img: String,
    pub flowers_img: String,
}

/// Level parameters derived from the owned upgrades (FUN_0044c170).
pub struct UpgradeEffects {
    pub score_fields: ScoreFields,
    /// patience bonus per seated guest (+0xa40)
    pub chair_bonus: f64,
    pub chef_delay_ms: f64,
    pub chef_table_tier: i64,
    pub chef_caps: [i32; 3],
}

impl UpgradeEffects {
    pub fn of(owned: &[i64]) -> Self {
        let tier = |ids: &[i64]| ids.iter().filter(|id| owned.contains(id)).count() as i64;
        let chef_table_tier = tier(&[9, 10]);
        UpgradeEffects {
            score_fields: ScoreFields {
                seating: 30,
                appetizer: 20 + 10 * tier(&[1, 2]),
                dinner: 20 + 10 * tier(&[3, 4]),
                gift: 10,
                reseat: 100,
                music: 200 + 20 * tier(&[11, 12]),
                drink: 200 + 20 * tier(&[13, 14]),
                dance: 20 + 10 * tier(&[17, 18]),
            },
            chair_bonus: 4000.0 * tier(&[5, 19]) as f64,
            chef_delay_ms: match tier(&[6, 30]) {
                0 => 2000.0,
                1 => 1000.0,
                _ => 500.0,
            },
            chef_table_tier,
            chef_caps: [if chef_table_tier >= 2 { 3 } else { 2 }, if chef_table_tier >= 1 { 3 } else { 2 }, 2],
        }
    }
}

#[derive(Clone, Copy)]
pub struct ScoreFields {
    pub seating: i64,   // +0xa1c 30
    pub appetizer: i64, // +0xa20 20 (+10 per upgrade 1/2)
    pub dinner: i64,    // +0xa24 20 (+10 per upgrade 3/4) — also cake (bug)
    pub gift: i64,      // +0xa2c 10
    pub reseat: i64,    // +0xa30 100
    pub music: i64,     // +0xa34 200 (+20 per upgrade 11/12)
    pub drink: i64,     // +0xa38 200 (+20 per upgrade 13/14)
    pub dance: i64,     // +0xa3c 20 (+10 per upgrade 17/18)
}

pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max_life: f64,
    pub kind: ParticleKind,
    pub size: f64,
    pub color: &'static str,
    pub grav: f64,
    pub rot: f64,
    pub vr: f64,
}

/// Desire-activation FX sprite (FUN_00443560): guest head icon + desire
/// icon floating up from the guest and fading.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    Confetti,
    Heart,
    Sparkle,
    Star,
    Flame,
    Bee,
    Note,
}
pub struct Floater {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub born: f64,
    pub color: String,
}

pub fn table_dims_from_anim(app: &App, image: &str, num_chairs: i64) -> (f64, f64) {
    if let Some(a) = app.assets.anim(image)
        && let Some(f) = a.frames.first()
        && f.w > 0
    {
        return (f.w as f64, f.h as f64);
    }
    // Tables are plain PNGs (no anim entry): use the loaded image's
    // natural size, else the sprite-variant widths (all 87 tall:
    // base 205, _2 135, _6 283, _8 378). Falling back to 205 for
    // every variant stretched _2 tables over their neighbours.
    if let Some(img) = app.assets.image(image) {
        return (img.width() as f64, img.height() as f64);
    }
    let _ = num_chairs;
    let base = image.to_lowercase();
    let base = base.strip_suffix(".png").unwrap_or(&base);
    if base.ends_with("_2") {
        (135.0, 87.0)
    } else if base.ends_with("_6") {
        (283.0, 87.0)
    } else if base.ends_with("_8") {
        (378.0, 87.0)
    } else {
        (205.0, 87.0)
    }
}

pub fn cake_images(serial: i64) -> (String, String) {
    // FUN_0043e550
    match serial {
        0 => ("assets/images/Wedding Panning/cake6.xml".into(), "assets/images/Problems/cake6_tipped.xml".into()),
        1 => ("assets/images/Wedding Panning/cake5.xml".into(), "assets/images/Problems/cake5_tipped.xml".into()),
        2 => ("assets/images/Wedding Panning/cake4.xml".into(), "assets/images/Problems/cake4_tipped.xml".into()),
        3 => ("assets/images/Wedding Panning/audrey.xml".into(), "assets/images/Problems/audrey_tipped.xml".into()),
        4 => ("assets/images/Wedding Panning/barbara.xml".into(), "assets/images/Problems/barbara_tipped.xml".into()),
        5 => ("assets/images/Wedding Panning/ira.xml".into(), "assets/images/Problems/ira_tipped.xml".into()),
        6 => ("assets/images/Wedding Panning/cake7.xml".into(), "assets/images/Problems/cake7_tipped.xml".into()),
        other => (
            format!("assets/images/Wedding Panning/cake{}.xml", other),
            format!("assets/images/Wedding Panning/cake{}_tipped.xml", other),
        ),
    }
}
