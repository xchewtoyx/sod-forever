//! What `forever-sim` tells a Druid.

use super::*;
use serde_json::json;

const CAT_FORM: u32 = 768;
const SHRED: u32 = 9830;
const HEALING_TOUCH: u32 = 9889;

fn druid(spec: &str, spells: &[u32], extra: Value) -> Response {
    let mut request = json!({
        "class": "druid", "spec": spec, "level": 60, "iterations": 100, "fight_length": 60,
        "rotation": spells.iter().map(|id| {
            json!({"action": {"castSpell": {"spellId": {"spellId": id}}}})
        }).collect::<Vec<_>>()
    });
    request
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    simulate(request.to_string().as_bytes()).unwrap()
}

#[test]
fn shred_lands_only_from_behind_the_target() {
    let hits = |extra| {
        druid("feral-cat", &[CAT_FORM, SHRED], extra)
            .casts
            .iter()
            .filter(|cast| cast.spell_id == SHRED)
            .map(|cast| cast.hits)
            .sum::<u64>()
    };
    assert_eq!(hits(json!({})), 0);
    assert_eq!(hits(json!({"behind_target": false})), 0);
    assert!(hits(json!({"behind_target": true})) > 0);
}

#[test]
fn healing_is_reported_only_for_a_player_that_heals() {
    let healer = druid("restoration", &[HEALING_TOUCH], json!({}));
    assert!(healer.hps.unwrap() > 0.0);
    let cat = druid("feral-cat", &[CAT_FORM], json!({}));
    assert!(!serde_json::to_string(&cat).unwrap().contains("hps"));
}
