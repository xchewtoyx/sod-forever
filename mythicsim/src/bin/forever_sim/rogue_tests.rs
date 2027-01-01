//! Every rank of the Combat Rogue talents `forever-sim` accepts up to level 26, held
//! against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read 1 January 2027).

use super::druid_tests::stats;
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, landed, number, player, swinging, taken,
};
use super::*;
use serde_json::json;

/// Sinister Strike rank 4, known at level 22 and the highest a level 26 Rogue knows.
const SINISTER_STRIKE: u32 = 1759;
/// Eviscerate rank 4, known at level 24.
const EVISCERATE: u32 = 6762;
/// Backstab rank 3, known at level 20.
const BACKSTAB: u32 = 2590;
/// Slice and Dice rank 1, known at level 10 (rank 2 is level 42).
const SLICE_AND_DICE: u32 = 5171;
/// Garrote rank 2, known at level 22.
const GARROTE: u32 = 8631;
/// Riposte, the talent spell.
const RIPOSTE: u32 = 14251;
/// Shank as the fight reports it: the registered rank 2 spell (1329549), which a level 24
/// Rogue presses through rank 1 (1329283).
const SHANK: u32 = 1329549;
/// Short Cutlass, a main hand sword, and Deft Stiletto, a one hand dagger.
const SWORD: u32 = 1829;
const DAGGER: u32 = 2766;

/// The level 26 Combat build (17 points): Coup de Grace 3, Efficient Strikes 2,
/// Puncturing Wounds 3, Deflection 3, Precision 2, Riposte 1, Composure 2, Flawless 1.
const BUILD: &str = "-320332001201-";

fn request(talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "rogue", "spec": "combat", "level": 26, "gear": [SWORD, DAGGER],
        "talents_string": talents, "fight_length": 60,
        "rotation": rotation, "iterations": iterations
    })
}

/// Casts a spell in the first second only.
fn once(spell: u32) -> Value {
    cast_if(
        spell,
        json!({"cmp": {
            "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "1s"}}
        }}),
    )
}

/// The Energy one cast of a spell takes, from the fight's resource ledger.
fn cost(result: &Value, spell: u32) -> f64 {
    let (spent, casts) = super::warrior_tests::rage(result, spell);
    assert!(casts > 0.0, "spell {spell} never cast");
    -spent / casts
}

/// A spell's target that landed hits, among its tagged actions.
fn hit_action(result: &Value, spell: u32) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|action| action["id"]["spellId"] == spell)
        .flat_map(|action| action["targets"].as_array().unwrap())
        .find(|target| target["hitRange"].is_object())
        .unwrap()
}

/// Eviscerate at four or more Combo Points, Sinister Strike otherwise.
fn eviscerate_rotation() -> Vec<Value> {
    vec![
        cast_if(
            EVISCERATE,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "4"}}
            }}),
        ),
        cast(SINISTER_STRIKE),
    ]
}

/// "Increases the damage done by your Eviscerate ability by 7/13/20%": the hit range of an
/// Eviscerate at the same Combo Points scales by that much a rank.
#[test]
fn coup_de_grace_strengthens_eviscerate_a_rank() {
    let run = |rank: u32| {
        fight(
            &request(&format!("-{rank}"), &eviscerate_rotation(), 200),
            &[],
        )
    };
    let untalented = run(0);
    for (rank, more) in [(1, 1.07), (2, 1.13), (3, 1.20)] {
        let result = run(rank);
        for end in ["min", "max"] {
            let ratio = number(&hit_action(&result, EVISCERATE)["hitRange"][end])
                / number(&hit_action(&untalented, EVISCERATE)["hitRange"][end]);
            assert_near(ratio, more, 0.002, "coup de grace");
        }
    }
}

/// "Reduces the Energy cost of your Sinister Strike and Hemorrhage abilities by 3/5":
/// Sinister Strike costs 45. Two casts fall in the first second of each fight and Poised
/// takes 10 off the first, so a fight spends (45 - 10 - rank's cut) + (45 - rank's cut).
#[test]
fn efficient_strikes_cheapens_sinister_strike_a_rank() {
    for (rank, expected) in [(0, 80.0), (1, 74.0), (2, 70.0)] {
        let result = fight(
            &request(&format!("-0{rank}"), &[once(SINISTER_STRIKE)], 20),
            &[],
        );
        let (spent, _) = super::warrior_tests::rage(&result, SINISTER_STRIKE);
        assert_near(-spent / 20.0, expected, 1e-9, "efficient strikes");
    }
}

/// "Increases the critical strike chance of your Backstab by 10/20/30% ... and gives
/// Backstab a 15/30/45% chance to add an additional Combo Point": from behind with a dagger
/// main hand. The Mutilate crit half (5/10/15%) shares the modifier and is read in
/// `tests/classes/rogue/mutilate.rs`; Mutilate's own talent is not accepted yet.
#[test]
fn puncturing_wounds_raises_backstab_crit_and_combo_points_a_rank() {
    let run = |rank: u32| {
        let mut request = request(&format!("-320{rank}"), &[cast(BACKSTAB)], 500);
        request["gear"] = json!([DAGGER, DAGGER]);
        request["behind_target"] = json!(true);
        fight(&request, &[])
    };
    let crit_share = |result: &Value| {
        let target = hit_action(result, BACKSTAB);
        number(&target["crits"]) / landed(target)
    };
    let untalented = run(0);
    for rank in 1..=3 {
        let result = run(rank);
        assert_near(
            crit_share(&result) - crit_share(&untalented),
            0.10 * f64::from(rank),
            0.02,
            "puncturing wounds crit",
        );
        // The extra Combo Point is granted under the triggered spell 1310710 beside a
        // landed Backstab.
        let combo = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| {
                resource["id"]["spellId"] == 1310710
                    && resource["type"] == "ResourceTypeComboPoints"
            })
            .unwrap();
        assert_near(
            number(&combo["gain"]) / landed(hit_action(&result, BACKSTAB)),
            0.15 * f64::from(rank),
            0.05,
            "puncturing wounds combo point",
        );
    }
}

/// "Increases your Parry chance by 2/4/6%": a swinging target is parried that much more.
#[test]
fn deflection_parries_more_of_the_targets_swings() {
    let parried = |rank: u32| {
        let request = swinging(
            request(&format!("-3200{rank}"), &[cast(SINISTER_STRIKE)], 200),
            10.0,
            1,
        );
        let result = fight(&request, &[]);
        let swings = taken(&result);
        100.0 * number(&swings["parries"]) / number(&swings["casts"])
    };
    let untalented = parried(0);
    for rank in 1..=3 {
        assert_near(
            parried(rank) - untalented,
            2.0 * f64::from(rank),
            1.0,
            "deflection",
        );
    }
}

/// "Improves your chance to hit by 1/2/3%", read on the prepared physical and spell hit.
#[test]
fn precision_adds_hit_a_rank() {
    for rank in 0..=3 {
        let prepared = stats(&request(
            &format!("-32000{rank}"),
            &[cast(SINISTER_STRIKE)],
            1,
        ));
        assert_near(
            prepared("PhysicalHitPercent"),
            f64::from(rank),
            1e-9,
            "precision physical hit",
        );
        assert_near(
            prepared("SpellHitPercent"),
            f64::from(rank),
            1e-9,
            "precision spell hit",
        );
    }
}

/// Riposte (150% weapon damage after a parry): without the point it never casts.
#[test]
fn riposte_answers_a_parry_only_with_the_talent() {
    let rotation = [cast(RIPOSTE), cast(SINISTER_STRIKE)];
    let without = fight(&swinging(request("-32033", &rotation, 50), 10.0, 1), &[]);
    assert_eq!(number(&action(&without, RIPOSTE)["casts"]), 0.0);
    let with = fight(
        &swinging(request("-320330001", &rotation, 50), 10.0, 1),
        &[],
    );
    assert!(number(&action(&with, RIPOSTE)["casts"]) > 0.0);
}

/// "Increases the Energy cost reduction of your Poised ability by 5/10": Poised takes 10
/// off the opener, and Composure adds its rank to that. Two Sinister Strikes (45, less
/// Efficient Strikes' 5 in this build) fall in the first second of each fight, so a fight
/// spends (40 - 10 - rank's bonus) + 40.
#[test]
fn composure_deepens_poiseds_discount_a_rank() {
    for (rank, expected) in [(0, 70.0), (1, 65.0), (2, 60.0)] {
        let result = fight(
            &request(&format!("-320332001{rank}"), &[once(SINISTER_STRIKE)], 20),
            &[],
        );
        let (spent, _) = super::warrior_tests::rage(&result, SINISTER_STRIKE);
        assert_near(-spent / 20.0, expected, 1e-9, "composure");
    }
}

/// "Reduces the Energy cost of your Eviscerate ability by 15": an Eviscerate costs 35, or
/// 20 with the point. Sinister Strike opens each fight, so Poised is spent before any
/// Eviscerate.
#[test]
fn flawless_execution_cheapens_eviscerate() {
    for (rank, expected) in [(0, 35.0), (1, 20.0)] {
        let result = fight(
            &request(&format!("-32033200120{rank}"), &eviscerate_rotation(), 100),
            &[],
        );
        assert_near(
            cost(&result, EVISCERATE),
            expected,
            1e-9,
            "flawless execution",
        );
    }
}

/// The whole level 26 build runs; a talent outside this slice is still refused by name.
#[test]
fn whole_level_26_build_runs_and_aggression_is_still_refused() {
    let result = simulate(
        request(BUILD, &[cast(SINISTER_STRIKE)], 20)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(result.dps.is_some_and(|dps| dps > 0.0));

    // The same build at level 30, plus one point of Aggression (position 13).
    let mut request = request("-32033200120101-", &[cast(SINISTER_STRIKE)], 1);
    request["level"] = json!(30);
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert!(error.message.contains("Aggression"), "{}", error.message);
}

/// The `levelling` rotation: Garrote opens, Slice and Dice goes up, Shank from 24,
/// Eviscerate finishes. At 20 there is no Shank yet.
#[test]
fn levelling_rotation_follows_its_levels() {
    let run = |level: u32, talents: &str| {
        let mut request = request(talents, &[], 20);
        request["level"] = json!(level);
        request["rotation"] = json!("levelling");
        // The guide walks in behind the target, where Garrote can open.
        request["behind_target"] = json!(true);
        simulate(request.to_string().as_bytes()).unwrap()
    };
    let spells = |result: &Response| {
        result
            .casts
            .iter()
            .map(|cast| cast.spell_id)
            .collect::<Vec<_>>()
    };

    let at_20 = run(20, "-3203-");
    // Sinister Strike rank 3 (1758) at level 20; rank 4 is known at 22.
    assert!(spells(&at_20).contains(&1758), "{:?}", spells(&at_20));
    assert!(!spells(&at_20).contains(&SHANK), "no Shank before 24");

    // Level 25: the build above without Flawless Execution (16 points).
    let at_25 = run(25, "-3203320012-");
    for spell in [GARROTE, SLICE_AND_DICE, SHANK, EVISCERATE, SINISTER_STRIKE] {
        assert!(
            spells(&at_25).contains(&spell),
            "L25 {spell}: {:?}",
            spells(&at_25)
        );
    }

    let at_26 = run(26, BUILD);
    assert!(at_26.dps.is_some_and(|dps| dps > 0.0));
    assert!(spells(&at_26).contains(&SHANK));
}

/// Riposte enters `levelling` only when the target swings back; other specs refuse it.
#[test]
fn levelling_riposte_needs_a_swinging_target_and_combat_only() {
    let mut request = request("-3203320012-", &[], 20);
    request["level"] = json!(25);
    request["rotation"] = json!("levelling");
    let still = simulate(request.to_string().as_bytes()).unwrap();
    assert!(!still.casts.iter().any(|cast| cast.spell_id == RIPOSTE));

    request["target_swing"] = json!({"min_damage": 10, "max_damage": 11, "speed": 1});
    let hit = simulate(request.to_string().as_bytes()).unwrap();
    assert!(hit.casts.iter().any(|cast| cast.spell_id == RIPOSTE));

    for spec in ["assassination", "subtlety"] {
        let request = json!({
            "class": "rogue", "spec": spec, "level": 25, "rotation": "levelling"
        });
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "rotation");
        assert!(
            error.message.contains("no levelling rotation"),
            "{}",
            error.message
        );
    }
}

/// A swinging fight naming Kidney Shot is still refused: its stun pauses the swings.
#[test]
fn swinging_fights_still_refuse_kidney_shot() {
    let mut request = request("-320330001", &[cast(408), cast(SINISTER_STRIKE)], 1);
    request["target_swing"] = json!({"min_damage": 10, "max_damage": 11, "speed": 1});
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "tanking_unsupported");
    assert!(error.message.contains("Kidney Shot"), "{}", error.message);
}
