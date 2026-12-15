//! Native unit tests for the pure logic (`cargo test`). Browser-facing code
//! is covered by the playtest bot (tools/bot).

use crate::data::{LevelsFile, TableDef};
use crate::game::{UpgradeEffects, transform_match_type, tutorial_match};
use crate::screens::illegal_name_chars_ok;
use crate::state::{I18n, Lang, Player, SaveData, b64url_decode, b64url_encode};

#[test]
fn save_code_roundtrip() {
    for data in [&b""[..], b"a", b"ab", b"abc", b"{\"players\":[\"Zo\xc3\xa9\"]}", &[0u8, 255, 128, 7][..]] {
        assert_eq!(b64url_decode(&b64url_encode(data)).unwrap(), data);
    }
    // padding, standard alphabet and pasted whitespace are accepted
    assert_eq!(b64url_decode("YWJj\n").unwrap(), b"abc");
    assert_eq!(b64url_decode("Pz8/").unwrap(), b"???");
    assert_eq!(b64url_decode("YQ==").unwrap(), b"a");
    assert!(b64url_decode("not*base64").is_none());
}

#[test]
fn old_saves_still_load() {
    // a save from a build without cheatmode / arcade_upgrades / rules_seen
    let old = r#"{"lang":"fr","music_volume":0.5,"sfx_volume":0.5,"muted":false,
        "current_player":"Léa","arcade_scores":[["Léa",1200,2]],
        "players":[{"name":"Léa","completed":{"1":{"1":900}},"lifetime_earned":900,
                    "spent":0,"upgrades":[1,3],"seen_intro_comic":true}]}"#;
    let save: SaveData = serde_json::from_str(old).expect("old save must parse");
    let p = &save.players[0];
    assert!(p.level_done(1, 1) && !p.level_done(1, 2));
    assert!(p.arcade_upgrades.is_empty() && p.rules_seen.is_empty());
    assert!(!save.cheatmode);
    // and an almost empty one
    let tiny: SaveData = serde_json::from_str(r#"{"players":[{"name":"X"}]}"#).unwrap();
    assert_eq!(tiny.players[0].balance(), 0);
}

#[test]
fn level_unlocking() {
    let mut p = Player::new("P".into());
    assert!(p.level_unlocked(1, 1) && !p.level_unlocked(1, 2) && !p.venue_unlocked(2));
    for l in 1..=10 {
        p.completed.entry("1".into()).or_default().insert(l.to_string(), 100);
    }
    assert!(p.venue_unlocked(2) && p.level_unlocked(2, 1) && !p.level_unlocked(2, 2));
}

#[test]
fn i18n_placeholders_and_fallback() {
    let mut i = I18n::new(true);
    assert!(i.lang == Lang::Fr);
    assert_eq!(i.t("no.such.key"), "no.such.key");
    i.lang = Lang::En;
    let s = i.t_args("appetizerCombo", &["3"]);
    assert!(s.contains('3') && !s.contains("%1%"), "{s}");
}

#[test]
fn names() {
    assert!(illegal_name_chars_ok("Zoé"));
    assert!(!illegal_name_chars_ok(""));
    assert!(!illegal_name_chars_ok(" Bob"));
    assert!(!illegal_name_chars_ok("a.b"));
}

fn table(id: i64, mark: &str) -> TableDef {
    TableDef {
        table_id: id,
        num_chairs: 4,
        x: 0.0,
        y: 0.0,
        color: String::new(),
        table_image: String::new(),
        mark_image: mark.into(),
    }
}

#[test]
fn match_type_encoding() {
    let tables = [table(7, "bell"), table(9, "dove")];
    assert_eq!(transform_match_type(-1, &tables), (-1, None)); // no wish
    assert_eq!(transform_match_type(3, &tables), (3, None)); // next to type 3
    assert_eq!(transform_match_type(23, &tables), (23, None)); // not next to type 3
    assert_eq!(transform_match_type(101, &tables), (109, Some("dove".into()))); // at table #1 (id 9)
    assert_eq!(transform_match_type(150, &tables), (157, Some("bell".into()))); // any table but #0 (id 7)
}

#[test]
fn upgrade_effects() {
    let none = UpgradeEffects::of(&[]);
    assert_eq!((none.score_fields.appetizer, none.chef_delay_ms, none.chef_caps), (20, 2000.0, [2, 2, 2]));
    let some = UpgradeEffects::of(&[1, 2, 6, 9, 10, 5]);
    assert_eq!(some.score_fields.appetizer, 40);
    assert_eq!(some.chef_delay_ms, 1000.0);
    assert_eq!(some.chef_caps, [3, 3, 2]);
    assert_eq!(some.chair_bonus, 4000.0);
}

#[test]
fn tutorial_conditions() {
    assert!(tutorial_match("REQUEST_DESIRE", "WANT_SIT", "REQUEST_DESIRE", 0));
    assert!(!tutorial_match("REQUEST_DESIRE", "WANT_GIFT", "REQUEST_DESIRE", 0));
}

#[test]
fn level_data_is_consistent() {
    let levels: LevelsFile = serde_json::from_str(crate::data::LEVELS_JSON).unwrap();
    assert_eq!(levels.levels.len(), 50);
    assert_eq!(levels.arcade.len(), 5);
    for l in &levels.levels {
        let ids: Vec<i64> = l.tables.iter().map(|t| t.table_id).collect();
        for g in &l.guests {
            // table wishes must point at a table of the level
            let m = g.match_type.unwrap_or(-1);
            if m >= 100 {
                let idx = (if m >= 150 { m - 150 } else { m - 100 }) as usize;
                assert!(idx < ids.len(), "level {}-{:?}: wish {m} for {} tables", l.venue, l.level, ids.len());
            }
        }
    }
}
