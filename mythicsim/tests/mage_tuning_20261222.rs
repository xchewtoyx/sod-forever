//! Mage tuning of 22 December 2026 pinned to client build 1.60.1.71619: the direct base damage
//! and per-level scaling of every rank of Pyroblast, Fire Blast, Fireball, Scorch, Arcane
//! Missiles, Arcane Blast and Arcane Wrath under Forever's rules. The Go reference keeps the
//! frozen rows, and so do variance, periodic damage, spell power coefficients and other spells.

use forever_engine::{prepare_json_with, Rules};
use serde_json::Value;
use std::{collections::HashMap, fs, path::Path};

const FROSTBOLT: i64 = 25304;

/// Every rank of the seven tuned spells from client build 1.60.1.71619:
/// `[spell_id, spell_level, max_level, check_level, base_points, ppl]`.
const CLIENT_71619: &str = r#"[
    [11366,20,24,23,122,1.7],[12505,24,30,29,149,1.9],[12522,30,36,35,212,2.3],[12523,36,42,41,272,2.7],
    [12524,42,48,47,345,3.0],[12525,48,54,53,437,3.3],[12526,54,60,59,534,3.8],[18809,60,66,60,647,5.1],
    [2136,6,11,13,31,0.7],[2137,14,19,21,63,1.1],[2138,22,27,29,109,1.5],[8412,30,35,37,178,2.0],
    [8413,38,43,45,257,2.4],[10197,46,51,53,361,2.8],[10199,54,59,60,477,3.3],
    [133,1,5,60,20,0.2],[143,6,10,60,36,0.3],[145,12,16,60,58,0.7],[3140,18,22,60,87,1.0],
    [8400,24,28,60,136,1.6],[8401,30,34,60,173,2.0],[8402,36,40,60,211,2.6],[10148,42,46,60,266,2.5],
    [10149,48,52,60,339,2.7],[10150,54,58,60,423,3.1],[10151,60,64,60,510,3.4],[25306,60,64,60,546,3.4],
    [2948,22,26,60,44,0.9],[8444,28,32,60,62,1.1],[8445,34,38,60,77,1.1],[8446,40,44,60,104,1.3],
    [10205,46,50,60,130,1.6],[10206,52,56,60,168,1.7],[10207,58,62,60,199,1.9],
    [7268,8,12,60,27,0.2],[7269,16,20,60,38,0.3],[7270,24,28,60,53,0.5],[8419,32,36,60,75,0.7],
    [8418,40,44,60,107,0.8],[10273,48,52,60,147,0.9],[10274,56,60,60,193,1.0],[25346,60,64,60,236,1.1],
    [400574,20,28,29,36,0.6],[1239696,30,38,39,89,0.9],[1239697,40,48,49,115,1.1],
    [1239699,50,58,59,192,1.5],[1239700,60,68,60,269,1.8],
    [1326079,25,35,35,143,1.7],[1326080,36,47,47,223,2.7],[1326081,48,59,59,357,2.9],[1326082,60,71,60,537,3.6]
]"#;

fn client_71619() -> Vec<(i64, i32, i32, i32, f64, f64)> {
    let rows: Vec<(i64, i32, i32, i32, f64, f64)> = serde_json::from_str(CLIENT_71619).unwrap();
    assert_eq!(rows.len(), 51);
    rows
}

/// The Fire reference's talents in the current Forever tree (Pyroblast taken).
const FIRE_TALENTS: &str = "0502052001001-55500001230133031-003";

fn client_average(sl: i32, ml: i32, level: i32, bp: f64, ppl: f64) -> f64 {
    let delta = (level.min(ml) - sl).max(0);
    let gain: f32 = delta as f32 * ppl as f32;
    f64::from(bp as f32 + gain).floor()
}

fn prepared_at(fixture: &str, talents: Option<&str>, level: i32, rules: Rules) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/mage/prepared-v2")
        .join(fixture);
    let mut request: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let player = &mut request["raid"]["parties"][0]["players"][0];
    if let Some(talents) = talents {
        player["talentsString"] = Value::from(talents);
    }
    if level < 60 {
        player["level"] = Value::from(level);
        player["equipment"] = serde_json::json!({"items": []});
        player["characterSheet"] = serde_json::json!({
            "attributes": [20, 20, 20, 40, 40], "base": [20, 20, 20, 40, 40],
            "health": 800, "level": level, "mana": 1000, "meleeCrit": 5.0,
            "spellCrit": [0, 0, 0, 0, 0, 0],
        });
    }
    prepare_json_with(request.to_string().as_bytes(), "rust", rules)
        .unwrap_or_else(|err| panic!("{fixture} L{level}: {err:?}"))
}

fn prepared(fixture: &str, talents: Option<&str>, rules: Rules) -> Value {
    prepared_at(fixture, talents, 60, rules)
}

/// `spell id -> (average, variance, spell power coefficient)` of every spell with a damage row.
fn rows(prepared: &Value) -> HashMap<i64, (f64, f64, f64)> {
    prepared["player"]["spells"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|spell| spell["action_id"]["tag"].as_i64().unwrap_or(0) == 0)
        .filter_map(|spell| {
            let effect = &spell["damage_effect"];
            Some((
                spell["action_id"]["spell_id"].as_i64()?,
                (
                    effect["average"].as_f64()?,
                    effect["variance"].as_f64()?,
                    spell["bonus_coefficient"].as_f64().unwrap_or(0.0),
                ),
            ))
        })
        .collect()
}

#[test]
fn the_seven_spells_roll_client_71619_base_damage_and_nothing_else_moves() {
    let tuned: HashMap<i64, (i32, i32, f64, f64)> = client_71619()
        .into_iter()
        .map(|(id, sl, ml, _, bp, ppl)| (id, (sl, ml, bp, ppl)))
        .collect();
    let mut seen = Vec::new();
    for (fixture, talents, reference_fixture) in [
        (
            "fire-reference.request.json",
            Some(FIRE_TALENTS),
            "fire-reference.request.json",
        ),
        (
            "board-arcane-mage-20261119.request.json",
            None,
            "arcane-reference.request.json",
        ),
    ] {
        let forever = rows(&prepared(fixture, talents, Rules::Forever));
        let reference = rows(&prepared(reference_fixture, None, Rules::GoReference));
        for (id, (average, variance, coefficient)) in &forever {
            let Some((before, before_variance, before_coefficient)) = reference.get(id) else {
                continue;
            };
            let expected = match tuned.get(id) {
                Some(&(sl, ml, bp, ppl)) => client_average(sl, ml, 60, bp, ppl),
                None => *before,
            };
            assert_eq!(*average, expected, "{fixture} spell {id}");
            assert_eq!(variance, before_variance, "{fixture} spell {id} variance");
            assert_eq!(
                coefficient, before_coefficient,
                "{fixture} spell {id} coefficient"
            );
            seen.push(*id);
        }
    }
    for id in [18809, 10199, 25306, 10207, 25346, 1239700, FROSTBOLT] {
        assert!(seen.contains(&id), "spell {id} was not prepared");
    }
}

#[test]
fn pyroblast_and_fireball_keep_their_periodic_damage() {
    let forever = prepared(
        "fire-reference.request.json",
        Some(FIRE_TALENTS),
        Rules::Forever,
    );
    let reference = prepared("fire-reference.request.json", None, Rules::GoReference);
    let ticks = |prepared: &Value, kind: &str| -> Value {
        prepared["effects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|effect| effect["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} effect"))
            .clone()
    };
    assert_eq!(ticks(&forever, "pyroblast"), ticks(&reference, "pyroblast"));
    assert_eq!(ticks(&forever, "fireball"), ticks(&reference, "fireball"));
}

/// Every rank of the seven tuned spells matches client build 1.60.1.71619 at its learn level
/// (clamped to the engine's minimum level 10) and at its scaled check level.
#[test]
fn every_rank_matches_client_71619() {
    let mut cache = HashMap::new();
    let mut lookup = |fixture: &'static str, talents: Option<&str>, level: i32, id: i64| {
        let map = cache
            .entry((fixture, level))
            .or_insert_with(|| rows(&prepared_at(fixture, talents, level, Rules::Forever)));
        map[&id].0
    };
    for (id, sl, ml, check_lvl, bp, ppl) in client_71619() {
        let (fixture, talents) = match id {
            400574 | 1239696 | 1239697 | 1239699 | 1239700 | 1326079 | 1326080 | 1326081
            | 1326082 | 7268 | 7269 | 7270 | 8419 | 8418 | 10273 | 10274 | 25346 => {
                ("board-arcane-mage-20261119.request.json", None)
            }
            _ => ("fire-reference.request.json", Some(FIRE_TALENTS)),
        };
        for level in [sl.max(10), check_lvl] {
            let want = client_average(sl, ml, level, bp, ppl);
            assert_eq!(
                lookup(fixture, talents, level, id),
                want,
                "spell {id} L{level}"
            );
        }
    }
}
