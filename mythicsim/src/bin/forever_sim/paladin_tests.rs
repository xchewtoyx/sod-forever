//! Every rank of the Paladin talents `forever-sim` accepts, fought at level 30 and at 60 and held
//! against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read
//! 28 December 2026).

use super::druid_tests::stats;
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, rage, swinging,
    swings, taken,
};
use super::*;
use forever_engine::contracts::prepared_v2::{Effect, PreparedV2, Spell};
use serde_json::json;

const JUDGEMENT: u32 = 20271;
/// Flurry Axe.
const ONE_HANDER: u32 = 871;

const HOLY_TREE: &str = "55325215222121251";
const HOLY_HEALS: [i32; 3] = [10329, 19943, 25903];

fn holy_request(tree: &str) -> Value {
    json!({
        "class": "paladin", "spec": "holy", "level": 60, "fight_length": 45, "iterations": 10,
        "talents_string": format!("{tree}-5-"), "rotation": [cast(19943)]
    })
}

fn holy_rank(slot: usize, rank: usize) -> PreparedV2 {
    let mut tree = HOLY_TREE.as_bytes().to_vec();
    tree[slot] = b'0' + rank as u8;
    if slot == 3 && rank < 2 {
        tree[7] = b'0'; // Illumination needs 2/2 Reverence.
    }
    if slot == 13 && rank == 0 {
        tree[14] = b'0'; // Boundless Light and Light's Vigil need Holy Shock.
        tree[16] = b'0';
    }
    let request = holy_request(std::str::from_utf8(&tree).unwrap());
    prepare(&serde_json::from_value(request).unwrap()).unwrap()
}

fn holy_spell(build: &PreparedV2, id: i32) -> Option<&Spell> {
    build.player.spells.iter().find(|spell| {
        spell
            .action_id
            .as_ref()
            .is_some_and(|action| action.spell_id == id)
    })
}

fn holy_effect<'a>(build: &'a PreparedV2, kind: &str) -> Option<&'a Effect> {
    build.effects.iter().find(|effect| effect.kind() == kind)
}

fn holy_curve(slot: usize, name: &str, expected: &[f64], value: impl Fn(&PreparedV2) -> f64) {
    for (rank, &expected) in expected.iter().enumerate() {
        assert_near(
            value(&holy_rank(slot, rank)),
            expected,
            1e-7,
            &format!("{name} rank {rank}"),
        );
    }
}

#[test]
fn holy_passive_talents_follow_foreverdb_curves() {
    for id in HOLY_HEALS {
        holy_curve(2, "Healing Light", &[1.0, 1.04, 1.08, 1.12], |build| {
            holy_spell(build, id).unwrap().damage_multiplier_additive
        });
        holy_curve(
            15,
            "Holy Power",
            &[0.0, 0.10, 0.20, 0.30, 0.40, 0.50],
            |build| holy_spell(build, id).unwrap().crit_multiplier_additive,
        );
    }
    holy_curve(3, "Reverence", &[0.0, 0.15, 0.30], |build| {
        build.player.pseudo_stats.spirit_regen_rate_casting
    });
    for id in [10314, 10318] {
        holy_curve(5, "Purifying Power", &[1.0, 0.83, 0.67], |build| {
            holy_spell(build, id).unwrap().cd_multiplier
        });
        holy_curve(9, "Divine Precision", &[0.0, 4.0, 8.0], |build| {
            holy_spell(build, id).unwrap().bonus_hit_percent
        });
    }
    holy_curve(14, "Boundless Light", &[0.0, 15.0, 30.0], |build| {
        let bonus = holy_spell(build, 25903).unwrap().bonus_crit_percent;
        let Some(Effect::OathOfLight {
            boundless_light_crit,
            ..
        }) = holy_effect(build, "oath_of_light")
        else {
            panic!("missing Oath of Light");
        };
        assert_eq!(bonus, *boundless_light_crit);
        bonus
    });
}

#[test]
fn holy_triggered_talents_follow_foreverdb_curves() {
    holy_curve(
        7,
        "Illumination",
        &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0],
        |build| match holy_effect(build, "illumination") {
            Some(Effect::Illumination {
                proc_chance,
                refund,
                ..
            }) => {
                assert_eq!(*refund, 0.70);
                *proc_chance
            }
            _ => 0.0,
        },
    );
    holy_curve(
        10,
        "Infusion of Light",
        &[0.0, -0.5, -1.0],
        |build| match holy_effect(build, "holy_light_haste") {
            Some(Effect::HolyLightHaste {
                on_crit,
                cast_time_ns,
                aura,
                ..
            }) => {
                assert!(*on_crit);
                let buff = build
                    .player
                    .auras
                    .iter()
                    .find(|buff| buff.label == *aura)
                    .unwrap();
                assert_eq!(buff.duration_ns, 15_000_000_000);
                *cast_time_ns as f64 / 1e9
            }
            _ => 0.0,
        },
    );
    holy_curve(12, "Consecrated Ground", &[1.0, 1.05, 1.10], |build| {
        let Some(Effect::Consecration {
            consecrated_ground, ..
        }) = holy_effect(build, "consecration")
        else {
            panic!("missing Consecration");
        };
        consecrated_ground
            .as_ref()
            .map_or(1.0, |mark| mark.multiplier)
    });
}

#[test]
fn holy_active_talents_unlock_their_spells() {
    for (slot, kind, id) in [
        (6, "divine_favor", 20216),
        (11, "oath_of_light", 1328548),
        (13, "holy_shock", 1311606),
        (16, "lights_vigil_ally", 1310911),
    ] {
        let absent = holy_rank(slot, 0);
        assert!(holy_spell(&absent, id).is_none(), "{kind} rank 0 spell");
        assert!(holy_effect(&absent, kind).is_none(), "{kind} rank 0 effect");
        let learned = holy_rank(slot, 1);
        assert!(holy_spell(&learned, id).is_some(), "{kind} rank 1 spell");
        match holy_effect(&learned, kind).unwrap() {
            Effect::DivineFavor { crit, spells, .. } => {
                assert_eq!(*crit, 100.0);
                assert_eq!(
                    spells,
                    &[
                        "holy_light",
                        "flash_of_light",
                        "holy_shock_heal",
                        "holy_shock"
                    ]
                );
            }
            Effect::OathOfLight {
                aura,
                holy_light,
                flash_of_light,
                holy_shock,
                ..
            } => {
                assert_eq!(
                    [*holy_light, *flash_of_light, *holy_shock],
                    [600.0, 350.0, 600.0]
                );
                let buff = learned
                    .player
                    .auras
                    .iter()
                    .find(|buff| buff.label == *aura)
                    .unwrap();
                assert_eq!(buff.duration_ns, 3_600_000_000_000);
            }
            Effect::HolyShock { ranks } => {
                assert_eq!(
                    (ranks[0].spell_id, ranks[0].min, ranks[0].max),
                    (id, 128.0, 140.0)
                );
                assert!(holy_spell(&absent, 1311605).is_none());
                let damage = holy_spell(&learned, id).unwrap();
                let heal = holy_spell(&learned, 1311605).unwrap();
                assert_eq!(damage.cd.as_ref().unwrap().duration_ns, 10_000_000_000);
                assert_eq!(
                    damage.cd.as_ref().unwrap().timer,
                    heal.cd.as_ref().unwrap().timer
                );
                let Some(Effect::PaladinHeals { ranks, .. }) =
                    holy_effect(&learned, "paladin_heals")
                else {
                    panic!("missing Holy Shock heal");
                };
                let heal = ranks.iter().find(|rank| rank.spell_id == 1311605).unwrap();
                assert_eq!([heal.min.round(), heal.max.round()], [264.0, 284.0]);
            }
            Effect::LightsVigilAlly { ranks } => {
                assert_eq!(ranks.len(), 3);
                for (rank, (average, cost)) in
                    ranks
                        .iter()
                        .zip([(334.0, 585), (500.0, 800), (704.0, 1070)])
                {
                    assert_eq!(rank.average, average);
                    assert_eq!(rank.players, 5);
                    let buff = learned
                        .player
                        .auras
                        .iter()
                        .find(|buff| buff.label == rank.aura)
                        .unwrap();
                    assert_eq!(buff.duration_ns, 30_000_000_000);
                    let spell = holy_spell(&learned, rank.spell_id).unwrap();
                    assert_eq!(spell.cost.as_ref().unwrap().base_cost, cost);
                }
            }
            _ => panic!("unexpected effect for {kind}"),
        }
    }
}

#[test]
fn level_60_holy_build_runs_in_forever_sim() {
    let mut request = holy_request(HOLY_TREE);
    request["rotation"] = json!([
        cast(20216),
        cast_if(
            1311595,
            json!({"not": {"val": {"auraIsActive": {"auraId": {"spellId": 1311597}}}}})
        ),
        cast(25903),
        cast(19943),
    ]);
    for entry in request["rotation"].as_array_mut().unwrap() {
        entry["action"]["castSpell"]["target"] = json!({"type": "Self"});
    }
    let run = |request: &Value| simulate(&serde_json::to_vec(request).unwrap());
    let output = run(&request).unwrap();
    assert!(output.hps.is_some_and(|hps| hps > 0.0));
    for id in [20216, 1311595, 25903] {
        assert!(
            output
                .casts
                .iter()
                .any(|cast| cast.spell_id == id && cast.casts > 0),
            "missing {id}"
        );
    }
    request["talents_string"] = json!(format!("{HOLY_TREE}-41-"));
    let refusal = run(&request).err().expect("Redoubt remains unsupported");
    assert_eq!(refusal.code, "unsupported_talents");
    assert!(refusal.message.contains("Redoubt"));
}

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
    /// Seal of Righteousness' own hit.
    sealed: u32,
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
        sealed: 25738,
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
        sealed: 25713,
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

/// All nine talents of the first three tiers at full rank, 26 points, are a legal build from level
/// 35.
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

/// The same case at the first level whose talent points reach the last tier.
fn deep(case: &Case) -> u32 {
    case.level.max(40)
}

/// "All critical strikes against you cause 5/10% of the damage taken to the attacker as well".
#[test]
fn eye_for_an_eye_returns_a_share_of_critical_strikes() {
    for case in &CASES {
        for rank in 0..=2 {
            let rotation = [seal(case.righteousness)];
            let request = request(case, &format!("552003000{rank}"), &rotation, 500);
            let result = fight(&swinging(request, 100.0, 2), &[]);
            let crits = number(&taken(&result)["critDamage"]);
            assert!(crits > 0.0);
            let returned = number(&action(&result, 9799)["damage"]);
            // A crit that lands as the fight ends is not answered.
            let what = format!("L{} rank {rank}", case.level);
            assert_near(returned / crits, 0.05 * f64::from(rank), 0.001, &what);
        }
    }
}

/// "Increases the damage of your Holy Strike ability by 20% and causes it to refresh all Judgement
/// effects on the target". Landed white swings refresh them too, which keeps a judgement up through
/// the fight without the talent, so only the damage shows here.
#[test]
fn sacred_arbiter_strengthens_holy_strike() {
    for case in &CASES {
        let run = |rank: u32| {
            let talents = format!("5520030000{rank}");
            fight(&request(case, &talents, &[cast(case.strike)], 500), &[])
        };
        let (without, with) = (run(0), run(1));
        for end in ["min", "max"] {
            let hit = |result: &Value| number(&action(result, case.strike)["hitRange"][end]);
            let what = format!("L{} {end}", case.level);
            assert_near(hit(&with) / hit(&without), 1.2, 0.005, &what);
        }
    }
}

/// "Increases the Physical and Holy damage you deal by 2/4/6%, and reduces all threat you generate
/// by 7/14/20% while a two-handed melee weapon is equipped".
#[test]
fn two_handed_specialization_needs_a_two_hander() {
    for case in &CASES {
        for (weapon, two_handed) in [(case.weapon, true), (ONE_HANDER, false)] {
            let run = |rank: u32| {
                let rotation = striking(case, case.righteousness);
                let talents = format!("55200300000{rank}");
                let mut request = request(case, &talents, &rotation, 200);
                request["gear"] = json!([weapon]);
                fight(&request, &[])
            };
            let per_damage = |result: &Value| {
                number(&player(result)["threat"]["avg"]) / number(&player(result)["dps"]["avg"])
            };
            let untalented = run(0);
            for (rank, less) in [(1, 0.07), (2, 0.14), (3, 0.2)] {
                let result = run(rank);
                let what = format!("L{} weapon {weapon} rank {rank}", case.level);
                let more = if two_handed {
                    0.02 * f64::from(rank)
                } else {
                    0.0
                };
                for (new, old) in [
                    (swings(&result, 1), swings(&untalented, 1)),
                    (
                        action(&result, case.judged),
                        action(&untalented, case.judged),
                    ),
                ] {
                    let ratio = number(&new["hitRange"]["max"]) / number(&old["hitRange"]["max"]);
                    assert_near(ratio, 1.0 + more, 0.002, &what);
                }
                let less = if two_handed { less } else { 0.0 };
                let ratio = per_damage(&result) / per_damage(&untalented);
                assert_near(ratio, 1.0 - less, 0.002, &what);
            }
        }
    }
}

/// "Increases your Physical and Holy damage dealt by 1/2/3% for 30 sec after landing a
/// non-periodic critical strike. Stacks up to 5 times".
#[test]
fn vengeance_stacks_five_times() {
    for case in &CASES {
        for rank in 0..=3 {
            let mut request = request(
                case,
                &format!("55200321220000{rank}"),
                &[seal(case.righteousness)],
                300,
            );
            request["level"] = json!(deep(case));
            request["fight_length"] = json!(300);
            // The seal's own hits do not vary, so their range is the stacks alone.
            let result = fight(&request, &[]);
            let range = &action(&result, case.sealed)["hitRange"];
            let most = number(&range["max"]) / number(&range["min"]);
            let what = format!("L{} rank {rank}", deep(case));
            assert_near(most, 1.0 + 0.05 * f64::from(rank), 1e-6, &what);
        }
    }
}

/// "Increases your spell damage by up to 12/24/36/48/60% of your Intellect, and reduces the cast
/// time of your Hammer of Wrath by 0.2/0.4/0.6/0.8/1.0 sec", from 1. The whole
/// fight is the execute phase here, more than a `forever-sim` request asks for, so the test sets it.
#[test]
fn champion_of_the_light_adds_spell_damage_and_hastens_hammer_of_wrath() {
    for (case, level, hammer) in [(&CASES[0], 44, 24275), (&CASES[1], 60, 24239)] {
        let request = |rank: u32| {
            let talents = format!("552003212200210{rank}");
            // The seal's global cooldown holds the first hammer for 1.5 seconds.
            let rotation = [seal(case.righteousness), cast(hammer)];
            let mut request = request(case, &talents, &rotation, 10);
            request["level"] = json!(level);
            request
        };
        // The hammers thrown by the end of a fight too short for a second.
        let thrown = |rank: u32, seconds: f64| {
            let result = fight_as(&request(rank), |proto| {
                proto["encounter"]["duration"] = json!(1.5 + seconds);
                proto["encounter"]["executeProportion90"] = json!(1);
                proto["encounter"]["executeProportion20"] = json!(1);
            });
            rage(&result, hammer).1
        };
        let untalented = stats(&request(0))("SpellDamage");
        for rank in 0..=5 {
            let what = format!("L{level} rank {rank}");
            let stats = stats(&request(rank));
            let share = 0.12 * f64::from(rank);
            let more = stats("SpellDamage") - untalented;
            assert_near(more, share * stats("Intellect"), 1e-6, &what);
            let cast_time = 1.0 - 0.2 * f64::from(rank);
            assert_eq!(thrown(rank, cast_time + 0.05), 10.0, "{what}");
            if rank < 5 {
                assert_eq!(thrown(rank, cast_time - 0.05), 0.0, "{what}");
            }
        }
    }
}

/// "Your melee attacks store a copy of your active Seal for 15 sec, stacking up to 3 times. Landing
/// an attack with a different Seal consumes all stacks, giving the stored Seal its normal chance to
/// activate once per stack". Seal of Righteousness always activates and is up for two swings or
/// three here, so each of its hits comes twice.
#[test]
fn unsealed_wrath_replays_the_other_seal() {
    let left = |seal: u32, seconds: &str| {
        json!({"cmp": {
            "op": "OpLt", "lhs": {"auraRemainingTime": {"auraId": {"spellId": seal}}},
            "rhs": {"const": {"val": seconds}}
        }})
    };
    let up = |seal: u32| json!({"auraIsActive": {"auraId": {"spellId": seal}}});
    let all = |conditions: Value| json!({"and": {"vals": conditions}});
    let down = |seal: u32| json!({"not": {"val": up(seal)}});
    for case in &CASES {
        let (first, second) = (case.command, case.righteousness);
        let swapping = [
            cast_if(first, all(json!([down(first), down(second)]))),
            cast_if(second, all(json!([up(first), left(first, "18s")]))),
            cast_if(first, all(json!([up(second), left(second, "22s")]))),
        ];
        let run = |rank: u32, rotation: &[Value]| {
            let talents = format!("5520032122002105{rank}");
            let mut request = request(case, &talents, rotation, 1000);
            request["level"] = json!(deep(case));
            // Long enough for the swing that spends the third round of stored seals.
            request["fight_length"] = json!(70);
            let result = fight(&request, &[]);
            let hits = landed(action(&result, case.sealed));
            (number(&player(&result)["dps"]["avg"]), hits)
        };
        let ((without, sealed), (with, replayed)) = (run(0, &swapping), run(1, &swapping));
        let what = format!("L{}", deep(case));
        assert!(with > without, "{what}");
        assert_near(replayed / sealed, 2.0, 0.1, &what);
        let one = [seal(first)];
        assert_eq!(run(0, &one), run(1, &one), "{what} with one seal");
    }
}

/// Turn Evil shortens Turn Undead, and Repentance is a spell that incapacitates a Humanoid until it
/// is next hurt. The engine has neither spell, so their points change nothing.
#[test]
fn turn_evil_and_repentance_wait_for_their_spells() {
    let case = &CASES[1];
    let run = |talents: &str| {
        let rotation = striking(case, case.righteousness);
        let request = request(case, talents, &rotation, 100);
        simulate(request.to_string().as_bytes()).unwrap().dps
    };
    for talents in ["552003212000200", "5520032120000100"] {
        assert_eq!(run(talents), run("5520032120000"), "{talents}");
    }
}

/// A request with a full Holy, Protection and Retribution string in place of the
/// Retribution only one `request` builds.
fn full_request(case: &Case, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    let mut request = request(case, "", rotation, iterations);
    request["talents_string"] = json!(talents);
    request
}

/// "Increases your Strength by 2/4/6/8/10%" and "Increases your total Intellect by
/// 2/4/6/8/10%". A stat is a whole number of points.
#[test]
fn divine_strength_and_divine_intellect_raise_their_stat() {
    for case in &CASES {
        for (talents, stat) in [("0{}", "Strength"), ("-{}", "Intellect")] {
            let at = |rank: u32| {
                let request = full_request(
                    case,
                    &talents.replace("{}", &rank.to_string()),
                    &[seal(case.righteousness)],
                    1,
                );
                stats(&request)(stat)
            };
            let untalented = at(0);
            for rank in 1..=5 {
                let whole = (untalented * (1.0 + 0.02 * f64::from(rank)) + 1e-9).floor();
                assert_eq!(at(rank), whole, "L{} {stat} rank {rank}", case.level);
            }
        }
    }
}

/// "Gives your Flash of Light, Holy Light, and Light's Vigil spells a 14/28/42/56/70%
/// chance to not lose casting time when you take damage": the spells it names are
/// heals, and a Retribution fight casts none of them for damage, so its points change
/// nothing here (docs/mechanics.md).
#[test]
fn spiritual_focus_changes_no_damage() {
    for case in &CASES {
        let run = |rank: u32| {
            let request = full_request(
                case,
                &rank.to_string(),
                &striking(case, case.righteousness),
                100,
            );
            let result = simulate(swinging(request, 10.0, 2).to_string().as_bytes()).unwrap();
            (result.dps, result.dtps)
        };
        for rank in 1..=5 {
            assert_eq!(run(rank), run(0), "L{} rank {rank}", case.level);
        }
    }
}

/// "Increases the damage done by your Seals and Judgements by 3/6/9/12/15%". Spiritual
/// Focus fills the tier above it and changes no damage.
#[test]
fn improved_seals_strengthens_seals_and_judgements() {
    for case in &CASES {
        let run = |rank: u32| {
            let request = full_request(
                case,
                &format!("5000{rank}"),
                &striking(case, case.righteousness),
                200,
            );
            fight(&request, &[])
        };
        let untalented = run(0);
        for rank in 1..=5 {
            let result = run(rank);
            for spell in [case.sealed, case.judged] {
                let ratio = number(&action(&result, spell)["hitRange"]["max"])
                    / number(&action(&untalented, spell)["hitRange"]["max"]);
                let what = format!("L{} spell {spell} rank {rank}", case.level);
                assert_near(ratio, 1.0 + 0.03 * f64::from(rank), 0.002, &what);
            }
        }
    }
}

/// "Reduces the mana cost of your Consecration, Holy Wrath, Exorcism, and Hammer of
/// Wrath spells by 20/40%". Spiritual Focus and Improved Seals fill the tiers above it
/// and change no cost.
#[test]
fn holy_conduit_cheapens_its_spells() {
    for case in &CASES {
        for spell in [case.consecration, 5614] {
            let costs = |rank: u32| {
                let request = full_request(case, &format!("50005000{rank}"), &[cast(spell)], 10);
                // Exorcism casts only on an Undead target.
                let result = fight_as(&request, |proto| {
                    proto["encounter"]["targets"][0]["mobType"] = json!("MobTypeUndead");
                });
                cost(&result, spell)
            };
            let untalented = costs(0);
            for rank in 1..=2 {
                let what = format!("L{} spell {spell} rank {rank}", case.level);
                assert_near(
                    costs(rank) / untalented,
                    1.0 - 0.2 * f64::from(rank),
                    1e-9,
                    &what,
                );
            }
        }
    }
}

/// "Improves your chance to hit by 1/2/3%", with melee weapons and spells alike.
/// Divine Intellect fills the tier above it and changes no hit.
#[test]
fn precision_adds_melee_and_spell_hit() {
    for case in &CASES {
        let at = |rank: u32| {
            let request = full_request(case, &format!("-50{rank}"), &[seal(case.righteousness)], 1);
            let stats = stats(&request);
            (stats("PhysicalHitPercent"), stats("SpellHitPercent"))
        };
        let untalented = at(0);
        for rank in 1..=3 {
            let (melee, spell) = at(rank);
            let what = format!("L{} rank {rank}", case.level);
            assert_near(melee - untalented.0, f64::from(rank), 1e-9, &what);
            assert_near(spell - untalented.1, f64::from(rank), 1e-9, &what);
        }
    }
}

/// A Retribution build using all six Holy and Protection talents runs at level 60, and
/// a level 25 build with points in Spiritual Focus runs too.
#[test]
fn holy_and_protection_talents_run_in_retribution_builds() {
    let case = &CASES[1];
    let request = full_request(
        case,
        "550050002-503-552333010013",
        &striking(case, case.command),
        50,
    );
    let casts = simulate(request.to_string().as_bytes()).unwrap().casts;
    for spell in [case.command, case.strike] {
        assert!(casts.iter().any(|cast| cast.spell_id == spell), "{spell}");
    }

    let case = &CASES[0];
    let mut request = full_request(
        case,
        "5--55",
        &[seal(case.righteousness), cast(JUDGEMENT)],
        20,
    );
    request["level"] = json!(25);
    let casts = simulate(request.to_string().as_bytes()).unwrap().casts;
    // The seal rank a level 25 Paladin knows, not the level 30 case's rank.
    assert!(casts.iter().any(|cast| cast.spell_id == 20288));
}

/// All seventeen talents at full rank at 60, 44 points, and with 31 points at 40, are legal builds,
/// and a talent of another tree is still refused by name.
#[test]
fn whole_retribution_builds_run() {
    for (case, talents) in CASES.iter().zip(["55231111111111321", "55233321221321351"]) {
        let run = |talents: &str| {
            let mut request = request(case, talents, &striking(case, case.command), 50);
            request["level"] = json!(deep(case));
            simulate(request.to_string().as_bytes())
        };
        let casts = run(talents).unwrap().casts;
        for spell in [case.command, case.strike] {
            assert!(casts.iter().any(|cast| cast.spell_id == spell), "{spell}");
        }
    }
    for (talents, name) in [("-05", "Redoubt")] {
        let mut request = request(&CASES[1], "", &[seal(20293)], 1);
        request["talents_string"] = json!(talents);
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "unsupported_talents");
        assert!(error.message.contains(name), "{}", error.message);
    }
}

/// The builds of `fixtures/paladin_builds.py`, ForeverDB's at 60, through the engine.
/// Some use Protection talents the compact CLI still refuses.
#[test]
fn foreverdbs_retribution_builds_run() {
    let case = &CASES[1];
    let rotation = striking(case, case.command);
    for talents in [
        "050050002-503-05233011201301351",
        "050050002-503-50233011201301351",
        "0502521022--05233021201301351",
        "05025210220101--0523301120130135",
        "05025210221021--0523320120130033",
        "50025010222101--5023310120130135",
    ] {
        let result = fight_as(&request(case, "", &rotation, 50), |proto| {
            proto["raid"]["parties"][0]["players"][0]["talentsString"] = json!(talents);
        });
        // Holy Strike, Seal of Command's hit and its judgement.
        for spell in [case.strike, 20424, 20968] {
            assert!(landed(action(&result, spell)) > 0.0, "{talents}: {spell}");
        }
    }
}

/// The Paladin abilities on ForeverDB's list of buffs and nerfs
/// (<https://foreverdb.net/data/buffs-nerfs.json>), at the highest rank and with a two-hander, but for
/// Seal of Righteousness on a one-hander and Retribution Aura's first rank.
#[test]
fn the_changed_abilities_do_what_foreverdb_lists() {
    let case = &CASES[1];
    let run = |rotation: &[Value], change: &dyn Fn(&mut Value)| {
        fight_as(&request(case, "", rotation, 100), change)
    };
    let least = |result: &Value, spell: u32| number(&action(result, spell)["hitRange"]["min"]);

    // Seal of Righteousness takes 12% of Holy spell power and its judgement 42.9%. A Flask of
    // Supreme Power adds 150.
    let rotation = [seal(case.righteousness), cast(JUDGEMENT)];
    let plain = run(&rotation, &|_| {});
    let flask = run(&rotation, &|proto| {
        proto["raid"]["parties"][0]["players"][0]["consumables"] = json!({"flaskId": 13512});
    });
    // With a one-hander the seal's share is 7.65%.
    let one_handed = |change: &dyn Fn(&mut Value)| {
        let mut request = request(case, "", &rotation, 100);
        request["gear"] = json!([ONE_HANDER]);
        least(&fight_as(&request, change), case.sealed)
    };
    let more = one_handed(&|proto| {
        proto["raid"]["parties"][0]["players"][0]["consumables"] = json!({"flaskId": 13512});
    }) - one_handed(&|_| {});
    assert_near(more, 0.0765 * 150.0, 1e-6, "one-hander");

    // Judgement of the Crusader adds "up to" 161: the same share of it as of spell power.
    let start = json!({"cmp": {
        "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "1s"}}
    }});
    let judged = [
        cast_if(case.crusader, start),
        cast(JUDGEMENT),
        seal(case.righteousness),
    ];
    let crusader = run(&judged, &|_| {});
    for (spell, share) in [(case.sealed, 0.12), (case.judged, 0.429)] {
        for (result, power) in [(&flask, 150.0), (&crusader, 161.0)] {
            let more = least(result, spell) - least(&plain, spell);
            // The judgement rolls its damage, so the least hit is only near its minimum.
            assert_near(more, share * power, 0.1, &format!("{spell} {power}"));
        }
    }

    // Consecration ticks for 12 on everyone and 27 more on the first four enemies: "96 Holy damage
    // over 8 sec" and "an additional 216".
    for targets in [1, 4, 5] {
        let result = run(&[cast(case.consecration)], &|proto| {
            let target = proto["encounter"]["targets"][0].clone();
            proto["encounter"]["targets"] = json!(vec![target; targets]);
        });
        let spells = player(&result)["actions"].as_array().unwrap();
        let ground = spells
            .iter()
            .find(|action| action["id"]["spellId"] == case.consecration)
            .unwrap();
        for target in 0..targets {
            let tick = number(&ground["targets"][target]["tickRange"]["max"]);
            let expected = if target < 4 { 39.0 } else { 12.0 };
            assert_near(tick, expected, 1e-9, &format!("{targets}: {target}"));
        }
    }

    // Retribution Aura answers each swing that lands with 20 at the highest rank and 5 at the first.
    for (rank, damage) in [(10301, 20.0), (7294, 5.0)] {
        let mut aura = swinging(request(case, "", &[seal(rank)], 100), 50.0, 2);
        aura["known_spells"] = json!([rank]);
        assert_near(least(&fight(&aura, &[]), rank), damage, 1e-9, "aura");
    }
}

/// `presets/paladin/retribution/levelling.apl.json` casts each spell from its level on, and nothing
/// else: Seal of Righteousness before 20 and Seal of Command after, Consecration only on a pack.
/// Exorcism waits for an Undead or a Demon, and Hammer of Wrath for a target under 20% health. A
/// `forever-sim` request has neither, so the test adds them. The engine has no Blessing of Might to
/// cast.
#[test]
fn the_levelling_rotation_follows_its_levels() {
    let preset = include_str!("../../../presets/paladin/retribution/levelling.apl.json");
    let preset: Value = serde_json::from_str(preset).unwrap();
    let request = |level: u32, talents: &str, targets: usize| {
        let weapon = if level < 60 { 6975 } else { 17076 };
        json!({
            "class": "paladin", "spec": "retribution", "level": level, "gear": [weapon],
            "talents_string": talents, "rotation": preset["priorityList"], "targets": targets,
            "fight_length": 60, "iterations": 50
        })
    };
    // Holy Strike, Retribution Aura, the seal and its judgement.
    for (level, talents, spells, consecration) in [
        (18, "--05", [678, 7294, 20288, 20281], None),
        (30, "--452330112", [680, 10298, 20915, 20962], Some(20116)),
        (60, "--552333212", [10333, 10301, 20920, 20968], Some(20924)),
    ] {
        for targets in [1, 3] {
            let request = request(level, talents, targets).to_string();
            let result = simulate(request.as_bytes()).unwrap();
            let mut casts: Vec<_> = result.casts.iter().map(|cast| cast.spell_id).collect();
            casts.sort_unstable();
            let mut expected = vec![0];
            expected.extend(spells);
            expected.extend(consecration.filter(|_| targets > 1));
            expected.sort_unstable();
            assert_eq!(casts, expected, "L{level}, {targets} targets");
        }
    }

    let casts = |level: u32, spell: u32, change: &dyn Fn(&mut Value)| {
        let result = fight_as(&request(level, "--452330112", 1), change);
        number(&action(&result, spell)["casts"])
    };
    let undead = |proto: &mut Value| {
        proto["encounter"]["targets"][0]["mobType"] = json!("MobTypeUndead");
    };
    assert_eq!(casts(30, 5614, &|_| {}), 0.0);
    assert!(casts(30, 5614, &undead) > 0.0);
    let dying = |proto: &mut Value| {
        proto["encounter"]["executeProportion90"] = json!(1);
        proto["encounter"]["executeProportion20"] = json!(1);
    };
    assert_eq!(casts(44, 24275, &|_| {}), 0.0);
    assert!(casts(44, 24275, &dying) > 0.0);
}
