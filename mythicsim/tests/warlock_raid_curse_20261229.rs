//! A Warlock's own Curse of the Elements beside the raid's, under Forever's rules (CCP-1566).
//!
//! The raid's curse is at the top rank and never fades, so the Warlock's never takes hold. The
//! reference's check for the Warlock's curse reads their own copy alone, always down, so a
//! rotation that casts the curse while it is missing cast little else.

use forever_engine::{prepare_json, simulate_prepared};
use serde_json::{json, Value};
use std::{fs, path::Path};

const WARLOCK: &str =
    "fixtures/mage/prepared-v2/affliction-warlock-raid-curse-of-elements.request.json";
const TOP: i64 = 1311680;
const RANK_3: i64 = 1311677;

/// The casts of the curse a fight, with the ranks in the spellbook, the raid's curse or not and
/// the rank the rotation names. `priority` replaces the fixture's list when given.
fn casts(book: &[i64], raid: bool, named: i64, priority: Option<Value>) -> f64 {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(WARLOCK);
    let request = fs::read_to_string(path).unwrap();
    let request = request.replace(&TOP.to_string(), &named.to_string());
    let mut request: Value = serde_json::from_str(&request).unwrap();
    request["raid"]["debuffs"]["curseOfElements"] = json!(raid);
    request["raid"]["parties"][0]["players"][0]["knownSpells"] = json!(book);
    if let Some(priority) = priority {
        request["raid"]["parties"][0]["players"][0]["rotation"]["priorityList"] = priority;
    }
    request["simOptions"]["iterations"] = json!(20);
    let prepared = prepare_json(request.to_string().as_bytes(), "rust").unwrap();
    let report = simulate_prepared(&serde_json::from_value(prepared).unwrap()).unwrap();
    let actions = &report.result["raidMetrics"]["parties"][0]["players"][0]["actions"];
    let curses = actions
        .as_array()
        .unwrap()
        .iter()
        .filter(|action| matches!(action["id"]["spellId"].as_i64(), Some(TOP | RANK_3)));
    curses
        .flat_map(|action| action["targets"].as_array().unwrap())
        .filter_map(|target| target["casts"].as_f64())
        .sum::<f64>()
        / 20.0
}

#[test]
fn a_warlock_leaves_the_curse_to_the_raid() {
    let (low, all) = ([1311676, RANK_3], [1311676, RANK_3, TOP]);
    for (book, named) in [(&low[..], TOP), (&low, RANK_3), (&all, TOP), (&[], TOP)] {
        assert_eq!(casts(book, true, named, None), 0.0, "{book:?} {named}");
        let alone = casts(book, false, named, None);
        assert!((1.0..2.0).contains(&alone), "{book:?} {named}: {alone}");
    }
}

/// "Should I refresh my curse?" is answered by the Warlock's own curse, whose rules it needs: never
/// beside the raid's, which holds the effect for good.
#[test]
fn a_refresh_check_leaves_the_curse_to_the_raid() {
    let curse = json!({"spellId": TOP});
    let priority = json!([{"action": {
        "condition": {"auraShouldRefresh": {
            "auraId": curse, "sourceUnit": {"type": "CurrentTarget"},
            "maxOverlap": {"const": {"val": "30s"}}
        }},
        "castSpell": {"spellId": curse}
    }}]);
    assert_eq!(casts(&[], true, TOP, Some(priority.clone())), 0.0);
    assert!(casts(&[], false, TOP, Some(priority)) >= 1.0);
}
