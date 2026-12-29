//! Every rank of the Paladin talents `forever-sim` accepts, fought at level 30 and at 60 and held
//! against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read
//! 28 December 2026).

use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, rage, swinging,
    swings, taken,
};
use super::*;
use serde_json::json;

const JUDGEMENT: u32 = 20271;

/// A level, a two-hander for it, and the ranks known there.
struct Case {
    level: u32,
    weapon: u32,
    righteousness: u32,
    crusader: u32,
    command: u32,
    strike: u32,
    consecration: u32,
    /// Judgement of Righteousness.
    judged: u32,
}

const CASES: [Case; 2] = [
    Case {
        level: 30,
        weapon: 6975,
        righteousness: 20289,
        crusader: 20305,
        command: 20915,
        strike: 680,
        consecration: 20116,
        judged: 20282,
    },
    Case {
        level: 60,
        weapon: 17076,
        righteousness: 20293,
        crusader: 20308,
        command: 20920,
        strike: 10333,
        consecration: 20924,
        judged: 20286,
    },
];

/// The attack power that doubles a target's swing in the engine.
const POWER_TO_DOUBLE: f64 = 1.0 / 0.00052;

/// Casts a seal whenever it is down.
fn seal(spell: u32) -> Value {
    cast_if(
        spell,
        json!({"not": {"val": {"auraIsActive": {"auraId": {"spellId": spell}}}}}),
    )
}

fn request(case: &Case, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "paladin", "level": case.level, "gear": [case.weapon], "fight_length": 60,
        "talents_string": format!("--{talents}"), "rotation": rotation, "iterations": iterations
    })
}

/// The seal, then Judgement and Holy Strike on cooldown: the order of ForeverDB's Retribution
/// rotation (<https://foreverdb.net/sim/paladin/retribution>).
fn striking(case: &Case, kept: u32) -> [Value; 3] {
    [seal(kept), cast(JUDGEMENT), cast(case.strike)]
}

/// The mana one cast of a spell takes.
fn cost(result: &Value, spell: u32) -> f64 {
    let (spent, casts) = rage(result, spell);
    -spent / casts
}

/// "Increases your Parry chance by 1/2/3/4/5%".
#[test]
fn deflection_parries_more_of_the_targets_swings() {
    for case in &CASES {
        let parried = |rank: u32| {
            let rotation = [seal(case.righteousness)];
            let request = request(case, &rank.to_string(), &rotation, 1000);
            let result = fight(&swinging(request, 10.0, 1), &[]);
            let swings = taken(&result);
            100.0 * number(&swings["parries"]) / number(&swings["casts"])
        };
        let untalented = parried(0);
        for rank in 1..=5 {
            // 60,000 swings a rank: half a percent is over three standard errors of the difference.
            let what = format!("L{} rank {rank}", case.level);
            assert_near(parried(rank) - untalented, f64::from(rank), 0.5, &what);
        }
    }
}

/// "Reduces the Mana cost of all instant cast spells and abilities by 2/4/6/8/10%": Holy Light,
/// which has a cast time, costs what it did.
#[test]
fn benediction_cheapens_instant_casts_only() {
    for (case, holy_light) in CASES.iter().zip([1026, 10329]) {
        let costs = |rank: u32, spells: &[u32]| -> Vec<f64> {
            let rotation: Vec<_> = spells.iter().map(|spell| cast(*spell)).collect();
            let result = fight(&request(case, &format!("0{rank}"), &rotation, 10), &[]);
            spells.iter().map(|spell| cost(&result, *spell)).collect()
        };
        for spells in [
            vec![case.righteousness, JUDGEMENT, case.strike],
            vec![case.crusader],
            vec![case.consecration],
            vec![25780],
            vec![holy_light],
        ] {
            let untalented = costs(0, &spells);
            for rank in 1..=5 {
                let less = if spells[0] == holy_light { 0.0 } else { 0.02 };
                for (cost, full) in costs(rank, &spells).iter().zip(&untalented) {
                    let what = format!("L{} {spells:?} rank {rank}", case.level);
                    assert_near(cost / full, 1.0 - less * f64::from(rank), 1e-9, &what);
                }
            }
        }
    }
}

/// "Decreases the cooldown of your Judgement ability by 1/2 sec", from 10.
#[test]
fn improved_judgement_judges_more_often() {
    for case in &CASES {
        for (rank, cooldown) in [10.0, 9.0, 8.0].into_iter().enumerate() {
            let rotation = [seal(case.righteousness), cast(JUDGEMENT)];
            let talents = format!("50{rank}");
            let mut request = request(case, &talents, &rotation, 1);
            request["fight_length"] = json!(119);
            let result = fight(&request, &[]);
            // The seal's global cooldown does not hold the first Judgement.
            let judgements = (119.0_f64 / cooldown).ceil();
            assert_eq!(
                rage(&result, JUDGEMENT).1,
                judgements,
                "L{} rank {rank}",
                case.level
            );
        }
    }
}

/// "Improves your chance to get a critical strike with all spells and attacks by 2/4/6%".
#[test]
fn conviction_crits_more_often_with_spells_and_attacks() {
    for case in &CASES {
        let crits = |rank: u32| {
            let rotation = [seal(case.righteousness), cast(JUDGEMENT), cast(case.strike)];
            let mut request = request(case, &format!("500{rank}"), &rotation, 4000);
            request["fight_length"] = json!(120);
            let result = fight(&request, &[]);
            // A swing rolls once for everything, so its crits are a share of all swings.
            let share = |target: &Value, of: f64| 100.0 * number(&target["crits"]) / of;
            let swing = swings(&result, 1);
            let [strike, judged] = [case.strike, case.judged].map(|spell| action(&result, spell));
            [
                share(swing, number(&swing["casts"])),
                share(strike, landed(strike)),
                share(judged, landed(judged)),
            ]
        };
        let untalented = crits(0);
        for rank in 1..=3 {
            for (index, crit) in crits(rank).into_iter().enumerate() {
                let what = format!("L{} rank {rank} attack {index}", case.level);
                assert_near(crit - untalented[index], 2.0 * f64::from(rank), 0.8, &what);
            }
        }
    }
}

/// "Gives your Judgement ability a 33/66/100% chance to return 20/40/60% of the Mana cost of the
/// judged seal", the cost before Benediction, whatever its rank.
#[test]
fn sanctified_judgement_returns_a_share_of_the_seals_cost() {
    for case in &CASES {
        let run = |talents: &str| {
            let rotation = striking(case, case.righteousness);
            fight(&request(case, talents, &rotation, 1000), &[])
        };
        let seal_cost = cost(&run("5"), case.righteousness);
        assert_eq!(rage(&run("5"), 1311074), (0.0, 0.0));
        for (benediction, others) in [(0, "5"), (3, "5"), (5, "0")] {
            for (rank, chance, share) in [(1, 0.33, 0.2), (2, 0.66, 0.4), (3, 1.0, 0.6)] {
                let result = run(&format!("{others}{benediction}00{rank}"));
                let what = format!("L{} rank {rank} beside {benediction}", case.level);
                let (gained, times) = rage(&result, 1311074);
                assert_near(gained / times, share * seal_cost, 1e-6, &what);
                let judgements = rage(&result, JUDGEMENT).1;
                assert_near(times / judgements, chance, 0.03, &what);
            }
        }
    }
}

/// Over ten minutes both mana talents are worth damage, which a one minute fight can not show.
#[test]
fn the_mana_talents_raise_damage_in_a_long_fight() {
    for case in &CASES {
        let dps = |talents: &str| {
            let mut rotation = striking(case, case.righteousness).to_vec();
            rotation.push(cast(case.consecration));
            let mut request = request(case, talents, &rotation, 100);
            request["fight_length"] = json!(600);
            simulate(request.to_string().as_bytes())
                .unwrap()
                .dps
                .unwrap()
        };
        let untalented = dps("5");
        assert!(dps("55") > untalented, "L{}", case.level);
        assert!(dps("50003") > 1.05 * untalented, "L{}", case.level);
    }
}

/// "Gives your damaging melee attacks a chance to reduce the target's Attack Power by 67/134/201
/// for 30 sec", at level 60.
#[test]
fn vindication_weakens_the_targets_swings() {
    const POWER: f64 = 300.0;
    for (case, reduction) in CASES.iter().zip([95.5 / 3.0, 200.5 / 3.0]) {
        for rank in 0..=3 {
            let rotation = [seal(case.righteousness)];
            let talents = format!("55000{rank}");
            let mut request = request(case, &talents, &rotation, 100);
            request["target_swing"] = json!({
                "min_damage": 100, "max_damage": 100, "speed": 2, "attack_power": POWER
            });
            let result = fight(&request, &[]);
            let range = &taken(&result)["hitRange"];
            // The first swings land before the debuff is up, and the rest while it is.
            let swing = |power: f64| 1.0 + power / POWER_TO_DOUBLE;
            let lowest = number(&range["min"]) / number(&range["max"]);
            let expected = swing(POWER - reduction * f64::from(rank)) / swing(POWER);
            assert_near(
                lowest,
                expected,
                1e-3,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Gives the Paladin a chance to deal additional Holy damage equal to 70% of normal weapon
/// damage", at each trained rank, and only with the talent.
#[test]
fn seal_of_command_hits_for_a_share_of_the_weapon() {
    const HIT: u32 = 20424;
    for (level, weapon, command, judged) in [
        (30, 6975, 20915, 20962),
        (40, 6975, 20918, 20961),
        (50, 17076, 20919, 20967),
        (60, 17076, 20920, 20968),
    ] {
        let run = |talents: &str| {
            let request = json!({
                "class": "paladin", "level": level, "gear": [weapon], "iterations": 1000,
                "talents_string": talents, "rotation": [seal(command), cast(JUDGEMENT)]
            });
            // Holy damage passes armor, so the swing it is measured against meets none.
            fight_as(&request, |proto| {
                proto["encounter"]["targets"][0]["stats"][30] = json!(0.0);
            })
        };
        let result = run("--55000001");
        let most = |target: &Value| number(&target["hitRange"]["max"]);
        let share = most(action(&result, HIT)) / most(swings(&result, 1));
        assert_near(share, 0.7, 0.01, &format!("L{level}"));
        assert!(number(&action(&result, judged)["hits"]) > 0.0, "L{level}");
        assert!(player(&run("--55"))["actions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|action| action["id"]["spellId"] != command));
    }
}

/// "Reduces the duration of Fear and Disorient effects on you by 15/30%" and "Increases movement
/// speed and mounted movement speed by 8/15%": no target frightens and the player never moves.
#[test]
fn talents_without_their_mechanic_change_nothing() {
    for case in &CASES {
        let run = |talents: &str| {
            let rotation = striking(case, case.righteousness);
            let request = swinging(request(case, talents, &rotation, 100), 10.0, 2);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            (result.dps, result.dtps)
        };
        for talents in ["5500001", "5500002", "550000001", "550000002"] {
            assert_eq!(run(talents), run("55"), "L{} {talents}", case.level);
        }
    }
}

/// All nine talents at full rank, 26 points, are a legal build from level 35, and a talent of the
/// next tier is still refused by name.
#[test]
fn whole_early_retribution_builds_run() {
    for (level, case) in [(35, &CASES[0]), (60, &CASES[1])] {
        let run = |talents: &str| {
            let mut rotation = vec![cast_if(
                case.crusader,
                json!({"cmp": {
                    "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "1s"}}
                }}),
            )];
            rotation.extend(striking(case, case.command));
            let mut request = request(case, talents, &rotation, 50);
            request["level"] = json!(level);
            simulate(request.to_string().as_bytes())
        };
        let casts = run("552333212").unwrap().casts;
        for spell in [case.command, case.strike] {
            assert!(
                casts.iter().any(|cast| cast.spell_id == spell),
                "L{level} {spell}"
            );
        }
        let error = run("5523330011").err().unwrap();
        assert_eq!(error.code, "unsupported_talents");
        assert!(error.message.contains("Eye for an Eye"));
        assert!(!error.message.contains("Vindication"));
    }
}

/// Attack power raises the target's swing, and a request without it reads as one with none.
#[test]
fn target_swing_takes_attack_power() {
    let swing = |power: Option<f64>| {
        let mut request = request(&CASES[1], "", &[seal(20293)], 200);
        request["target_swing"] = json!({"min_damage": 50, "max_damage": 50, "speed": 2});
        if let Some(power) = power {
            request["target_swing"]["attack_power"] = json!(power);
        }
        simulate(request.to_string().as_bytes()).map(|result| result.dtps.unwrap())
    };
    let bare = swing(None).unwrap();
    assert_eq!(swing(Some(0.0)).unwrap(), bare);
    assert_near(
        swing(Some(POWER_TO_DOUBLE)).unwrap() / bare,
        2.0,
        1e-6,
        "doubled",
    );
    assert_eq!(swing(Some(-1.0)).err().unwrap().code, "target_swing");
}

/// A talent head start buys Seal of Command before level 20, which its row states. The point
/// teaches the first rank, so it casts, by whichever rank the rotation names. Without the point it
/// does not.
#[test]
fn seal_of_command_casts_as_soon_as_it_is_bought() {
    let case = &CASES[0];
    for named in [20375, 20920] {
        let casts = |talents: &str| {
            let mut request = request(case, talents, &[seal(named)], 20);
            request["level"] = json!(15);
            request["talent_head_start"] = json!(5);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            result.casts.iter().any(|cast| cast.spell_id == 20375)
        };
        assert!(casts("55000001"), "{named}");
        assert!(!casts("55000000"), "{named}");
    }
}
