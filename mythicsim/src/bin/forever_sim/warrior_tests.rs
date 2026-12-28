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
    health: f64,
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
        health: 1026.0,
        heroic_strike: 1608,
        rend: 6548,
        overpower: 7887,
        charge: (6178, 12.0),
    },
    Case {
        level: 60,
        weapon: 17076,
        average: 258.0,
        health: 3299.0,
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
            let swings = taken(&result);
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

/// A pair of Main Gauches (1.6 speed), a plain dagger both levels can wield, for many swings in
/// each hand.
const DAGGERS: [u32; 2] = [2526, 2526];
const HOWL: u32 = 12323;

fn swinging(mut request: Value, damage: f64, speed: u32) -> Value {
    request["target_swing"] =
        json!({"min_damage": damage, "max_damage": damage + 1.0, "speed": speed});
    request
}

/// The player's own swings with one hand, 1 for the main hand and 2 for the off hand.
fn swings(result: &Value, hand: u32) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| {
            action["id"]["otherId"] == "OtherActionAttack" && action["id"]["tag"] == hand
        })
        .map(|action| &action["targets"][0])
        .unwrap()
}

/// How the target's swings at the player went.
fn taken(result: &Value) -> &Value {
    result["encounterMetrics"]["targets"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|action| action["targets"].as_array().unwrap())
        .find(|target| target["casts"].is_number())
        .unwrap()
}

/// How often one of the player's auras went up, over all fights.
fn procs(result: &Value, aura: u32, fights: f64) -> f64 {
    player(result)["auras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|metrics| metrics["id"]["spellId"] == aura)
        .map_or(0.0, |metrics| {
            (number(&metrics["procsAvg"]) * fights).round()
        })
}

fn landed(target: &Value) -> f64 {
    ["hits", "crits", "glances", "blocks"]
        .iter()
        .map(|outcome| number(&target[outcome]))
        .sum()
}

/// "Reduces the Rage cost of your Shouts and Howls by 5/10/15/20/25%", from 10 for both. The
/// larger area is not in the engine: every shout already reaches every target. Demoralizing Shout
/// stands for the shouts, as `forever-sim` refuses a rotation that casts Battle Shout.
#[test]
fn booming_voice_cuts_the_cost_of_shouts_and_howls() {
    for (case, shout) in CASES.iter().zip([6190, 11556]) {
        for (rank, cost) in [10.0, 9.5, 9.0, 8.5, 8.0, 7.5].into_iter().enumerate() {
            for spell in [shout, HOWL] {
                let talents = format!("-{rank}55001");
                let result = fight(
                    &request(case, &talents, &[cast(BATTLE), cast(spell)], 100),
                    &[],
                );
                let (spent, casts) = rage(&result, spell);
                assert!(casts > 0.0);
                assert_near(
                    -spent / casts,
                    cost,
                    1e-9,
                    &format!("L{} {spell} rank {rank}", case.level),
                );
            }
        }
    }
}

/// "Improves your chance to get a critical strike with melee attacks by 1/2/3/4/5%".
#[test]
fn cruelty_crits_more_often() {
    for case in &CASES {
        let crit = |rank: usize| {
            let mut request = request(case, &format!("-0{rank}"), &[cast(BATTLE)], 1000);
            request["gear"] = json!(DAGGERS);
            let result = fight(&request, &[]);
            let (main, off) = (swings(&result, 1), swings(&result, 2));
            100.0 * (number(&main["crits"]) + number(&off["crits"]))
                / (number(&main["casts"]) + number(&off["casts"]))
        };
        let untalented = crit(0);
        for rank in 1..=5 {
            // 70,000 swings a rank: half a percent is over three standard errors.
            assert_near(
                crit(rank) - untalented,
                rank as f64,
                0.5,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases the time before your Rage begins to decay after leaving combat by 2/4/6/8/10 sec".
/// A request is one fight that starts at no Rage and ends with the fight, so nothing decays and
/// no rank may change it. The gap is a chain of pulls, which the engine has no way to run.
#[test]
fn lingering_rage_changes_nothing_inside_one_fight() {
    for case in &CASES {
        let rotation = [cast(BATTLE), cast(case.heroic_strike)];
        let run = |rank: usize| fight(&request(case, &format!("-05{rank}"), &rotation, 100), &[]);
        let untalented = run(0);
        for rank in 1..=5 {
            assert_eq!(run(rank), untalented, "L{} rank {rank}", case.level);
        }
    }
}

/// "Gives you a 12/24/36/48/60% chance to generate 1 additional Rage when you deal melee damage
/// with a weapon": swings, and Heroic Strike in place of one.
#[test]
fn unbridled_wrath_gives_a_rage_for_a_share_of_the_hits() {
    for case in &CASES {
        for (rank, chance) in [0.0, 12.0, 24.0, 36.0, 48.0, 60.0].into_iter().enumerate() {
            let what = format!("L{} rank {rank}", case.level);
            let rotation = [cast(BATTLE), cast(case.heroic_strike)];
            let mut request = request(case, &format!("-050{rank}"), &rotation, 1500);
            let result = fight(&request, &[]);
            let strikes = landed(action(&result, case.heroic_strike));
            let hits = strikes + landed(swings(&result, 1));
            assert!(strikes > 0.25 * hits, "{strikes} of {hits}");
            let (gain, procs) = rage(&result, 12964);
            assert_eq!(gain, procs);
            // 20,000 hits a rank: 1.2 percent is over three standard errors.
            assert_near(100.0 * procs / hits, chance, 1.2, &what);

            // Both hands of a pair. A light hit that is blocked can deal no damage, which gives
            // nothing, so the hits it is a share of lie between the unblocked and all of them.
            request["gear"] = json!(DAGGERS);
            request["rotation"] = json!([cast(BATTLE)]);
            let result = fight(&request, &[]);
            let hands = [swings(&result, 1), swings(&result, 2)];
            let hits: f64 = hands.iter().map(|hand| landed(hand)).sum();
            let blocks: f64 = hands.iter().map(|hand| number(&hand["blocks"])).sum();
            let (_, procs) = rage(&result, 12964);
            assert!(100.0 * procs / hits <= chance + 1.0, "{what}");
            assert!(100.0 * procs / (hits - blocks) >= chance - 1.0, "{what}");
        }
    }
}

/// "Increases your chance to hit with off-hand attacks by 4/7/10%", and only with those.
#[test]
fn furious_precision_misses_less_with_the_off_hand() {
    for case in &CASES {
        let missed = |rank: usize| {
            let mut request = request(case, &format!("-0550{rank}"), &[cast(BATTLE)], 1000);
            request["gear"] = json!(DAGGERS);
            let result = fight(&request, &[]);
            [1, 2].map(|hand| {
                let swings = swings(&result, hand);
                100.0 * number(&swings["misses"]) / number(&swings["casts"])
            })
        };
        let [main, off] = missed(0);
        for (rank, more) in [(1, 4.0), (2, 7.0), (3, 10.0)] {
            // 35,000 swings a hand and rank: one percent is three standard errors.
            let [with_main, with_off] = missed(rank);
            let what = format!("L{} rank {rank}", case.level);
            assert_near(off - with_off, more, 1.0, &what);
            assert_near(main - with_main, 0.0, 1.0, &what);
        }
    }
}

/// "Causes all enemies within 10 yds to be Dazed": 10 Rage and a global cooldown, landing on
/// every target. The daze slows movement only, and nothing in the engine reads it.
#[test]
fn piercing_howl_lands_on_every_target_for_its_rage() {
    for case in &CASES {
        for rank in [0, 1] {
            let rotation = [cast(BATTLE), cast(HOWL)];
            let mut request = request(case, &format!("-05500{rank}"), &rotation, 100);
            request["targets"] = json!(3);
            let result = fight(&request, &[]);
            let (spent, casts) = rage(&result, HOWL);
            assert_eq!(casts > 0.0, rank == 1, "L{} rank {rank}", case.level);
            assert_eq!(spent, -10.0 * casts);
            if rank == 1 {
                let howl = player(&result)["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|action| action["id"]["spellId"] == HOWL)
                    .unwrap();
                for target in 0..3 {
                    let target = &howl["targets"][target];
                    assert_eq!(number(&target["hits"]), casts);
                    assert_eq!(number(&target["damage"]), 0.0);
                }
            }
        }
    }
    // Extra talent points reach the talent before the level the spell is listed at.
    let early = json!({
        "class": "warrior", "level": 15, "talent_head_start": 5, "talents_string": "-550001",
        "rotation": [cast(BATTLE), cast(HOWL)], "iterations": 20
    });
    assert!(rage(&fight(&early, &[]), HOWL).1 > 0.0);
}

/// "Regenerates 1/2/3% of your total Health over 6 sec after being the victim of a critical
/// strike or suffering more than 20% of your maximum Health from a single attack".
#[test]
fn blood_craze_heals_after_a_crit_or_a_heavy_hit() {
    const HEAL: u32 = 16488;
    const FIGHTS: u32 = 400;
    for case in &CASES {
        // Swings ten seconds apart, so each heal ends before the next can start.
        let run = |rank: usize, damage: f64| {
            let talents = format!("-055000{rank}");
            let request = request(case, &talents, &[cast(BATTLE)], FIGHTS);
            fight(&swinging(request, damage, 10), &[])
        };
        // The heal is what states the health: it is the same share of it at every rank.
        let tick = |result: &Value| {
            let heal = player(result)["resources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|resource| resource["id"]["spellId"] == HEAL)
                .unwrap();
            number(&heal["gain"]) / number(&heal["events"])
        };
        let health = case.health;
        assert_eq!(procs(&run(0, health), HEAL, FIGHTS.into()), 0.0);
        for (rank, share) in [(1, 0.01), (2, 0.02), (3, 0.03)] {
            let what = format!("L{} rank {rank}", case.level);
            for (part, heavy) in [(0.05, false), (0.5, true)] {
                let result = run(rank, part * health);
                let swing = taken(&result);
                let (hits, crits) = (number(&swing["hits"]), number(&swing["crits"]));
                assert!(hits > 500.0 && crits > 20.0, "{hits} {crits}");
                // Three ticks, two seconds apart.
                assert_near(tick(&result), share * health / 3.0, 1e-6, &what);
                let expected = if heavy { hits + crits } else { crits };
                assert_near(procs(&result, HEAL, FIGHTS.into()), expected, 2.0, &what);
            }
        }
    }
}

/// "Gives you a 30% chance to deal 2/4/6/8/10% increased Physical damage after being the victim
/// of any damaging attack, and a 100% chance to deal 5/10/15/20/25% increased Physical damage
/// after being the victim of a Critical Strike. Lasts 12 sec."
#[test]
fn enrage_raises_damage_after_a_hit_and_more_after_a_crit() {
    const BUFF: u32 = 12880;
    const FIGHTS: u32 = 200;
    for case in &CASES {
        let not_bleeding = json!({"not": {"val": {"dotIsActive": {
            "spellId": {"spellId": case.rend}
        }}}});
        let run = |rank: usize, iterations: u32, seed: u32, length: u32, speed: u32| {
            let rotation = [cast(BATTLE), cast_if(case.rend, not_bleeding.clone())];
            let mut request = request(case, &format!("-0550000{rank}"), &rotation, iterations);
            request["seed"] = json!(seed);
            request["fight_length"] = json!(length);
            fight(&swinging(request, 10.0, speed), &[])
        };
        // Rend's ticks differ only by the damage done modifier, so the sizes seen over many
        // single fights are the untouched tick and one for each strength of Enrage.
        let ticks = |rank: usize| {
            let mut sizes: Vec<f64> = (1..=60)
                .flat_map(|seed| {
                    let result = fight_ticks(&run(rank, 1, seed, 60, 8), case.rend);
                    result.into_iter().flatten()
                })
                .collect();
            sizes.sort_by(f64::total_cmp);
            sizes.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            sizes
        };
        let untalented = ticks(0);
        assert_eq!(untalented.len(), 1);
        for rank in 1..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let sizes = ticks(rank);
            assert_eq!(sizes.len(), 3, "{what}: {sizes:?}");
            let bonus = [0.0, 0.02 * rank as f64, 0.05 * rank as f64];
            for (size, bonus) in sizes.iter().zip(bonus) {
                assert_near(size / untalented[0], 1.0 + bonus, 1e-9, &what);
            }
            // Swings 20 seconds apart, so each Enrage ends before the next can start, and in
            // fights long enough that few are cut short by the end.
            let result = run(rank, FIGHTS, 1, 600, 20);
            let swing = taken(&result);
            let (hits, crits) = (number(&swing["hits"]), number(&swing["crits"]));
            let after_hits = procs(&result, BUFF, FIGHTS.into()) - crits;
            assert!(hits > 4000.0 && crits > 200.0, "{hits} {crits}");
            // Three percent is over four standard errors of 4,000 hits.
            assert_near(100.0 * after_hits / hits, 30.0, 3.0, &what);
            let up = player(&result)["auras"]
                .as_array()
                .unwrap()
                .iter()
                .find(|metrics| metrics["id"]["spellId"] == BUFF)
                .unwrap();
            assert_near(
                number(&up["uptimeSecondsAvg"]) / number(&up["procsAvg"]),
                12.0,
                0.3,
                &what,
            );
        }
    }
}

/// The smallest and largest tick of a bleed that did not crit, if it ticked.
fn fight_ticks(result: &Value, bleed: u32) -> [Option<f64>; 2] {
    let range = &action(result, bleed)["tickRange"];
    ["min", "max"].map(|end| range[end].as_f64())
}

/// These talents and the early Arms ones make legal builds at level 31 and 60. The next Fury
/// talent, which this list does not check yet, is still refused by name.
#[test]
fn accepts_the_early_fury_talents_and_refuses_the_next_by_name() {
    for (case, talents) in CASES.iter().zip(["35-55000103", "05323213-55553135"]) {
        let rotation = [
            cast(BATTLE),
            cast(case.overpower),
            cast(case.rend),
            cast(HOWL),
            cast(case.heroic_strike),
        ];
        let input = swinging(request(case, talents, &rotation, 20), 10.0, 2).to_string();
        let result = simulate(input.as_bytes()).unwrap();
        for spell in [case.overpower, case.rend, HOWL, case.heroic_strike] {
            assert!(result
                .casts
                .iter()
                .any(|cast| cast.spell_id == spell && cast.casts > 0));
        }
    }
    let input = request(&CASES[1], "-555000001", &[], 1).to_string();
    let error = simulate(input.as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert_eq!(
        error.message,
        "unsupported talents: Dual Wield Specialization"
    );
}
