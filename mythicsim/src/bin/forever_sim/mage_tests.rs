//! Every rank of the Mage talents `forever-sim` accepts, fought at a levelling level and at 60 and
//! held against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read
//! 29 December 2026).

use super::warrior_tests::{action, assert_near, cast, fight, number, player, rage};
use super::*;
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

/// A legal build of this slice, at both levels. Cone of Cold's talent comes later, and is still
/// refused by name.
#[test]
fn accepts_the_frost_talents_that_stand_alone() {
    const BUILD: &str = "--053502330021";
    for case in &CASES {
        let spells = [case.frost_nova, case.frostbolt];
        let request = request(case, BUILD, &spells, 60, 20);
        assert!(simulate(request.to_string().as_bytes()).unwrap().dps > Some(0.0));
    }
    let later = request(
        &CASES[1],
        &format!("{BUILD}03"),
        &[CASES[1].frostbolt],
        60,
        20,
    );
    let error = simulate(later.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert_eq!(error.message, "unsupported talents: Improved Cone of Cold");
}
