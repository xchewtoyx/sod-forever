//! Every rank of the Warrior talents `forever-sim` accepts, fought at a levelling level and at 60
//! and held against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read
//! 28 December 2026). Each build is a legal one, so a test moves one talent and keeps the rest.

use super::*;
use serde_json::json;

/// A level, a two-hander for it with its average damage, and the ranks known there.
struct Case {
    level: u32,
    weapon: u32,
    average: f64,
    heroic_strike: u32,
    rend: u32,
    overpower: u32,
    charge: (u32, f64),
}

const CASES: [Case; 2] = [
    Case {
        level: 31,
        weapon: 6975,
        average: 128.0,
        heroic_strike: 1608,
        rend: 6548,
        overpower: 7887,
        charge: (6178, 12.0),
    },
    Case {
        level: 60,
        weapon: 17076,
        average: 258.0,
        heroic_strike: 11567,
        rend: 11574,
        overpower: 11585,
        charge: (11578, 15.0),
    },
];

const BATTLE: u32 = 2457;
const BERSERKER: u32 = 2458;

fn cast(spell: u32) -> Value {
    json!({"action": {"castSpell": {"spellId": {"spellId": spell}}}})
}

fn cast_if(spell: u32, condition: Value) -> Value {
    let mut entry = cast(spell);
    entry["action"]["condition"] = condition;
    entry
}

fn request(case: &Case, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "warrior", "level": case.level, "gear": [case.weapon], "fight_length": 60,
        "talents_string": talents, "rotation": rotation, "iterations": iterations
    })
}

/// The engine's own result for a request `forever-sim` accepts, which names what it leaves out:
/// rage, tick sizes and the target's swings. `prepull` is what a request has no field for.
fn fight(request: &Value, prepull: &[Value]) -> Value {
    let request: translate::Request = serde_json::from_value(request.clone()).unwrap();
    let (mut request, auto_attack) = request
        .to_protojson()
        .unwrap_or_else(|error| panic!("{}", error.message));
    if !prepull.is_empty() {
        request["raid"]["parties"][0]["players"][0]["rotation"]["prepullActions"] = json!(prepull);
    }
    let bytes = serde_json::to_vec(&request).unwrap();
    let prepared =
        forever_engine::levelling::prepare_request(&bytes, "forever-sim", auto_attack, false)
            .unwrap();
    match simulate_prepared_gated(&prepared).unwrap() {
        Gated::Simulated(report) => report.result,
        Gated::Refused(refusals) => panic!("{refusals:?}"),
    }
}

fn player(result: &Value) -> &Value {
    &result["raidMetrics"]["parties"][0]["players"][0]
}

/// What a spell did to the first target.
fn action(result: &Value, spell: u32) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["id"]["spellId"] == spell)
        .map_or(&Value::Null, |action| &action["targets"][0])
}

/// Rage a spell gave or took over all fights, and how many times.
fn rage(result: &Value, spell: u32) -> (f64, f64) {
    player(result)["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["id"]["spellId"] == spell)
        .map_or((0.0, 0.0), |resource| {
            (number(&resource["gain"]), number(&resource["events"]))
        })
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

fn assert_near(actual: f64, expected: f64, within: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual}, expected {expected}"
    );
}

/// "Reduces the cost of your Heroic Strike ability by 1/2/3 Rage", from 15.
#[test]
fn improved_heroic_strike_costs_less_rage() {
    for case in &CASES {
        for (rank, cost) in [15.0, 14.0, 13.0, 12.0].into_iter().enumerate() {
            let rotation = [cast(BATTLE), cast(case.heroic_strike)];
            let result = fight(&request(case, &rank.to_string(), &rotation, 100), &[]);
            let (spent, casts) = rage(&result, case.heroic_strike);
            assert!(casts > 0.0);
            assert_near(
                -spent / casts,
                cost,
                1e-9,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases your Parry chance by 1/2/3/4/5%", so the target's swing is parried that much more.
#[test]
fn deflection_parries_more_of_the_targets_swings() {
    for case in &CASES {
        let parried = |rank: usize| {
            let mut request = request(case, &format!("0{rank}"), &[cast(BATTLE)], 1000);
            request["target_swing"] = json!({"min_damage": 10, "max_damage": 20, "speed": 1});
            let result = fight(&request, &[]);
            let swings = result["encounterMetrics"]["targets"][0]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|action| action["targets"].as_array().unwrap())
                .find(|target| target["casts"].is_number())
                .unwrap();
            100.0 * number(&swings["parries"]) / number(&swings["casts"])
        };
        let untalented = parried(0);
        for rank in 1..=5 {
            // 60,000 swings a rank: half a percent is over three standard errors of the difference.
            assert_near(
                parried(rank) - untalented,
                rank as f64,
                0.5,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases the Bleed damage done by your Rend ability by 12/23/35%".
#[test]
fn improved_rend_makes_each_tick_larger() {
    for case in &CASES {
        let not_bleeding = json!({"not": {"val": {"dotIsActive": {
            "spellId": {"spellId": case.rend}
        }}}});
        let tick = |rank: usize| {
            let rotation = [cast(BATTLE), cast_if(case.rend, not_bleeding.clone())];
            let result = fight(&request(case, &format!("00{rank}"), &rotation, 100), &[]);
            let rend = action(&result, case.rend);
            assert!(number(&rend["casts"]) > 0.0 && number(&rend["ticks"]) > 0.0);
            // No attack power moves in this fight, so every tick that does not crit is alike.
            assert_eq!(rend["tickRange"]["min"], rend["tickRange"]["max"]);
            number(&rend["tickRange"]["min"])
        };
        let untalented = tick(0);
        for (rank, more) in [1.0, 1.12, 1.23, 1.35].into_iter().enumerate() {
            assert_near(
                tick(rank) / untalented,
                more,
                1e-9,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases the Rage generated by your Charge ability by 3/6". The engine casts Charge only
/// before the pull, which a `forever-sim` request can not ask for, so the test adds it.
#[test]
fn improved_charge_gives_more_rage_before_the_pull() {
    let at = |seconds: &str, mut entry: Value| {
        entry["doAtValue"] = json!({"const": {"val": seconds}});
        entry
    };
    for case in &CASES {
        let (charge, base) = case.charge;
        let prepull = [
            at(
                "-6s",
                json!({"action": {"move": {"rangeFromTarget": {"const": {"val": "25"}}}}}),
            ),
            at("-3s", cast(BATTLE)),
            at("-1s", cast(charge)),
        ];
        for (rank, more) in [0.0, 3.0, 6.0].into_iter().enumerate() {
            let result = fight(
                &request(case, &format!("050{rank}"), &[cast(BATTLE)], 10),
                &prepull,
            );
            assert_eq!(
                rage(&result, charge),
                (10.0 * (base + more), 10.0),
                "L{} rank {rank}",
                case.level
            );
        }
    }
}

/// "Tactical Mastery lets you retain up to an additional 5/10/15 Rage when you change stances",
/// over the 10 the trained Tactical Mastery (1310185) keeps.
#[test]
fn improved_tactical_mastery_keeps_more_rage_through_a_stance_change() {
    for case in &CASES {
        for (rank, kept) in [10.0, 15.0, 20.0, 25.0].into_iter().enumerate() {
            // A minute and a half without a spender fills the bar, so the change starts from 100.
            let late = json!({"cmp": {
                "op": "OpGt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "90s"}}
            }});
            let mut request = request(
                case,
                &format!("0500{rank}"),
                &[cast_if(BERSERKER, late)],
                20,
            );
            request["fight_length"] = json!(100);
            let result = fight(&request, &[]);
            assert_eq!(
                rage(&result, BERSERKER),
                (-20.0 * (100.0 - kept), 20.0),
                "L{} rank {rank}",
                case.level
            );
        }
    }
}

/// "Increases the critical strike chance of your Overpower ability by 25/50%".
#[test]
fn improved_overpower_crits_more_often() {
    for case in &CASES {
        let crit = |rank: usize| {
            let rotation = [cast(BATTLE), cast(case.overpower)];
            let result = fight(
                &request(case, &format!("05000{rank}"), &rotation, 4000),
                &[],
            );
            let overpower = action(&result, case.overpower);
            let landed = number(&overpower["crits"]) + number(&overpower["hits"]);
            assert!(landed > 2000.0, "{landed}");
            100.0 * number(&overpower["crits"]) / landed
        };
        let untalented = crit(0);
        for (rank, more) in [(1, 25.0), (2, 50.0)] {
            // Over 2,000 landed a rank: four points is over three standard errors.
            assert_near(
                crit(rank) - untalented,
                more,
                4.0,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Generates 1 Rage every 3 sec while in combat". Out of combat there is no fight to simulate.
#[test]
fn anger_management_gives_one_rage_every_three_seconds() {
    for case in &CASES {
        for (rank, total) in [(0, (0.0, 0.0)), (1, (200.0, 200.0))] {
            // Ten fights of 60 seconds.
            let talents = format!("050230{rank}");
            let result = fight(&request(case, &talents, &[cast(BATTLE)], 10), &[]);
            assert_eq!(rage(&result, 12296), total, "L{} rank {rank}", case.level);
        }
    }
}

/// "Your critical strikes cause your opponent to Bleed, dealing 20/40/60% of your melee weapon's
/// average damage over 12 sec", in four ticks.
#[test]
fn deep_wounds_bleeds_for_a_share_of_the_weapon() {
    const BLEED: u32 = 412609;
    for case in &CASES {
        for (rank, share) in [0.0, 0.2, 0.4, 0.6].into_iter().enumerate() {
            let talents = format!("0532000{rank}");
            let result = fight(&request(case, &talents, &[cast(BATTLE)], 200), &[]);
            let bleed = action(&result, BLEED);
            if rank == 0 {
                assert!(number(&bleed["casts"]) == 0.0);
                continue;
            }
            // The smallest tick is a lone crit's; one that lands on a running bleed adds to it.
            assert_near(
                number(&bleed["tickRange"]["min"]),
                share * case.average / 4.0,
                1e-9,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// All eight talents at full rank, 22 points, are a legal build from level 31. A talent the
/// engine has but this list does not check yet is still refused by name.
#[test]
fn accepts_the_early_arms_talents_and_refuses_the_next_by_name() {
    for case in &CASES {
        let rotation = [
            cast(BATTLE),
            cast(case.overpower),
            cast(case.rend),
            cast(case.heroic_strike),
        ];
        let input = request(case, "35323213", &rotation, 20).to_string();
        let result = simulate(input.as_bytes()).unwrap();
        for spell in [case.overpower, case.rend, case.heroic_strike] {
            assert!(result
                .casts
                .iter()
                .any(|cast| cast.spell_id == spell && cast.casts > 0));
        }
    }
    let input = request(&CASES[1], "353232131", &[], 1).to_string();
    let error = simulate(input.as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert_eq!(error.message, "unsupported talents: Spearing Strike");
}
