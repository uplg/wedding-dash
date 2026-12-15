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

// ---------------------------------------------------------------------------
// Emotion/desire/phase codes (guest +0x21c / +0x224 in the original)
// ---------------------------------------------------------------------------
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
pub const STATE_PLAYING: i32 = 2;
pub const STATE_WIN: i32 = 3;
pub const STATE_LOSE: i32 = 4;
pub const STATE_CELEBRATE: i32 = 5;
pub const STATE_PAUSED: i32 = 13;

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

// ---------------------------------------------------------------------------
// Guest (TWeddingGuest)
// ---------------------------------------------------------------------------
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
    pub reseat_blocked: bool, // +0x15a no reseat request allowed (never set in the port)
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
        matches!(self.anim, 2 | 4 | 5 | 6 | 7)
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

// ---------------------------------------------------------------------------
// Items carried by servers (TRequestItem, type at +0xbc)
// ---------------------------------------------------------------------------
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

// ---------------------------------------------------------------------------
// Tables (TWeddingTable + chairs TWeddingChair)
// ---------------------------------------------------------------------------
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

// ---------------------------------------------------------------------------
// Quinn alert registry (game +0x148c, FUN_00415da0/FUN_00414910/...)
// ---------------------------------------------------------------------------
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

// ---------------------------------------------------------------------------
// Tutorial manager (game +0x40, FUN_004200d0 registrations)
// ---------------------------------------------------------------------------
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

// ---------------------------------------------------------------------------
// GameLevel
// ---------------------------------------------------------------------------
pub struct Game {
    pub venue: u32,
    pub level: Option<u32>,
    pub arcade: bool,
    pub def: LevelDef,
    pub state: i32,
    pub saved_state: i32,       // +0xa4c
    pub pending_end_state: i32, // +0xa50 (3/4)
    pub celebrate_timer: f64,   // +0x1438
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
    pub chef_caps: [i32; 3],  // by chef table tier (FUN_00432d20)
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
        // --- score fields from upgrades (FUN_0044c170) ---
        let tier = |ids: &[i64]| -> i64 {
            match app.player() {
                Some(p) => p.upgrade_tier(ids),
                None => 0,
            }
        };
        let score_fields = ScoreFields {
            seating: 30,
            appetizer: 20 + 10 * tier(&[1, 2]),
            dinner: 20 + 10 * tier(&[3, 4]),
            gift: 10,
            reseat: 100,
            music: 200 + 20 * tier(&[11, 12]),
            drink: 200 + 20 * tier(&[13, 14]),
            dance: 20 + 10 * tier(&[17, 18]),
        };
        let chair_bonus = 4000.0 * tier(&[5, 19]) as f64; // game +0xa40
        let chef_delay_ms = match tier(&[6, 30]) {
            0 => 2000.0,
            1 => 1000.0,
            _ => 500.0,
        };
        let chef_table_tier = tier(&[9, 10]);
        let chef_caps = [if chef_table_tier >= 2 { 3 } else { 2 }, if chef_table_tier >= 1 { 3 } else { 2 }, 2];
        // --- tables (FUN_00450960) ---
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
        // --- servers (FUN_00450df0 loop) + Quinn (FUN_0042d380) ---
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
        // --- planning food images (FUN_00451470 defaults + category setters) ---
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
        // --- guests (FUN_00457070) ---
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
        // --- Quinn alerts from Lua quinnEvents (FUN_0043d750, category 2000) ---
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
        // --- tutorial (FUN_004200d0 mgr at game+0x40) ---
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
            state: STATE_PLAYING,
            saved_state: 0,
            pending_end_state: 0,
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

    pub fn tier_of(app: &App, ids: &[i64]) -> i64 {
        match app.player() {
            Some(p) => p.upgrade_tier(ids),
            None => 0,
        }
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

    // --- tutorial ---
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
    fn apply_tut_call(&mut self, app: &mut App, call: &TutCall) {
        let a = &call.args;
        let num = |i: usize| a.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let s = |i: usize| a.get(i).and_then(|v| v.as_str()).unwrap_or("").to_string();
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
                tut.textbox = Some((num(0), num(1), app.t(&s(2)), 0.0, dur));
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

    // --- guest desire machinery (FUN_0042a570 / FUN_00429560 / push-pop) ---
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
        if p == 17 {
            if g.course_idx > 2 {
                g.course_idx -= 1;
            }
            g.desire = DESIRE_MATCH;
        } else if p == 18 && g.course_idx > 2 {
            g.course_idx -= 1;
        }
    }
    /// FUN_00429240: set desire (17/18 divert to phase; 10 => phase=-3).
    pub fn guest_set_desire(&mut self, gi: usize, d: i32) {
        let g = &mut self.guests[gi];
        if d == 18 {
            g.phase = 18;
        } else if d == 17 {
            g.phase = 17;
        } else {
            g.desire = d;
        }
        if g.desire == 10 {
            g.phase = PHASE_BETWEEN;
        }
    }
    /// FUN_0042a570: advance to next desire from course index; returns desire.
    pub fn guest_advance_desire(&mut self, gi: usize) -> i32 {
        let g = &mut self.guests[gi];
        if g.phase == 18 {
            g.phase = PHASE_ACTIVE;
            return g.desire;
        }
        if g.course_idx < 5 {
            g.desire = g.course_idx;
        }
        let desire = g.desire;
        g.phase = PHASE_ACTIVE;
        if desire < 4 {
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
        g.anim = 4; // vslot14(6,1) -> seated angry anim state via FUN_00429b10 path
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

impl Game {
    /// FUN_0045cf30 dispatcher equivalent: called every frame from lib step.
    pub fn update(&mut self, app: &mut App, dt_ms: f64) {
        app.audio.tick(&app.assets);
        if self.note_bubble_open {
            // FUN_0045ca90 early-out while Quinn talk bubble is open:
            // only the bubble timer (FUN_00444ed0) advances.
            self.note_bubble_timer += dt_ms;
            if self.note_bubble_timer > 12000.0 {
                self.close_note_bubble(app);
            }
            self.update_particles(dt_ms);
            return;
        }
        match self.state {
            STATE_PLAYING => self.main_tick(app, dt_ms),
            STATE_CELEBRATE => self.celebrate_tick(app, dt_ms),
            STATE_WIN | STATE_LOSE => {
                self.update_particles(dt_ms);
            }
            STATE_PAUSED => {
                self.update_particles(dt_ms);
            }
            _ => {}
        }
    }

    pub fn close_note_bubble(&mut self, app: &mut App) {
        if !self.note_bubble_open {
            return;
        }
        self.note_bubble_open = false;
        self.tut_emit(app, "CLOSE_QUINN_TALK_BUBBLE", 0);
    }

    /// FUN_0045ca90 main tick (state 2).
    fn main_tick(&mut self, app: &mut App, dt_ms: f64) {
        self.time_ms += dt_ms;
        let t = self.time_ms;
        // planning reward FX (FUN_0045ca90 +0x14e9 branch)
        if self.planning_reward_pending {
            self.planning_reward_pending = false;
            let msg = app.t_args("gotPlanningPoints", &[&self.planning_bonus_points.to_string()]);
            self.floaters.push(Floater {
                x: 400.0,
                y: 90.0,
                text: crate::screens::strip_tags(&msg),
                born: t,
                color: "#a0206a".into(),
            });
            app.sfx("audio/sfx/wedding_planning_bonus.ogg");
        }
        // bridezilla meter (FUN_00448ab0 when +0x14a0 pending)
        if !self.music_armed && self.music_init {
            self.music_meter_tick(dt_ms);
        }
        // couple timers (FUN_00458280 head)
        self.couple_timers_tick(app, dt_ms);
        // ambient dancing-guest sounds (FUN_004409e0)
        if self.music_init {
            self.ambient_timer += dt_ms;
            if self.ambient_timer > 29999.0 {
                self.ambient_timer = 0.0;
                app.sfx("audio/sfx/dancing_guest_01.ogg");
            }
            self.ambient_timer2 += dt_ms;
            if self.ambient_timer2 > 53999.0 {
                self.ambient_timer2 = 0.0;
                app.sfx("audio/sfx/dancing_guest_02.ogg");
            }
        }
        // bridesmaids/dog object (FUN_00443160 -> FUN_00401970)
        self.bridesmaids_tick(app, dt_ms);
        // cake table object (FUN_004026a0)
        self.cake_tick(app, dt_ms);
        // scheduled reseat events (list at +0xc34)
        if let Some((time, gtype)) = self.scheduled.first().copied()
            && t >= time
        {
            self.scheduled.remove(0);
            self.trigger_scheduled_reseat(app, gtype);
        }
        // tutorial timers (FUN_0041eb80)
        if let Some(tut) = &mut self.tut {
            tut.tick(dt_ms);
        }
        // chef refill FIFO (FUN_0044bd90)
        self.chef_tick(app, dt_ms);
        // scoreboard/couple mood (FUN_00438de0)
        self.scoreboard_tick(app, dt_ms);
        // goal reached FX (FUN_00440a70)
        self.goal_tick(app);
        // hint timer (main tick +0x1500 block)
        if self.hint_enabled {
            self.hint_timer = (self.hint_timer + dt_ms).min(60000.0);
            if self.hint_timer >= 60000.0 {
                self.hint_flash += dt_ms;
                if self.hint_flash > 1000.0 {
                    self.hint_flash = 0.0;
                }
            }
        }
        if self.arcade {
            self.arcade_tick(app, dt_ms);
            if self.state != STATE_PLAYING {
                self.update_particles(dt_ms);
                return;
            }
        }
        // Quinn registry tick (FUN_00414910): activation + -$50/8s
        self.registry_tick(app, dt_ms);
        // waitresses + Quinn (FUN_00453010)
        self.servers_update(app, dt_ms);
        // guests (FUN_00458540)
        self.guests_update(app, dt_ms);
        // music selection: slow <-> fast by dancing, stop while speaker down
        {
            let track = self.current_music_track();
            if track.is_empty() {
                app.audio.stop_music();
            } else {
                app.music(&track);
            }
        }
        self.update_particles(dt_ms);
        // end check (FUN_0045ca90 tail): all last-requests delivered
        if !self.arcade && self.total_created <= self.last_request_done {
            self.state = STATE_CELEBRATE;
            self.celebrate_timer = 10000.0;
            self.pending_end_state = if self.score < self.pass_score() { STATE_LOSE } else { STATE_WIN };
            app.sfx("audio/sfx/preparing_food.ogg");
        }
    }

    fn music_meter_tick(&mut self, dt_ms: f64) {
        // FUN_00448ab0: counter += step; bounce/arm at ends
        let step = self.music_step;
        self.music_counter += (step as f64 * dt_ms / 1000.0) as i64;
        if step < 0 {
            if self.music_counter < 1 {
                self.music_counter = step * 2;
                self.music_step = -step;
            }
        } else if self.music_counter >= self.music_level {
            self.music_counter = self.music_level;
            self.music_armed = true;
        }
    }

    fn couple_timers_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00458280: bride/groom held timers (match-couple sequence)
        if self.bride.is_none() {
            self.couple_timer1 += dt_ms;
        } else {
            self.couple_timer2 += dt_ms;
        }
        if self.couple_limit1 <= self.couple_timer1 {
            self.couple_timer1 = 0.0;
            self.couple_held = false;
            if let Some(gi) = self.bride.take() {
                self.guest_pop(gi);
                self.guests[gi].reseat_blocked = false;
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
            }
            if let Some(gi) = self.groom.take() {
                self.guest_pop(gi);
                self.guests[gi].reseat_blocked = false;
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
            }
            self.couple_timer2 = 0.0;
            self.couple_limit1 = 99999.0;
            self.couple_limit2 = 99999.0;
        }
        let _ = &mut self.couple_timer2;
    }

    fn bridesmaids_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00401970 on the b3c object
        self.bridesmaids_elapsed += dt_ms;
        if self.bridesmaids_elapsed < self.bridesmaids_delay {
            return;
        }
        self.bridesmaids_elapsed = 0.0;
        if app.chance(self.bridesmaids_chance) {
            self.bridesmaids_delay = 9_999_000.0;
            self.bridesmaids_chance = 0.0;
            // sprite (+0xb3c) setPos in FUN_00443160 when the event fires:
            // dog (20,140), bridesmaids fight (635,324)
            let (cat, kind, pos) = if self.bridesmaids_use_dog {
                (ALERT_DOG, AlertKind::Dog, (20.0, 140.0))
            } else {
                (ALERT_BRIDESMAIDS, AlertKind::Bridesmaids, (635.0, 324.0))
            };
            self.create_alert(cat, kind, pos, None, true);
            // FUN_004377b0(couple, 1|2) speech on event start
            self.couple_say(app, if self.bridesmaids_use_dog { "couple1" } else { "couple2" });
            self.tut_emit(app, "QUINN_EVENT_STARTED", 3);
            if self.bridesmaids_use_dog {
                app.sfx("audio/sfx/dog_bark.ogg");
            } else {
                app.sfx("audio/sfx/bridesmaids_fight.ogg");
            }
        }
    }

    fn cake_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_004026a0 on the TCakeTable object
        self.cake_elapsed += dt_ms;
        if self.cake_elapsed <= self.cake_delay || self.cake_chance == 0.0 {
            return;
        }
        self.cake_elapsed = 0.0;
        if app.chance(self.cake_chance) {
            self.cake_chance = 0.0;
            app.sfx("audio/sfx/cake_teetering.ogg");
            // FUN_00415da0(registry,1002,475,h+115,455,30,465,80)
            self.create_alert(ALERT_CAKE_TIP, AlertKind::CakeTip, (465.0, 80.0), None, true);
        }
    }

    fn create_alert(
        &mut self,
        category: i32,
        kind: AlertKind,
        pos: (f64, f64),
        guest: Option<usize>,
        active: bool,
    ) -> i32 {
        let uid = self.next_alert_uid;
        self.next_alert_uid += 1;
        self.alerts.push(Alert {
            category,
            uid,
            pos,
            active,
            delay_left: 0.0,
            penalty_acc: 0.0,
            guest,
            kind,
            active_since: if active { self.time_ms } else { -1.0 },
        });
        uid
    }

    fn registry_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00414910
        let mut to_score: Vec<(i64, (f64, f64))> = Vec::new();
        for a in self.alerts.iter_mut() {
            if a.active {
                a.penalty_acc += dt_ms;
                if a.penalty_acc > 8000.0 {
                    a.penalty_acc = 0.0;
                    to_score.push((-50, a.pos));
                }
            } else {
                a.delay_left -= dt_ms;
                if a.delay_left < 1.0 {
                    a.active = true;
                    if a.active_since < 0.0 {
                        a.active_since = self.time_ms;
                    }
                }
            }
        }
        for (pts, (x, y)) in to_score {
            // FUN_00443560(game,-50,itemX,itemY,2,NULL)
            self.add_score("bonus", pts, x, y, app);
        }
        // dynamic alert FX (chef fire flames / bees hover while active)
        let dyn_pos: Vec<(AlertKind, (f64, f64))> =
            self.alerts.iter().filter(|a| a.active && a.category == ALERT_DYNAMIC).map(|a| (a.kind, a.pos)).collect();
        for (kind, pos) in dyn_pos {
            match kind {
                AlertKind::ChefFire => {
                    if (self.time_ms as i64) % 2 == 0 {
                        self.particles_burst(ParticleKind::Flame, pos.0, pos.1, 1, app);
                    }
                }
                AlertKind::Bees if (self.time_ms as i64) % 3 == 0 => {
                    self.particles_burst(ParticleKind::Bee, pos.0, pos.1, 1, app);
                }
                _ => {}
            }
        }
    }

    fn chef_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_0044bd90: serial FIFO refill queue, head only
        if self.tut_pause_cook() {
            return;
        }
        self.chef_anim = if self.chef_refills.is_empty() { 0 } else { 1 };
        if let Some((code, rem)) = self.chef_refills.front_mut() {
            *rem -= dt_ms;
            if *rem < 0.0 {
                let code = *code;
                self.chef_refills.pop_front();
                self.chef_add_food(app, code);
            }
        }
    }

    fn chef_add_food(&mut self, app: &mut App, food_code: i32) {
        // FUN_00440c40 AddFood: 2=appetizer(item1), 3=dinner(item2), 4=cake(item3)
        let (idx, item_type) = match food_code {
            2 => (0usize, ITEM_APPETIZER),
            3 => (1, ITEM_DINNER),
            4 => (2, ITEM_CAKE),
            _ => return,
        };
        if self.chef_ready[idx] < self.chef_caps[idx] {
            self.chef_ready[idx] += 1;
        }
        app.sfx("audio/sfx/preparing_food.ogg");
        self.tut_emit(app, "ITEM_CREATED", item_type);
    }

    pub fn chef_schedule_refill(&mut self, food_code: i32) {
        // FUN_004504a0
        self.chef_refills.push_back((food_code, self.chef_delay_ms));
    }

    fn scoreboard_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_00437760: FUN_00436d50 lerp displayed happiness toward target
        // (step 25 every 0.75s, snap when |delta| <= 25), then stage from
        // displayed ratio (FUN_00436e90: >0.6666->0, >0.3333->1, <=0->3, else 2)
        self.happy_accum += dt_ms / 1000.0;
        if self.happy_accum > 0.75 {
            self.happy_accum -= 0.75;
            let delta = self.happiness_target - self.happiness;
            if delta.abs() <= 25.0 {
                self.happiness = self.happiness_target;
            } else {
                self.happiness += if delta > 0.0 { 25.0 } else { -25.0 };
                if self.happiness > self.happiness_target {
                    self.happiness = self.happiness_target;
                }
            }
        }
        let ratio = if self.happiness_max > 0.0 { self.happiness / self.happiness_max } else { 1.0 };
        let new_mood = if ratio > 0.6666 {
            0
        } else if ratio > 0.3333 {
            1
        } else if ratio <= 0.0 {
            3
        } else {
            2
        };
        if new_mood == self.mood {
            self.mood_timer += dt_ms;
            // stage 0 sustained: kiss FX every 10s (FUN_004380f0), hearts
            // sprite shown every 3rd kiss for ~8s
            if new_mood == 0 && self.mood_timer > 10000.0 {
                // FUN_004380f0: kissing.ogg (+0x150), fx_kiss; every 3rd
                // kiss shows the hintbox with a random bgHappy speech
                self.mood_timer = 0.0;
                self.mood_kiss_count += 1;
                app.sfx("audio/sfx/kissing.ogg");
                self.particles_burst(ParticleKind::Heart, 340.0, 130.0, 6, app);
                if self.mood_kiss_count == 3 {
                    self.mood_kiss_count = 0;
                    self.couple_say_random(app, "bgHappy", 30);
                }
            }
        } else {
            let prev_mood = self.mood;
            self.mood_timer = 0.0;
            self.mood = new_mood;
            // stage-entry speeches (FUN_00438de0 switch on new stage,
            // random picks via FUN_00436f10 over the bg* lists)
            match new_mood {
                0 => {
                    self.mood_kiss_count = 0;
                    self.couple_say_random(app, "bgHappy", 30);
                }
                1 => {
                    if prev_mood == 0 {
                        self.couple_say_random(app, "bgNeutral", 20);
                    } else {
                        self.couple_say_random(app, "bgMadToNeutral", 5);
                    }
                }
                _ => {}
            }
            if new_mood == 2 {
                if !self.mood_steam_shown {
                    // FUN_00438de0 case2: steam FX once (byte+0x18d latch
                    // until FUN_00439bb0 mood reset)
                    self.mood_steam_shown = true;
                    self.particles_burst(ParticleKind::Sparkle, 340.0, 70.0, 10, app);
                }
                app.sfx("audio/sfx/bride_groom_sad.ogg");
                self.couple_say_random(app, "bgMad", 20);
            }
            if new_mood == 3 {
                // FUN_00438de0 case3: hide hintbox, bridezilla.ogg (+0x140),
                // fx_bridezilla, item1004 (career only)
                self.couple_speech = None;
                app.sfx("audio/sfx/bridezilla.ogg");
                self.particles_burst(ParticleKind::Sparkle, 400.0, 80.0, 8, app);
                if !self.arcade && !self.alerts.iter().any(|a| a.category == ALERT_BRIDEZILLA_MOOD && a.active) {
                    // FUN_00401060(game,1004,340,0,340,0,340,50)
                    self.create_alert(ALERT_BRIDEZILLA_MOOD, AlertKind::BridezillaMood, (340.0, 50.0), None, true);
                }
            }
        }
        if new_mood == 3 {
            self.bridezilla_timer += dt_ms;
        } else {
            self.bridezilla_timer = 0.0;
        }
    }

    fn goal_tick(&mut self, app: &mut App) {
        // FUN_004440a70: pass reached / expert reached celebrations.
        // Both sites call FUN_0042d5c0(activeServer): Quinn (type 1) with an
        // empty path switches to happy anim 19 (slot16(19,1)).
        if !self.level_end_shown && self.score >= self.pass_score() {
            self.level_end_shown = true;
            if !self.arcade {
                app.sfx("audio/sfx/goal_completed.ogg");
                self.particles_burst(ParticleKind::Heart, 400.0, 100.0, 10, app);
            }
            if self.quinn.path.is_empty() {
                let j = self.next_anim_jitter();
                self.quinn.anim_jitter = j;
                self.quinn.anim_logical = 19;
                self.quinn.anim_loop = false;
                self.quinn.anim_t0 = self.time_ms;
            }
        }
        if !self.expert_shown && self.score >= self.high_score() {
            self.expert_shown = true;
            if !self.arcade {
                app.sfx("audio/sfx/expert_score.ogg");
                self.particles_burst(ParticleKind::Star, 400.0, 100.0, 12, app);
            }
            if self.quinn.path.is_empty() {
                let j = self.next_anim_jitter();
                self.quinn.anim_jitter = j;
                self.quinn.anim_logical = 19;
                self.quinn.anim_loop = false;
                self.quinn.anim_t0 = self.time_ms;
            }
        }
    }

    fn arcade_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_0045ca30: bridezilla-mood lose after 6s, else spawn + goal check
        if self.mood == 3 && self.bridezilla_timer > 6000.0 {
            self.state = STATE_LOSE;
            self.pending_end_state = STATE_LOSE;
            self.arcade_record(app);
            return;
        }
        self.arcade_spawn(app, dt_ms);
        self.arcade_goal_check(app);
    }

    fn arcade_goal_check(&mut self, app: &mut App) {
        // FUN_00440310: pass doubled each goal, spawn interval speeds up
        if self.score >= self.pass_score() && self.pass_score() > 0 {
            let interval = &mut self.arcade_spawn_interval;
            *interval = (*interval - self.arcade_spawn_speedup).max(10000.0);
            self.arcade_level_counter += 1;
            self.def.settings.0.insert("passScore".into(), serde_json::Value::from(self.pass_score() * 2));
            if self.arcade_level_counter + self.arcade_upgrades_taken < 8 {
                // FUN_00440310: fx/fx_upgrade.lua effect + show the
                // "upgrade" button at (140,550); no direct sfx file
                self.particles_burst(ParticleKind::Sparkle, 400.0, 140.0, 10, app);
            }
        }
    }

    fn arcade_record(&mut self, app: &mut App) {
        if self.end_saved {
            return;
        }
        self.end_saved = true;
        app.sfx("audio/sfx/end_of_level_lose.ogg");
        let name = app.player().map(|p| p.name.clone()).unwrap_or_else(|| "Quinn".into());
        let score = self.score;
        let venue = self.venue;
        app.save.arcade_scores.push((name, score, venue));
        app.save.arcade_scores.sort_by_key(|e| std::cmp::Reverse(e.1));
        app.save.arcade_scores.truncate(10);
        if let Some(p) = app.player_mut() {
            p.lifetime_earned += score;
        }
        app.store_save();
    }

    fn trigger_scheduled_reseat(&mut self, app: &mut App, gtype: i64) {
        // FUN_004510a0: random seated guest (desire 1/2/3, type filter) gets reseat_scheduled
        let candidates: Vec<usize> = self
            .guests
            .iter()
            .filter(|g| {
                g.table.is_some()
                    && (gtype < 0 || g.guest_type == gtype)
                    && matches!(g.desire, DESIRE_GIFT | DESIRE_APPETIZER | DESIRE_DINNER)
            })
            .map(|g| g.id)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let pick = candidates[app.rand_range(0, candidates.len() as i64 - 1) as usize];
        if !self.guests[pick].reseat_blocked {
            self.guests[pick].reseat_scheduled = true;
        }
    }

    // --- guest update (FUN_0042aeb0) ---
    pub fn guest_update(&mut self, app: &mut App, gi: usize, dt_ms: f64) -> i32 {
        let g = &mut self.guests[gi];
        if g.patience < 1.0 {
            g.angry_cd -= dt_ms;
        }
        let phase = g.phase;
        if phase == PHASE_DONE {
            return -3;
        }
        if phase == 18 {
            return 18;
        }
        if phase == 17 {
            return 17;
        }
        if g.reseat_pending {
            g.reseat_pending = false;
            app.sfx("audio/sfx/ready_to_switch_seats.ogg");
            let g = &mut self.guests[gi];
            g.special_threshold = g.match_time;
            g.desire = DESIRE_RESEAT;
            return DESIRE_RESEAT;
        }
        if g.wait_ms > 0.0 && phase != PHASE_ACTIVE {
            g.wait_ms -= dt_ms;
            if let Some(ti) = g.table
                && (self.tables[ti].coffee_count > 0 || self.tables[ti].tissue_count > 0)
            {
                self.guests[gi].patience -= dt_ms / 10.0;
            }
            return -3;
        }
        if phase == PHASE_BETWEEN {
            let course = g.course_idx;
            if course == 0 {
                g.desire = DESIRE_SIT;
            } else if course == -1 {
                g.gift_wait -= dt_ms;
                let empty_adj = match g.table {
                    Some(ti) => {
                        let ci = g.chair.map(|c| c.1 as i32).unwrap_or(-1);
                        self.tables[ti].empty_neighbors(ci)
                    }
                    None => 0,
                };
                if empty_adj == 0 || g.gift_wait < 0.0 {
                    self.guest_patience_bonus(gi);
                    self.guests[gi].desire = 1;
                    self.guests[gi].course_idx = 1;
                    let nd = self.guest_advance_desire(gi);
                    self.desire_activated(app, nd, gi);
                    if self.guests[gi].gift_wait < 0.0 {
                        self.guest_patience_penalty_third(gi);
                        self.guest_mark_angry(gi);
                        self.seating_chain = 0;
                    }
                    return -3;
                }
                // fall through to shared tail with desire=-1
            } else if g.desire == DESIRE_DANCE || (g.desire == DESIRE_RESEAT && course == 10) {
                g.course_idx = 10;
                if g.dance_partner.is_some() {
                    g.wait_ms = 0.0;
                    g.desire = DESIRE_DANCE;
                } else if g.desire == DESIRE_DANCE {
                    // LAB_b499: desire stays 10 (uVar4=10)
                    g.desire = DESIRE_DANCE;
                } else {
                    g.desire = DESIRE_RESEAT;
                    g.wait_ms = 5000.0;
                }
            } else if g.reseat_scheduled {
                g.reseat_scheduled = false;
                self.guest_push(gi);
                self.guests[gi].reseat_pending = true;
                self.guests[gi].pct_resit = 0.0;
                self.guests[gi].desire = course;
            } else {
                // random special rolls
                let roll = |app: &mut App, pct: f64| pct > 0.0 && app.next_f64() * 101.0 < pct;
                let (desire_pick, patio) = {
                    let g = &self.guests[gi];
                    (g.desire, g.patience)
                };
                let _ = desire_pick;
                if roll(app, self.guests[gi].pct_music) {
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_MUSIC;
                    g.special_threshold = patio - g.music_time;
                    g.pct_music = 0.0;
                } else if roll(app, self.guests[gi].pct_drink) {
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_DRINK;
                    g.special_threshold = patio - g.drink_time;
                    g.pct_drink = 0.0;
                } else if roll(app, self.guests[gi].pct_coffee) {
                    let pos = self.guests[gi].pos;
                    let uid = self.create_alert(ALERT_COFFEE, AlertKind::Coffee, pos, Some(gi), false);
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_COFFEE;
                    g.special_uid = uid;
                    g.special_threshold = patio - g.coffee_time;
                    let ci = g.course_idx.clamp(0, 4) as usize;
                    g.wait_ms = g.waits[ci];
                    if g.anim == 2 {
                        g.anim = 7;
                    }
                    g.pct_coffee = 0.0;
                } else if roll(app, self.guests[gi].pct_tissue) {
                    let pos = self.guests[gi].pos;
                    let uid = self.create_alert(ALERT_TISSUE, AlertKind::Tissue, pos, Some(gi), false);
                    app.sfx("audio/sfx/aunt_sobs.ogg");
                    let g = &mut self.guests[gi];
                    g.desire = DESIRE_TISSUE;
                    g.special_uid = uid;
                    g.special_threshold = patio - g.tissue_time;
                    let ci = g.course_idx.clamp(0, 4) as usize;
                    g.wait_ms = g.waits[ci];
                    if g.anim == 2 {
                        g.anim = 7;
                    }
                    g.pct_tissue = 0.0;
                } else if self.arcade
                    && self.guests[gi].table.is_some()
                    && roll(app, self.guests[gi].pct_resit)
                    && !self.guests[gi].reseat_blocked
                {
                    self.guest_push(gi);
                    self.guests[gi].reseat_pending = true;
                    self.guests[gi].pct_resit = 0.0;
                    self.guests[gi].desire = course;
                } else {
                    self.guests[gi].desire = course;
                }
            }
            // shared tail (line 258+)
            let idx_before = self.guests[gi].course_idx;
            self.guests[gi].phase = PHASE_ACTIVE;
            if idx_before < 10 {
                let desire = self.guests[gi].desire;
                match desire {
                    DESIRE_MUSIC | DESIRE_DRINK => {
                        self.guests[gi].wait_ms = 1000.0;
                    }
                    DESIRE_TISSUE | DESIRE_COFFEE => {
                        if idx_before >= 0 {
                            let ci = idx_before.min(4) as usize;
                            self.guests[gi].wait_ms = self.guests[gi].waits[ci];
                        }
                    }
                    _ => {
                        if desire != DESIRE_RESEAT && desire != DESIRE_MATCH {
                            if desire < 5 {
                                self.desire_effect(app, desire, gi);
                            }
                            if desire < 4 {
                                self.guests[gi].course_idx += 1;
                            }
                            if self.guests[gi].course_idx < 0 {
                                self.guests[gi].wait_ms = 0.0;
                            } else {
                                let ci = self.guests[gi].course_idx.min(4) as usize;
                                self.guests[gi].wait_ms = self.guests[gi].waits[ci];
                            }
                        }
                    }
                }
            }
            // bubble icon refresh is handled at draw time from desire
            return self.guests[gi].desire;
        }
        if phase != PHASE_ACTIVE {
            return -3;
        }
        // --- phase ACTIVE ---
        if self.guests[gi].desire == -1 {
            self.guests[gi].gift_wait -= dt_ms;
            let (empty_adj, ti_opt, ci_opt) = match self.guests[gi].table {
                Some(ti) => {
                    let ci = self.guests[gi].chair.map(|c| c.1 as i32).unwrap_or(-1);
                    (self.tables[ti].empty_neighbors(ci), Some(ti), Some(ci))
                }
                None => (0, None, None),
            };
            if empty_adj == 0 || self.guests[gi].gift_wait < 0.0 {
                self.guest_patience_bonus(gi);
                self.guests[gi].desire = 1;
                self.guests[gi].course_idx = 1;
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
                if self.guests[gi].gift_wait < 0.0 {
                    let mt = self.guests[gi].match_type;
                    let mut bonus_done = false;
                    if (19..100).contains(&mt)
                        && let (Some(ti), Some(ci)) = (ti_opt, ci_opt)
                    {
                        let left = self.guest_at_chair(ti, ci - 1);
                        let right = self.guest_at_chair(ti, ci + 1);
                        let lv = self.match_eval(gi, left);
                        let rv = self.match_eval(gi, right);
                        let edge = self.tables[ti].edge_count(ci as usize);
                        if lv + rv == edge - empty_adj {
                            self.seating_bonus(app, gi);
                            bonus_done = true;
                        }
                    }
                    if !bonus_done {
                        self.guest_patience_penalty_third(gi);
                        self.guest_mark_angry(gi);
                        self.seating_chain = 0;
                    }
                }
                return -3;
            }
            // fall through to patience drain below
        }
        let stage_before = self.guests[gi].patience_stage();
        self.guests[gi].patience -= dt_ms;
        let stage_after = self.guests[gi].patience_stage();
        if stage_before != stage_after || self.guests[gi].refresh_desire_fx {
            self.guests[gi].refresh_desire_fx = false;
            let d = self.guests[gi].desire;
            self.desire_effect(app, d, gi);
        }
        if self.guests[gi].patience < 1.0 {
            self.guests[gi].patience = 0.0;
            return 14;
        }
        let desire = self.guests[gi].desire;
        if !matches!(desire, DESIRE_MUSIC | DESIRE_DRINK | DESIRE_RESEAT | DESIRE_TISSUE | DESIRE_COFFEE | DESIRE_MATCH)
            || self.guests[gi].special_threshold >= self.guests[gi].patience
        {
            return -3;
        }
        // special expiry
        if desire == DESIRE_COFFEE {
            let uid = self.guests[gi].special_uid;
            self.alerts.retain(|a| !(a.category == ALERT_COFFEE && a.uid == uid));
            self.guests[gi].refresh_desire_fx = true;
        } else if desire == DESIRE_TISSUE {
            let uid = self.guests[gi].special_uid;
            self.alerts.retain(|a| !(a.category == ALERT_TISSUE && a.uid == uid));
            self.guests[gi].refresh_desire_fx = true;
        }
        self.guests[gi].patience -= self.guests[gi].patience_penalty;
        if self.guests[gi].patience > 0.0 {
            if desire != DESIRE_RESEAT {
                return 15;
            }
            self.guest_pop(gi);
            return self.guests[gi].desire;
        }
        self.guests[gi].patience = 0.0;
        14
    }

    /// FUN_00444950: floating desire effect (points=0 text/sprite effect).
    pub fn desire_effect(&mut self, app: &mut App, desire: i32, _gi: usize) {
        // FUN_00443560 cases 0xe/0xf: coffee/tissue activations trigger
        // couple speech (couple3/couple4)
        match desire {
            DESIRE_COFFEE => self.couple_say(app, "couple3"),
            DESIRE_TISSUE => self.couple_say(app, "couple4"),
            _ => {}
        }
    }

    /// FUN_00450580 dispatcher.
    pub fn desire_activated(&mut self, app: &mut App, code: i32, gi: usize) {
        match code {
            2..=4 => {
                self.handle_desire_code(app, code, gi);
            }
            17 | 18 | -1 => {}
            8 | 9 => {
                // the original also stamps special_threshold with the clock
                // here; the port keeps the current value
                self.desire_effect(app, code, gi);
            }
            0 => {
                self.guests[gi].visible = true;
                self.guests[gi].spawned = true;
                app.sfx("audio/sfx/ready_to_be_seated.ogg");
                let slot = self.guests[gi].queue_slot.unwrap_or(0);
                let p = queue_slot_pos(slot);
                self.guests[gi].pos = (p.0, p.1);
                self.guests[gi].saved_pos = p;
            }
            _ => {
                self.handle_desire_code(app, code, gi);
            }
        }
    }

    /// FUN_00444a60: desire activated/expired handling.
    pub fn handle_desire_code(&mut self, app: &mut App, code: i32, gi: usize) {
        match code {
            1 => {
                app.sfx("audio/sfx/main_click.ogg");
                self.tut_emit(app, "ITEM_CREATED", ITEM_GIFT);
            }
            5 => {
                app.sfx("audio/sfx/main_click.ogg");
                self.tut_emit(app, "ITEM_CREATED", ITEM_MUSIC);
            }
            6 => {
                app.sfx("audio/sfx/main_click.ogg");
            }
            8 => {
                if let Some(ti) = self.guests[gi].table {
                    self.tables[ti].tissue_count += 1;
                }
                app.sfx("audio/sfx/main_click.ogg");
            }
            9 => {
                if let Some(ti) = self.guests[gi].table {
                    self.tables[ti].coffee_count += 1;
                }
                app.sfx("audio/sfx/main_click.ogg");
            }
            14 => {
                // angry expiry: table special counts decay, -50 penalty (cooldown +274)
                let desire = self.guests[gi].desire;
                if let Some(ti) = self.guests[gi].table {
                    if desire == DESIRE_COFFEE {
                        if self.tables[ti].coffee_count > 0 {
                            self.tables[ti].coffee_count -= 1;
                        }
                    } else if desire == DESIRE_TISSUE && self.tables[ti].tissue_count > 0 {
                        self.tables[ti].tissue_count -= 1;
                    }
                }
                if self.guests[gi].angry_cd < 1.0 {
                    self.guests[gi].angry_cd = 8000.0;
                    let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1);
                    self.add_score("bonus", -50, gx, gy - 80.0, app);
                    app.sfx("audio/sfx/lost_points.ogg");
                    if desire == DESIRE_RESEAT {
                        let nd = self.guest_advance_desire(gi);
                        self.desire_activated(app, nd, gi);
                        if self.special_guest == Some(gi) {
                            self.special_guest = None;
                        }
                    }
                }
            }
            15 => {
                let nd = self.guest_advance_desire(gi);
                self.desire_activated(app, nd, gi);
            }
            _ => {}
        }
    }

    /// FUN_00458540 guests update.
    pub fn guests_update(&mut self, app: &mut App, dt_ms: f64) {
        let mut all_visible = true;
        for gi in 0..self.guests.len() {
            if !self.guests[gi].visible && self.guests[gi].phase != PHASE_DONE {
                all_visible = false;
            }
            let desire = self.guests[gi].desire;
            if desire == DESIRE_POSTCAKE {
                if self.guests[gi].dance_timer < 1.0 {
                    let gi2 = gi;
                    self.guest_set_desire(gi2, DESIRE_DANCE);
                    self.guests[gi2].dance_timer = 5000.0;
                } else {
                    if self.guests[gi].dance_timer < 1000.0 && !self.guests[gi].dance_fx_shown {
                        self.guests[gi].dance_fx_shown = true;
                        self.particles_burst(
                            ParticleKind::Heart,
                            self.guests[gi].pos.0,
                            self.guests[gi].pos.1 - 60.0,
                            3,
                            app,
                        );
                    }
                    self.guests[gi].dance_timer -= dt_ms;
                }
                continue;
            }
            if self.dragged == Some(gi) || self.guests[gi].phase == PHASE_DONE {
                continue;
            }
            if self.guests[gi].desire == DESIRE_DANCE {
                let partner_ok = match self.guests[gi].dance_partner {
                    None => true,
                    Some(p) => {
                        self.guests[p].desire == DESIRE_DANCE
                            || (self.guests[p].guest_type == 7 && self.guests[p].course_idx == 10)
                    }
                };
                if partner_ok {
                    self.send_to_dance(app, gi);
                }
                continue;
            }
            // FUN_00458540 gate: (seated-range || !pauseSeating) &&
            // (!seated-range || !pauseRequests)
            let seated_range = self.guests[gi].anim_seated_range();
            let pause_seating = self.tut.as_ref().map(|t| t.pause_seating).unwrap_or(false);
            let pause_requests = self.tut.as_ref().map(|t| t.pause_requests).unwrap_or(false);
            let anim_ok = seated_range || !pause_seating;
            let req_ok = !seated_range || !pause_requests;
            let mut ret = -1;
            if anim_ok && req_ok {
                ret = self.guest_update(app, gi, dt_ms);
                if ret >= 0 {
                    self.tut_emit(app, "REQUEST_DESIRE", ret);
                }
            }
            // seated/queue anim states (FUN_00429440 / FUN_00429b10)
            self.guest_anim_tick(gi);
            if ret == DESIRE_RESEAT && self.guests[gi].pushed.is_none() {
                ret = self.guest_advance_desire(gi);
            }
            if ret >= 0 || !self.guests[gi].spawned {
                self.desire_activated(app, ret, gi);
            }
            // FUN_00462790 jitter assigned at anim set time during the
            // guest update (global counter order: servers, then guests)
            {
                let anim = self.char_anim(app, &self.guests[gi]);
                if !anim.is_empty() && self.guests[gi].last_anim_name != anim {
                    let j = self.next_anim_jitter();
                    self.guests[gi].anim_jitter = j;
                    self.guests[gi].last_anim_name = anim;
                }
            }
            if !self.guests[gi].visible && self.guests[gi].phase != PHASE_DONE {
                all_visible = false;
            }
        }
        if !self.arcade && all_visible && !self.last_guest_fx && !self.guests.is_empty() {
            self.last_guest_fx = true;
            self.particles_burst(ParticleKind::Confetti, 400.0, 120.0, 40, app);
        }
    }

    fn guest_anim_tick(&mut self, gi: usize) {
        let g = &self.guests[gi];
        if g.anim == 3 || g.anim < 2 || g.anim > 7 {
            // FUN_00429440 queue anims: patience > max/3 -> 0 else 1
            let a = if g.patience_max / 3.0 < g.patience { 0 } else { 1 };
            self.guests[gi].anim = a;
        } else {
            // Eating (anim 2, play-once): maintenance must not overwrite
            // it until the meal finishes (eat_until).
            if g.anim == 2 && self.time_ms < g.eat_until {
                return;
            }
            // FUN_00429b10 seated anims by patience stage (codedesire 8/9 excluded)
            if g.course_idx != 0 && !matches!(g.desire, 0 | 8 | 9) {
                let stage = g.patience_stage();
                let target = match stage {
                    0 => 6,
                    1 => 5,
                    _ => 4,
                };
                self.guests[gi].anim = target;
                self.guests[gi].prev_stage = stage;
                self.guests[gi].prev_anim = target;
            }
        }
    }

    fn update_particles(&mut self, dt_ms: f64) {
        let dt = dt_ms / 1000.0;
        for p in &mut self.particles {
            p.life -= dt_ms;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += p.grav * dt;
            p.rot += p.vr * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for f in &mut self.floaters {
            f.y -= 22.0 * dt;
        }
        self.floaters.retain(|f| self.time_ms - f.born < 1300.0);
    }

    fn celebrate_tick(&mut self, app: &mut App, dt_ms: f64) {
        // FUN_004534d0
        self.time_ms += dt_ms;
        self.celebrate_timer -= dt_ms;
        self.servers_update(app, dt_ms);
        for gi in 0..self.guests.len() {
            if self.guests[gi].desire == DESIRE_POSTCAKE && self.guests[gi].phase != PHASE_DONE {
                if self.guests[gi].dance_timer < 1.0 {
                    self.guest_set_desire(gi, DESIRE_DANCE);
                    self.guests[gi].dance_timer = 10000.0;
                } else {
                    self.guests[gi].dance_timer -= dt_ms;
                }
            } else if self.guests[gi].desire == DESIRE_DANCE && self.guests[gi].phase != PHASE_DONE {
                let partner_ok = match self.guests[gi].dance_partner {
                    None => true,
                    Some(p) => {
                        self.guests[p].desire == DESIRE_DANCE
                            || (self.guests[p].guest_type == 7 && self.guests[p].course_idx == 10)
                    }
                };
                if partner_ok {
                    self.send_to_dance(app, gi);
                }
            }
        }
        self.update_particles(dt_ms);
        if self.celebrate_timer < 1.0 {
            self.state = self.pending_end_state;
            if self.pass_score() < self.score {
                self.state = STATE_WIN;
            }
            self.goal_tick(app);
            if self.state == STATE_WIN {
                self.save_score_career(app, true);
            } else {
                self.save_score_career(app, false);
            }
        }
    }

    pub fn save_score_career(&mut self, app: &mut App, _win: bool) {
        // FUN_00440f60/FUN_00440650: best score + expert flags, lifetime earned
        if self.arcade || self.end_saved {
            return;
        }
        self.end_saved = true;
        if self.state == STATE_WIN
            && let Some(level) = self.level
        {
            let venue = self.venue;
            let score = self.score;
            if let Some(p) = app.player_mut() {
                let entry = p.completed.entry(venue.to_string()).or_default();
                let best = entry.entry(level.to_string()).or_insert(0);
                let gained = (score - *best).max(0);
                *best = (*best).max(score);
                p.lifetime_earned += gained;
            }
            app.store_save();
        }
    }
}

impl Game {
    /// FUN_0043cfd0(dest, count±1): the destination sprite's red
    /// checkmark anim plays whenever a task is enqueued to / completes
    /// at it. Spawn the checkmark FX at the destination's bottom-right.
    fn spawn_checkmark(&mut self, dest: &TaskDest) {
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

    // --- server task enqueue (FUN_00430820 guest / FUN_00430950 station) ---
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
        if self.quinn.queue.back() == Some(&TaskDest::Alert(uid)) {
            return false;
        }
        self.quinn.queue.push_back(TaskDest::Alert(uid));
        self.spawn_checkmark(&TaskDest::Alert(uid));
        true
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
    fn quinn_happy(&mut self) {
        let j = self.next_anim_jitter();
        self.quinn.anim_jitter = j;
        self.quinn.anim_logical = 19;
        self.quinn.anim_loop = false;
        self.quinn.anim_t0 = self.time_ms;
    }

    /// Current-frame dims (w,h,regx,regy) of an anim at time t (draw_anim
    /// frame selection). Used for bounds-based destinations.
    /// `delay_override` > 0 applies the DoAnim jittered delay.
    fn frame_dims_at(app: &App, anim_name: &str, t_ms: f64, delay_override: f64) -> (f64, f64, f64, f64) {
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
    fn guest_bounds(&self, app: &App, gi: usize) -> (f64, f64, f64, f64) {
        let g = &self.guests[gi];
        let name = self.char_anim(app, g);
        let gd = (app.assets.anim(&name).map(|a| a.delay).unwrap_or(60) + g.anim_jitter as i64).max(1) as f64;
        let (w, h, regx, regy) = Self::frame_dims_at(app, &name, app.time_ms + g.anim_off, gd);
        let x1 = g.pos.0 - regx;
        let y1 = g.pos.1 - regy;
        (x1, y1, x1 + w, y1 + h)
    }

    /// Current server anim frame size (slot11/12 for case 1304).
    fn server_frame_wh(&self, app: &App, srv: &Server) -> (i32, i32) {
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
    fn task_target(&self, app: &App, dest: TaskDest, srv_w: i32, srv_h: i32) -> (f64, f64) {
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
                let band_tier = Game::tier_of(app, &[11, 12]);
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
    fn begin_task(&mut self, app: &App, is_quinn: bool, si: usize, dest: TaskDest) {
        let (sw, sh) = {
            let srv = if is_quinn { &self.quinn } else { &self.servers[si] };
            self.server_frame_wh(app, srv)
        };
        let pt = self.task_target(app, dest, sw, sh);
        let srv = if is_quinn { &mut self.quinn } else { &mut self.servers[si] };
        srv.current = Some(dest);
        srv.cur_dest = Some(pt);
        srv.idle_wait = false;
    }

    /// FUN_004226b0: cell of a world point — column = px/20, row = py/20
    /// (unsigned division), then scan DOWNWARD while the current cell is
    /// blocked (flag byte 0 = inside a table rect), stopping at the last row.
    fn find_cell(&self, pos: (f64, f64)) -> (usize, usize) {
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
    fn walk_path(&mut self, is_quinn: bool, si: usize, target: (f64, f64), speed: f64, dt_ms: f64) -> bool {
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
    fn next_anim_jitter(&mut self) -> i32 {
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
    fn refresh_server_anim(&mut self, app: &mut App, si: usize, is_quinn: bool, dt_ms: f64) {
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

    fn update_one_server(&mut self, app: &mut App, si: usize, dt_ms: f64, is_quinn: bool) {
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

    fn on_task_arrive_quinn(&mut self, app: &mut App, dest: TaskDest) {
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

    fn on_task_arrive(&mut self, app: &mut App, si: usize, dest: TaskDest) {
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

    // --- delivery/pickup at guest (FUN_00446a40) ---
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
            if self.guests[gi].phase == 18 {
                continue;
            }
            let desire = self.guests[gi].desire;
            if !item.matches_desire(desire) {
                continue;
            }
            if self.guests[gi].anim == 2 {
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
                self.guests[gi].anim = 2; // eat anim (vslot13)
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
                self.guest_set_phase(gi, 12);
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

    fn pickup_plate_table(&mut self, app: &mut App, si: usize) {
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

    fn pickup_drink(&mut self, app: &mut App, si: usize, _wine: bool) {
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
    fn mood_reset(&mut self) {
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

    fn gift_to_couple(&mut self, app: &mut App, si: usize) {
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

    fn music_to_dj(&mut self, app: &mut App, si: usize) {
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

    fn dispose_items(&mut self, app: &mut App, si: usize) {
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

    fn champagne_arrive_quinn(&mut self, app: &mut App) {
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

    fn quinn_deliver_guest(&mut self, app: &mut App, gi: usize) {
        // FUN_00451440 -> FUN_004512a0: tissue/coffee fixes only
        // FUN_00429f10 (guest counter--) is cosmetic and not ported
        let desire = self.guests[gi].desire;
        if desire != DESIRE_TISSUE && desire != DESIRE_COFFEE {
            return;
        }
        app.sfx("audio/sfx/bonus_points.ogg");
        let gtype = self.guests[gi].guest_type;
        let uid = self.guests[gi].special_uid;
        if gtype == 9 {
            self.alerts.retain(|a| !(a.category == ALERT_TISSUE && a.uid == uid));
            self.tut_emit(app, "QUINN_EVENT_SOLVED", 0);
        } else if gtype == 8 {
            self.alerts.retain(|a| !(a.category == ALERT_COFFEE && a.uid == uid));
            self.tut_emit(app, "QUINN_EVENT_SOLVED", 1);
        }
        let (gx, gy) = (self.guests[gi].pos.0, self.guests[gi].pos.1 - 84.0);
        self.particles_burst(ParticleKind::Sparkle, gx, gy, 6, app);
        self.guests[gi].anim = 6;
        self.guest_patience_bonus(gi);
        let nd = self.guest_advance_desire(gi);
        self.add_score_labeled("disaster", 200, gx, gy, app, Some("scoreFix"));
        self.guests[gi].refresh_desire_fx = true;
        self.desire_activated(app, nd, gi);
    }

    fn fix_alert(&mut self, app: &mut App, uid: i32, _who: Option<usize>) {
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
                        g.anim = 3;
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

    // --- seating (FUN_004539d0) / reseat (FUN_0044a630) / seating bonus (FUN_00448d50) ---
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
        self.guests[gi].anim = 6; // seated normal (FUN_00429b10 maintainance from here)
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

    fn seat_neighbor_recheck(&mut self, app: &mut App, _gi: usize, nb: Option<usize>, eval: i32) {
        let Some(n) = nb else { return };
        if self.guests[n].desire != -1 {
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
        let correct = mt == -1
            || Some(mt) == lt
            || Some(mt) == rt
            || ((20..100).contains(&mt) && Some(mt - 20) != lt && Some(mt - 20) != rt)
            || (mt >= 100 && mt - 100 == self.tables[ti].def.table_id as i32);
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
                        g.anim = 1;
                    }
                }
                app.sfx("audio/sfx/speakerwire_flap.ogg");
                app.audio.stop_music();
                self.particles_burst(ParticleKind::Sparkle, SPEAKER_WIRE_POS.0, SPEAKER_WIRE_POS.1, 6, app);
            }
        }
    }

    fn dance_one(&mut self, app: &mut App, gi: usize, is_partner: bool) {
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
        self.guests[gi].anim = if self.alerts.iter().any(|a| a.active && a.category == ALERT_SPEAKER) { 1 } else { 3 };
        // first dancer hidden when row>=4; partner always shown
        self.guests[gi].visible = is_partner || row < 4;
        let (gx, gy) = (pos.0, pos.1 - 84.0);
        self.add_score("bonus", self.score_fields.dance, gx, gy, app);
        self.particles_burst(ParticleKind::Heart, gx, gy - 10.0, 3, app);
    }

    fn end_of_level_fx(&mut self, app: &mut App) {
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

    // --- arcade spawn (FUN_0045c4a0) ---
    fn arcade_spawn(&mut self, app: &mut App, dt_ms: f64) {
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

    fn make_arcade_guest(&mut self, app: &mut App) {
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

impl Game {
    /// Slot18 debug keys (FUN_00445f20), gated by user setting "cheatmode".
    pub fn debug_key(&mut self, app: &mut App, ch: char) {
        if !app.save.cheatmode {
            return;
        }
        match ch {
            // FUN_00445f20: '1'/'2' = FUN_00443560(game,1000/50,400,400,2,NULL)
            '1' => self.add_score("bonus", 1000, 400.0, 400.0, app),
            '2' => self.add_score("bonus", 50, 400.0, 400.0, app),
            'w' => {
                self.end_of_level_fx(app);
                self.state = STATE_WIN;
            }
            'l' => {
                self.state = STATE_LOSE;
            }
            'm' => {
                // FUN_00445f20 'm': FUN_0041e6c0(tut,300) winText3.8
                if let Some(tut) = &mut self.tut {
                    tut.textbox = Some((300.0, 150.0, app.t("winText3.8"), 0.0, 300.0));
                }
                app.sfx("audio/sfx/tutorial_window.ogg");
            }
            'j' => {
                if let Some(tut) = &mut self.tut {
                    tut.arrow = Some((320.0, 220.0));
                }
            }
            'k' => {
                if let Some(tut) = &mut self.tut {
                    tut.arrow = None;
                }
            }
            'q' => {
                if self.arcade {
                    app.screen = Screen::ArcadeSelect { selected: self.venue };
                } else {
                    app.screen = Screen::Metamap { venue: self.venue, selected: self.level.unwrap_or(1) };
                }
            }
            'd' => {
                // FUN_00445f20 'd': FUN_004387e0 scoreboard celebration
                // (bg_genericdance at (490,520), couple sprites hidden)
                // + celebration sounds (+0xef4/+0xf0c)
                self.debug_dance_until = self.time_ms + 10000.0;
                app.sfx("audio/sfx/bride_groom_to_dancefloor.ogg");
                app.sfx("audio/sfx/crowd_cheer.ogg");
            }
            'c' => {
                // FUN_004447c0(this,1): bring the empty TMovingParticle
                // sprite (+0xac0) to the root front — no visible content
            }
            'a' => {
                if let Some(p) = app.player_mut() {
                    p.upgrades.clear();
                }
                app.store_save();
            }
            's' => self.add_score("bonus", 100, 400.0, 300.0, app),
            'n' => {
                let v = self.pass_score();
                self.add_score("bonus", v, 400.0, 300.0, app);
            }
            'e' => {
                let v = self.high_score();
                self.add_score("bonus", v, 400.0, 300.0, app);
            }
            '7' => {
                if let Some(p) = app.player_mut() {
                    for v in 1..=5u32 {
                        let m = p.completed.entry(v.to_string()).or_default();
                        for l in 1..=10u32 {
                            m.entry(l.to_string()).or_insert(1000);
                        }
                    }
                }
                app.store_save();
            }
            _ => {}
        }
    }

    pub fn toggle_pause(&mut self, app: &mut App) {
        // FUN_0044a450
        if self.state == STATE_PLAYING || self.state == STATE_CELEBRATE {
            self.saved_state = self.state;
            self.state = STATE_PAUSED;
            self.overlay = Some(Overlay::Pause);
            app.audio.stop_music();
        } else if self.state == STATE_PAUSED {
            self.state = self.saved_state;
            self.overlay = None;
            self.resume_music(app);
        }
    }

    pub fn resume_music(&mut self, app: &App) {
        let track = self.current_music_track();
        if !track.is_empty() {
            app.music(&track);
        }
    }

    pub fn current_music_track(&self) -> String {
        let dancing = self.guests.iter().any(|g| g.anim == 3 && g.phase == PHASE_DONE);
        let speaker_down = self.alerts.iter().any(|a| a.category == ALERT_SPEAKER && a.active);
        if speaker_down {
            return String::new();
        }
        if dancing {
            let fast = self.def.settings.s("fastMusic", "");
            let fast2 = self.def.settings.s("fastMusic2", "");
            if (self.time_ms / 45000.0) as i64 % 2 == 0 && !fast2.is_empty() { fast2 } else { fast }
        } else {
            self.def.settings.s("slowMusic", "")
        }
    }

    pub fn switch_server(&mut self, app: &mut App) {
        if self.servers.len() > 1 && self.state == STATE_PLAYING && self.overlay.is_none() {
            self.active_server = (self.active_server + 1) % self.servers.len();
            app.sfx("audio/sfx/switch_waitress.ogg");
            self.tut_emit(app, "WAITRESS_SELECTED", 0);
        }
    }
    pub fn active_server(&self) -> usize {
        self.active_server.min(self.servers.len().saturating_sub(1))
    }

    fn guest_at_point(&self, app: &App, pos: (f64, f64)) -> Option<usize> {
        // sprite-accurate hit (original slot11 hit = current frame bounds):
        // the old generous 88x124 box hijacked clicks meant for the
        // couple table / stations behind seated guests
        let mut best: Option<(usize, f64)> = None;
        for g in &self.guests {
            if !g.visible {
                // invisible (not yet entered) guests are never hit:
                // the original slot11 hit-tests visible sprites only.
                // (Previously BETWEEN-phase pre-enter guests could be
                // grabbed and seated while invisible/unclickable.)
                continue;
            }
            if g.phase == PHASE_DONE {
                continue;
            }
            let anim = self.char_anim(app, g);
            if anim.is_empty() {
                continue;
            }
            let (w, h, regx, regy) = Self::frame_dims_at(app, &anim, app.time_ms, 0.0);
            let x1 = g.pos.0 - regx;
            let y1 = g.pos.1 - regy;
            if pos.0 >= x1 && pos.0 <= x1 + w && pos.1 >= y1 && pos.1 <= y1 + h {
                let dx = pos.0 - (x1 + w / 2.0);
                let dy = pos.1 - (y1 + h / 2.0);
                let d = dx * dx + dy * dy;
                if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((g.id, d));
                }
            }
        }
        best.map(|(id, _)| id)
    }

    pub fn chair_at(&self, pos: (f64, f64)) -> Option<(usize, usize)> {
        // slot14 hover: first chair (table order, chair order) whose expanded
        // rect contains the point and which tutorial seating restriction allows.
        for (ti, t) in self.tables.iter().enumerate() {
            for ci in 0..t.occupied.len() {
                if let Some(tut) = &self.tut
                    && !tut.chair_allowed(ci as i32)
                {
                    continue;
                }
                let (cp, _) = (t.chair_pos(ci), ());
                // slot14 chair rect (FUN_0044ae30 disasm): chair bounds
                // (x1,y1,x2,y2) expanded x[-10,+10], y[-15,+70], inclusive
                // (JL/JG compares). Chair bounds are 35x30 at cp.
                let (x0, x1) = (cp.0 - 10.0, cp.0 + 35.0 + 10.0);
                let (y0, y1) = (cp.1 - 15.0, cp.1 + 30.0 + 70.0);
                if pos.0 >= x0 && pos.0 <= x1 && pos.1 >= y0 && pos.1 <= y1 {
                    return Some((ti, ci));
                }
            }
        }
        None
    }

    pub fn slot_centers(tier: i64) -> &'static [(usize, (f64, f64))] {
        // FUN_00432910 plate slot centers relative to serving table origin.
        // indices: 0 appetizer, 1 dinner, 2 cake
        match tier {
            // capacity 7: counts 3/2/2 (FUN_00432910)
            1 => &[
                (0, (40.0, 85.0)),
                (0, (40.0, 115.0)),
                (0, (80.0, 129.0)),
                (1, (125.0, 138.0)),
                (1, (170.0, 138.0)),
                (2, (215.0, 138.0)),
                (2, (260.0, 138.0)),
            ],
            t if t >= 2 => &[
                (0, (40.0, 73.0)),
                (0, (40.0, 94.0)),
                (0, (40.0, 115.0)),
                (1, (80.0, 129.0)),
                (1, (125.0, 138.0)),
                (1, (170.0, 138.0)),
                (2, (215.0, 138.0)),
                (2, (260.0, 138.0)),
            ],
            _ => &[
                (0, (40.0, 115.0)),
                (0, (80.0, 129.0)),
                (1, (125.0, 138.0)),
                (1, (170.0, 138.0)),
                (2, (215.0, 138.0)),
                (2, (260.0, 138.0)),
            ],
        }
    }

    /// Drink/champagne station rect (+0xad0): champagnetable sprite when the
    /// level has mood boosts, QuinnsTable otherwise (ctor stage 8).
    pub fn drink_station_rect(&self) -> (f64, f64, f64, f64) {
        if self.mood_boosts_initial >= 1 { CHAMPAGNE_TABLE_RECT } else { QUINN_TABLE_RECT }
    }

    fn plate_at(&self, pos: (f64, f64)) -> Option<(usize, (f64, f64))> {
        // slot rects overlap by 10px; the original hit-tests sprites
        // topmost-first (last created = cake slots on top), so check
        // in reverse creation order or boundary clicks pick the
        // previous course's plate
        let slots = Self::slot_centers(self.chef_table_tier);
        // Match ANY slot sprite (filled or empty): in the original the
        // empty plate sprite is hit-tested too, so clicking an empty
        // dinner/cake plate must target that course (pickup then
        // no-ops) instead of falling through to the generic serving
        // table click, which grabs the first available (appetizer).
        for (course, (cx, cy)) in slots.iter().rev() {
            // expanded by 6px for touch: a near-miss on a plate must
            // target that plate, never fall through to the generic
            // serving-table pickup (which grabs an appetizer instead)
            let rx = SERVING.0 + cx - 25.0 - 6.0;
            let ry = SERVING.1 + cy - 40.0 - 6.0;
            if pos.0 >= rx && pos.0 < rx + 62.0 && pos.1 >= ry && pos.1 < ry + 52.0 {
                return Some((*course, (*cx, *cy)));
            }
        }
        None
    }

    fn in_rect(pos: (f64, f64), x: f64, y: f64, w: f64, h: f64) -> bool {
        pos.0 >= x && pos.0 <= x + w && pos.1 >= y && pos.1 <= y + h
    }

    /// slot11 mouse-down (FUN_0044b360).
    pub fn on_mouse_down(&mut self, app: &mut App, pos: (f64, f64)) {
        if self.overlay.is_some() {
            return;
        }
        if self.state != STATE_PLAYING && self.state != STATE_CELEBRATE {
            return;
        }
        // Quinn note bubble consumes the click
        if self.note_bubble_open {
            self.close_note_bubble(app);
            return;
        }
        // tutorial textbox (THintBox 300x200 at its step position):
        // clicking it dismisses it ("click to continue" steps)
        if let Some(t) = &self.tut
            && let Some((tx, ty, _, _, _)) = t.textbox
        {
            let dx = tx.clamp(0.0, 500.0);
            let dy = ty.clamp(0.0, 400.0);
            if Self::in_rect(pos, dx, dy, 300.0, 200.0) {
                if let Some(t2) = &mut self.tut {
                    t2.textbox = None;
                }
                return;
            }
        }
        // hint icon (after 60s idle)
        if self.hint_enabled && self.hint_timer > 59999.0 && Self::in_rect(pos, 140.0, 470.0, 45.0, 90.0) {
            self.show_hint(app);
            return;
        }
        // Quinn alerts (registry items by category / sprite bounds)
        if self.alert_click(app, pos) {
            return;
        }
        // Table gifts / music sheets: hit the item sprite itself
        // (topmost, last guest wins — as in the original sprite hit
        // test), with a small touch margin. The guest frame bounds
        // alone miss the lower half of the gift box on the table.
        for gi in (0..self.guests.len()).rev() {
            let g = &self.guests[gi];
            if g.table.is_none() || g.phase != PHASE_ACTIVE {
                continue;
            }
            let (rx, ry, w, h) = match g.desire {
                DESIRE_GIFT => (g.pos.0 - 11.0, g.pos.1 - 13.0, 26.0, 28.0),
                DESIRE_MUSIC => (g.pos.0 - 8.0, g.pos.1 - 13.0, 20.0, 20.0),
                _ => continue,
            };
            if Self::in_rect(pos, rx - 6.0, ry - 6.0, w + 12.0, h + 12.0) {
                if self.guest_click(app, gi) {
                    return;
                }
                break;
            }
        }
        // guests
        if let Some(gi) = self.guest_at_point(app, pos)
            && self.guest_click(app, gi)
        {
            return;
        }
        // stations
        self.station_click(app, pos);
    }

    fn alert_click(&mut self, app: &mut App, pos: (f64, f64)) -> bool {
        // slot11 (FUN_0044b360): hit = problem-sprite bounds (FUN_004142b0
        // on +b3c/+b64/+b34 sprite rect) OR balloon bounds
        // (FUN_00414d90 by category); dynamic via FUN_00415080 expanded rect.
        let in_rect = |x: f64, y: f64, w: f64, h: f64| pos.0 >= x && pos.0 <= x + w && pos.1 >= y && pos.1 <= y + h;
        let hit = self.alerts.iter().find(|a| {
            if !a.active {
                return false;
            }
            let (x, y) = a.pos;
            let balloon = in_rect(x, y, 90.0, 90.0);
            match a.category {
                ALERT_DYNAMIC => {
                    let in_balloon = pos.0 >= x - 45.0 && pos.0 <= x + 45.0 && pos.1 >= y - 45.0 && pos.1 <= y + 45.0;
                    let in_expanded = (pos.0 - x).abs() <= 50.0 && pos.1 >= y - 150.0 && pos.1 <= y - 50.0;
                    in_balloon || in_expanded
                }
                ALERT_BRIDESMAIDS => {
                    let (fw, fh, frx, fry) = crate::ui::anim_frame_size(app, "images/Problems/Fight/fight1");
                    balloon || (fw > 0.0 && in_rect(x - frx, y - fry, fw, fh))
                }
                ALERT_DOG => {
                    let (fw, fh, frx, fry) = crate::ui::anim_frame_size(app, "images/Problems/dog/dogbarkloop");
                    let (bcx, bcy) = (x - frx + fw / 2.0, y - fry + fh / 2.0);
                    in_rect(bcx - 45.0, bcy - 45.0, 90.0, 90.0) || (fw > 0.0 && in_rect(x - frx, y - fry, fw, fh))
                }
                ALERT_CAKE_TIP => balloon || in_rect(CAKE_TABLE.0, CAKE_TABLE.1, 90.0, 81.0),
                ALERT_SPEAKER => {
                    balloon
                        || in_rect(SPEAKER_WIRE_POS.0 - 52.0, SPEAKER_WIRE_POS.1 - 10.0, 105.0, 21.0)
                        || in_rect(SPEAKER_POS.0 - 21.0, SPEAKER_POS.1 - 50.0, 42.0, 100.0)
                }
                _ => balloon,
            }
        });
        let Some(alert) = hit else { return false };
        let (cat, uid, guest) = (alert.category, alert.uid, alert.guest);
        match cat {
            ALERT_BRIDESMAIDS | ALERT_DOG => {
                if self.enqueue_alert_task_active(uid) {
                    self.tut_emit(app, "QUINN_EVENT_STARTED", -1);
                    app.sfx("audio/sfx/quinn_problem.ogg");
                }
                true
            }
            ALERT_CAKE_TIP | ALERT_SPEAKER | ALERT_DYNAMIC => {
                if self.enqueue_alert_task_active(uid) {
                    app.sfx("audio/sfx/quinn_problem.ogg");
                }
                true
            }
            ALERT_TISSUE | ALERT_COFFEE => {
                let _ = guest;
                false
            }
            _ => false,
        }
    }

    /// FUN_00429820: patience += max/2 (clamped), stage field reset;
    /// seated guests at full patience switch to happy anim 4.
    /// Skipped entirely for anim-7 (tissue/coffee) guests.
    fn patience_boost(&mut self, gi: usize) {
        if self.guests[gi].anim == 7 {
            return;
        }
        let (p, max) = (self.guests[gi].patience, self.guests[gi].patience_max);
        self.guests[gi].patience = (p + max / 2.0).min(max);
        self.guests[gi].refresh_desire_fx = true;
        if self.guests[gi].anim_seated_range() && self.guests[gi].patience >= max && self.guests[gi].anim != 2 {
            self.guests[gi].anim = 4;
        }
    }

    fn show_hint(&mut self, app: &mut App) {
        // FUN_00448b40 hint-icon click: confetti_blaster.ogg (+0xe14),
        // active-server anim tick, hint timer reset, fx_quinn_boost_meter
        // at the hint sprite, patience boost for seated-range guests
        app.sfx("audio/sfx/confetti_blaster.ogg");
        self.hint_timer = 0.0;
        if self.quinn_selected {
            self.quinn_happy();
        }
        self.hint_flash = 0.0;
        self.confetti_blaster_burst(app);
        for gi in 0..self.guests.len() {
            if self.guests[gi].anim_seated_range() {
                self.patience_boost(gi);
                self.guest_happier_burst(app, gi);
            }
        }
    }

    /// FUN_004293a0 + slot24(1500/1501) -> FUN_00440110/FUN_004400b0.
    pub fn guest_click(&mut self, app: &mut App, gi: usize) -> bool {
        if self.dragged.is_some() {
            return false;
        }
        let anim_ok = self.guests[gi].anim_seated_range();
        let desire = self.guests[gi].desire;
        let p3 = self.special_guest.is_some();
        let si = self.active_server();
        let p2 = self.servers[si].carrying.iter().any(|c| c.is_some());
        if anim_ok || desire == DESIRE_SIT || desire == DESIRE_RESEAT || desire == DESIRE_MATCH || p3 {
            self.slot24_guest_pickup(app, gi);
            return true;
        }
        if p2 {
            // FUN_004400b0 secondary path
            if self.guests[gi].phase != PHASE_DONE && anim_ok {
                self.detach_guest(gi);
                self.slot24_guest_pickup(app, gi);
                return true;
            }
        }
        false
    }

    fn detach_guest(&mut self, gi: usize) {
        // FUN_0042a4e0(guest, 0, -1)
        if let Some((ti, ci)) = self.guests[gi].chair {
            self.tables[ti].occupied[ci] = None;
        }
        if self.guests[gi].table.is_some() {
            self.guests[gi].table = None;
            self.guests[gi].chair = None;
        }
    }

    fn slot24_guest_pickup(&mut self, app: &mut App, gi: usize) {
        // FUN_00440110
        if self.dragged.is_some() {
            return;
        }
        let si = self.active_server();
        let desire = self.guests[gi].desire;
        let has_table = self.guests[gi].table.is_some();
        if has_table && desire != DESIRE_RESEAT && desire != DESIRE_MATCH {
            // anim==7 special (tissue/coffee): summon Quinn
            if self.guests[gi].anim == 7 {
                let uid = self.guests[gi].special_uid;
                if self.alerts.iter().any(|a| a.active && a.uid == uid) {
                    for a in self.alerts.iter_mut() {
                        if a.uid == uid {
                            a.active = false;
                        }
                    }
                    self.enqueue_guest_task_quinn(gi);
                    return;
                }
            }
            if self.servers[si].server_type == 0 && !self.tut_pause_waitress() {
                if desire == DESIRE_GIFT && !self.tut_pickup_allowed(ITEM_GIFT) {
                    app.sfx("audio/sfx/planning_wrong_choice.ogg");
                    return;
                }
                self.enqueue_guest_task(si, gi);
                return;
            }
            app.sfx("audio/sfx/planning_wrong_choice.ogg");
            return;
        }
        // start drag
        self.drag_orig_chair = self.guests[gi].chair;
        self.drag_orig_pos = self.guests[gi].pos;
        self.detach_guest(gi);
        self.dragged = Some(gi);
        app.sfx("audio/sfx/pickup_guest.ogg");
        self.tut_emit(app, "GUEST_CLICKED", 0);
    }

    fn station_click(&mut self, app: &mut App, pos: (f64, f64)) {
        let si = self.active_server();
        // server sprite click (switch / Quinn emit) — FUN_00442e30 via slot24 id1900
        for (i, srv) in self.servers.iter().enumerate() {
            if (pos.0 - srv.pos.0).abs() < 36.0 && (pos.1 - srv.pos.1).abs() < 62.0 && pos.1 <= srv.pos.1 + 8.0 {
                if i != si {
                    self.active_server = i;
                    app.sfx("audio/sfx/switch_waitress.ogg");
                }
                self.quinn_selected = false;
                self.tut_emit(app, "WAITRESS_SELECTED", 0);
                return;
            }
        }
        if (pos.0 - self.quinn.pos.0).abs() < 36.0
            && (pos.1 - self.quinn.pos.1).abs() < 62.0
            && pos.1 <= self.quinn.pos.1 + 8.0
        {
            self.quinn_selected = true;
            // FUN_00442e30 Quinn-select FX: heart effects at the couple
            if self.bride.is_some() && self.groom.is_some() {
                self.particles_burst(ParticleKind::Heart, 340.0, 105.0, 8, app);
            }
            self.tut_emit(app, "WAITRESS_SELECTED", 1);
            return;
        }
        // menu panel (topmost sprite over the serving counter): its
        // course icons enqueue that course's first plate; clicks on
        // the panel itself are consumed (no generic fallthrough)
        if Self::in_rect(pos, MENU_POS.0, MENU_POS.1, 99.0, 130.0) {
            for i in 0..3usize {
                let (ix, iy) = [(33.0, 12.0), (33.0, 45.0), (33.0, 78.0)][i];
                if Self::in_rect(pos, MENU_POS.0 + ix, MENU_POS.1 + iy, 32.0, 23.0) {
                    if let Some(&(_, center)) = Self::slot_centers(self.chef_table_tier).iter().find(|(c, _)| *c == i) {
                        let course = i;
                        if self.tut_pickup_allowed(match course {
                            0 => ITEM_APPETIZER,
                            1 => ITEM_DINNER,
                            _ => ITEM_CAKE,
                        }) && self.enqueue_station_active(TaskDest::Plate(course, center))
                        {}
                    }
                    return;
                }
            }
            return;
        }
        // plates on chef table (specific plate pickup): enqueue walk to plate
        if let Some((course, center)) = self.plate_at(pos) {
            let item = match course {
                0 => ITEM_APPETIZER,
                1 => ITEM_DINNER,
                _ => ITEM_CAKE,
            };
            if self.tut_pickup_allowed(item) {
                self.enqueue_station_active(TaskDest::Plate(course, center));
            }
            return;
        }
        // chef serving table body
        if Self::in_rect(pos, SERVING.0, SERVING.1, 282.0, 200.0) {
            self.enqueue_station_active(TaskDest::Station(StationKind::ChefTable));
            return;
        }
        // couple head table (slot24 1303): gift delivery; if the
        // bridezilla-mood latch (+0x18c, stage 3) is set, remove item
        // 1004 now and send the active server (FUN_00458070 case1303);
        // the mood only resets when Quinn herself arrives (FUN_0044a8d0
        // tail: FUN_00439bb0 gated on server type 1)
        if Self::in_rect(pos, HEADTABLE_RECT.0, HEADTABLE_RECT.1, HEADTABLE_RECT.2, HEADTABLE_RECT.3) {
            let mood_active = !self.arcade && self.mood == 3;
            if mood_active {
                // FUN_00458070 case 1303 (latch set): enqueue QUINN
                // (*(game+0xb70)) and START item 1004 (FUN_004154f0);
                // the item is only removed on Quinn's arrival
                // (FUN_00439bb0 via FUN_0044a8d0 type-1 tail).
                for a in self.alerts.iter_mut() {
                    if a.category == ALERT_BRIDEZILLA_MOOD {
                        a.active = true;
                    }
                }
                self.mood_fix_pending = true;
                self.enqueue_quinn_station(TaskDest::Station(StationKind::CoupleTable));
                return;
            }
            // FUN_0043e740: active server walks to the couple table
            // (arrival delivers a carried gift if any, else nothing)
            self.enqueue_station_active(TaskDest::Station(StationKind::CoupleTable));
            return;
        }
        // wine table (only when level uses it)
        let use_wine = self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5;
        if use_wine && Self::in_rect(pos, WINE_TABLE.0, WINE_TABLE.1, 84.0, 90.0) {
            self.enqueue_station_active(TaskDest::Station(StationKind::WineTable));
            return;
        }
        // drink/champagne station (+0xad0, item 1306): enqueues to the
        // active server — Quinn gets a mood boost, waitress a drink pickup;
        // invalid when the level has no mood boosts (slot24 case 5).
        {
            let (x, y, w, h) = self.drink_station_rect();
            if Self::in_rect(pos, x, y, w, h) {
                // FUN_00458070 case 1306: gate is the CURRENT boost count
                // (*(game+0xaf0) < 1 -> wrong-choice sound), enqueue Quinn
                if self.mood_boosts >= 1 {
                    if self.enqueue_alert_task_quinn_station_champagne() {}
                } else {
                    app.sfx("audio/sfx/planning_wrong_choice.ogg");
                }
                return;
            }
        }
        // music table / DJ
        if Self::in_rect(pos, MUSIC_TABLE_RECT.0, MUSIC_TABLE_RECT.1, MUSIC_TABLE_RECT.2, MUSIC_TABLE_RECT.3) {
            self.enqueue_station_active(TaskDest::Station(StationKind::MusicTable));
            return;
        }
        // dish bin
        if Self::in_rect(pos, DISHBIN.0 - 6.0, DISHBIN.1 - 4.0, 62.0, 92.0) && !self.tut_pause_dishbin() {
            self.enqueue_station_active(TaskDest::Station(StationKind::DishBin));
        }
    }

    fn enqueue_alert_task_quinn_station_champagne(&mut self) -> bool {
        let maxq = self.def.settings.f("waitressMaxQueue", 6.0) as usize;
        if self.quinn.queue.len() >= maxq.saturating_sub(1).max(1) {
            return false;
        }
        self.quinn.queue.push_back(TaskDest::Station(StationKind::ChampagneTable));
        true
    }

    /// slot14 mouse-move (FUN_0044ae30).
    pub fn on_mouse_move(&mut self, app: &mut App, pos: (f64, f64)) {
        if self.overlay.is_some() {
            return;
        }
        if self.state != STATE_PLAYING && self.state != STATE_CELEBRATE {
            return;
        }
        if let Some(gi) = self.dragged {
            // FUN_0044ae30 drag move: follow the mouse, but when the point
            // is over a free chair (rect hit + occupant clears hover), the
            // guest SNAPS onto that chair (FUN_0043b4d0 bounds -> setPos).
            self.guests[gi].pos = (pos.0, pos.1 + 31.0);
            let chair = self.chair_at(pos).filter(|(ti, ci)| {
                let occupied_by_other = self.tables[*ti].occupied[*ci].map(|o| o != gi).unwrap_or(false);
                !occupied_by_other
            });
            self.hovered_chair = chair;
            if let Some((ti, ci)) = chair {
                self.guests[gi].pos = self.tables[ti].guest_anchor(ci);
                self.tut_emit(app, "GUEST_OVER_CHAIR", 0);
            }
        } else {
            self.hovered_chair = None;
            let hover = self.guest_at_point(app, pos).filter(|&gi| {
                let g = &self.guests[gi];
                g.anim_seated_range() || g.desire == DESIRE_SIT
            });
            if hover != self.hovered_guest {
                if let Some(old) = self.hovered_guest {
                    self.guests[old].highlight = false;
                }
                self.hovered_guest = hover;
                if let Some(h) = hover {
                    self.guests[h].highlight = true;
                }
            }
        }
    }

    /// slot13 mouse-up (FUN_0043ef70 -> slot24 id1502 drop FUN_00457cb0).
    pub fn on_mouse_up(&mut self, app: &mut App, pos: (f64, f64)) {
        if self.overlay.is_some() {
            return;
        }
        if self.state != STATE_PLAYING && self.state != STATE_CELEBRATE {
            return;
        }
        let Some(gi) = self.dragged else { return };
        self.drop_guest(app, gi, pos);
        self.dragged = None;
        self.hovered_chair = None;
    }

    fn drop_guest(&mut self, app: &mut App, gi: usize, _pos: (f64, f64)) {
        // FUN_00457cb0: seats only on the STORED hovered chair (+0xb90,
        // set by the last slot14 move, occupant already cleared there).
        // The release point itself is never consulted in the binary, and
        // there is no nearest-chair fallback. The guest visible on a
        // chair (snapped during the move) is exactly the hovered one.
        let hovered = self.hovered_chair;
        let orig = self.drag_orig_chair;
        let valid_new = matches!(hovered, Some(h) if Some(h) != orig);
        if let Some((ti, ci)) = hovered.filter(|_| valid_new) {
            // swap: displaced guest moves to the dragged guest's original
            // chair first (FUN_00457cb0 order), then the dragged guest
            // attaches to the target chair
            let other = self.guest_at_chair(ti, ci as i32);
            if let (Some(o), Some((oti, oci))) = (other, orig)
                && o != gi
            {
                self.guest_push(o);
                self.attach_guest(o, oti, oci);
                self.guests[o].pos = self.tables[oti].guest_anchor(oci);
                self.guest_pop(o);
                match self.guests[o].desire {
                    DESIRE_RESEAT => self.reseat_eval(app, Some(o), true),
                    DESIRE_MATCH => self.match_couple_eval(app, o),
                    _ => {}
                }
            }
            self.attach_guest(gi, ti, ci);
            self.drag_orig_chair = None;
            match self.guests[gi].desire {
                DESIRE_RESEAT => self.reseat_eval(app, Some(gi), true),
                DESIRE_MATCH => self.match_couple_eval(app, gi),
                _ => self.seat_evaluate(app, gi, ti, ci),
            }
            return;
        }
        // return to original chair/queue
        if let Some((oti, oci)) = orig {
            self.attach_guest(gi, oti, oci);
            let p = self.tables[oti].guest_anchor(oci);
            self.guests[gi].pos = p;
            self.guests[gi].saved_pos = p;
            self.guest_pop(gi);
        } else {
            self.guests[gi].pos = self.guests[gi].saved_pos;
        }
        self.drag_orig_chair = None;
    }

    pub fn attach_guest(&mut self, gi: usize, ti: usize, ci: usize) {
        self.guests[gi].visible = true;
        self.guests[gi].spawned = true;
        // FUN_0042a4e0 attach branch (clear old slot only if still ours:
        // during swaps the occupant of the target chair is moved first,
        // FUN_00457cb0 order, so its slot must not be wiped here)
        if let Some((oti, oci)) = self.guests[gi].chair
            && (oti != ti || oci != ci)
            && self.tables[oti].occupied[oci] == Some(gi)
        {
            self.tables[oti].occupied[oci] = None;
        }
        self.guests[gi].orig_table = Some(ti);
        self.guests[gi].orig_chair = ci as i32;
        self.tables[ti].occupied[ci] = Some(gi);
        self.guests[gi].table = Some(ti);
        self.guests[gi].chair = Some((ti, ci));
        let p = self.tables[ti].guest_anchor(ci);
        self.guests[gi].pos = p;
        self.guests[gi].saved_pos = p;
        self.queue_clear(gi);
    }

    /// Seating evaluation after attach (FUN_004539d0 body without the
    /// chair-occupancy bookkeeping, which attach_guest already did).
    pub fn seat_evaluate(&mut self, app: &mut App, gi: usize, ti: usize, ci: usize) {
        // reuse seat_guest's evaluation (attach already done by drop path;
        // seat_guest re-attaches idempotently and runs the full evaluation)
        self.seat_guest(app, gi, ti, ci);
    }
}

impl Game {
    fn char_anim(&self, app: &App, g: &Guest) -> String {
        self.char_anim_state(app, g, g.anim, true)
    }

    fn char_anim_state(&self, app: &App, g: &Guest, state: i32, allow_special: bool) -> String {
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
        match state {
            0 => pick(1),
            1 => pick(2),
            2 => pick(3),
            3 => pick(4),
            4 => pick(7),
            5 => pick(5),
            6 => pick(6),
            _ => pick(7),
        }
    }

    /// Logical anim (+0x110) -> sprite anim name. Waitress slot15/16
    /// (FUN_0042f7e0/FUN_0042f8b0): the animatable-map index (+0x1ac,
    /// FUN_0042f990) has the carried-item count ADDED for type != 1 when
    /// the logical anim is nonzero (Quinn never offsets). The sprite lists
    /// (FUN_0042c950 / Quinn ctor) are: 0 idle, 3/6/9/12 + carry =
    /// west/south/north/east{0,1,2}, 15 + carry = ambient variants.
    fn server_anim(&self, srv: &Server) -> String {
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

    pub fn draw(&mut self, app: &mut App) {
        self.textbox_click = None;
        let ctx = app.ctx.clone();
        let bg = self.def.background.clone().unwrap_or_else(|| "images/bg_backyard.jpg".into());
        draw_image_rect(&ctx, app, &bg, 0.0, 0.0, 800.0, 600.0);
        self.draw_stations(app, &ctx);
        self.draw_tables_and_guests(app, &ctx);
        self.draw_guestbook(app, &ctx);
        self.draw_servers(app, &ctx);
        self.draw_problems(app, &ctx);
        self.draw_couple(app, &ctx);
        self.draw_balloons(app, &ctx);
        self.draw_particles_floaters(app, &ctx);
        self.draw_hud(app, &ctx);
        self.draw_drag_highlight(app, &ctx);
        // tutorial textbox / arrow
        if let Some((tx, ty, text, _, _)) = self.tut.as_ref().and_then(|t| t.textbox.clone()) {
            self.draw_textbox(app, &ctx, tx, ty, &text);
        }
        if let Some((ax, ay)) = self.tut.as_ref().and_then(|t| t.arrow) {
            // FUN_0041fca0: pointleft sprite (106x60) setPos(x,y,anchor0), static
            draw_image_rect(&ctx, app, "images/pointleft.png", ax, ay, 106.0, 60.0);
        }
        // Quinn note bubble (FUN_004548d0: quinnbubble sprite setPos(140,
        // 580-h) with noteText child at rel (75,15); freezes sim until clicked)
        if self.note_bubble_open {
            // FUN_004548d0: quinnbubble 370x160 at (140,420), noteText
            // Arial16 child rel (75,15), specialIntroImage sprite at
            // rel (bubbleW-introW-10, 0)
            draw_image(&ctx, app, "images/quinnbubble.png", 140.0, 420.0);
            let intro_key = format!("specialIntroImage{}.{}", self.venue, self.level.unwrap_or(1));
            let intro = app.t(&intro_key);
            // FUN_004548d0: special image at rel (bubbleW-introW-10, 0);
            // text child width = bubbleW-90-local_40 where local_40 is
            // that x offset (0 when no image) -> 280 without image,
            // introW-80 with image. Height = bubbleH-30 = 130.
            let (text_w, has_intro) = if !intro.is_empty() && intro != "#####" && intro != intro_key {
                let (iw, _, irx, iry) = crate::ui::anim_frame_size(app, &intro);
                draw_anim(&ctx, app, &intro, 140.0 + (370.0 - iw - 10.0) + irx, 420.0 + iry, app.time_ms, false);
                // binary formula imgW-80 goes negative for the small
                // special portraits (FG4 30px -> -50: one word per line
                // spilling out of the bubble); floor at 200 so the text
                // stays readable inside the bubble
                ((iw - 80.0).max(200.0), true)
            } else {
                (280.0, false)
            };
            let _ = has_intro;
            rich_text_box(
                &ctx,
                &self.note_text.clone(),
                215.0,
                435.0,
                text_w,
                130.0,
                FONT_ARIAL,
                16.0,
                "#1a1a1a",
                true,
                true,
            );
        }
        match self.overlay {
            Some(Overlay::Pause) => self.draw_pause(app, &ctx),
            Some(Overlay::Shop { from_pause }) => {
                let venue = self.venue;
                // One click buys and closes the shop (original flow)
                let bought = draw_shop(&ctx, app, venue, true).map(|id| buy_upgrade(app, id)).unwrap_or(false);
                // upgrade1.lua chooseok button at (800,600) BR anchor
                if bought
                    || script_button(
                        &ctx,
                        app,
                        (700.0, 556.0, 100.0, 44.0),
                        &app.t("common.ok.label"),
                        BtnKind::GoldLong,
                    )
                {
                    self.overlay = if from_pause { Some(Overlay::Pause) } else { None };
                }
            }
            Some(Overlay::Help { .. }) => {
                let page = match &mut self.overlay {
                    Some(Overlay::Help { page }) => page,
                    _ => unreachable!(),
                };
                if draw_help(&ctx, app, page) {
                    self.overlay = Some(Overlay::Pause);
                }
            }
            None => {
                if self.state == STATE_WIN || self.state == STATE_LOSE {
                    self.draw_complete(app, &ctx);
                }
            }
        }
    }

    fn draw_stations(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // couple head table (TScoreTable setPos(340,180,7)) + cake display table
        draw_image_rect(
            ctx,
            app,
            "images/table/headtable1.png",
            HEADTABLE_RECT.0,
            HEADTABLE_RECT.1,
            HEADTABLE_RECT.2,
            HEADTABLE_RECT.3,
        );
        // (cake display table is drawn after the serving counter
        // below — TCakeTable is created after it in the ctor, so the
        // cake draws on top of the counter's left edge)
        // chef behind serving table
        let chef_anim = if self.time_ms - self.last_chef_pickup_ms < 900.0 {
            "images/character/chef_spin"
        } else if !self.chef_refills.is_empty() {
            "images/character/chef_fast_work"
        } else {
            "images/character/chef_normal"
        };
        draw_anim(ctx, app, chef_anim, CHEF_POS.0, CHEF_POS.1, app.time_ms, false);
        let serving_img = if self.chef_table_tier < 1 {
            "images/table/servingtable_large.png"
        } else {
            "images/table/servingtable_extend.png"
        };
        draw_image_rect(ctx, app, serving_img, SERVING.0, SERVING.1, 282.0, 200.0);
        let mut per_course = [0i32; 3];
        for (course, (cx, cy)) in Self::slot_centers(self.chef_table_tier) {
            let slot = per_course[*course];
            per_course[*course] += 1;
            // TItemTable slot sprites carry the planning-chosen images
            // (game +0x1458 full/empty strings copied to +0xa6c+0xc0 in
            // FUN_00451470; items created by FUN_00434700 use the full)
            let (full, empty) = match course {
                0 => (self.food_images[0].as_str(), self.food_images[1].as_str()),
                1 => (self.food_images[3].as_str(), self.food_images[4].as_str()),
                _ => (self.food_images[6].as_str(), self.food_images[7].as_str()),
            };
            let filled = slot < self.chef_ready[*course];
            draw_image_rect(
                ctx,
                app,
                if filled { full } else { empty },
                SERVING.0 + cx - 25.0,
                SERVING.1 + cy - 40.0,
                50.0,
                40.0,
            );
            // plate hover highlight (TItemTable slot7 FUN_00432e90)
            if filled && Self::in_rect(app.hover, SERVING.0 + cx - 25.0, SERVING.1 + cy - 40.0, 50.0, 40.0) {
                ctx.set_stroke_style_str("#ffd94a");
                ctx.set_line_width(2.5);
                ctx.stroke_rect(SERVING.0 + cx - 25.0, SERVING.1 + cy - 40.0, 50.0, 40.0);
                ctx.set_line_width(1.0);
            }
        }
        // cake display table + TCakeTable cake child sprite (+0xc0,
        // FUN_00402770): planning-chosen cake design (tipped variant
        // while the cake-tip alert is active), reg point at the table
        // surface center; drawn after the serving counter.
        let cake_tip = self.alerts.iter().any(|a| a.category == ALERT_CAKE_TIP && a.active);
        let shake = if cake_tip { ((self.time_ms / 90.0) as i64).rem_euclid(3) as f64 - 1.0 } else { 0.0 };
        draw_image_rect(ctx, app, "images/cake_table.png", CAKE_TABLE.0 + shake, CAKE_TABLE.1, 90.0, 81.0);
        let cake_img = if cake_tip { self.cake_tipped_img.as_str() } else { self.cake_normal_img.as_str() };
        draw_anim(ctx, app, cake_img, CAKE_TABLE.0 + shake + 45.0, CAKE_TABLE.1 + 46.0, app.time_ms, false);
        // menu panel (+0xa98) with chosen course icons; created after the
        // serving/item tables in the ctor, so it draws ON TOP of them.
        // Icons flash for the first 3000ms at 250ms intervals
        // (FUN_00434da0 timers 3000/250 set at planning end).
        draw_image_rect(ctx, app, "images/food/menu.png", MENU_POS.0, MENU_POS.1, 99.0, 130.0);
        let menu_flash = self.time_ms > 3000.0 || ((self.time_ms / 250.0) as i64).rem_euclid(2) == 0;
        if menu_flash {
            let icons = [self.food_images[2].clone(), self.food_images[5].clone(), self.food_images[8].clone()];
            for (i, icon) in icons.iter().enumerate() {
                // Original capture: icons centered horizontally on the
                // 99px panel (centers x≈749), stacked at y≈33/66/99.
                let (ix, iy) = [(33.0, 12.0), (33.0, 45.0), (33.0, 78.0)][i];
                draw_image_rect(ctx, app, icon, MENU_POS.0 + ix, MENU_POS.1 + iy, 32.0, 23.0);
            }
        }
        let use_wine = self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5;
        if use_wine {
            draw_image_rect(ctx, app, "images/table/winetable.png", WINE_TABLE.0, WINE_TABLE.1, 84.0, 90.0);
        }
        // drink/champagne station (+0xad0): one sprite, chosen by the
        // level's numMoodBoosts at load; glasses at (28+i*15, 407+8i),
        // visible for i < numMoodBoosts (ctor loop, max 3 sprites)
        if self.mood_boosts_initial >= 1 {
            draw_image_rect(
                ctx,
                app,
                "images/table/champagnetable.png",
                CHAMPAGNE_TABLE_RECT.0,
                CHAMPAGNE_TABLE_RECT.1,
                CHAMPAGNE_TABLE_RECT.2,
                CHAMPAGNE_TABLE_RECT.3,
            );
            let n = self.mood_boosts.min(3);
            for i in 0..n {
                draw_image_rect(
                    ctx,
                    app,
                    "images/food/champagneglass.png",
                    28.0 + i as f64 * 15.0,
                    407.0 + i as f64 * 8.0,
                    20.0,
                    50.0,
                );
            }
        } else {
            draw_image_rect(
                ctx,
                app,
                "images/table/QuinnsTable.png",
                QUINN_TABLE_RECT.0,
                QUINN_TABLE_RECT.1,
                QUINN_TABLE_RECT.2,
                QUINN_TABLE_RECT.3,
            );
        }
        // speaker idle sprite (+0xb2c) setPos(780,490,-1)
        draw_anim(ctx, app, "images/speaker_idle", SPEAKER_POS.0, SPEAKER_POS.1, app.time_ms, false);
        // music table (+0xa64) anchor3 (814,603)
        draw_image_rect(
            ctx,
            app,
            "images/table/musicTable.png",
            MUSIC_TABLE_RECT.0,
            MUSIC_TABLE_RECT.1,
            MUSIC_TABLE_RECT.2,
            MUSIC_TABLE_RECT.3,
        );
        // DJ/band sprite (+0xb24) setPos(805,605,-1)
        let band_tier = Game::tier_of(app, &[11, 12]);
        if band_tier > 0 {
            draw_anim(ctx, app, "images/band", DJ_POS.0, DJ_POS.1, app.time_ms, false);
        } else {
            draw_anim(ctx, app, "images/character/dj", DJ_POS.0, DJ_POS.1, app.time_ms, false);
        }
        // speaker wire (+0xb34): visible at (633,538) while the alert is up
        let speaker_down = self.alerts.iter().any(|a| a.category == ALERT_SPEAKER && a.active);
        if speaker_down {
            draw_anim(ctx, app, "images/speakerwire", SPEAKER_WIRE_POS.0, SPEAKER_WIRE_POS.1, app.time_ms, false);
        }
        draw_image_rect(ctx, app, "images/table/dishbin.png", DISHBIN.0, DISHBIN.1, 50.0, 85.0);
        // Planning-chosen flower vases (FUN_00451470 tail loop over
        // DAT_0057f760 count=9, positions DAT_0057f764/DAT_0057f788):
        // along the serving counter top edge, the dance-disc corners
        // and one on Quinn's table. Career only.
        if !self.arcade {
            const FLOWER_X: [f64; 9] = [765.0, 708.0, 651.0, 594.0, -24.0, 33.0, 90.0, 147.0, 30.0];
            const FLOWER_Y: [f64; 9] = [175.0, 177.0, 179.0, 175.0, 535.0, 539.0, 543.0, 539.0, 490.0];
            for i in 0..9 {
                draw_image(ctx, app, &self.flowers_img, FLOWER_X[i], FLOWER_Y[i]);
            }
        }
    }

    fn draw_tables_and_guests(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let dragging = self.dragged;
        let chair_img = if Game::tier_of(app, &[5, 19]) > 0 {
            "images/table/chair06".to_string()
        } else {
            self.def.settings.s("chair_image", "images/table/chair")
        };
        // chairs (back row behind tables in original draw order)
        for t in &self.tables {
            for ci in 0..t.occupied.len() {
                let (cx, cy) = t.chair_pos(ci);
                draw_image_rect(ctx, app, &chair_img, cx, cy, 35.0, 30.0);
            }
        }
        // tables + marks (mark child of the table sprite, drawn ON TOP;
        // measured on the original 4.10 capture: the 24x24 mark sits at
        // table rel (floor(w/2)-12, floor(h/2)+3) — centered in the
        // garland oval, NOT at the bitmap center)
        for t in &self.tables {
            draw_image_rect(ctx, app, &t.def.table_image, t.def.x, t.def.y, t.w, t.h);
            draw_image_rect(
                ctx,
                app,
                &t.def.mark_image,
                t.def.x + (t.w / 2.0).floor() - 12.0,
                t.def.y + (t.h / 2.0).floor() + 3.0,
                24.0,
                24.0,
            );
        }
        // seated guests drawn AFTER tables (guests are game-root children
        // added at creation, after the tables from the ctor): anchor
        // Y = boundsY1 + chairH/2 + 9 puts the seated frame's head above
        // the chair back, sitting on the chair at the table edge.
        for gi in 0..self.guests.len() {
            if Some(gi) == dragging {
                continue;
            }
            if self.guests[gi].table.is_some() && self.guests[gi].visible {
                self.draw_guest(app, ctx, gi, 0.0);
                // Table item sprite (guest +0x1bc, FUN_0042a350): gift
                // rests on the table from its desire activation until
                // pickup; a served dish sits on its plate on the table
                // only while the guest is eating it (anim 2) — food
                // does NOT appear at desire time, only in the bubble.
                let (desire, anim, phase, pos, food) = {
                    let g = &self.guests[gi];
                    (
                        g.desire,
                        g.anim,
                        g.phase,
                        g.pos,
                        [g.food_images[0].clone(), g.food_images[3].clone(), g.food_images[6].clone()],
                    )
                };
                let table_item_visible = match desire {
                    DESIRE_GIFT | DESIRE_MUSIC => phase == PHASE_ACTIVE,
                    DESIRE_APPETIZER | DESIRE_DINNER | DESIRE_CAKE => anim == 2,
                    _ => false,
                };
                if table_item_visible {
                    // food items sit ON their plate on the table
                    // (full plate images); gift/music have no plate
                    let img: Option<String> = match desire {
                        DESIRE_GIFT => Some("images/food/item_gift.png".into()),
                        DESIRE_APPETIZER => Some(food[0].clone()),
                        DESIRE_DINNER => Some(food[1].clone()),
                        DESIRE_CAKE => Some(food[2].clone()),
                        DESIRE_MUSIC => Some("images/food/item_list.png".into()),
                        _ => None,
                    };
                    if let Some(img) = img {
                        let iw = app.assets.image(&img).map(|im| im.width() as f64).unwrap_or(match desire {
                            DESIRE_GIFT => 26.0,
                            DESIRE_MUSIC => 20.0,
                            _ => 32.0,
                        });
                        draw_image_rect(
                            ctx,
                            app,
                            &img,
                            pos.0 - iw / 2.0 + 2.0,
                            pos.1 - 13.0,
                            iw,
                            app.assets.image(&img).map(|im| im.height() as f64).unwrap_or(28.0),
                        );
                    }
                }
            }
        }
        // standing/queue/dancing/dragged guests sorted by y
        let mut others: Vec<usize> = (0..self.guests.len())
            .filter(|&gi| Some(gi) != dragging && self.guests[gi].visible && self.guests[gi].table.is_none())
            .collect();
        others.sort_by(|a, b| {
            self.guests[*a].pos.1.partial_cmp(&self.guests[*b].pos.1).unwrap_or(std::cmp::Ordering::Equal)
        });
        for gi in others {
            self.draw_guest(app, ctx, gi, 0.0);
        }
        if let Some(gi) = dragging {
            self.draw_guest(app, ctx, gi, 0.0);
        }
    }

    fn draw_guest(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d, gi: usize, lift: f64) {
        let (vis, anim) = {
            let g = &self.guests[gi];
            if !g.visible {
                return;
            }
            // while snapped onto a free chair during drag, preview the
            // seated pose (anim 6) the guest will have after the drop,
            // instead of towering standing between seated guests
            let snapped = self.dragged == Some(gi) && self.hovered_chair.is_some();
            let anim = if snapped { self.char_anim_state(app, g, 6, false) } else { self.char_anim(app, g) };
            (true, anim)
        };
        let _ = vis;
        if anim.is_empty() {
            return;
        }
        // FUN_00462790 DoAnim build on anim change: advance jitter cycle
        if self.guests[gi].last_anim_name != anim {
            let j = self.next_anim_jitter();
            self.guests[gi].anim_jitter = j;
            self.guests[gi].last_anim_name = anim.clone();
        }
        let g = &self.guests[gi];
        let base_delay = app.assets.anim(&anim).map(|a| a.delay).unwrap_or(60);
        let delay = (base_delay + g.anim_jitter as i64).max(1) as f64;
        let t = app.time_ms + g.anim_off;
        draw_anim_ex(ctx, app, &anim, g.pos.0, g.pos.1 - lift, t, g.pos.0 < g.saved_pos.0 && g.table.is_none(), delay);
    }

    fn draw_servers(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        {
            let q = &self.quinn;
            let anim = self.server_anim(q);
            let cycle = self.anim_cycle_ms(app, q);
            let t = if q.anim_loop {
                app.time_ms - q.anim_t0
            } else {
                (app.time_ms - q.anim_t0).min((cycle - 1.0).max(0.0))
            };
            let qdelay = (app.assets.anim(&anim).map(|a| a.delay).unwrap_or(60) + q.anim_jitter as i64).max(1) as f64;
            draw_anim_ex(ctx, app, &anim, q.pos.0, q.pos.1, t, q.flip, qdelay);
        }
        // FUN_0042d410: carried-item sprite offsets per direction code
        // (+0x108: 0 west, 1 south, 2 north, 3 east, 4 default), dumped
        // from DAT_0057e8c0 (single item) / DAT_0057e8e8 + DAT_0057e910.
        const CARRY_ONE: [(f64, f64); 5] = [(25.0, -74.0), (28.0, -74.0), (-28.0, -72.0), (30.0, -76.0), (25.0, -74.0)];
        const CARRY_TWO_A: [(f64, f64); 5] =
            [(25.0, -74.0), (28.0, -74.0), (-28.0, -72.0), (32.0, -80.0), (25.0, -74.0)];
        const CARRY_TWO_B: [(f64, f64); 5] =
            [(-26.0, -80.0), (-25.0, -74.0), (34.0, -74.0), (-20.0, -74.0), (-28.0, -74.0)];
        for (i, srv) in self.servers.iter().enumerate() {
            let anim = self.server_anim(srv);
            let (sx, sy) = srv.pos;
            let cycle = self.anim_cycle_ms(app, srv);
            let t = if srv.anim_loop {
                app.time_ms - srv.anim_t0
            } else {
                (app.time_ms - srv.anim_t0).min((cycle - 1.0).max(0.0))
            };
            let sdelay = (app.assets.anim(&anim).map(|a| a.delay).unwrap_or(60) + srv.anim_jitter as i64).max(1) as f64;
            draw_anim_ex(ctx, app, &anim, sx, sy, t, srv.flip, sdelay);
            let dc = srv.dir_code.clamp(0, 4) as usize;
            let both = srv.carrying[0].is_some() && srv.carrying[1].is_some();
            for (ci, carry) in srv.carrying.iter().enumerate() {
                if let Some(c) = carry {
                    // FUN_0042d410 only positions items when slot 0 is held;
                    // slot 0 always fills first here, so ci matches.
                    let (ox, oy) =
                        if both { if ci == 0 { CARRY_TWO_A[dc] } else { CARRY_TWO_B[dc] } } else { CARRY_ONE[dc] };
                    // carried item sprite keeps the full planning image
                    // it was created with (FUN_00434700), not a generic icon.
                    // FUN_0042d410 offsets are the item sprite's CENTER
                    // (reg point) relative to the server's reg point:
                    // plates sit right in her hands, one per hand when
                    // carrying two (no tray sprite in the original).
                    let icon = match c {
                        CarryKind::Appetizer => self.food_images[0].clone(),
                        CarryKind::Dinner => self.food_images[3].clone(),
                        CarryKind::Cake => self.food_images[6].clone(),
                        _ => c.icon().to_string(),
                    };
                    match app.assets.image(&icon) {
                        Some(im) => {
                            let (iw, ih) = (im.width() as f64, im.height() as f64);
                            draw_image_rect(ctx, app, &icon, sx + ox - iw / 2.0, sy + oy - ih / 2.0, iw, ih);
                        }
                        None => draw_image(ctx, app, &icon, sx + ox - 25.0, sy + oy - 20.0),
                    }
                }
            }
            if self.servers.len() > 1 && i == self.active_server {
                let bob = ((app.time_ms / 300.0) as i64).rem_euclid(2) as f64 * 3.0;
                draw_image_rect(ctx, app, "images/YellowArrow.png", sx - 40.0, sy - 138.0 - bob, 80.0, 25.0);
            }
        }
    }

    /// GuestBook (game +0xaa0 at (0,440), FUN_00431ab0): the "guestbk"
    /// background sprite is absent from the original pack, so the
    /// whole subtree (Welcome! text at rel (30,25), four item icons
    /// at y=67) never renders in the original.
    fn draw_guestbook(&mut self, _app: &mut App, _ctx: &CanvasRenderingContext2d) {
        // The guestbk sprite is absent from the original pack, so the
        // whole GuestBook subtree (Welcome! text + item icons) is
        // invisible in the original — confirmed on captures (bottom
        // left shows only the champagne table, Quinn/Flo, flowers and
        // optionally the boostmeter cannon). Nothing to draw here.
    }

    fn draw_problems(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let t = app.time_ms;
        let alerts: Vec<(i32, AlertKind, (f64, f64), i32, f64)> = self
            .alerts
            .iter()
            .filter(|a| a.active)
            .map(|a| (a.category, a.kind, a.pos, a.uid, a.active_since))
            .collect();
        let enter_dur = |app: &App, name: &str| -> f64 {
            app.assets.anim(name).map(|a| a.delay.max(1) as f64 * a.seq.len().max(1) as f64).unwrap_or(0.0)
        };
        for (cat, kind, (x, y), uid, since) in alerts {
            let age = if since >= 0.0 { t - since } else { 1e9 };
            match kind {
                AlertKind::Dog => {
                    // enter (dogenter) -> bark loop (dogbarkloop)
                    let enter = "images/Problems/dog/dogenter";
                    if age < enter_dur(app, enter) {
                        draw_anim(ctx, app, enter, x, y, age, false);
                    } else {
                        draw_anim(ctx, app, "images/Problems/dog/dogbarkloop", x, y, t, false);
                    }
                }
                AlertKind::Bridesmaids => {
                    // enter1..3 (by uid) -> fight loop
                    let enter = format!("images/Problems/Fight/enter{}", (uid.rem_euclid(3) + 1));
                    if age < enter_dur(app, &enter) {
                        draw_anim(ctx, app, &enter, x, y, age, false);
                    } else {
                        draw_anim(ctx, app, "images/Problems/Fight/fight1", x, y, t, false);
                    }
                }
                AlertKind::Bees => {
                    draw_image_rect(ctx, app, "fx/bee.png", x - 12.0, y + 8.0, 24.0, 24.0);
                }
                _ => {}
            }
            let _ = cat;
            if !matches!(kind, AlertKind::Tissue | AlertKind::Coffee) {
                // FUN_00415800: balloon sprite setPos(param6,param7) top-left
                // (speaker (633,538), cake (465,80), bridesmaids (635,324),
                // dog (20,140)); dynamic 2000: (x+120, y-30). Balloon wobbles
                // ±2px every 0.4s (FUN_00414910 accum +0x58 vs _DAT_00532250=0.4).
                let seed = ((t / 400.0) as i64).wrapping_add(uid as i64 * 7919);
                let wx = (((seed.wrapping_mul(2654435761) >> 8) % 5) - 2) as f64;
                let wy = (((seed.wrapping_mul(40503) >> 8) % 5) - 2) as f64;
                if cat == ALERT_DYNAMIC {
                    // centered on the problem itself (chef fire / bees),
                    // not offset to the right of it
                    draw_image_rect(
                        ctx,
                        app,
                        "images/quinn_alert_balloon.png",
                        x - 45.0 + wx,
                        y - 45.0 + wy,
                        90.0,
                        90.0,
                    );
                } else if kind == AlertKind::Dog {
                    // centered on the dog sprite bounds
                    let (fw, fh, frx, fry) = crate::ui::anim_frame_size(app, "images/Problems/dog/dogbarkloop");
                    let (cx, cy) = (x - frx + fw / 2.0, y - fry + fh / 2.0);
                    draw_image_rect(
                        ctx,
                        app,
                        "images/quinn_alert_balloon.png",
                        cx - 45.0 + wx,
                        cy - 45.0 + wy,
                        90.0,
                        90.0,
                    );
                } else {
                    draw_image_rect(ctx, app, "images/quinn_alert_balloon.png", x + wx, y + wy, 90.0, 90.0);
                }
            }
        }
    }

    fn draw_couple(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let t = app.time_ms;
        let mood = match self.mood {
            0 => "happy",
            1 => "normal",
            2 => "angry",
            _ => "mad",
        };
        let v = self.venue.min(4);
        // bride/groom are TScoreTable children at relative (90,53)/(126,53);
        // bridezilla stage: bride sprite jittered randomly each tick
        // (FUN_00438de0 when +0x18c set)
        // bride jitter: stage 3 latched (FUN_00438de0 top) or stage 2 with
        // happiness ratio < 0.17 (FUN_00436e50 < _DAT_00535498)
        let ratio_now = if self.happiness_max > 0.0 { self.happiness / self.happiness_max } else { 1.0 };
        let (bjx, bjy) = if self.mood == 3 || (self.mood == 2 && ratio_now < 0.17) {
            let h = ((t / 40.0) as i64).wrapping_mul(2654435761);
            ((((h >> 8) % 5) - 2) as f64, (((h >> 16) % 5) - 2) as f64)
        } else {
            (0.0, 0.0)
        };
        // FUN_004387e0 (all-guests-dancing finale / debug 'd'): bride/
        // groom sprites hidden, bg_genericdance at (490,520). Fired from
        // FUN_00446490's tail when the LAST guest is sent to dance —
        // not at celebrate-state entry (last cake delivery), while the
        // last guest is still eating.
        let all_dancing = !self.arcade && !self.guests.is_empty() && self.guests.iter().all(|g| g.phase == PHASE_DONE);
        if all_dancing || t < self.debug_dance_until {
            draw_anim(ctx, app, "images/character/Brides and Grooms/bg_genericdance", 490.0, 520.0, t, false);
            return;
        }
        draw_anim(
            ctx,
            app,
            &format!("images/character/Brides and Grooms/bfg{v}_{mood}"),
            COUPLE_BRIDE_POS.0 + bjx,
            COUPLE_BRIDE_POS.1 + bjy,
            t,
            false,
        );
        draw_anim(
            ctx,
            app,
            &format!("images/character/Brides and Grooms/gmg{v}_{mood}"),
            COUPLE_GROOM_POS.0,
            COUPLE_GROOM_POS.1,
            t,
            false,
        );
        // couple speech THintBox (+0x118, FUN_00437c20): thoughtballoon
        // 238x82 at scoreboard rel (-70,0) => abs (167,57); Arial12 text
        // child rel (60,-4) size 198x42 align center+middle
        if let Some((text, until)) = self.couple_speech.clone()
            && t < until
        {
            draw_image(ctx, app, "backgrounds/thoughtballoon.png", HEADTABLE_RECT.0 - 70.0, HEADTABLE_RECT.1);
            rich_text_box(
                ctx,
                &text,
                HEADTABLE_RECT.0 - 70.0 + 60.0,
                HEADTABLE_RECT.1 - 4.0,
                198.0,
                42.0,
                FONT_ARIAL,
                12.0,
                "#1a1a1a",
                true,
                true,
            );
        }
    }

    fn draw_balloons(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        for gi in 0..self.guests.len() {
            let g = &self.guests[gi];
            if !g.visible || g.phase == PHASE_DONE {
                continue;
            }
            if self.dragged == Some(gi) {
                continue;
            }
            // Desire bubbles are STATIC in the original (no rising FX):
            // the persistent bubble simply appears at activation.
            let (gx, gy) = g.pos;
            // FUN_0042a7d0 bubble position: frame bounds + type/state offsets
            let anim_name = self.char_anim(app, g);
            let (_fw, _fh, regx, regy) = crate::ui::anim_frame_size(app, &anim_name);
            let seated_range = g.anim_seated_range();
            let (mut bx, by) =
                if seated_range { (gx - regx - 6.0, gy - regy - 37.0) } else { (gx - regx - 2.0, gy - regy - 42.0) };
            let seated = g.table.is_some();
            let stage0 = g.patience_max > 0.0 && g.patience < g.patience_max / 3.0;
            bx += match g.guest_type {
                2 => {
                    if seated {
                        0.0
                    } else {
                        6.0
                    }
                }
                5 => {
                    if seated {
                        1.0
                    } else if stage0 {
                        13.0
                    } else {
                        1.0
                    }
                }
                7 => {
                    if seated {
                        0.0
                    } else {
                        2.0
                    }
                }
                8 => {
                    if seated {
                        18.0
                    } else {
                        6.0
                    }
                }
                9 if seated => 1.0,
                _ => 0.0,
            };
            let lift = 0.0;
            let _ = lift;
            // FUN_0042a7d0 tail: patience stage 0 (patience < max/3)
            // jitters the bubble by rand()%2-1 px on both axes
            let (bx, by) = if stage0 {
                let t = app.time_ms;
                let seed = ((t / 400.0) as i64).wrapping_add(gi as i64 * 7919);
                let jx = (seed.wrapping_mul(2654435761) >> 8).rem_euclid(2) - 1;
                let jy = (seed.wrapping_mul(40503) >> 8).rem_euclid(2) - 1;
                (bx + jx as f64, by + jy as f64)
            } else {
                (bx, by)
            };
            if g.table.is_some() {
                // seated: stage bubble bg (FUN_00429680 guestbubble_* by
                // patience stage, same as queue) at frameTL+(-10,-45)
                // (FUN_00429ec0); desire icon = item_* sprite at the
                // FUN_0042a7d0 position (bx,by), rel bg = (+4,+8)+type
                // offsets, natural size (32x23 items center in 42x42)
                let icon_opt: Option<String> = match g.desire {
                    // seated gift desire has NO bubble: the gift box
                    // rests on the table (table item sprite above)
                    DESIRE_GIFT => None,
                    DESIRE_APPETIZER => Some(g.food_images[2].clone()),
                    DESIRE_DINNER => Some(g.food_images[5].clone()),
                    DESIRE_CAKE => Some(g.food_images[8].clone()),
                    DESIRE_MUSIC => Some("images/food/item_list.png".into()),
                    DESIRE_DRINK => Some("images/food/wineglass_icon.png".into()),
                    DESIRE_RESEAT => Some("images/guestbubble_alert_reseat.png".into()),
                    DESIRE_TISSUE => Some("images/tissuesIcon.png".into()),
                    DESIRE_COFFEE => Some("images/coffeeIcon.png".into()),
                    DESIRE_MATCH => Some("images/guestbubble_alert_reseat.png".into()),
                    _ => None,
                };
                if let Some(icon) = icon_opt
                    && g.phase == PHASE_ACTIVE
                {
                    // The bubble is only shown once its icon can
                    // actually be drawn (never an empty white bubble),
                    // and the icon is centered inside the balloon
                    // (scaled to fit: tissue/coffee icons are bigger
                    // than the 42x42 balloon at natural size).
                    let icon_anim = app.assets.anim(&icon).is_some();
                    let icon_img = if icon_anim { None } else { app.assets.image(&icon) };
                    let icon_ready = if icon_anim {
                        app.assets
                            .anim(&icon)
                            .and_then(|a| a.sheet.as_deref().map(|s| app.assets.image(s).is_some()))
                            .unwrap_or(false)
                    } else {
                        icon_img.is_some()
                    };
                    if !icon_ready {
                        app.assets.request(&icon);
                    } else {
                        let frac =
                            if g.patience_max > 0.0 { (g.patience / g.patience_max).clamp(0.0, 1.0) } else { 1.0 };
                        let reseat = matches!(g.desire, DESIRE_MUSIC | DESIRE_DRINK | DESIRE_RESEAT);
                        let balloon = if frac < 1.0 / 3.0 {
                            if reseat {
                                "images/guestbubble_alert_reseat.png"
                            } else {
                                "images/guestbubble_alert0003.png"
                            }
                        } else if frac < 2.0 / 3.0 {
                            if reseat {
                                "images/guestbubble_warning_reseat.png"
                            } else {
                                "images/guestbubble_warning.png"
                            }
                        } else if reseat {
                            "images/guestbubble_normal_reseat.png"
                        } else {
                            "images/guestbubble_normal.png"
                        };
                        let (ball_x, ball_y) = (gx - regx - 10.0, gy - regy - 45.0);
                        draw_image(ctx, app, balloon, ball_x, ball_y);
                        let (bcx, bcy) = (ball_x + 21.0, ball_y + 21.0);
                        if icon_anim {
                            draw_anim(ctx, app, &icon, bcx, bcy, app.time_ms + g.anim_off, false);
                        } else if let Some(img) = icon_img {
                            let (iw, ih) = (img.width() as f64, img.height() as f64);
                            let scale = (36.0 / iw).min(36.0 / ih).min(1.0);
                            draw_image_rect(
                                ctx,
                                app,
                                &icon,
                                bcx - iw * scale / 2.0,
                                bcy - ih * scale / 2.0,
                                iw * scale,
                                ih * scale,
                            );
                        }
                    }
                }
            } else if g.spawned {
                // queue balloon (FUN_00429680): stage = patience/(max/3)
                // 0 alert / 1 warning / 2 normal; reseat variants when the
                // desire is music(5)/drink(6)/reseat(7)
                let frac = if g.patience_max > 0.0 { (g.patience / g.patience_max).clamp(0.0, 1.0) } else { 1.0 };
                let reseat = matches!(g.desire, DESIRE_MUSIC | DESIRE_DRINK | DESIRE_RESEAT);
                let balloon = if frac < 1.0 / 3.0 {
                    if reseat { "images/guestbubble_alert_reseat.png" } else { "images/guestbubble_alert0003.png" }
                } else if frac < 2.0 / 3.0 {
                    if reseat { "images/guestbubble_warning_reseat.png" } else { "images/guestbubble_warning.png" }
                } else if reseat {
                    "images/guestbubble_normal_reseat.png"
                } else {
                    "images/guestbubble_normal.png"
                };
                // Only show the balloon once its icon can be drawn
                // (never an empty white bubble); icons are centered.
                let draw_balloon = |ctx: &CanvasRenderingContext2d, app: &App| {
                    draw_image_rect(ctx, app, balloon, bx, by, 42.0, 42.0);
                };
                let mut icon_drawn = false;
                if let Some(icon) = &g.match_icon {
                    if let Some(anim) = app.assets.anim(icon) {
                        let sheet_ready = anim.sheet.as_deref().map(|s| app.assets.image(s).is_some()).unwrap_or(false);
                        if sheet_ready {
                            draw_balloon(ctx, app);
                            draw_anim(ctx, app, icon, bx + 21.0, by + 21.0, app.time_ms + g.anim_off, false);
                            icon_drawn = true;
                        } else if let Some(s) = anim.sheet.as_deref() {
                            app.assets.request(s);
                        }
                    } else if let Some(img) = app.assets.image(icon) {
                        // static table-mark logos (item_mark*.png) are not anims
                        draw_balloon(ctx, app);
                        let (iw, ih) = (img.width() as f64, img.height() as f64);
                        draw_image_rect(ctx, app, icon, bx + 21.0 - iw / 2.0, by + 21.0 - ih / 2.0, iw, ih);
                        icon_drawn = true;
                    } else {
                        app.assets.request(icon);
                    }
                } else if let Some(mt) = Some(g.match_type) {
                    if (0..=9).contains(&mt) {
                        if let Some(icon) = app.data.basic.char_img.get(mt as usize).and_then(|v| v.first())
                            && let Some(anim) = app.assets.anim(icon)
                        {
                            let sheet_ready =
                                anim.sheet.as_deref().map(|s| app.assets.image(s).is_some()).unwrap_or(false);
                            if sheet_ready {
                                draw_balloon(ctx, app);
                                draw_anim(ctx, app, icon, bx + 21.0, by + 21.0, app.time_ms + g.anim_off, false);
                            }
                        }
                    } else if app.assets.image("images/heart.png").is_some() {
                        draw_balloon(ctx, app);
                        draw_image_rect(ctx, app, "images/heart.png", bx + 21.0 - 15.0, by + 21.0 - 15.0, 30.0, 30.0);
                        icon_drawn = true;
                    } else {
                        app.assets.request("images/heart.png");
                    }
                }
                // Anti-companion guests (stored matchType 20..99) carry
                // the forbidden symbol over their face icon for as long
                // as the bubble shows (the spawn FX shows it too, but it
                // must persist — FUN_00443560 cases 5/0xd cross child).
                if icon_drawn && (20..100).contains(&g.match_type) {
                    if app.assets.image("images/cross.png").is_some() {
                        draw_image_rect(ctx, app, "images/cross.png", bx + 21.0 - 18.0, by + 21.0 - 18.0, 36.0, 36.0);
                    } else {
                        app.assets.request("images/cross.png");
                    }
                }
            }
        }
    }

    fn draw_particles_floaters(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // Desire bubbles are STATIC in the original (verified): no
        // rising/fading FX above heads — the persistent bubble in
        // draw_balloons is the whole effect.
        let now = self.time_ms;
        ctx.set_global_alpha(1.0);
        for p in &self.particles {
            let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
            ctx.set_global_alpha(alpha);
            match p.kind {
                ParticleKind::Heart => {
                    draw_image_rect(
                        ctx,
                        app,
                        "images/heart.png",
                        p.x - p.size,
                        p.y - p.size,
                        p.size * 2.0,
                        p.size * 2.0,
                    );
                }
                ParticleKind::Bee => {
                    draw_image_rect(ctx, app, "fx/bee.png", p.x - 8.0, p.y - 8.0, 16.0, 16.0);
                }
                ParticleKind::Confetti => {
                    // confetti texture (pfx_confetti_*), rotated; size<=1.5
                    // is the Lua InitScale range of the blaster burst
                    let side = if p.size <= 1.5 { 44.0 * p.size } else { 26.0 };
                    ctx.save();
                    let _ = ctx.translate(p.x, p.y);
                    let _ = ctx.rotate(p.rot);
                    draw_image_rect(ctx, app, "fx/confetti.png", -side / 2.0, -side / 2.0, side, side);
                    ctx.restore();
                }
                ParticleKind::Sparkle if p.size <= 1.5 => {
                    // fx_guest_is_happier (pfx_sparkle_medium): sparkle2
                    // texture, scale 0.5..1.0 shrinking/fading over life
                    let side = 34.0 * p.size * (0.35 + 0.65 * alpha);
                    draw_image_rect(ctx, app, "fx/sparkle2.png", p.x - side / 2.0, p.y - side / 2.0, side, side);
                }
                ParticleKind::Sparkle | ParticleKind::Star => {
                    ctx.set_fill_style_str(p.color);
                    ctx.fill_rect(p.x - 1.5, p.y - p.size, 3.0, p.size * 2.0);
                    ctx.fill_rect(p.x - p.size, p.y - 1.5, p.size * 2.0, 3.0);
                }
                ParticleKind::Flame => {
                    ctx.set_fill_style_str(p.color);
                    ctx.begin_path();
                    let _ = ctx.ellipse(p.x, p.y, p.size * 0.7, p.size, 0.0, 0.0, std::f64::consts::TAU);
                    ctx.fill();
                }
                ParticleKind::Note => {
                    if !draw_text_mvec_left(ctx, FONT_COMIC, 16.0, p.color, p.x, p.y, "♪") {
                        ctx.set_font("16px serif");
                        ctx.set_fill_style_str(p.color);
                        let _ = ctx.fill_text("♪", p.x, p.y);
                    }
                }
            }
            ctx.set_global_alpha(1.0);
        }
        // red checkmark anims (FUN_0043cfd0): play once at the
        // destination's bottom-right corner on select / put-down
        self.checkmarks.retain(|&(_, _, born)| now - born < 400.0);
        let checks: Vec<(f64, f64, f64)> = self.checkmarks.clone();
        for (cx_, cy_, born) in checks {
            let age = now - born;
            let _ = draw_anim_ex(ctx, app, "images/checkmark", cx_, cy_, age, false, 60.0);
        }
        for f in &self.floaters {
            let age = (self.time_ms - f.born) / 1300.0;
            ctx.set_global_alpha((1.0 - age).clamp(0.0, 1.0));
            // score floaters may be two-line ("Entrée\n+20")
            for (li, line) in f.text.split('\n').enumerate() {
                draw_centered_text(
                    ctx,
                    line,
                    f.x,
                    f.y + li as f64 * 19.0,
                    &format!("700 17px {}", FONT_COMIC),
                    &f.color,
                );
            }
            ctx.set_global_alpha(1.0);
        }
    }

    /// Cheatmode-gated state dump for automated playthrough testing
    /// (written to localStorage by lib.rs; unused in normal play).
    pub fn debug_json(&self, app: &App) -> String {
        let carry_name = |c: Option<CarryKind>| match c {
            Some(CarryKind::Appetizer) => "\"app\"",
            Some(CarryKind::Dinner) => "\"din\"",
            Some(CarryKind::Cake) => "\"cake\"",
            Some(CarryKind::Gift) => "\"gift\"",
            Some(CarryKind::MusicSheet) => "\"sheet\"",
            Some(CarryKind::Drink) => "\"drink\"",
            None => "null",
        };
        let mut s = String::with_capacity(8192);
        s.push_str(&format!(
            "{{\"time\":{},\"score\":{},\"state\":{},\"chain\":{},\"chain_kind\":{},\"mood_boosts\":{},\"hint_ready\":{},\"paused\":{},\"active\":{},\"quinn_sel\":{},\"guests\":[",
            self.time_ms as i64, self.score, self.state, self.chain_count,
            self.chain_kind.unwrap_or(-1), self.mood_boosts,
            self.hint_timer > 59999.0, self.overlay.is_some(), self.active_server,
            self.quinn_selected as i32
        ));
        for (i, g) in self.guests.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let (bx1, by1, bx2, by2) = self.guest_bounds(app, i);
            let (hw, hh, hrx, hry) = Self::frame_dims_at(app, &self.char_anim(app, g), app.time_ms, 0.0);
            let (hx1, hy1, hx2, hy2) = (g.pos.0 - hrx, g.pos.1 - hry, g.pos.0 - hrx + hw, g.pos.1 - hry + hh);
            s.push_str(&format!(
                "{{\"id\":{},\"x\":{},\"y\":{},\"desire\":{},\"phase\":{},\"anim\":{},\"course\":{},\"table\":{},\"chair\":{},\"type\":{},\"match\":{},\"pat\":{:.0},\"patmax\":{:.0},\"click\":[{:.0},{:.0}],\"b\":[{:.0},{:.0},{:.0},{:.0}],\"hb\":[{:.0},{:.0},{:.0},{:.0}],\"an\":\"{}\",\"vis\":{},\"spn\":{}}}",
                i, g.pos.0 as i64, g.pos.1 as i64, g.desire, g.phase, g.anim, g.course_idx,
                g.table.map(|t| t as i64).unwrap_or(-1),
                g.chair.map(|c| c.1 as i64).unwrap_or(-1),
                g.guest_type, g.match_type, g.patience, g.patience_max,
                g.pos.0 as i64, (g.pos.1 - 40.0) as i64,
                bx1, by1, bx2, by2,
                hx1, hy1, hx2, hy2,
                self.char_anim(app, g).replace(['\\', '"'], ""),
                g.visible as i32, g.spawned as i32
            ));
        }
        s.push_str("],\"servers\":[");
        let mut first = true;
        let mut push_srv = |s: &mut String, srv: &Server| {
            if !first {
                s.push(',');
            }
            first = false;
            s.push_str(&format!(
                "{{\"carry\":[{},{}],\"q\":{},\"x\":{},\"y\":{}}}",
                carry_name(srv.carrying[0]),
                carry_name(srv.carrying[1]),
                srv.queue.len(),
                srv.pos.0 as i64,
                srv.pos.1 as i64
            ));
        };
        for srv in &self.servers {
            push_srv(&mut s, srv);
        }
        push_srv(&mut s, &self.quinn);
        s.push_str("],\"alerts\":[");
        for (i, a) in self.alerts.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let (cx, cy) = if a.category == ALERT_DYNAMIC { a.pos } else { (a.pos.0 + 45.0, a.pos.1 + 45.0) };
            s.push_str(&format!(
                "{{\"cat\":{},\"active\":{},\"click\":[{:.0},{:.0}]}}",
                a.category, a.active as i32, cx, cy
            ));
        }
        s.push_str("],\"slots\":[");
        for (i, (c, (cx, cy))) in Self::slot_centers(self.chef_table_tier).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{{\"c\":{},\"x\":{:.0},\"y\":{:.0}}}", c, 518.0 + cx, 30.0 + cy - 20.0));
        }
        let tb = self.textbox_click.or(if self.note_bubble_open { Some((325.0, 500.0)) } else { None });
        let wine = if self.def.extra.use_wine_table.unwrap_or(0.0) > 0.5 { "[758,295]" } else { "null" };
        let cannon = if self.hint_enabled { "[162,515]" } else { "null" };
        s.push_str("],\"chairs\":[");
        {
            let mut first_ch = true;
            for (ti, t) in self.tables.iter().enumerate() {
                let _ = ti;
                for ci in 0..t.occupied.len() {
                    let (ax, ay) = t.guest_anchor(ci);
                    if !first_ch {
                        s.push(',');
                    }
                    first_ch = false;
                    s.push_str(&format!(
                        "{{\"ti\":{},\"ci\":{},\"ax\":{:.0},\"ay\":{:.0},\"tid\":{}}}",
                        ti, ci, ax, ay, t.def.table_id
                    ));
                }
            }
        }
        s.push_str(&format!(
            "],\"ready\":[{},{},{}],\"textbox\":{},\"tut\":{},\"stations\":{{\"wine\":{},\"dj\":[745,552],\"couple\":[340,150],\"dishbin\":[769,396],\"champagne\":[50,470],\"cannon\":{}}}}}",
            self.chef_ready[0], self.chef_ready[1], self.chef_ready[2],
            match tb { Some((x, y)) => format!("[{:.0},{:.0}]", x, y), None => "null".to_string() },
            match &self.tut {
                Some(t) => format!(
                    "{{\"cur\":\"{}\",\"rp\":{},\"rc\":{},\"pause_pickup\":{},\"pause_seating\":{},\"done\":{}}}",
                    t.current.replace(['\\', '"'], ""), t.restrict_pickup, t.restrict_chair,
                    t.pause_server_pickup as i32, t.pause_seating as i32, t.done as i32
                ),
                None => "null".to_string(),
            },
            wine, cannon
        ));
        s
    }

    fn draw_textbox(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d, x: f64, y: f64, text: &str) {
        // THintBox (FUN_004200d0 ctor): hintbg.png 300x200, Arial15 text
        // child rel (68,45) size 175x118 align center+middle
        // (FUN_004373c0), positioned by FUN_0041e6c0 setPos(x,y)
        let dest_x = x.clamp(0.0, 800.0 - 300.0);
        let dest_y = y.clamp(0.0, 600.0 - 200.0);
        self.textbox_click = Some((dest_x + 150.0, dest_y + 100.0));
        draw_image(ctx, app, "backgrounds/hintbg.png", dest_x, dest_y);
        rich_text_box(ctx, text, dest_x + 68.0, dest_y + 45.0, 175.0, 118.0, FONT_ARIAL, 15.0, "#1a1a1a", true, true);
    }

    fn draw_drag_highlight(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        let Some(gi) = self.dragged else { return };
        // highlight/heart show exactly on the stored hovered chair
        // (+0xb90) — the same chair the drop will seat on
        if let Some((ti, ci)) = self.hovered_chair {
            let cp = self.tables[ti].chair_pos(ci);
            let t = self.guests[gi].guest_type;
            if let Some(hl) = app.data.basic.guest_highlight_images.get(t.max(0) as usize) {
                draw_anim(ctx, app, hl, cp.0, cp.1 + 4.0, app.time_ms, false);
            }
            let mt = self.guests[gi].match_type;
            let ok = if mt == -1 {
                true
            } else if (0..10).contains(&mt) {
                self.match_eval(gi, self.guest_at_chair(ti, ci as i32 - 1)) > 0
                    || self.match_eval(gi, self.guest_at_chair(ti, ci as i32 + 1)) > 0
            } else if mt >= 100 {
                mt - 100 == self.tables[ti].def.table_id as i32
            } else {
                true
            };
            if ok {
                draw_image_rect(ctx, app, "images/heart.png", cp.0 - 14.0, cp.1 - 96.0, 28.0, 26.0);
            }
        }
    }

    fn draw_hud(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // TStatusWidget (FUN_0043aa10 + Lua StatusWidget table):
        // bg (0,0), goal (23,5), score (24,48), level (28,76), meter (133,54)
        draw_image(ctx, app, "images/UI/UI_BG.png", 0.0, 0.0);
        // TStatusWidget texts are Arial (FUN_00436ab0/368f0/43aa10):
        // goal arial15 align4 (center) box 120x25 at (23,5); score arial20
        // align5 box 80x20 at (24,48); level arial15 align5 box 76x15 at (28,76)
        // FUN_0043abf0: "goal"+pass below PASS, "expertgoal"+high above
        let goal_txt = if self.score < self.pass_score() {
            format!("{}{}", app.t("goal"), self.pass_score())
        } else {
            format!("{}{}", app.t("expertgoal"), self.def.settings.f("highScore", 0.0) as i64)
        };
        draw_centered_text(ctx, &goal_txt, 23.0 + 60.0, 5.0 + 11.0, &format!("15px {}", FONT_ARIAL), "#3a2a12");
        let score_txt = app.t_fmt("scoreDisplay", self.score);
        draw_centered_text(ctx, &score_txt, 24.0 + 40.0, 48.0 + 17.0, &format!("20px {}", FONT_ARIAL), "#3a2a12");
        let lvl_txt = format!("Level: {}.{}", self.venue, self.level.unwrap_or(1));
        draw_centered_text(ctx, &lvl_txt, 28.0 + 38.0, 76.0 + 13.0, &format!("15px {}", FONT_ARIAL), "#3a2a12");
        // FUN_00436610: flute frame from score/passScore thresholds
        // 0.08/0.16/0.25/0.33/0.41/0.5/0.58/0.66/0.75/0.83/0.91/1.0 (+1 at >=1)
        let pass = self.pass_score().max(1) as f64;
        let ratio = self.score as f64 / pass;
        let mut frame = 0i64;
        for t in [0.08, 0.16, 0.25, 0.33, 0.41, 0.5, 0.58, 0.66, 0.75, 0.83, 0.91, 1.0] {
            if ratio >= t {
                frame += 1;
            }
        }
        if ratio >= 1.0 {
            frame += 1;
        }
        let frame = frame.min(13);
        let flute = format!("images/UI/UI_Flute/ui_flute_{:02}", frame);
        // TScoreMeter uses plain setPos (FUN_00462000): (133,54) is the
        // frame REGISTRATION point, so draw_anim takes it directly
        // (TL = 133-regx, 54-regy; frame 13 reg differs -> stays put)
        draw_anim(ctx, app, &flute, 133.0, 54.0, app.time_ms, false);
        // no countdown text in the original HUD (no timer sprite/format
        // string in the binary or Lua recordings; career ends when the
        // guest schedule completes, FUN_0045ca90 tail)
        // Quinn boost meter (hint sprite +0x14f4): boostmeter anim at
        // setPos(140,470), frame = idle seconds/10 stages 0..5, then
        // flash 6/7 every 500ms after 60s (FUN_0045ca90 hint block)
        if self.hint_enabled {
            let stage = if self.hint_timer < 60000.0 {
                ((self.hint_timer / 10000.0) as i64).min(5)
            } else if self.hint_flash < 500.0 {
                6
            } else {
                7
            };
            let delay = app.assets.anim("images/boostmeter").map(|a| a.delay.max(1) as f64).unwrap_or(60.0);
            draw_anim_ex(ctx, app, "images/boostmeter", 162.0, 515.0, stage as f64 * delay, false, 0.0);
        }
        if self.chain_count >= 2
            && let Some(kind) = self.chain_kind
        {
            let key = match kind {
                ITEM_APPETIZER => Some("appetizerCombo"),
                ITEM_DINNER => Some("dinnerCombo"),
                ITEM_CAKE => Some("cakeCombo"),
                ITEM_GIFT => Some("giftCombo"),
                ITEM_DRINK => None,
                _ => None,
            };
            if let Some(key) = key {
                let txt = app.t_args(key, &[&self.chain_count.to_string()]);
                draw_text_left(ctx, FONT_COMIC, 15.0, "#a0206a", 10.0, 130.0, &txt);
            }
        }
        if script_button(ctx, app, (20.0, 550.0, 86.0, 36.0), &app.t("ui.dialog.pause.title"), BtnKind::GoldLong) {
            self.toggle_pause(app);
        }
        // arcade "upgrade" button: hidden until the first goal
        // (FUN_00440310 shows it at (140,550) while goals+upgrades < 8)
        if self.arcade
            && self.arcade_level_counter > 0
            && self.arcade_level_counter + self.arcade_upgrades_taken < 8
            && script_button(ctx, app, (140.0, 550.0, 130.0, 44.0), &app.t("upgrade_available"), BtnKind::GoldLong)
        {
            self.overlay = Some(Overlay::Shop { from_pause: false });
        }
    }

    fn draw_pause(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        draw_dialog_frame(ctx, app, "dialog");
        // pausemenu recording: Monotype48 black at y150 (baseline ~180)
        draw_centered_text(
            ctx,
            &app.t("ui.dialog.pause.title"),
            400.0,
            180.0,
            &format!("48px {}", FONT_SCRIPT),
            "#000000",
        );
        // pausemenu recording: buttons at (280,210)/(410,210)/(280,288)/
        // (410,288)/(280,365)/(410,365) with StandardButtonGraphics
        // natural size 100x44 (150-wide rects overlapped by 20px)
        if script_button(
            ctx,
            app,
            (280.0, 210.0, 100.0, 44.0),
            &app.t("ui.dialog.pause.resume.label"),
            BtnKind::GoldLong,
        ) {
            self.toggle_pause(app);
        }
        if script_button(ctx, app, (410.0, 210.0, 100.0, 44.0), &app.t("ui.dialog.options.label"), BtnKind::GoldLong) {
            app.options_open = true;
        }
        if script_button(ctx, app, (280.0, 288.0, 100.0, 44.0), &app.t("ui.dialog.help.title"), BtnKind::GoldLong) {
            self.overlay = Some(Overlay::Help { page: 0 });
        }
        if script_button(
            ctx,
            app,
            (410.0, 288.0, 100.0, 44.0),
            &app.t("ui.dialog.restartlevel.title"),
            BtnKind::GoldLong,
        ) {
            // slot9 restartlevel: pop and reload game script -> LevelIntro
            // (career) / reload arcade level (arcade)
            let (v, l) = (self.venue, self.level.unwrap_or(1));
            if self.arcade {
                self.restart_arcade(app);
            } else {
                app.screen = Screen::LevelIntro {
                    venue: v,
                    level: l,
                    planning: false,
                    choices: [None; 3],
                    revealed: false,
                    tip: v == 1 && l == 1,
                };
            }
            return;
        }
        if script_button(ctx, app, (280.0, 365.0, 100.0, 44.0), &app.t("common.metamap.label"), BtnKind::GoldLong) {
            app.sfx("audio/sfx/meta_map_click.ogg");
            let venue = self.venue;
            if self.arcade {
                self.arcade_record(app);
                app.screen = Screen::ArcadeSelect { selected: venue };
            } else {
                let level = self.level.unwrap_or(1);
                app.screen = Screen::Metamap { venue, selected: level };
            }
            return;
        }
        if script_button(ctx, app, (410.0, 365.0, 100.0, 44.0), &app.t("common.quit.label"), BtnKind::GoldLong) {
            if self.arcade {
                self.arcade_record(app);
                app.screen = Screen::ArcadeSelect { selected: self.venue };
            } else {
                app.screen = Screen::MainMenu;
            }
            app.music("audio/music/wedding_march_sting.ogg");
        }
    }

    fn draw_complete(&mut self, app: &mut App, ctx: &CanvasRenderingContext2d) {
        // End dialog (builder FUN_0040b040 + modes FUN_0040bb50, texts set by
        // FUN_00409fb0): bg sprite = the level's introBG image (same dialog
        // object as the intro), portrait Quinn at (45,0), speech sprite
        // +0x104, and ONLY the four score lines (yourscore/passscore/
        // masterscore/totalscore on sprites +0x19c/+0x1e8/+0x234/+0x280,
        // 180x20 arial). Modes 1/2 (FUN_0040bb50 tail): speech bounds
        // 230x130, rows from 130+160=290 (+20 each), Continue at (350,400).
        // Mode 4: speech bounds 400x95, Flo bounds 400x100, rows from
        // 95+240=335, Continue at (375,430), badge/text. Placement X is
        // user-verified against the original: speech/scores sit in the
        // gold sheet at the LEFT (x=120/160 like the intro pass/master
        // lines), NOT at the tail-block bounds origins (282/310/330),
        // which render centered over the portrait and unreadable.
        // All Continue buttons keep
        // the builder GoldLong images (100x44): the btn_*_long vector in
        // the tail block is built but never assigned (disasm-verified:
        // pushes then setPos, no FUN_0040a680 call).
        // Creation-size semantics: FUN_0046b4a0 resize changes only sprite
        // bounds; the text object wrap width/box height stay at their
        // FUN_0047e120 creation values (speech 230x120, Flo 250x150,
        // scores 180x20) and setText relayout uses those, so wrap below
        // uses creation sizes with the mode bounds origins.
        let bg = self.def.settings.s("introBG", "assets/images/intro/intro_bg02");
        draw_image_rect(ctx, app, &bg, 0.0, 0.0, 800.0, 600.0);
        let win = self.state == STATE_WIN;
        let expert = win && self.score >= self.high_score();
        let (venue, level) = (self.venue, self.level.unwrap_or(1));
        let speech_key: String = if self.arcade {
            if win { format!("arcadeWinText{}", venue) } else { format!("arcadeLoseText{}", venue) }
        } else if win {
            format!("winText{}.{}", venue, level)
        } else {
            format!("loseText{}.{}", venue, level)
        };
        let portrait = if expert {
            "images/Quinn_expert.png"
        } else if win {
            "images/Quinn_normal.png"
        } else {
            "images/Quinn_poor.png"
        };
        // Portrait sprite (+0x84) is added LAST in FUN_0040bb50's show
        // sequence; addChild inserts at the head of the child list and
        // drawing walks head->tail, so the portrait ends up BEHIND the
        // speech/score texts (words stay readable over Quinn). The bg
        // sprite is drawn before the children loop.
        draw_image(ctx, app, portrait, 45.0, 0.0);
        let speech = app.t(&speech_key);
        let score_line = |ctx: &CanvasRenderingContext2d, app: &App, key: &str, val: i64, x: f64, y: f64| {
            let txt = format!("{}{}", app.t(key), val);
            if !draw_text_mvec_left(ctx, FONT_ARIAL, 20.0, "#1a1a1a", x, y + 15.0, &txt) {
                ctx.set_font(&format!("20px {}", FONT_ARIAL));
                ctx.set_fill_style_str("#1a1a1a");
                let _ = ctx.fill_text(&txt, x, y + 15.0);
            }
        };
        if expert {
            rich_text_box(ctx, &speech, 120.0, 87.0, 230.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
            let flo_key = if self.arcade {
                format!("arcadeWinTextFlo{}", venue)
            } else {
                format!("winTextFlo{}.{}", venue, level)
            };
            let flo = app.t(&flo_key);
            if !flo.is_empty() && flo != flo_key && flo != "#####" {
                rich_text_box(ctx, &flo, 140.0, 232.0, 250.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
            }
            score_line(ctx, app, "yourscore", self.score, 160.0, 335.0);
            score_line(ctx, app, "passscore", self.pass_score(), 160.0, 355.0);
            score_line(ctx, app, "masterscore", self.high_score(), 160.0, 375.0);
            score_line(ctx, app, "totalscore", self.score, 160.0, 395.0);
            // expert badge (208,390) + expert text sprite (141,339) 215x150
            draw_image(ctx, app, "images/expertbadge.png", 208.0, 390.0);
            rich_text_box(ctx, &app.t("expert"), 141.0, 339.0, 230.0, 150.0, FONT_SCRIPT, 20.0, BURGUNDY, true, true);
            if script_button(ctx, app, (375.0, 430.0, 100.0, 44.0), &app.t("continue"), BtnKind::GoldLong) {
                if self.arcade {
                    self.arcade_record(app);
                    app.screen = Screen::ArcadeSelect { selected: venue };
                } else {
                    self.advance_after_win(app);
                }
                return;
            }
            return;
        }
        rich_text_box(ctx, &speech, 120.0, 172.0, 230.0, 0.0, FONT_SCRIPT, 20.0, "#1a1a1a", true, false);
        if win {
            // mode 1: yourscore (160,290) + totalscore (160,350) + Continue long (350,400)
            score_line(ctx, app, "yourscore", self.score, 160.0, 290.0);
            score_line(ctx, app, "totalscore", self.score, 160.0, 350.0);
            if script_button(ctx, app, (350.0, 400.0, 100.0, 44.0), &app.t("continue"), BtnKind::GoldLong) {
                if self.arcade {
                    self.arcade_record(app);
                    app.screen = Screen::ArcadeSelect { selected: venue };
                } else {
                    self.advance_after_win(app);
                }
            }
        } else {
            // mode 2: yourscore (160,290) + passscore (160,310) + Restart (350,351) + LevelMap (350,400)
            score_line(ctx, app, "yourscore", self.score, 160.0, 290.0);
            score_line(ctx, app, "passscore", self.pass_score(), 160.0, 310.0);
            if script_button(
                ctx,
                app,
                (350.0, 351.0, 100.0, 44.0),
                &app.t("ui.dialog.restartlevel.title"),
                BtnKind::GoldLong,
            ) {
                if self.arcade {
                    self.restart_arcade(app);
                } else {
                    app.screen = Screen::LevelIntro {
                        venue,
                        level,
                        planning: false,
                        choices: [None; 3],
                        revealed: false,
                        tip: venue == 1 && level == 1,
                    };
                }
                return;
            }
            if script_button(
                ctx,
                app,
                (350.0, 400.0, 100.0, 44.0),
                &app.t("ui.dialog.metamap.title"),
                BtnKind::GoldLong,
            ) {
                if self.arcade {
                    self.arcade_record(app);
                    app.screen = Screen::ArcadeSelect { selected: venue };
                } else {
                    app.screen = Screen::Metamap { venue, selected: level };
                }
            }
        }
    }

    fn advance_after_win(&mut self, app: &mut App) {
        // TGameLevel slot9 state3 branch (FUN_00451e20):
        // odd level (except 1.1) -> upgrade window first; level 10 of venue1
        // -> comic2, venue5 level10 -> comic3 (ending); else next level/album.
        let (venue, level) = (self.venue, self.level.unwrap_or(1));
        if level < 10 {
            let odd_beyond_first = !(venue == 1 && level == 1) && level % 2 == 1;
            if odd_beyond_first {
                app.screen = Screen::Shop { venue, after: crate::state::ShopAfter::ToLevel(venue, level) };
            } else {
                app.screen = Screen::LevelIntro {
                    venue,
                    level: level + 1,
                    planning: false,
                    choices: [None; 3],
                    revealed: false,
                    tip: venue == 1 && level + 1 == 1,
                };
            }
        } else if venue == 1 {
            // slot9: old venue1/level10 -> comic2.lua (Done pops to album)
            app.screen =
                Screen::Comic { page: 2, caption: 0, caption_t: 0.0, after: crate::state::ComicAfter::ToVenue(2) };
        } else if venue >= 5 {
            // old venue5/level10 -> comic3.lua -> game_over.lua -> album
            app.screen = Screen::Comic { page: 3, caption: 0, caption_t: 0.0, after: crate::state::ComicAfter::Ending };
        } else {
            // venues 2-4 level10: straight to next venue album (no comic)
            app.screen = Screen::Metamap { venue: venue + 1, selected: 1 };
        }
    }

    fn restart_arcade(&mut self, app: &mut App) {
        // Restart from the pristine level data: self.def has been mutated
        // during play (arcade_goal_check doubles passScore at each goal).
        let venue = self.venue;
        let def = app.data.arcade.iter().find(|l| l.venue == venue).cloned().unwrap_or_else(|| self.def.clone());
        *self = Game::new(app, def, true, 0, [None; 3]);
    }
}

// Backwards-compatible input aliases used by lib.rs during transition.
impl Game {
    pub fn on_press(&mut self, app: &mut App, pos: (f64, f64)) {
        self.on_mouse_down(app, pos);
    }
    pub fn on_release(&mut self, app: &mut App, pos: (f64, f64)) {
        self.on_mouse_up(app, pos);
    }
}
