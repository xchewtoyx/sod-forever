//! Mage builds at a levelling level and at 60, with the ranks `forever-sim` accepts
//! held against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read
//! 29 and 30 December 2026).

use super::class_option_tests::gained;
use super::druid_tests::{once, stats};
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, prepare_as, procs,
    rage, swinging, taken,
};
use super::*;
use forever_engine::contracts::prepared_v2::{Effect, PreparedV2, Spell};
use serde_json::json;

/// A level, the ranks known there, and what they cost.
struct Case {
    level: u32,
    frostbolt: u32,
    frost_nova: u32,
    fire_blast: u32,
}

const CASES: [Case; 2] = [
    Case {
        level: 36,
        frostbolt: 8407,
        frost_nova: 865,
        fire_blast: 8412,
    },
    Case {
        level: 60,
        frostbolt: 10181,
        frost_nova: 10230,
        fire_blast: 10199,
    },
];

fn request(case: &Case, talents: &str, spells: &[u32], seconds: u32, iterations: u32) -> Value {
    json!({
        "class": "mage", "level": case.level, "talents_string": talents,
        "rotation": spells.iter().map(|spell| cast(*spell)).collect::<Vec<_>>(),
        "iterations": iterations, "fight_length": seconds
    })
}

/// "Increases the critical strike damage bonus of your Frost spells by 20/40/60/80/100%", from a
/// bonus of 50%.
#[test]
fn ice_shards_raises_the_crit_bonus_of_frost_spells_only() {
    for case in &CASES {
        let crit = |rank: u32, spell: u32| {
            let talents = format!("--050{rank}");
            let result = fight(&request(case, &talents, &[spell], 60, 1000), &[]);
            number(&action(&result, spell)["critRange"]["max"])
        };
        let hit = fight(&request(case, "--050", &[case.frostbolt], 60, 1000), &[]);
        let largest_hit = number(&action(&hit, case.frostbolt)["hitRange"]["max"]);
        let (frost, fire) = (crit(0, case.frostbolt), crit(0, case.fire_blast));
        assert_near(frost / largest_hit, 1.5, 0.01, "rank 0");
        for rank in 0..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let bonus = 1.0 + 0.5 * (1.0 + 0.2 * f64::from(rank));
            assert_near(crit(rank, case.frostbolt) / frost, bonus / 1.5, 1e-6, &what);
            assert_near(crit(rank, case.fire_blast) / fire, 1.0, 1e-6, &what);
        }
    }
}

/// "Reduces the mana cost of your Frost spells by 5/10/15% and reduces the threat caused by your
/// Frost spells by 10/20/30%." In a fight longer than the mana lasts, that is more Frostbolts.
#[test]
fn frost_channeling_cuts_the_mana_and_threat_of_frost_spells() {
    for case in &CASES {
        let run = |rank: u32, spell: u32| {
            let talents = format!("--0505000{rank}");
            fight(&request(case, &talents, &[spell], 600, 200), &[])
        };
        let cost = |result: &Value, spell: u32| {
            let (mana, casts) = rage(result, spell);
            -mana / casts
        };
        let threat = |result: &Value, spell: u32| {
            let target = action(result, spell);
            number(&target["threat"]) / number(&target["damage"])
        };
        let untalented = run(0, case.frostbolt);
        let fire = run(0, case.fire_blast);
        let mut dps = 0.0;
        for rank in 0..=3 {
            let what = format!("L{} rank {rank}", case.level);
            let share = 1.0 - 0.05 * f64::from(rank);
            let frost = run(rank, case.frostbolt);
            let paid = cost(&frost, case.frostbolt) / cost(&untalented, case.frostbolt);
            assert_near(paid, share, 0.006, &what);
            assert_near(
                threat(&frost, case.frostbolt) / threat(&untalented, case.frostbolt),
                1.0 - 0.1 * f64::from(rank),
                1e-6,
                &what,
            );
            let now = number(&player(&frost)["dps"]["avg"]);
            assert!(now > 1.02 * dps, "{what}: {now} after {dps}");
            dps = now;
            let other = run(rank, case.fire_blast);
            for read in [&cost as &dyn Fn(&Value, u32) -> f64, &threat] {
                let share = read(&other, case.fire_blast) / read(&fire, case.fire_blast);
                assert_near(share, 1.0, 1e-6, &what);
            }
        }
    }
}

/// "Reduces the cooldown of your Frost Nova spell by 2/4 sec", from 25. A second Frost Nova fits
/// in a fight only once the cooldown has passed.
#[test]
fn improved_frost_nova_comes_back_sooner() {
    for case in &CASES {
        for (rank, cooldown) in [(0, 25), (1, 23), (2, 21)] {
            let novas = |seconds: u32| {
                let talents = format!("--05000{rank}");
                let request = request(case, &talents, &[case.frost_nova], seconds, 20);
                number(&action(&fight(&request, &[]), case.frost_nova)["casts"]) / 20.0
            };
            let what = format!("L{} rank {rank}", case.level);
            assert_near(novas(cooldown - 1), 1.0, 1e-9, &what);
            assert_near(novas(cooldown + 1), 2.0, 1e-9, &what);
        }
    }
}

/// What no fight can show yet: Arctic Reach's range, Permafrost's slow and Ice Block's shield
/// (docs/mechanics.md).
#[test]
fn arctic_reach_permafrost_and_ice_block_change_nothing() {
    for case in &CASES {
        let run = |talents: &str| {
            let spells = [case.frost_nova, case.frostbolt];
            fight(&request(case, talents, &spells, 60, 50), &[])["raidMetrics"].to_string()
        };
        let plain = run("--05350002");
        for talents in [
            // Permafrost, Arctic Reach, Ice Block.
            "--05350012",
            "--05350022",
            "--05350032",
            "--05350002001",
            "--05350002002",
            "--053500020001",
        ] {
            assert!(run(talents) == plain, "L{} {talents}", case.level);
        }
    }
}

/// A Mage of 36 knows Frostbolt rank 6 and can still cast rank 5, with Arctic Reach or without.
#[test]
fn arctic_reach_leaves_a_lower_rank_alone() {
    for talents in ["--05350002", "--05350002002"] {
        let result = fight(&request(&CASES[0], talents, &[8406], 30, 20), &[]);
        assert!(number(&action(&result, 8406)["casts"]) > 0.0, "{talents}");
    }
}

/// The deeper talents need 20 points above them, which 40 gives with room for the talent itself.
struct Late {
    level: u32,
    frostbolt: u32,
    ice_lance: u32,
    cone_of_cold: u32,
    ice_barrier: u32,
    blizzard: u32,
    fire_blast: u32,
}

const LATE: [Late; 2] = [
    Late {
        level: 40,
        frostbolt: 8408,
        ice_lance: 1240044,
        cone_of_cold: 8492,
        ice_barrier: 11426,
        blizzard: 8427,
        fire_blast: 8413,
    },
    Late {
        level: 60,
        frostbolt: 10181,
        ice_lance: 1240047,
        cone_of_cold: 10161,
        ice_barrier: 13033,
        blizzard: 10187,
        fire_blast: 10199,
    },
];

/// Twenty points in the first three rows, Ice Lance's among them and Ice Shards' not.
const EARLY: &str = "--0530323301";
const FINGERS: u32 = 400669;
const CHILL: u32 = 12579;

fn late(level: u32, talents: &str, rotation: &[Value], seconds: u32, iterations: u32) -> Value {
    json!({
        "class": "mage", "level": level, "talents_string": talents, "rotation": rotation,
        "iterations": iterations, "fight_length": seconds
    })
}

fn up(aura: u32) -> Value {
    json!({"auraIsActive": {"auraId": {"spellId": aura}}})
}

fn stacks(aura: u32, op: &str, count: u32) -> Value {
    json!({"cmp": {
        "op": op, "lhs": {"auraNumStacks": {"auraId": {"spellId": aura}}},
        "rhs": {"const": {"val": count.to_string()}}
    }})
}

fn largest(result: &Value, spell: u32) -> f64 {
    number(&action(result, spell)["hitRange"]["max"])
}

/// "Increases the Armor and resistances granted by your Frost Armor and Ice Armor spells by
/// 15/30%", and "increases the amount absorbed by your Ice Barrier and Frost Ward by 10/20%".
#[test]
fn frost_warding_raises_ice_armor_and_no_other() {
    for (level, armor, resistance) in [(36, 290.0, 6.0), (60, 560.0, 15.0)] {
        for (rank, share) in [(0, 1.0), (1, 1.15), (2, 1.3)] {
            let with = |armor: &str, stat: &str| {
                let options = json!({"armor": armor, "talents_string": format!("--{rank}")});
                gained("mage", level, &options, stat)
            };
            let what = format!("L{level} rank {rank}");
            assert_near(with("Ice Armor", "Armor"), share * armor, 1e-6, &what);
            let frost = with("Ice Armor", "FrostResistance");
            assert_near(frost, share * resistance, 1e-6, &what);
            let other = with("Mage Armor", "FrostResistance");
            assert_near(other, if level == 60 { 15.0 } else { 5.0 }, 1e-6, &what);
        }
    }
}

/// "Deals 26 to 30 Frost damage to an enemy target" at rank 1, every 8 seconds.
#[test]
fn ice_lance_hits_for_its_rank_on_its_cooldown() {
    let spell = 1312002;
    let request = late(20, "--0530200001", &[cast(spell)], 25, 500);
    let lance = action(&fight(&request, &[]), spell).clone();
    assert_near(number(&lance["hitRange"]["min"]), 26.0, 0.5, "smallest");
    assert_near(number(&lance["hitRange"]["max"]), 30.0, 0.5, "largest");
    assert_near(number(&lance["casts"]) / 500.0, 4.0, 1e-9, "casts");
}

/// Without the talent's point a rotation that names Ice Lance casts none, and the fight still runs.
#[test]
fn ice_lance_needs_its_point() {
    for case in &LATE {
        let rotation = [cast(case.ice_lance), cast(case.frostbolt)];
        let casts = |talents: &str| {
            let request = late(case.level, talents, &rotation, 60, 20).to_string();
            let response = simulate(request.as_bytes()).unwrap();
            assert!(response.dps > Some(0.0), "L{}", case.level);
            let cast = |spell: u32| {
                let casts = response.casts.iter().filter(|cast| cast.spell_id == spell);
                casts.map(|cast| cast.casts).sum::<u64>()
            };
            [case.ice_lance, case.frostbolt].map(cast)
        };
        let [lances, bolts] = casts(EARLY.strip_suffix('1').unwrap());
        assert!(
            lances == 0 && bolts > 0,
            "L{}: {lances} {bolts}",
            case.level
        );
        assert!(casts(EARLY)[0] > 0, "L{}", case.level);
    }
}

/// "Gives your Chill effects a 15% chance to grant you the Fingers of Frost effect, which treats
/// your next 1/2 spells cast as if the target were Frozen", and Ice Lance "deals 300% increased
/// damage to Frozen targets". Shatter: "Increases the critical strike chance of all your spells
/// against Frozen targets by 17/33/50%".
#[test]
fn fingers_of_frost_freezes_the_target_for_ice_lance_and_shatter() {
    for case in &LATE {
        let bolts = |shatter: u32, fingers: u32| {
            let talents = format!("{EARLY}00{shatter}00{fingers}");
            let request = late(case.level, &talents, &[cast(case.frostbolt)], 30, 4000);
            let result = fight(&request, &[]);
            let bolt = action(&result, case.frostbolt);
            let landed = landed(bolt);
            if fingers == 0 {
                assert_eq!(procs(&result, FINGERS, 4000.0), 0.0);
            }
            (number(&bolt["crits"]) / landed, landed / 4000.0)
        };
        let plain = bolts(0, 0).0;
        // Shatter alone does nothing: no target here is Frozen.
        assert_near(bolts(3, 0).0, plain, 1e-9, "Shatter alone");
        for fingers in [1, 2] {
            for (shatter, crit) in [(0, 0.0), (1, 0.17), (2, 0.33), (3, 0.5)] {
                let what = format!("L{} Shatter {shatter} Fingers {fingers}", case.level);
                let (crits, cast) = bolts(shatter, fingers);
                // The first bolt has no chill behind it, and the second only one.
                let frozen = match fingers {
                    1 => 0.15 * (cast - 1.0) / cast,
                    _ => (0.15 + (1.0 - 0.85 * 0.85) * (cast - 2.0)) / cast,
                };
                assert_near(crits, plain + crit * frozen, 0.01, &what);
            }
        }

        let lance = |condition: Value| {
            let rotation = [cast_if(case.ice_lance, condition), cast(case.frostbolt)];
            let talents = format!("{EARLY}000002");
            let result = fight(&late(case.level, &talents, &rotation, 60, 500), &[]);
            largest(&result, case.ice_lance)
        };
        let unfrozen = lance(json!({"not": {"val": up(FINGERS)}}));
        assert_near(lance(up(FINGERS)) / unfrozen, 4.0, 0.02, "Ice Lance");
    }
}

fn frozen_fight(request: &Value) -> Value {
    let request = translate::Request::from_json(request.to_string().as_bytes()).unwrap();
    let prepared = prepare(&request).unwrap();
    let Gated::Simulated(report) = simulate_prepared_gated(&prepared).unwrap() else {
        panic!("Mage fight refused");
    };
    report.result
}

fn freeze_aura(result: &Value, spell: u32) -> &Value {
    result["encounterMetrics"]["targets"][0]["auras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|aura| aura["id"]["spellId"] == spell)
        .unwrap_or(&Value::Null)
}

#[test]
fn frost_nova_freezes_for_eight_seconds_and_empowers_shatter_and_ice_lance() {
    let case = &LATE[1];
    let nova = CASES[1].frost_nova;
    let lance = case.ice_lance;
    let iterations = 4000;
    let mut request = late(
        60,
        &format!("{EARLY}003"),
        &[once(nova), cast(lance)],
        7,
        iterations,
    );
    let absent = frozen_fight(&request);
    request["target_freezable"] = json!(false);
    assert_eq!(frozen_fight(&request), absent);

    request["target_freezable"] = json!(true);
    let frozen = frozen_fight(&request);
    let frost_nova = action(&frozen, nova);
    let freeze_rate = landed(frost_nova) / f64::from(iterations);
    assert!(freeze_rate > 0.5 && freeze_rate < 1.0);
    assert_eq!(frost_nova, action(&absent, nova));
    assert_near(
        number(&freeze_aura(&frozen, 122)["procsAvg"]),
        freeze_rate,
        1e-9,
        "landed Nova",
    );
    assert_near(
        largest(&frozen, lance) / largest(&absent, lance),
        4.0,
        0.01,
        "Ice Lance",
    );
    let crit_rate = |result| {
        let hits = action(result, lance);
        number(&hits["crits"]) / landed(hits)
    };
    assert_near(
        crit_rate(&frozen) - crit_rate(&absent),
        0.5 * freeze_rate,
        0.025,
        "Shatter",
    );

    request["fight_length"] = json!(12);
    let frozen = frozen_fight(&request);
    assert_near(
        number(&freeze_aura(&frozen, 122)["uptimeSecondsAvg"])
            / number(&freeze_aura(&frozen, 122)["procsAvg"]),
        8.0,
        1e-9,
        "Frost Nova duration despite incoming Ice Lance damage",
    );
    assert_near(
        number(&action(&frozen, lance)["hitRange"]["min"]),
        number(&action(&absent, lance)["hitRange"]["min"]),
        0.1,
        "Ice Lance can hit unempowered after expiry",
    );
}

#[test]
fn ice_lance_can_be_gated_on_either_target_freeze() {
    let lance = LATE[1].ice_lance;
    let nova = CASES[1].frost_nova;
    for (opener, aura, target) in [
        (nova, 122, 0),
        (CASES[1].frostbolt, 12494, 0),
        (nova, 122, 1),
    ] {
        let frozen = json!({"auraIsActive": {
            "auraId": {"spellId": aura}, "sourceUnit": {"type": "Target", "index": target}
        }});
        let mut request = late(
            60,
            "--0533323301003",
            &[once(opener), cast_if(lance, frozen)],
            7,
            200,
        );
        request["targets"] = json!(target + 1);
        for enabled in [false, true] {
            request["target_freezable"] = json!(enabled);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            assert!(result.casts.iter().any(|cast| cast.spell_id == opener));
            assert_eq!(
                result.casts.iter().any(|cast| cast.spell_id == lance),
                enabled,
                "aura {aura}, target {target}, target_freezable {enabled}",
            );
        }
    }
}

#[test]
fn frostbite_freezes_a_landed_chill_at_each_talent_rank() {
    let bolt = CASES[1].frostbolt;
    let iterations = 8000;
    for (rank, expected) in [(0, 0.0), (1, 0.05), (2, 0.10), (3, 0.15)] {
        let mut request = late(
            60,
            &format!("--0533{rank}23301003"),
            &[once(bolt)],
            12,
            iterations,
        );
        request["target_freezable"] = json!(true);
        let result = frozen_fight(&request);
        let aura = freeze_aura(&result, 12494);
        let activations = number(&aura["procsAvg"]);
        let chills = landed(action(&result, bolt)) / f64::from(iterations);
        assert!(chills > 0.5 && chills < 1.0);
        if rank == 0 {
            assert_eq!(activations, 0.0);
        } else {
            assert_near(
                activations / chills,
                expected,
                0.012,
                "Frostbite proc chance",
            );
            assert_near(
                number(&aura["uptimeSecondsAvg"]) / activations,
                5.0,
                1e-9,
                "Frostbite duration",
            );
        }
    }
}

#[test]
fn frozen_target_does_not_stack_with_fingers_of_frost() {
    let case = &LATE[1];
    let lance = case.ice_lance;
    let cone = cast_if(
        case.cone_of_cold,
        json!({"cmp": {
            "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "2s"}}
        }}),
    );
    let mut request = late(
        60,
        "--2531023301003002",
        &[once(CASES[1].frost_nova), cone, cast_if(lance, up(FINGERS))],
        7,
        4000,
    );
    let fingers = frozen_fight(&request);
    request["target_freezable"] = json!(true);
    let both = frozen_fight(&request);
    assert!(number(&freeze_aura(&both, 122)["procsAvg"]) > 0.5);
    assert!(landed(action(&fingers, lance)) > 200.0);
    assert_eq!(action(&fingers, lance), action(&both, lance));
}

#[test]
fn target_freezable_is_an_optional_boolean() {
    let mut request = late(60, "", &[cast(10181)], 5, 1);
    let prepare_request = |value: &Value| {
        let request = translate::Request::from_json(value.to_string().as_bytes()).unwrap();
        serde_json::to_value(prepare(&request).unwrap()).unwrap()
    };
    let absent = prepare_request(&request);
    assert!(absent.get("target_freezable").is_none());
    request["target_freezable"] = json!(false);
    assert_eq!(prepare_request(&request), absent);
    request["target_freezable"] = json!(true);
    assert_eq!(prepare_request(&request)["target_freezable"], true);
    request["target_freezable"] = json!("true");
    let Err(error) = simulate(request.to_string().as_bytes()) else {
        panic!("non-boolean target_freezable accepted");
    };
    assert_eq!(error.code, "request");
    assert!(error.message.contains("expected a boolean"));
}

/// "Increases the damage dealt by your Cone of Cold spell by 12/23/35%."
#[test]
fn improved_cone_of_cold_raises_its_damage_alone() {
    for case in &LATE {
        let hits = |rank: u32| {
            let rotation = [cast(case.cone_of_cold), cast(case.frostbolt)];
            let talents = format!("{EARLY}000{rank}");
            let result = fight(&late(case.level, &talents, &rotation, 30, 200), &[]);
            [case.cone_of_cold, case.frostbolt].map(|spell| {
                let target = action(&result, spell);
                number(&target["hitRange"]["total"]) / number(&target["hitRange"]["count"])
            })
        };
        let [cone, bolt] = hits(0);
        for (rank, share) in [(1, 1.12), (2, 1.23), (3, 1.35)] {
            let what = format!("L{} rank {rank}", case.level);
            let [now, other] = hits(rank);
            assert_near(now / cone, share, 0.005, &what);
            assert_near(other / bolt, 1.0, 0.005, &what);
        }
    }
}

/// "Gives your Frostbolt and Fingers of Frost empowered Ice Lance spells a 20/40/60/80/100% chance
/// to apply Winter's Chill, increasing the target's damage taken from your next Cone of Cold by 20%
/// and it gains an additional 7% of your spell damage, stacking up to 5 times."
#[test]
fn winters_chill_builds_up_for_the_next_cone_of_cold() {
    const RING_OF_SPELL_POWER: u32 = 19147;
    for case in &LATE {
        let run = |talents: &str, rotation: &[Value], gear: &[u32]| {
            let mut request = late(case.level, talents, rotation, 120, 300);
            request["gear"] = json!(gear);
            fight(&request, &[])
        };
        // Two points of Fingers of Frost and three of Improved Cone of Cold open the row.
        let build = |rank: u32| format!("{EARLY}000302{rank}");
        let bolts = |rank: u32, count: u32, gear: &[u32]| {
            let rotation = [
                cast_if(case.cone_of_cold, stacks(CHILL, "OpGe", count)),
                cast(case.frostbolt),
            ];
            run(&build(rank), &rotation, gear)
        };
        // Fingers of Frost gives no damage of its own, so a Cone of Cold differs by its stacks.
        let cone = |count, gear: &[u32]| largest(&bolts(5, count, gear), case.cone_of_cold);
        let full = cone(5, &[]);
        let first = [cast_if(case.cone_of_cold, stacks(CHILL, "OpEq", 0))];
        let none = largest(&run(&build(5), &first, &[]), case.cone_of_cold);
        // Improved Cone of Cold's 35% adds to the 20% a stack.
        assert_near(full / none, 2.35 / 1.35, 0.01, "five stacks");
        let ring = [RING_OF_SPELL_POWER];
        let spell_damage = cone(5, &ring) - full;
        let without = largest(&run(&build(5), &first, &ring), case.cone_of_cold) - none;
        // The ring's own share of the cone, raised by five stacks, and 7% a stack on top.
        let extra = spell_damage - without * 2.35 / 1.35;
        assert_near(extra, 33.0 * 0.35 * 2.35, 1.0, "spell damage");

        // Six seconds hold one Frostbolt that lands before the next choice of a spell.
        for rank in 0..=5 {
            let rotation = [
                cast_if(case.cone_of_cold, stacks(CHILL, "OpGe", 1)),
                cast(case.frostbolt),
            ];
            let result = fight(&late(case.level, &build(rank), &rotation, 6, 4000), &[]);
            let bolt = action(&result, case.frostbolt);
            let cones = number(&action(&result, case.cone_of_cold)["casts"]) / 4000.0;
            let hit = landed(bolt) / (landed(bolt) + number(&bolt["misses"]));
            let what = format!("L{} rank {rank}", case.level);
            assert_near(cones, 0.2 * f64::from(rank) * hit, 0.03, &what);
        }

        // An Ice Lance empowered by Fingers of Frost adds one too, and a plain one doesn't.
        // Improved Blizzard's chill is what grants it here.
        let lances = |blizzard: u32, condition: Value| {
            let talents = format!("--05303233{blizzard}10003023");
            let rotation = [cast_if(case.ice_lance, condition), cast(case.blizzard)];
            let result = run(&talents, &rotation, &[]);
            [FINGERS, CHILL].map(|aura| procs(&result, aura, 300.0))
        };
        // Every rank chills, and the chance to grant it is Fingers of Frost's own.
        let ranks = [1, 2, 3].map(|blizzard| lances(blizzard, up(FINGERS)));
        for [fingers, chill] in ranks {
            assert!(fingers > 0.0 && chill > 0.0, "{ranks:?}");
            assert_near(fingers / ranks[2][0], 1.0, 0.05, "Improved Blizzard");
        }
        let [fingers, chill] = lances(3, json!({"not": {"val": up(FINGERS)}}));
        assert!(fingers > 0.0 && chill == 0.0, "{fingers} {chill}");
        // Without Improved Blizzard nothing in this rotation chills.
        assert_eq!(lances(0, up(FINGERS)), [0.0, 0.0]);
    }
}

/// Ice Barrier's build: 31 points, Cold Snap and four of Winter's Chill among them.
const SHIELDED: &str = "--053032330100031241";

/// "Finishes the remaining cooldown on all your other Frost spells": Cone of Cold's 10 seconds
/// here, and not Fire Blast's 8. The build has no Ice Lance, which shares Fire Blast's.
#[test]
fn cold_snap_finishes_the_cooldown_of_frost_spells_alone() {
    const COLD_SNAP: u32 = 12472;
    for case in &LATE {
        let ready = json!({"spellIsReady": {"spellId": {"spellId": case.cone_of_cold}}});
        let rotation = [
            cast(case.cone_of_cold),
            cast(case.fire_blast),
            cast_if(COLD_SNAP, json!({"not": {"val": ready}})),
        ];
        let casts = |rotation: &[Value]| {
            let request = late(case.level, "--053032331000001", rotation, 7, 100);
            let result = fight(&request, &[]);
            [case.cone_of_cold, case.fire_blast, COLD_SNAP]
                .map(|spell| number(&action(&result, spell)["casts"]) / 100.0)
        };
        let what = format!("L{}", case.level);
        assert_eq!(casts(&rotation[..2])[..2], [1.0, 1.0], "{what}");
        assert_eq!(casts(&rotation)[..2], [2.0, 1.0], "{what}");
    }
}

/// "Shield yourself, absorbing 517 (+10% of Frost spell power) damage and increasing your Frost
/// damage by 15% for 1 min. While shielded, your Frost damage is increased by an additional 5%",
/// and Frost Warding "increases the amount absorbed by your Ice Barrier and Frost Ward by 10/20%".
#[test]
fn ice_barrier_absorbs_and_raises_frost_damage() {
    // One cast: Frigid Power lasts the minute that the shield does.
    let run = |case: &Late, talents: &str, shield: bool, swing: f64, count: u32| {
        let up = up(case.ice_barrier);
        let used = json!({"cmp": {"op": "OpLt", "lhs": {"currentTime": {}},
            "rhs": {"const": {"val": "1s"}}}});
        let barrier = json!({"and": {"vals": [used, {"not": {"val": up}}]}});
        let rotation = [cast_if(case.ice_barrier, barrier), cast(case.frostbolt)];
        let request = late(
            case.level,
            talents,
            &rotation[usize::from(!shield)..],
            55,
            count,
        );
        let request = if swing > 0.0 {
            swinging(request, swing, 1)
        } else {
            request
        };
        fight(&request, &[])
    };
    let absorbed = |case: &Late, talents: &str| {
        let damage = |shield: bool| {
            let result = run(case, talents, shield, 60.0, 2000);
            number(&taken(&result)["damage"]) / 2000.0
        };
        damage(false) - damage(true)
    };
    assert_near(absorbed(&LATE[0], SHIELDED), 517.0, 12.0, "rank 1");
    let plain = absorbed(&LATE[1], SHIELDED);
    for (rank, share) in [(1, 1.1), (2, 1.2)] {
        let talents = SHIELDED.replacen("--0", &format!("--{rank}"), 1);
        let shield = absorbed(&LATE[1], &talents);
        assert_near(
            shield / plain,
            share,
            0.03,
            &format!("Frost Warding {rank}"),
        );
    }
    for case in &LATE {
        let bolt = |shield: bool, swing: f64| {
            let result = run(case, SHIELDED, shield, swing, 500);
            let bolt = action(&result, case.frostbolt)["hitRange"].clone();
            number(&bolt["total"]) / number(&bolt["count"])
        };
        let what = format!("L{}", case.level);
        let plain = bolt(false, 0.0);
        assert_near(bolt(true, 0.0) / plain, 1.2, 0.006, &what);
        // A swing breaks the shield before the first Frostbolt is done.
        assert_near(bolt(true, 5000.0) / plain, 1.15, 0.006, &what);
    }
}

/// Every Mage Frost talent, at the first level that reaches them and at 60. No target here can be
/// frozen, so Frostbite does nothing.
#[test]
fn accepts_every_frost_talent() {
    for (case, build) in LATE.iter().zip([SHIELDED, "--253532333121331251"]) {
        let rotation = [
            cast_if(case.ice_lance, up(FINGERS)),
            cast(case.cone_of_cold),
            cast(case.ice_barrier),
            cast(case.frostbolt),
        ];
        let run = |talents: &str| late(case.level, talents, &rotation, 60, 20).to_string();
        assert!(simulate(run(build).as_bytes()).unwrap().dps > Some(0.0));

        let frostbite = |rank: u32| {
            let talents = format!("--0533{rank}23301003");
            fight(&late(case.level, &talents, &rotation[3..], 60, 50), &[])["raidMetrics"]
                .to_string()
        };
        let plain = frostbite(0);
        assert!(
            (1..=3).all(|rank| frostbite(rank) == plain),
            "L{}",
            case.level
        );
    }
}

const BLAST: u32 = 1239700;
const MISSILES: u32 = 10212;
const EXPLOSION: u32 = 10202;

#[test]
fn arcane_resilience_adds_armor_from_intellect_against_swings() {
    let base = stats(&request(&CASES[1], "", &[10181], 30, 1));
    let mut previous = f64::INFINITY;
    for rank in 0..=3 {
        let req = swinging(
            request(&CASES[1], &format!("00{rank}"), &[10181], 30, 100),
            250.0,
            2,
        );
        let current = stats(&req);
        assert_near(
            current("Armor") - base("Armor"),
            current("Intellect") * 0.25 * f64::from(rank),
            1e-6,
            "armor",
        );
        let damage = number(&taken(&fight(&req, &[]))["damage"]);
        assert!(damage > 0.0 && damage < previous);
        previous = damage;
    }
}

#[test]
fn arcane_subtlety_pierces_resistance_and_lowers_arcane_threat() {
    for (rank, piercing) in [(0, 0.0), (1, 8.0), (2, 15.0)] {
        let req = request(&CASES[1], &format!("050{rank}"), &[EXPLOSION], 15, 200);
        assert_eq!(stats(&req)("SpellPiercing"), piercing);
        let result = fight(&req, &[]);
        let hit = action(&result, EXPLOSION);
        assert_near(
            number(&hit["threat"]) / number(&hit["damage"]),
            1.0 - 0.15 * f64::from(rank),
            1e-6,
            "Arcane threat",
        );
    }
}

#[test]
fn arcane_impact_adds_two_crit_points_per_rank() {
    let chance = |rank: u32| {
        let result = fight(
            &request(
                &CASES[1],
                &format!("25300000{rank}"),
                &[EXPLOSION],
                12,
                3000,
            ),
            &[],
        );
        let hit = action(&result, EXPLOSION);
        number(&hit["crits"]) / landed(hit)
    };
    let plain = chance(0);
    for rank in 1..=3 {
        assert_near(
            chance(rank) - plain,
            0.02 * f64::from(rank),
            0.005,
            "Arcane crit",
        );
    }
}

#[test]
fn arcane_concentration_makes_casts_free_and_sustains_damage() {
    let mut previous = 0.0;
    for rank in 0..=5 {
        let result = fight(
            &request(&CASES[1], &format!("05000{rank}"), &[10181], 600, 500),
            &[],
        );
        let hit = action(&result, 10181);
        let chance = 0.02 * f64::from(rank);
        let clears = procs(&result, 12536, 500.0);
        assert_near(clears / landed(hit), chance, 0.007, "Clearcasting");
        let (mana, paid) = rage(&result, 10181);
        let casts = number(&hit["casts"]);
        // Frostbolt costs 260 mana. Each Clearcasting replaces one paid cast.
        assert_eq!(-mana, 260.0 * paid);
        assert_eq!(casts - paid, clears);
        let dps = number(&player(&result)["dps"]["avg"]);
        assert!(dps > previous);
        previous = dps;
    }
}

#[test]
fn missile_barrage_makes_missiles_free_and_twice_as_fast() {
    let plain = fight(&late(60, "2530000001", &[once(MISSILES)], 6, 100), &[]);
    assert!(rage(&plain, MISSILES).0 < 0.0);
    let channel = action(&plain, MISSILES);
    assert_eq!(
        number(&channel["castTimeMs"]) / number(&channel["casts"]),
        5000.0
    );
    for rank in 0..=2 {
        for (trigger, chance) in [(10181, 0.1), (BLAST, 0.2)] {
            let rotation = [cast_if(MISSILES, up(44404)), cast(trigger)];
            let req = late(60, &format!("253000{rank}001"), &rotation, 30, 3000);
            let result = fight(&req, &[]);
            let opportunities = landed(action(&result, trigger));
            let count = procs(&result, 44404, 3000.0);
            assert_near(
                count / opportunities,
                chance * f64::from(rank),
                0.012,
                "Barrage",
            );
            let channel = action(&result, MISSILES);
            let casts = number(&channel["casts"]);
            if rank > 0 {
                // The last channel may be cut short by the end of the fight.
                let ms = number(&channel["castTimeMs"]) / casts;
                assert!((2000.0..=2500.0).contains(&ms), "{trigger}: {ms}");
                let prepared = prepare_as(&req, |_| {});
                assert!(prepared.effects.iter().any(|e| matches!(
                    e,
                    forever_engine::contracts::prepared_v2::Effect::MissileBarrage {
                        tick_length_delta_ns: -500_000_000,
                        cost_percent_add: -1.0,
                        ..
                    }
                )));
            }
            assert_eq!(rage(&result, MISSILES).0, 0.0);
            assert_eq!(casts > 0.0, rank > 0);
        }
    }
}

#[test]
fn arcane_blast_grants_the_spell_and_stacking_buff() {
    for rank in 0..=1 {
        let req = request(
            &CASES[1],
            &format!("253000000{rank}"),
            &[BLAST, 10181],
            20,
            50,
        );
        let result = fight(&req, &[]);
        let prepared = prepare_as(&req, |_| {});
        let buff = prepared
            .player
            .auras
            .iter()
            .find(|a| a.label == "Arcane Blast");
        let effect = prepared.effects.iter().find_map(|e| match e {
            forever_engine::contracts::prepared_v2::Effect::ArcaneBlast {
                intellect_per_stack,
                cost_per_stack,
                ..
            } => Some((*intellect_per_stack, *cost_per_stack)),
            _ => None,
        });
        assert_eq!(effect, (rank == 1).then_some((0.12, 1.0)));
        assert_eq!(
            buff.map(|a| (a.max_stacks, a.duration_ns)),
            (rank == 1).then_some((4, 18_000_000_000))
        );
        let casts = number(&action(&result, BLAST)["casts"]);
        assert_eq!(casts > 0.0, rank == 1);
        assert_eq!(procs(&result, 400573, 50.0) > 0.0, rank == 1);
    }
}

#[test]
fn magic_absorption_adds_five_resistance_per_rank() {
    for rank in 0..=2 {
        let req = request(&CASES[1], &format!("0500{rank}"), &[10181], 10, 1);
        let current = stats(&req);
        for school in ["Fire", "Frost", "Arcane", "Shadow", "Nature"] {
            let key = format!("{school}Resistance");
            assert_eq!(current(&key), 5.0 * f64::from(rank));
        }
    }
}

// No wand attack or range check. Swings do damage but neither interrupt the channel nor
// delay Blast, even before learning Improved Channeling.
#[test]
fn arcane_missing_mechanics_leave_casts_unchanged() {
    for spell in [BLAST, MISSILES] {
        let run = |talents: &str, swings: bool| {
            let mut req = request(&CASES[1], talents, &[spell], 15, 50);
            if swings {
                req = swinging(req, 100.0, 1);
            }
            let result = fight(&req, &[]);
            if swings {
                assert!(number(&taken(&result)["damage"]) > 0.0);
            }
            let hit = action(&result, spell);
            assert!(number(&hit["casts"]) > 0.0);
            (number(&hit["casts"]), number(&hit["castTimeMs"]))
        };
        let plain = run("2032201001", false);
        for rank in 0..=5 {
            assert_eq!(run(&format!("2{rank}32201001"), true), plain);
        }
        for rank in 0..=2 {
            assert_eq!(run(&format!("{rank}532201001"), true), plain);
            assert_eq!(run(&format!("2532201{rank}01"), true), plain);
        }
    }
}

#[test]
fn arcane_accepts_all_seven_tiers() {
    let preset: Value =
        serde_json::from_str(include_str!("../../../presets/mage/dps/arcane.apl.json")).unwrap();
    for (level, build) in [
        (36, "2532252231"),
        (54, "253225223122311531"),
        (60, "253225223122311531"),
    ] {
        let rotation = preset["priorityList"].as_array().unwrap();
        let run = |talents| late(level, talents, rotation, 60, 20).to_string();
        let result = simulate(run(build).as_bytes()).unwrap();
        assert!(result.dps > Some(0.0), "L{level}");
    }
}

#[test]
fn arcane_geometry_adds_three_yards_per_rank() {
    let ranges = |rank: u32| {
        let req = request(
            &CASES[1],
            &format!("2530000{rank}01"),
            &[BLAST, MISSILES],
            10,
            1,
        );
        let prepared = prepare_as(&req, |_| {});
        [BLAST, MISSILES].map(|spell| {
            prepared
                .player
                .spells
                .iter()
                .find(|s| {
                    s.action_id
                        .as_ref()
                        .is_some_and(|id| id.spell_id == spell as i32)
                })
                .unwrap()
                .max_range
        })
    };
    let base = ranges(0);
    for rank in 1..=2 {
        assert_eq!(
            ranges(rank),
            base.map(|yards| yards + 3.0 * f64::from(rank))
        );
    }
}

#[test]
fn arcane_shielding_scales_only_mage_armor_resistances() {
    for (level, base) in [(36, 5.0), (60, 15.0)] {
        for rank in 0..=2 {
            let with = |armor: &str, stat: &str| {
                let options =
                    json!({"armor": armor, "talents_string": format!("2532000201{rank}")});
                gained("mage", level, &options, stat)
            };
            for school in ["Arcane", "Fire", "Frost", "Nature", "Shadow"] {
                assert_eq!(
                    with("Mage Armor", &format!("{school}Resistance")),
                    base * (1.0 + 0.25 * f64::from(rank))
                );
            }
            assert_eq!(
                with("Ice Armor", "FrostResistance"),
                if level == 60 { 15.0 } else { 6.0 }
            );
        }
    }
}

#[test]
fn improved_counterspell_lacks_a_silence_target() {
    let run = |rank: u32| {
        let req = request(&CASES[1], &format!("25320002010{rank}"), &[10181], 30, 20);
        fight(&req, &[])["raidMetrics"].clone()
    };
    let plain = run(0);
    assert_eq!(run(1), plain);
    assert_eq!(run(2), plain);
}

#[test]
fn arcane_meditation_keeps_spirit_regen_while_casting() {
    let mut previous = 0.0;
    for (rank, share) in [0.0, 0.17, 0.33, 0.50].into_iter().enumerate() {
        let req = request(
            &CASES[1],
            &format!("253005000000{rank}"),
            &[10181],
            600,
            200,
        );
        let prepared = prepare_as(&req, |_| {});
        let mana = &prepared.player.mana;
        assert_near(
            mana.regen_per_second_casting,
            share * mana.spirit_regen_per_second,
            1e-6,
            "casting regen",
        );
        let casts = number(&action(&fight(&req, &[]), 10181)["casts"]);
        assert!(casts > previous);
        previous = casts;
    }
}

#[test]
fn arcane_wrath_adds_max_mana_damage_and_triggers_barrage() {
    let wrath = 1326082;
    for rank in 0..=1 {
        let req = request(
            &CASES[1],
            &format!("2530002201000{rank}"),
            &[wrath],
            15,
            4000,
        );
        let result = fight(&req, &[]);
        let hit = action(&result, wrath);
        assert_eq!(number(&hit["casts"]) > 0.0, rank == 1);
        let triggers = procs(&result, 44404, 4000.0);
        if rank == 0 {
            assert_eq!(triggers, 0.0);
        } else {
            // Spell rank 4 has a base roll of 537 +/- 10.05% at 60 (client 1.60.1.71619).
            let bonus = stats(&req)("Mana") * 0.05;
            assert_near(
                largest(&result, wrath),
                537.0 * 1.1005025 + bonus,
                1.0,
                "Wrath",
            );
            assert_near(triggers / landed(hit), 0.2, 0.015, "Wrath Barrage");
        }
    }
}

#[test]
fn arcane_mind_raises_intellect_and_arcane_crit_damage() {
    for (level, explosion) in [(40, 8439), (60, EXPLOSION)] {
        let build = |rank: u32| {
            late(
                level,
                &format!("253020220122000{rank}"),
                &[cast(explosion)],
                15,
                1000,
            )
        };
        let base = stats(&build(0));
        for rank in 0..=5 {
            let req = build(rank);
            let current = stats(&req);
            // The game floors primary stats before deriving mana.
            let extra = (base("Intellect") * 0.02 * f64::from(rank)).floor();
            assert_near(
                current("Intellect") - base("Intellect"),
                extra,
                1e-6,
                "Intellect",
            );
            assert_near(current("Mana") - base("Mana"), 15.0 * extra, 1e-6, "Mana");
            let result = fight(&req, &[]);
            let crit = number(&action(&result, explosion)["critRange"]["max"]);
            assert_near(
                crit / largest(&result, explosion),
                1.5 + 0.1 * f64::from(rank),
                0.01,
                "Arcane crit",
            );
        }
    }
}

#[test]
fn arcane_instability_raises_spell_damage_and_crit_chance() {
    for (level, bolt) in [(40, 8407), (60, 10181)] {
        let run = |rank: u32| {
            let req = late(
                level,
                &format!("2530202201220005{rank}"),
                &[cast(bolt)],
                20,
                4000,
            );
            let result = fight(&req, &[]);
            let hit = action(&result, bolt);
            (largest(&result, bolt), number(&hit["crits"]) / landed(hit))
        };
        let (base, crit) = run(0);
        assert!(base > 0.0 && crit > 0.0);
        for rank in 1..=3 {
            let (damage, chance) = run(rank);
            let bonus = 0.01 * f64::from(rank);
            assert_near(damage / base, 1.0 + bonus, 1e-5, "spell damage");
            assert_near(chance - crit, bonus, 0.004, "spell crit");
        }
    }
}

#[test]
fn presence_of_mind_makes_only_the_next_frostbolt_instant() {
    for rank in 0..=1 {
        let rotation = [cast(12043), cast(10181)];
        let req = late(60, &format!("25322002012200{rank}"), &rotation, 5, 100);
        let result = fight(&req, &[]);
        // In five seconds a three-second bolt finishes once. With Presence the
        // instant bolt spends a 1.5 second global cooldown, then a normal bolt lands.
        assert_eq!(procs(&result, 12043, 100.0), 100.0 * f64::from(rank));
        assert_eq!(
            number(&action(&result, 10181)["casts"]),
            100.0 * (1.0 + f64::from(rank))
        );
    }
}

#[test]
fn arcane_power_raises_damage_and_mana_cost_for_fifteen_seconds() {
    let run = |rank: u32| {
        let rotation = [cast(12042), cast(10181)];
        let req = late(60, &format!("25322022012201150{rank}"), &rotation, 10, 500);
        let prepared = prepare_as(&req, |_| {});
        let aura = prepared
            .player
            .auras
            .iter()
            .find(|a| a.label == "Arcane Power");
        assert_eq!(
            aura.map(|a| a.duration_ns),
            (rank == 1).then_some(15_000_000_000)
        );
        let result = fight(&req, &[]);
        let (mana, paid) = rage(&result, 10181);
        (largest(&result, 10181), -mana / paid)
    };
    let (damage, cost) = run(0);
    let (powered, price) = run(1);
    assert_near(powered / damage, 1.3, 1e-6, "damage");
    assert_near(price / cost, 1.3, 1e-6, "mana cost");
}

#[test]
fn first_arcane_wrath_rank_matches_the_level_25_tooltip() {
    let req = late(25, "25320002010001", &[cast(1326079)], 10, 1);
    let prepared = prepare_as(&req, |_| {});
    let roll = prepared
        .player
        .spells
        .iter()
        .find(|s| {
            s.action_id
                .as_ref()
                .is_some_and(|id| id.spell_id == 1326079)
        })
        .unwrap()
        .damage_effect
        .as_ref()
        .unwrap();
    // The tooltip gives whole numbers. The engine rolls a continuous range
    // around 143 (client 1.60.1.71619), with a half-width of 10.05% of that average.
    assert_near(roll.average, 143.0, 1e-6, "Wrath base");
    let half_width = roll.average * roll.variance / 2.0;
    assert_eq!(roll.average.round() - half_width.round(), 129.0);
    assert_eq!(roll.average.round() + half_width.round(), 157.0);
}

const FIREBALL: u32 = 25306;
const FIRE_BLAST: u32 = 10199;
const SCORCH: u32 = 10207;
const FLAMESTRIKE: u32 = 10216;
const PYROBLAST: u32 = 18809;
const FIRE_BUILD: &str = "-555233312";

fn fire_spell(prepared: &PreparedV2, id: u32) -> &Spell {
    prepared
        .player
        .spells
        .iter()
        .find(|spell| {
            spell
                .action_id
                .as_ref()
                .is_some_and(|a| a.spell_id == id as i32)
        })
        .unwrap()
}

#[test]
fn fire_accepts_every_talent_in_tiers_one_to_three() {
    for (level, spells) in [
        (38, [12523, 8412, 8402]),
        (60, [PYROBLAST, FIRE_BLAST, FIREBALL]),
    ] {
        let req = late(level, FIRE_BUILD, &spells.map(cast), 30, 20);
        assert!(simulate(req.to_string().as_bytes()).unwrap().dps > Some(0.0));
        assert!(number(&action(&fight(&req, &[]), spells[0])["casts"]) > 0.0);
    }
}

const LATE_FIRE: &str = "-555000010";
const FULL_FIRE: &str = "0502052001002-50500301230133131-003";
const FIRE_VULNERABILITY: u32 = 22959;
const HEATING_UP: u32 = 400625;
const COMBUSTION: u32 = 11129;
const FROSTFIRE_BOLT: u32 = 1237313;
const TRAINED_FIREBALL: u32 = 10151;

#[test]
fn fire_accepts_all_seven_tiers() {
    for (level, build, spells) in [
        (40, "-55500001030133131", [13018, 8446, 8402]),
        (60, FULL_FIRE, [13021, SCORCH, TRAINED_FIREBALL]),
    ] {
        let req = late(level, build, &spells.map(cast), 30, 20);
        assert!(simulate(req.to_string().as_bytes()).unwrap().dps > Some(0.0));
        assert!(number(&action(&fight(&req, &[]), spells[0])["casts"]) > 0.0);
    }
}

#[test]
fn improved_scorch_stacks_three_percent_fire_vulnerability() {
    const SAMPLES: u32 = 2000;
    for (rank, chance) in [(0, 0.0), (1, 0.33), (2, 0.67), (3, 1.0)] {
        let mut req = late(
            60,
            &format!("{LATE_FIRE}{rank}"),
            &[once(SCORCH)],
            4,
            SAMPLES,
        );
        req["seed"] = json!(42 + rank * SAMPLES);
        let prepared = prepare_as(&req, |_| {});
        let effect = prepared.effects.iter().find_map(|effect| match effect {
            Effect::Scorch { improved_scorch } => improved_scorch
                .as_ref()
                .map(|effect| (effect.proc_chance, effect.damage_per_stack)),
            _ => None,
        });
        assert_eq!(effect, (rank > 0).then_some((chance, 0.03)));
        let result = fight(&req, &[]);
        let hit = landed(action(&result, SCORCH));
        let applied = procs(&result, FIRE_VULNERABILITY, f64::from(SAMPLES));
        assert_near(applied / hit, chance, 0.025, "Improved Scorch proc chance");
    }

    let rotation = [
        cast_if(FIRE_BLAST, stacks(FIRE_VULNERABILITY, "OpEq", 5)),
        cast(SCORCH),
    ];
    let req = late(60, &format!("{LATE_FIRE}3"), &rotation, 11, 500);
    let prepared = prepare_as(&req, |_| {});
    let aura = prepared
        .player
        .auras
        .iter()
        .find(|a| a.label == "Fire Vulnerability")
        .unwrap();
    assert_eq!(aura.max_stacks, 5);
    assert_eq!(aura.duration_ns, 30_000_000_000);
    let stacked = largest(&fight(&req, &[]), FIRE_BLAST);
    let plain = late(60, LATE_FIRE, &[once(FIRE_BLAST)], 2, 500);
    assert_near(
        stacked / largest(&fight(&plain, &[]), FIRE_BLAST),
        1.15,
        0.005,
        "five Scorch stacks",
    );
}

#[test]
fn improved_fire_ward_ranks_are_accepted_without_the_missing_spell() {
    for rank in 0..=2 {
        let req = late(60, &format!("{LATE_FIRE}0{rank}"), &[cast(SCORCH)], 10, 1);
        assert!(simulate(req.to_string().as_bytes()).unwrap().dps > Some(0.0));
        let prepared = prepare_as(&req, |_| {});
        assert!(!prepared.player.spells.iter().any(|spell| {
            spell
                .action_id
                .as_ref()
                .is_some_and(|id| [543, 8457, 8458, 10223, 10225].contains(&id.spell_id))
        }));
    }
}

#[test]
fn heating_up_gains_stacks_from_the_four_builders() {
    const SAMPLES: u32 = 2000;
    for (index, spell) in [TRAINED_FIREBALL, FROSTFIRE_BOLT, FIRE_BLAST, SCORCH]
        .into_iter()
        .enumerate()
    {
        for rank in 0..=1 {
            let rotation = [
                once(spell),
                cast_if(PYROBLAST, stacks(HEATING_UP, "OpGe", 1)),
            ];
            let mut req = late(60, &format!("{LATE_FIRE}00{rank}"), &rotation, 10, SAMPLES);
            req["seed"] = json!(42 + (2 * index as u32 + rank) * SAMPLES);
            let result = fight(&req, &[]);
            let hit = action(&result, spell);
            let crits = number(&hit["crits"]);
            assert!(crits > 0.0, "{spell}");
            let casts = number(&action(&result, PYROBLAST)["casts"]);
            let expected = if spell == FIRE_BLAST {
                landed(hit)
            } else {
                crits
            };
            assert_eq!(casts, f64::from(rank) * expected, "{spell}");
            if rank == 1 {
                let time = number(&action(&result, PYROBLAST)["castTimeMs"]);
                let second_stacks = if spell == FIRE_BLAST { crits } else { 0.0 };
                assert_eq!(time, 4500.0 * casts - 1500.0 * second_stacks, "{spell}");
            }
        }
    }
}

#[test]
fn pyroblast_spends_three_heating_up_stacks() {
    let rotation = [
        once(FIRE_BLAST),
        cast_if(PYROBLAST, stacks(HEATING_UP, "OpEq", 3)),
        cast_if(SCORCH, before_fire(8)),
    ];
    let req = late(60, &format!("{LATE_FIRE}001"), &rotation, 14, 300);
    let prepared = prepare_as(&req, |_| {});
    let aura = prepared
        .player
        .auras
        .iter()
        .find(|a| a.label == "Heating Up")
        .unwrap();
    assert_eq!(aura.max_stacks, 3);
    assert_eq!(aura.duration_ns, 20_000_000_000);
    let result = fire_crit_fight(&req);
    let pyro = action(&result, PYROBLAST);
    let casts = number(&pyro["casts"]);
    assert!(casts >= 300.0);
    assert_eq!(number(&pyro["castTimeMs"]), 1500.0 * casts);
}

fn before_fire(seconds: u32) -> Value {
    json!({"cmp": {
        "op": "OpLt", "lhs": {"currentTime": {}},
        "rhs": {"const": {"val": format!("{seconds}s")}}
    }})
}

fn fire_crit_fight(req: &Value) -> Value {
    fight_as(req, |proto| {
        let mut stats = [0.0; 14];
        stats[13] = 14.0 * 200.0;
        proto["raid"]["parties"][0]["players"][0]["bonusStats"] = json!({"stats": stats});
    })
}

#[test]
fn master_of_elements_refunds_base_mana_and_sustains_damage() {
    const SAMPLES: u32 = 300;
    for spell in [TRAINED_FIREBALL, CASES[1].frostbolt, EXPLOSION] {
        let mut last_dps = 0.0;
        for rank in 0..=3 {
            let mut req = late(
                60,
                &format!("{LATE_FIRE}000{rank}"),
                &[cast(spell)],
                600,
                SAMPLES,
            );
            req["seed"] = json!(42 + rank * SAMPLES);
            let result = fire_crit_fight(&req);
            let hit = action(&result, spell);
            let crits = number(&hit["crits"]);
            let (mana, events) = rage(&result, spell);
            let (refund, refunds) = rage(&result, 29074);
            let applies = spell != EXPLOSION && rank > 0;
            assert_eq!(
                refunds,
                if applies { crits } else { 0.0 },
                "{spell} rank {rank}"
            );
            let expected = if applies {
                -mana / events * crits * f64::from(rank) / 10.0
            } else {
                0.0
            };
            assert_near(refund, expected, 1e-5, "base mana refund");
            let dps = number(&player(&result)["dps"]["avg"]);
            if spell != EXPLOSION {
                assert!(dps > last_dps, "{spell} rank {rank}: {dps} <= {last_dps}");
            }
            last_dps = dps;
        }
    }
}

#[test]
fn critical_mass_adds_two_crit_points_per_rank_to_fire_spells() {
    let spells = [
        FIREBALL,
        FIRE_BLAST,
        FROSTFIRE_BOLT,
        CASES[1].frostbolt,
        EXPLOSION,
    ];
    let crit = |rank| {
        let req = request(&CASES[1], &format!("{LATE_FIRE}3003{rank}"), &spells, 10, 1);
        let prepared = prepare_as(&req, |_| {});
        spells.map(|id| fire_spell(&prepared, id).bonus_crit_percent)
    };
    let base = crit(0);
    for rank in 0..=3 {
        let mut expected = base;
        for value in &mut expected[..3] {
            *value += 2.0 * f64::from(rank);
        }
        assert_eq!(crit(rank), expected, "rank {rank}");
    }
}

#[test]
fn blast_wave_unlocks_fire_damage_at_its_trained_rank() {
    for (level, spell) in [(30, 11113), (60, 13021)] {
        for rank in 0..=1 {
            let req = late(
                level,
                &format!("{LATE_FIRE}30100{rank}"),
                &[cast(spell)],
                20,
                100,
            );
            let prepared = prepare_as(&req, |_| {});
            let result = fight(&req, &[]);
            assert_eq!(number(&action(&result, spell)["damage"]) > 0.0, rank == 1);
            if rank == 1 && level == 30 {
                let roll = fire_spell(&prepared, spell).damage_effect.as_ref().unwrap();
                assert_eq!(
                    [-0.5, 0.5].map(|edge| (roll.average * (1.0 + edge * roll.variance)).round()),
                    [148.0, 178.0]
                );
            }
        }
    }
}

#[test]
fn fire_power_counts_only_pure_fire_effects_up_to_four() {
    let rotation = [
        once(PYROBLAST),
        cast_if(TRAINED_FIREBALL, before_fire(7)),
        cast_if(FLAMESTRIKE, before_fire(10)),
        cast_if(SCORCH, before_fire(13)),
        cast(FIRE_BLAST),
    ];
    for (effects, mixed, builders) in [
        (0, false, vec![]),
        (0, true, vec![once(FROSTFIRE_BOLT)]),
        (1, false, vec![once(TRAINED_FIREBALL)]),
        (4, false, rotation[..4].to_vec()),
    ] {
        let mut builders = builders;
        builders.push(cast_if(
            FIRE_BLAST,
            json!({"not": {"val": before_fire(if effects == 4 { 13 } else { 5 })}}),
        ));
        let damage = |rank| {
            let mut req = late(
                60,
                &format!("-550033312300331{rank}"),
                &builders,
                if effects == 4 { 15 } else { 7 },
                1500,
            );
            req["seed"] = json!(42 + rank * 1500);
            let prepared = prepare_as(&req, |_| {});
            let effect = prepared.effects.iter().find_map(|effect| match effect {
                Effect::FirePower {
                    per_effect,
                    max_effects,
                } => Some((*per_effect, *max_effects)),
                _ => None,
            });
            assert_eq!(effect, (rank > 0).then_some((f64::from(rank) / 100.0, 4)));
            let result = fight(&req, &[]);
            if mixed {
                assert!(number(&action(&result, FROSTFIRE_BOLT)["ticks"]) > 0.0);
            }
            largest(&result, FIRE_BLAST)
        };
        let base = damage(0);
        assert!(base > 0.0);
        for rank in 0..=3 {
            let expected = 1.0 + f64::from(effects * rank) / 100.0;
            assert_near(damage(rank) / base, expected, 0.004, "Fire Power");
        }
    }
}

#[test]
fn combustion_builds_crit_chance_and_spends_three_crits() {
    const SAMPLES: u32 = 3000;
    let rates = [0, 1].map(|rank| {
        let rotation = [once(COMBUSTION), once(SCORCH)];
        let mut req = late(
            60,
            &format!("{LATE_FIRE}3013313{rank}"),
            &rotation,
            2,
            SAMPLES,
        );
        req["seed"] = json!(42 + rank * SAMPLES);
        let prepared = prepare_as(&req, |_| {});
        let effect = prepared.effects.iter().find_map(|effect| match effect {
            Effect::Combustion {
                crit_per_stack,
                max_crits,
                ..
            } => Some((*crit_per_stack, *max_crits)),
            _ => None,
        });
        assert_eq!(effect, (rank == 1).then_some((10.0, 3)));
        let first = fight(&req, &[]);
        let scorch = action(&first, SCORCH);

        let rotation = [once(COMBUSTION), cast_if(SCORCH, up(COMBUSTION))];
        let req = late(60, &format!("{LATE_FIRE}3013313{rank}"), &rotation, 25, 300);
        let result = fire_crit_fight(&req);
        assert_eq!(
            number(&action(&result, SCORCH)["crits"]),
            900.0 * f64::from(rank)
        );
        number(&scorch["crits"]) / landed(scorch)
    });
    assert_near(rates[1] - rates[0], 0.10, 0.025, "Combustion's first stack");
}

#[test]
fn incineration_adds_two_crit_points_per_rank_to_four_spells() {
    let spells = [FIRE_BLAST, LATE[1].ice_lance, BLAST, SCORCH, FIREBALL];
    let crit = |rank| {
        let req = request(
            &CASES[1],
            &format!("2530002201-{rank}{}", &EARLY[1..]),
            &spells,
            10,
            1,
        );
        let prepared = prepare_as(&req, |_| {});
        spells.map(|id| fire_spell(&prepared, id).bonus_crit_percent)
    };
    let base = crit(0);
    for rank in 0..=5 {
        let mut expected = base.map(|crit| crit + 2.0 * f64::from(rank));
        expected[4] = base[4];
        assert_eq!(crit(rank), expected, "rank {rank}");
    }
}

#[test]
fn accelerant_shortens_fireball_frostfire_bolt_and_arcane_wrath() {
    let spells = [FIREBALL, 1237313, 1326082, SCORCH];
    let times = |rank| {
        let req = request(
            &CASES[1],
            &format!("25300022010001-0{rank}"),
            &spells,
            10,
            1,
        );
        let prepared = prepare_as(&req, |_| {});
        spells.map(|id| fire_spell(&prepared, id).default_cast.cast_time_ns)
    };
    let base = times(0);
    assert!(base.iter().all(|&ns| ns > 0));
    for rank in 0..=5 {
        let mut expected = base.map(|ns| ns - rank * 100_000_000);
        expected[3] = base[3];
        assert_eq!(times(rank), expected, "rank {rank}");
    }
}

#[test]
fn ignite_pays_its_rank_share_of_a_fire_crit_over_four_seconds() {
    const SAMPLES: u32 = 2000;
    for rank in 0..=5 {
        let mut req = late(60, &format!("-05{rank}"), &[once(FIRE_BLAST)], 5, SAMPLES);
        req["seed"] = json!(42 + rank * SAMPLES);
        let prepared = prepare_as(&req, |_| {});
        let ignite = prepared.effects.iter().find_map(|effect| match effect {
            Effect::Ignite {
                spell_id,
                share,
                num_ticks,
                ..
            } => Some((*spell_id, *share, *num_ticks)),
            _ => None,
        });
        let expected = f64::from(rank * 8) / 100.0;
        assert_eq!(ignite, (rank > 0).then_some((412538, expected, 2)));
        if rank > 0 {
            let dot = fire_spell(&prepared, 412538).dot.as_ref().unwrap();
            assert_eq!(dot.base_tick_length_ns, 2_000_000_000);
        }
        let result = fight(&req, &[]);
        let crit = action(&result, FIRE_BLAST);
        let crit_damage = number(&crit["critRange"]["total"]);
        assert!(crit_damage > 0.0);
        let burn = action(&result, 412538);
        assert_eq!(
            number(&burn["ticks"]),
            if rank == 0 {
                0.0
            } else {
                2.0 * number(&crit["crits"])
            }
        );
        assert_near(
            number(&burn["damage"]) / crit_damage,
            expected,
            1e-6,
            "Ignite",
        );
    }
}

#[test]
fn improved_flamestrike_adds_five_crit_points_per_rank_only_to_flamestrike() {
    let spells = [FLAMESTRIKE, SCORCH];
    let crit = |rank| {
        let req = request(&CASES[1], &format!("-550000{rank}"), &spells, 10, 1);
        let prepared = prepare_as(&req, |_| {});
        spells.map(|id| fire_spell(&prepared, id).bonus_crit_percent)
    };
    let [flamestrike, scorch] = crit(0);
    for rank in 0..=3 {
        assert_eq!(crit(rank), [flamestrike + 5.0 * f64::from(rank), scorch]);
    }
}

#[test]
fn pyroblast_unlocks_the_cast_and_its_twelve_second_burn() {
    for (level, spell) in [(20, 11366), (60, PYROBLAST)] {
        for rank in 0..=1 {
            let req = late(level, &format!("-5500000{rank}"), &[once(spell)], 25, 30);
            let result = fight(&req, &[]);
            assert_eq!(number(&action(&result, spell)["casts"]) > 0.0, rank == 1);
            if rank == 1 {
                let prepared = prepare_as(&req, |_| {});
                let cast = fire_spell(&prepared, spell);
                let dot = cast.dot.as_ref().unwrap();
                assert_eq!(
                    i64::from(dot.base_tick_count) * dot.base_tick_length_ns,
                    12_000_000_000
                );
                if level == 20 {
                    let roll = cast.damage_effect.as_ref().unwrap();
                    assert_eq!(
                        [-0.5, 0.5]
                            .map(|edge| (roll.average * (1.0 + edge * roll.variance)).round()),
                        [105.0, 139.0]
                    );
                    assert!(prepared.effects.iter().any(|effect| {
                        matches!(effect, Effect::Pyroblast { spell_id: 11366, tick_base, .. } if *tick_base == 11.0)
                    }));
                }
            }
        }
    }
}

#[test]
fn improved_fire_blast_shortens_its_cooldown_and_extends_its_range() {
    let spells = [FIRE_BLAST, LATE[1].ice_lance];
    let stats = |rank| {
        let req = request(
            &CASES[1],
            &format!("-55000000{rank}{}", &EARLY[1..]),
            &spells,
            20,
            1,
        );
        let prepared = prepare_as(&req, |_| {});
        spells.map(|id| {
            let spell = fire_spell(&prepared, id);
            (spell.cd.as_ref().unwrap().duration_ns, spell.max_range)
        })
    };
    let [(base_cd, base_range), ice_lance] = stats(0);
    for (rank, yards) in [0.0, 8.0, 15.0].into_iter().enumerate() {
        assert_eq!(
            stats(rank),
            [
                (base_cd - rank as i64 * 1_000_000_000, base_range + yards),
                ice_lance
            ]
        );
    }
}

#[test]
fn flame_throwing_extends_fire_cast_range_by_three_yards_per_rank() {
    let spells = [
        FIREBALL,
        FIRE_BLAST,
        SCORCH,
        FLAMESTRIKE,
        PYROBLAST,
        1237313,
        10181,
    ];
    let req = |rank| request(&CASES[1], &format!("-550{rank}0001"), &spells, 15, 1);
    let ranges = |rank| {
        let prepared = prepare_as(&req(rank), |_| {});
        spells.map(|id| fire_spell(&prepared, id).max_range)
    };
    let base = ranges(0);
    assert!(base.iter().all(|&yards| yards > 0.0));
    for rank in 0..=2 {
        let mut expected = base.map(|yards| yards + 3.0 * f64::from(rank));
        expected[6] = base[6];
        assert_eq!(ranges(rank), expected);
        for (step, extra) in [-1.0, 2.0, 5.0, 7.0].into_iter().enumerate() {
            let req = late(60, &format!("-550{rank}"), &[cast(FIRE_BLAST)], 5, 1);
            let distance = base[1] + extra;
            let result = fight_as(&req, |proto| {
                proto["raid"]["parties"][0]["players"][0]["distanceFromTarget"] = json!(distance);
            });
            assert_eq!(
                number(&action(&result, FIRE_BLAST)["casts"]) > 0.0,
                step <= rank as usize,
                "rank {rank}, {distance} yards"
            );
        }
    }
}

#[test]
fn burning_soul_reduces_fire_threat_without_mage_pushback() {
    for rank in 0..=3 {
        for (spell, share) in [(SCORCH, 1.0 - 0.1 * f64::from(rank)), (10181, 1.0)] {
            let req = late(60, &format!("-55000{rank}"), &[once(spell)], 10, 30);
            let still = fight(&req, &[]);
            let swinging = fight(&swinging(req, 100.0, 1), &[]);
            assert!(number(&taken(&swinging)["damage"]) > 0.0);
            let hit = action(&swinging, spell);
            assert_near(
                number(&hit["threat"]) / number(&hit["damage"]),
                share,
                1e-6,
                "threat",
            );
            assert_eq!(number(&hit["casts"]), 30.0);
            assert_eq!(hit["castTimeMs"], action(&still, spell)["castTimeMs"]);
        }
    }
}

#[test]
fn impact_does_not_stop_target_swings_without_a_stun_mechanic() {
    for rank in 0..=3 {
        let run = |impact| {
            let mut req = late(60, &format!("-5500{impact}"), &[cast(SCORCH)], 15, 50);
            req["seed"] = json!(42 + rank * 50);
            fight(&swinging(req, 100.0, 1), &[])
        };
        let plain = run(0);
        assert!(number(&taken(&plain)["damage"]) > 0.0);
        assert_eq!(taken(&run(rank)), taken(&plain), "Impact rank {rank}");
    }
}

#[test]
fn arcane_power_charges_only_ordinary_missiles() {
    // No Arcane Concentration, so Clearcasting cannot pay for a channel.
    for power in 0..=1 {
        let build = format!("25322022012201150{power}");
        let run = |rotation: &[Value]| fight(&late(60, &build, rotation, 12, 500), &[]);
        let ordinary = run(&[cast(12042), cast(MISSILES)]);
        let (mana, paid) = rage(&ordinary, MISSILES);
        assert_near(
            -mana / paid,
            595.0 * (1.0 + 0.3 * f64::from(power)),
            1e-6,
            "ordinary Missiles",
        );

        let barrage = run(&[cast(12042), cast_if(MISSILES, up(44404)), cast(BLAST)]);
        assert!(number(&action(&barrage, MISSILES)["casts"]) > 0.0);
        assert_eq!(rage(&barrage, MISSILES).0, 0.0);
    }
}
