//! Sacred Arbiter's second half: a Holy Strike that lands refreshes the judgements on the target
//! (CCP-1569). White swings refresh them too and would hide it, so the prepared fight's white swing
//! refresh is emptied here.

use forever_engine::{prepare_json, simulate_prepared};
use serde_json::{json, Value};
use std::{fs, path::Path};

const PALADIN: &str = "fixtures/mage/prepared-v2/production-retribution-paladin.request.json";
const CRUSADER: i64 = 20308;
const JUDGEMENT_OF_THE_CRUSADER: i64 = 20303;
const JUDGEMENT: i64 = 20271;
const HOLY_STRIKE: i64 = 10333;

/// Seconds a fight that one Judgement of the Crusader, cast at the pull, stays on the target.
fn judged(talents: &str, strikes: bool) -> f64 {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(PALADIN);
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let start = json!({"cmp": {
        "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "3s"}}
    }});
    let cast = |spell: i64| json!({"castSpell": {"spellId": {"spellId": spell}}});
    let once = |spell: i64| {
        let mut action = cast(spell);
        action["condition"] = json!({"and": {"vals": [start, {"not": {"val": {
            "auraIsActive": {"auraId": {"spellId": CRUSADER}}
        }}}]}});
        json!({ "action": action })
    };
    let mut judge = cast(JUDGEMENT);
    judge["condition"] = start.clone();
    let mut rotation = vec![json!({ "action": judge }), once(CRUSADER)];
    if strikes {
        rotation.push(json!({ "action": cast(HOLY_STRIKE) }));
    }
    request["raid"]["debuffs"] = json!({});
    request["encounter"]["duration"] = json!(60);
    request["encounter"]["durationVariation"] = json!(0);
    request["simOptions"]["iterations"] = json!(50);
    let player = &mut request["raid"]["parties"][0]["players"][0];
    player["talentsString"] = json!(talents);
    player["rotation"] = json!({"type": "TypeAPL", "priorityList": rotation});

    let mut prepared = prepare_json(request.to_string().as_bytes(), "rust").unwrap();
    let effects = prepared["effects"].as_array_mut().unwrap();
    let swings = effects
        .iter_mut()
        .find(|effect| effect["kind"] == "judgement_refresh")
        .unwrap();
    swings["judgement_auras"] = json!([]);
    let report = simulate_prepared(&serde_json::from_value(prepared).unwrap()).unwrap();
    let auras = &report.result["encounterMetrics"]["targets"][0]["auras"];
    let judgement = auras
        .as_array()
        .unwrap()
        .iter()
        .find(|aura| aura["id"]["spellId"] == JUDGEMENT_OF_THE_CRUSADER)
        .unwrap();
    judgement["uptimeSecondsAvg"].as_f64().unwrap()
}

#[test]
fn a_landed_holy_strike_refreshes_the_judgements_with_sacred_arbiter_only() {
    let (without, with) = ("--55200300000", "--55200300001");
    // Left alone, the judgement lasts its own 40 seconds of the 60.
    assert_eq!(judged(without, true), 40.0);
    assert_eq!(judged(with, false), 40.0);
    assert_eq!(judged(with, true), 60.0);
}
