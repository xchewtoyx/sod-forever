//! Every rank of the Combat Rogue talents `forever-sim` accepts up to level 26, held
//! against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read 1 January 2027).

use super::druid_tests::stats;
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, landed, number, player, swinging, swings, taken,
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

/// "Increases your Dodge chance by 1/2/3/4/5%": the prepared DodgePercent rises by
/// that much a rank, a swinging target is dodged that much more and takes less
/// damage from it, and the Rogue's own damage does not move, because no Combat
/// ability in this build triggers on a dodge.
#[test]
fn lightning_reflexes_adds_dodge_a_rank() {
    let run = |rank: u32| {
        let request = swinging(
            request(&format!("-32{rank}"), &[cast(SINISTER_STRIKE)], 400),
            10.0,
            1,
        );
        let dodge_stat = stats(&request)("DodgePercent");
        let result = fight(&request, &[]);
        let swings = taken(&result);
        let dodge_rate = 100.0 * number(&swings["dodges"]) / number(&swings["casts"]);
        let dtps = number(&player(&result)["dtps"]["avg"]);
        let dps = number(&player(&result)["dps"]["avg"]);
        (dodge_stat, dodge_rate, dtps, dps)
    };
    let (stat0, rate0, mut last_dtps, dps0) = run(0);
    for rank in 1..=5 {
        let (stat, rate, dtps, dps) = run(rank);
        assert_near(
            stat - stat0,
            f64::from(rank),
            1e-9,
            "lightning reflexes stat",
        );
        assert_near(
            rate - rate0,
            f64::from(rank),
            1.0,
            "lightning reflexes rate",
        );
        assert!(dtps < last_dtps, "rank {rank}: {dtps} >= {last_dtps}");
        last_dtps = dtps;
        // A dodge changes which random rolls follow, so the swinging damage
        // cannot match exactly. Across ranks 0 to 5 it spread by 0.129 DPS in
        // this fight, so 0.25 catches a change bigger than about 1% of it.
        assert_near(dps, dps0, 0.25, "lightning reflexes swinging dps");
    }
    // Without a swinging target a dodge never happens, so the damage stays put.
    let still = |rank: u32| {
        simulate(
            request(&format!("-32{rank}"), &[cast(SINISTER_STRIKE)], 20)
                .to_string()
                .as_bytes(),
        )
        .unwrap()
        .dps
        .unwrap()
    };
    for rank in 1..=5 {
        assert_near(still(rank), still(0), 1e-9, "lightning reflexes dps");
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

/// The whole level 26 build runs, and Lightning Reflexes runs with it.
#[test]
fn whole_level_26_build_runs_and_lightning_reflexes_now_runs() {
    let result = simulate(
        request(BUILD, &[cast(SINISTER_STRIKE)], 20)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(result.dps.is_some_and(|dps| dps > 0.0));

    // The same build at level 30, plus one point of Lightning Reflexes (position 2).
    let mut request = request("-321332001201-", &[cast(SINISTER_STRIKE)], 1);
    request["level"] = json!(30);
    let result = simulate(request.to_string().as_bytes()).unwrap();
    assert!(result.dps.is_some_and(|dps| dps > 0.0));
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

/// Blade Flurry, the Combat cooldown a pack is pulled with.
const BLADE_FLURRY: u32 = 13877;
/// Adrenaline Rush, which doubles Energy regeneration for 15 seconds.
const ADRENALINE_RUSH: u32 = 13750;
/// Shank rank 1 (1329283), which a Rogue below 44 presses.
const SHANK_RANK_ONE: u32 = 1329283;

/// A request at a level past 26, with the level 26 request's gear and fight.
fn past(level: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    let mut request = request(talents, rotation, iterations);
    request["level"] = json!(level);
    request
}

/// The level 46 Combat build: the level 26 build (Precision 3 instead of 2) plus Weapon Expertise 2, Aggression 3,
/// Dual Wield Specialization 2, Blade Flurry 1, Hack and Slash 5, Flash of Steel 5 and
/// Adrenaline Rush 1 (37 points).
const BUILD_46: &str = "-3203330012012321551-";

/// "Reduces the chance for your attacks to be dodged or parried by 1/2%", read on the
/// prepared player's expertise.
#[test]
fn weapon_expertise_adds_expertise_a_rank() {
    for rank in 0..=2 {
        let prepared = stats(&past(
            30,
            &format!("-320333001201{rank}-"),
            &[cast(SINISTER_STRIKE)],
            1,
        ));
        assert_near(
            prepared("ExpertisePercent"),
            f64::from(rank),
            1e-9,
            "weapon expertise",
        );
    }
}

/// "Increases the damage of your Sinister Strike and Eviscerate abilities by 10/20/30%":
/// both hit ranges scale by that much a rank.
#[test]
fn aggression_strengthens_sinister_strike_and_eviscerate_a_rank() {
    // At level 35 the known ranks are Sinister Strike 5 (1760) and Eviscerate 5 (8623).
    for spell in [1760, 8623] {
        let rotation = if spell == 8623 {
            eviscerate_rotation()
        } else {
            vec![cast(1760)]
        };
        let run = |rank: u32| {
            fight(
                &past(35, &format!("-3203330012010{rank}-"), &rotation, 200),
                &[],
            )
        };
        let untalented = run(0);
        for rank in 1..=3 {
            let result = run(rank);
            for end in ["min", "max"] {
                let ratio = number(&hit_action(&result, spell)["hitRange"][end])
                    / number(&hit_action(&untalented, spell)["hitRange"][end]);
                assert_near(ratio, 1.0 + 0.10 * f64::from(rank), 0.002, "aggression");
            }
        }
    }
}

/// "Increases the damage done by your Off-Hand weapon by 50/100%": the off hand's hit
/// range scales by that much a rank.
#[test]
fn dual_wield_specialization_strengthens_the_off_hand_a_rank() {
    let run = |rank: u32| {
        fight(
            &past(
                35,
                &format!("-32033300120123{rank}-"),
                &[cast(SINISTER_STRIKE)],
                200,
            ),
            &[],
        )
    };
    let untalented = run(0);
    for (rank, more) in [(1, 1.5), (2, 2.0)] {
        let result = run(rank);
        for end in ["min", "max"] {
            let ratio = number(&swings(&result, 2)["hitRange"][end])
                / number(&swings(&untalented, 2)["hitRange"][end]);
            assert_near(ratio, more, 0.01, "dual wield specialization");
        }
    }
}

/// Blade Flurry is the talent spell: without the point it never casts, with it a pack
/// fight casts it and its swings reach the second target.
#[test]
fn blade_flurry_casts_only_with_the_talent() {
    let rotation = [cast(BLADE_FLURRY), cast(SINISTER_STRIKE)];
    let mut without = past(35, "-32033300120123-", &rotation, 20);
    without["targets"] = json!(2);
    let result = fight(&without, &[]);
    assert_eq!(number(&action(&result, BLADE_FLURRY)["casts"]), 0.0);

    let mut with = past(35, "-3203330012012301-", &rotation, 20);
    with["targets"] = json!(2);
    let result = fight(&with, &[]);
    assert!(number(&action(&result, BLADE_FLURRY)["casts"]) > 0.0);
}

/// Hack and Slash with daggers in both hands: "1% critical strike chance a rank", read
/// on the prepared player's crit. (With a sword it is an extra attack instead, and with a
/// mace armor ignored; the prepared crit is the half a request can read.)
#[test]
fn hack_and_slash_adds_dagger_crit_a_rank() {
    let crit = |rank: u32| {
        let mut request = past(
            40,
            &format!("-3203330012012300{rank}-"),
            &[cast(SINISTER_STRIKE)],
            1,
        );
        request["gear"] = json!([DAGGER, DAGGER]);
        stats(&request)("PhysicalCritPercent")
    };
    let untalented = crit(0);
    for rank in 1..=5 {
        assert_near(
            crit(rank) - untalented,
            f64::from(rank),
            1e-9,
            "hack and slash",
        );
    }
}

/// "Increases the Energy generated by your Shank ability by 3 a rank and reduces its
/// cooldown by 0.4 sec a rank": at level 42 Shank rank 1 costs 5 Energy and generates 15
/// on a 10 second cooldown, so its ledger nets 10 + 3 a rank and the cooldown falls.
#[test]
fn flash_of_steel_feeds_and_hastens_shank_a_rank() {
    for rank in 0..=5u32 {
        let talents = format!("-32033300120123005{rank}-");
        // Shank only under 50 Energy, so its gain is never capped by a full bar.
        let rotation = [
            cast_if(
                SHANK_RANK_ONE,
                json!({"cmp": {
                    "op": "OpLt", "lhs": {"currentEnergy": {}}, "rhs": {"const": {"val": "50"}}
                }}),
            ),
            cast(11294),
        ];
        let result = fight(&past(42, &talents, &rotation, 50), &[]);
        let (gained, _) = super::warrior_tests::rage(&result, SHANK);
        assert_near(
            gained / number(&hit_action(&result, SHANK)["casts"]),
            10.0 + 3.0 * f64::from(rank),
            1e-9,
            "flash of steel energy",
        );
        let prepared = super::warrior_tests::prepare_as(
            &past(42, &talents, &[cast(SHANK_RANK_ONE)], 1),
            |_| {},
        );
        let shank = prepared
            .player
            .spells
            .iter()
            .find(|spell| {
                spell
                    .action_id
                    .as_ref()
                    .is_some_and(|id| id.spell_id == SHANK as i32)
            })
            .unwrap();
        assert_eq!(
            shank.cd.as_ref().unwrap().duration_ns,
            10_000_000_000 - i64::from(rank) * 400_000_000,
            "flash of steel cooldown rank {rank}"
        );
    }
}

/// Adrenaline Rush is the talent spell: without the point it never casts, with it the
/// doubled Energy regeneration casts more Sinister Strikes in the same fight.
#[test]
fn adrenaline_rush_casts_only_with_the_talent_and_feeds_strikes() {
    // Sinister Strike is named by its top rank (11294), as the presets name it; casts are
    // read on the command line result's cast list, which aggregates tagged actions.
    let rotation = [cast(ADRENALINE_RUSH), cast(11294)];
    let casts_of = |result: &Response, spell: u32| {
        result
            .casts
            .iter()
            .filter(|cast| cast.spell_id == spell)
            .map(|cast| cast.casts)
            .sum::<u64>() as f64
    };
    let run =
        |talents: &str| simulate(past(46, talents, &rotation, 100).to_string().as_bytes()).unwrap();
    let without = run("-320333001201232155-");
    assert_eq!(casts_of(&without, ADRENALINE_RUSH), 0.0);

    let with = run(BUILD_46);
    assert!(casts_of(&with, ADRENALINE_RUSH) > 0.0);
    // Every remaining cast is a Sinister Strike (the list's other entry is auto attacks).
    let strikes = |result: &Response| {
        result
            .casts
            .iter()
            .filter(|cast| cast.spell_id != 0 && cast.spell_id != ADRENALINE_RUSH)
            .map(|cast| cast.casts)
            .sum::<u64>() as f64
    };
    assert!(
        strikes(&with) > strikes(&without) * 1.05,
        "{} against {}",
        strikes(&with),
        strikes(&without)
    );
}

/// The whole level 46 build runs, and a Combat talent outside this slice (Improved
/// Sprint, which this build never takes) is still refused by name beside it.
#[test]
fn whole_level_46_build_runs_and_improved_kick_is_still_refused() {
    let result = simulate(
        past(46, BUILD_46, &[cast(SINISTER_STRIKE)], 20)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(result.dps.is_some_and(|dps| dps > 0.0));

    let request = past(47, "-3203330012112321551-", &[cast(SINISTER_STRIKE)], 1);
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert!(error.message.contains("Improved Kick"), "{}", error.message);
}

/// The `levelling` rotation's pack steps follow the guide's levels: Blade Flurry from
/// 32 against two targets, and Adrenaline Rush with it from 42.
#[test]
fn levelling_pack_steps_follow_their_levels() {
    let run = |level: u32, talents: &str| {
        let mut request = past(level, talents, &[], 20);
        request["rotation"] = json!("levelling");
        request["behind_target"] = json!(true);
        request["targets"] = json!(2);
        simulate(request.to_string().as_bytes()).unwrap()
    };
    let casts = |result: &Response, spell: u32| {
        result
            .casts
            .iter()
            .filter(|cast| cast.spell_id == spell)
            .map(|cast| cast.casts)
            .sum::<u64>()
    };

    // A build with Blade Flurry at 31: the guide waits until 32.
    assert_eq!(casts(&run(31, "-3203330012012101-"), BLADE_FLURRY), 0);
    assert!(casts(&run(32, "-3203330012012101-"), BLADE_FLURRY) > 0);

    // A build with Adrenaline Rush at 41: the guide waits until 42, and Blade Flurry
    // still casts.
    let at_41 = run(41, "-3203330012012321501-");
    assert!(casts(&at_41, BLADE_FLURRY) > 0);
    assert_eq!(casts(&at_41, ADRENALINE_RUSH), 0);
    assert!(casts(&run(42, "-3203330012012321501-"), ADRENALINE_RUSH) > 0);
}

/// The guide's Shank rule is "won't overflow your bar": the levelling rotation casts
/// Shank below 80 Energy, lowered by 3 for each Flash of Steel point (65 with five),
/// because each point adds 3 to what a cast brings back. Read on the translated
/// rotation a request with and without the points produces.
#[test]
fn levelling_shank_threshold_follows_flash_of_steel() {
    for (talents, expected) in [
        ("-3203330012012321501-", "80"),
        ("-3203330012012321551-", "65"),
    ] {
        let mut request = past(46, talents, &[], 1);
        request["rotation"] = json!("levelling");
        let request: super::translate::Request = serde_json::from_value(request).unwrap();
        let (proto, _) = request.to_protojson().unwrap();
        let lines = proto["raid"]["parties"][0]["players"][0]["rotation"]["priorityList"]
            .as_array()
            .unwrap();
        let shank = lines
            .iter()
            .find(|line| {
                line.pointer("/action/castSpell/spellId/spellId")
                    .and_then(Value::as_u64)
                    == Some(1329549)
            })
            .unwrap();
        assert_eq!(
            shank["action"]["condition"]["cmp"]["rhs"]["const"]["val"],
            json!(expected),
            "{talents}"
        );
    }
}
/// The same rule with Vigor: each rank adds 5 Energy to the bar, so it raises the
/// threshold by 5 (90 with two and no Flash of Steel, 75 with two and five).
#[test]
fn levelling_shank_threshold_follows_vigor() {
    for (talents, level, expected) in [
        ("0151032-3203330012012321501-", 53, "90"),
        ("0151032-3203330012012321551-", 58, "75"),
    ] {
        let mut request = past(level, talents, &[], 1);
        request["rotation"] = json!("levelling");
        let request: super::translate::Request = serde_json::from_value(request).unwrap();
        let (proto, _) = request.to_protojson().unwrap();
        let lines = proto["raid"]["parties"][0]["players"][0]["rotation"]["priorityList"]
            .as_array()
            .unwrap();
        let shank = lines
            .iter()
            .find(|line| {
                line.pointer("/action/castSpell/spellId/spellId")
                    .and_then(Value::as_u64)
                    == Some(1329549)
            })
            .unwrap();
        assert_eq!(
            shank["action"]["condition"]["cmp"]["rhs"]["const"]["val"],
            json!(expected),
            "{talents}"
        );
    }
}

/// Malice below level 60: the generated character sheet carries the talent's crit, so
/// calibrating crit per Agility does not solve Malice away, and the prepared player's
/// crit rises a rank at level 30 as it does at level 60.
#[test]
fn malice_adds_crit_below_level_60() {
    let crit = |rank: u32| {
        stats(&assassination(
            &format!("00{rank}--"),
            &[cast(SINISTER_STRIKE)],
            1,
        ))("PhysicalCritPercent")
    };
    let untalented = crit(0);
    for rank in 1..=5 {
        assert_near(
            crit(rank) - untalented,
            f64::from(rank),
            1e-9,
            "malice below 60",
        );
    }
}

/// Cold Blood, the Assassination cooldown.
const COLD_BLOOD: u32 = 14177;
/// The Venom aura Venom puts up (1310703).
const VENOM_AURA: u32 = 1310703;
/// Rupture as a level 30 Rogue knows it (8639).
const RUPTURE: u32 = 8639;

/// An Assassination request at level 30, the level Venom is taught.
fn assassination(talents: &str, rotation: &[Value], iterations: u32) -> Value {
    let mut request = request(talents, rotation, iterations);
    request["level"] = json!(30);
    request
}

/// The level 30 Assassination build that reaches Venom: Remorseless Attacks 1, Malice 5,
/// Ruthlessness 1, Improved Slice and Dice 3, Vigor 2, Blood Splatter 1, Lethality 2,
/// Cold Blood 1, Improved Poisons 4 and Venom 1 (21 points).
const ASSASSINATION_30: &str = "01510321201401--";

/// "Increases your critical strike chance with all attacks and Poisons by 1/2/3/4/5%":
/// the prepared player's crit rises a rank.
#[test]
fn malice_adds_crit_a_rank() {
    let crit = |rank: u32| {
        stats(&past(60, &format!("00{rank}--"), &[cast(1760)], 1))("PhysicalCritPercent")
    };
    let untalented = crit(0);
    for rank in 1..=5 {
        assert_near(crit(rank) - untalented, f64::from(rank), 1e-9, "malice");
    }
}

/// "Gives your finishing moves a 20/40/60% chance to add a Combo Point to your target":
/// the triggered Combo Point spell (14161) lands beside that share of Eviscerates.
#[test]
fn ruthlessness_returns_combo_points_a_rank() {
    for rank in 1..=3 {
        let result = fight(
            &assassination(&format!("005{rank}--"), &eviscerate_rotation(), 200),
            &[],
        );
        let grants = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["id"]["spellId"] == 14161)
            .map_or(0.0, |resource| number(&resource["gain"]));
        assert_near(
            grants / landed(hit_action(&result, EVISCERATE)),
            0.20 * f64::from(rank),
            0.06,
            "ruthlessness",
        );
    }
}

/// Remorseless Attacks (after a kill) has no fight to show, and Improved Poisons changes
/// nothing when a request names no poison. A build with either is byte-identical to one without.
#[test]
fn remorseless_and_improved_poisons_do_not_move_a_fight() {
    let rotation = [cast(SINISTER_STRIKE)];
    let bare = simulate(assassination("-", &rotation, 20).to_string().as_bytes()).unwrap();
    // Improved Poisons is compared against the same build without its five points.
    let no_poisons = simulate(
        assassination("015103212010--", &rotation, 20)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    for (talents, expected) in [("02--", bare.dps), ("015103212015--", no_poisons.dps)] {
        let result =
            simulate(assassination(talents, &rotation, 20).to_string().as_bytes()).unwrap();
        assert_eq!(result.dps, expected, "{talents}");
    }
}

/// "Increases the duration of your Slice and Dice ability by 15/30/45%": one Slice and
/// Dice at three Combo Points (15 seconds) stays up that much longer a rank.
#[test]
fn improved_slice_and_dice_lengthens_slice_and_dice_a_rank() {
    let condition: Value = serde_json::from_str(
        "{\"and\": {\"vals\": [{\"cmp\": {\"op\": \"OpGe\", \"lhs\": {\"currentComboPoints\": {}}, \"rhs\": {\"const\": {\"val\": \"3\"}}}}, {\"cmp\": {\"op\": \"OpLt\", \"lhs\": {\"currentTime\": {}}, \"rhs\": {\"const\": {\"val\": \"10s\"}}}}]}}",
    )
    .unwrap();
    for rank in 0..=3 {
        let result = fight(
            &assassination(
                &format!("00500{rank}--"),
                &[
                    cast_if(SLICE_AND_DICE, condition.clone()),
                    cast(SINISTER_STRIKE),
                ],
                50,
            ),
            &[],
        );
        let aura = player(&result)["auras"]
            .as_array()
            .unwrap()
            .iter()
            .find(|aura| aura["id"]["spellId"] == SLICE_AND_DICE)
            .unwrap();
        assert_near(
            number(&aura["uptimeSecondsAvg"]),
            15.0 * (1.0 + 0.15 * f64::from(rank)),
            1.5,
            "improved slice and dice",
        );
    }
}

/// "Increases your maximum Energy by 5/10": the prepared player's Energy maximum.
#[test]
fn vigor_raises_maximum_energy_a_rank() {
    for (rank, expected) in [(0, 100.0), (1, 105.0), (2, 110.0)] {
        let prepared = super::warrior_tests::prepare_as(
            &assassination(&format!("015103{rank}--"), &[cast(SINISTER_STRIKE)], 1),
            |_| {},
        );
        assert_near(
            prepared.player.energy.unwrap().max_energy,
            expected,
            1e-9,
            "vigor",
        );
    }
}

/// "Increases the duration of your Rupture ability by 6 sec and your Garrote ability by
/// 9 sec": Garrote's prepared ticks go from six to nine, and one Rupture at five Combo
/// Points stays up six seconds longer.
#[test]
fn blood_splatter_lengthens_garrote_and_rupture() {
    for (talents, ticks) in [("015103--", 6), ("01510301--", 9)] {
        let prepared = super::warrior_tests::prepare_as(
            &assassination(talents, &[cast(SINISTER_STRIKE)], 1),
            |_| {},
        );
        let garrote = prepared
            .player
            .spells
            .iter()
            .find(|spell| spell.class_spell.as_deref() == Some("garrote"))
            .unwrap();
        assert_eq!(garrote.dot.as_ref().unwrap().base_tick_count, ticks);
    }

    let condition: Value = serde_json::from_str(
        "{\"and\": {\"vals\": [{\"cmp\": {\"op\": \"OpGe\", \"lhs\": {\"currentComboPoints\": {}}, \"rhs\": {\"const\": {\"val\": \"5\"}}}}, {\"cmp\": {\"op\": \"OpLt\", \"lhs\": {\"currentTime\": {}}, \"rhs\": {\"const\": {\"val\": \"35s\"}}}}]}}",
    )
    .unwrap();
    let uptime = |talents: &str| {
        let result = fight(
            &assassination(
                talents,
                &[cast_if(RUPTURE, condition.clone()), cast(SINISTER_STRIKE)],
                50,
            ),
            &[],
        );
        let aura = result["encounterMetrics"]["targets"][0]["auras"]
            .as_array()
            .unwrap()
            .iter()
            .find(|aura| aura["id"]["spellId"] == RUPTURE)
            .unwrap();
        number(&aura["uptimeSecondsAvg"])
    };
    assert_near(
        uptime("01510301--") - uptime("015103--"),
        6.0,
        1.5,
        "blood splatter rupture",
    );
}

/// "Increases the critical strike damage bonus of your Sinister Strike, Gouge, Backstab,
/// Mutilate, Ghostly Strike, and Hemorrhage abilities by 10/20%": Sinister Strike's crit
/// range scales by that much a rank.
#[test]
fn lethality_strengthens_sinister_strike_crits_a_rank() {
    // At level 30 Sinister Strike is rank 5 (1760).
    let run = |rank: u32| {
        fight(
            &assassination(&format!("01510321{rank}--"), &[cast(1760)], 200),
            &[],
        )
    };
    let untalented = run(0);
    for rank in 1..=2 {
        let result = run(rank);
        for end in ["min", "max"] {
            let ratio = number(&hit_action(&result, 1760)["critRange"][end])
                / number(&hit_action(&untalented, 1760)["critRange"][end]);
            assert_near(ratio, 1.0 + 0.05 * f64::from(rank), 0.01, "lethality");
        }
    }
}

/// Cold Blood is the talent spell: without the point it never casts, with it the next
/// Sinister Strike always crits.
#[test]
fn cold_blood_casts_only_with_the_talent_and_guarantees_a_crit() {
    let rotation = [
        cast(COLD_BLOOD),
        cast_if(
            SINISTER_STRIKE,
            json!({"cmp": {
                "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "3s"}}
            }}),
        ),
    ];
    let without = fight(&assassination("0151032120--", &rotation, 50), &[]);
    assert_eq!(number(&action(&without, COLD_BLOOD)["casts"]), 0.0);

    let with = fight(&assassination("01510321201--", &rotation, 50), &[]);
    assert!(number(&action(&with, COLD_BLOOD)["casts"]) > 0.0);
    // At level 30 Sinister Strike is rank 5 (1760). One Sinister Strike a fight is
    // guaranteed, so crits land far oftener than the untalented share.
    let share = |result: &Value| {
        let strikes = hit_action(result, 1760);
        number(&strikes["crits"]) / landed(strikes)
    };
    assert!(share(&with) > 0.2, "{}", share(&with));
    assert!(share(&without) < 0.1, "{}", share(&without));
}

/// "Causes your Shank ability to increase your Poison damage by 30% and your chance to
/// apply Poisons by 20% for 6 sec": with the point, Shank puts the Venom aura up. With
/// poisons named below, the same point also raises fight damage.
#[test]
fn venom_puts_its_aura_up_after_shank_only_with_the_talent() {
    let procs = |talents: &str| {
        let result = fight(&assassination(talents, &[cast(SHANK_RANK_ONE)], 20), &[]);
        player(&result)["auras"]
            .as_array()
            .unwrap()
            .iter()
            .find(|aura| aura["id"]["spellId"] == VENOM_AURA)
            .map_or(0.0, |aura| number(&aura["procsAvg"]))
    };
    assert_eq!(procs("0151032120140--"), 0.0);
    assert!(procs("01510321201401--") > 0.0);
}

/// The whole level 30 Assassination build runs, and a Combat talent the build never
/// takes is still refused by name beside it.
#[test]
fn whole_assassination_build_runs_and_combat_is_still_refused() {
    let result = simulate(
        assassination(ASSASSINATION_30, &[cast(SINISTER_STRIKE)], 20)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(result.dps.is_some_and(|dps| dps > 0.0));

    // The same build at level 46, plus a Combat build that reaches Improved Kick
    // (position 10), a talent no slice has accepted.
    let mut request = assassination("01510321201401-32033300101-", &[cast(SINISTER_STRIKE)], 1);
    request["level"] = json!(46);
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert!(error.message.contains("Improved Kick"), "{}", error.message);
}
/// Ghostly Strike, the Subtlety strike.
const GHOSTLY_STRIKE: u32 = 14278;
/// Premeditation, which adds two Combo Points from Stealth.
const PREMEDITATION: u32 = 14183;
/// Preparation, which finishes the other Rogue cooldowns.
const PREPARATION: u32 = 14185;
/// Hemorrhage, the Subtlety builder.
const HEMORRHAGE: u32 = 16511;
/// Death Mark, the Subtlety finisher (1325758).
const DEATH_MARK: u32 = 1325758;
/// Ambush as a level 30 Rogue knows it (8724).
const AMBUSH: u32 = 8724;
/// Backstab as a level 40 Rogue knows it (8721).
const BACKSTAB_40: u32 = 8721;

/// A Subtlety request at level 40, the level Death Mark is taught. Subtlety is the
/// third tree, so its builds start with two empty trees.
fn subtlety(talents: &str, rotation: &[Value], iterations: u32) -> Value {
    let mut request = request(talents, rotation, iterations);
    request["level"] = json!(40);
    request
}

/// Combo Points a fight gained under one spell, from the resource ledger.
fn combo_grants(result: &Value, spell: u32) -> f64 {
    player(result)["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["id"]["spellId"] == spell)
        .map_or(0.0, |resource| number(&resource["gain"]))
}

/// The level 40 Subtlety build that reaches Death Mark: Opportunity 5, Dirty Deeds 1,
/// Dirty Tricks 2, Improved Ambush 3, Initiative 3, Serrated Blades 3, Premeditation 1,
/// Elusiveness 2, Ghostly Strike 1, Quick Getaway 2, Preparation 1, Hemorrhage 1,
/// Boot Knife 5 and Death Mark 1 (31 points).
const SUBTLETY_40: &str = "--005103231321201151";

/// "Increases the damage dealt by your Backstab, Garrote, Ambush, and Mutilate abilities
/// by 4/8/12/16/20%": Backstab's hit range scales by that much a rank, from behind with
/// a dagger main hand.
#[test]
fn opportunity_strengthens_backstab_a_rank() {
    let run = |rank: u32| {
        let mut request = subtlety(&format!("--00{rank}"), &[cast(BACKSTAB_40)], 200);
        request["gear"] = json!([DAGGER, DAGGER]);
        request["behind_target"] = json!(true);
        fight(&request, &[])
    };
    let untalented = run(0);
    for rank in 1..=5 {
        let result = run(rank);
        for end in ["min", "max"] {
            let ratio = number(&hit_action(&result, BACKSTAB_40)["hitRange"][end])
                / number(&hit_action(&untalented, BACKSTAB_40)["hitRange"][end]);
            assert_near(ratio, 1.0 + 0.04 * f64::from(rank), 0.002, "opportunity");
        }
    }
}

/// Dirty Tricks (Sap and Blind cost) and Quick Getaway (Sap targets and movement after
/// a Sap) have no fight to show in a `forever-sim` request: neither spell is cast, and
/// the sim has no movement. Builds with either are byte-identical to the same build
/// without.
#[test]
fn dirty_tricks_and_quick_getaway_do_not_move_a_fight() {
    let rotation = [cast(SINISTER_STRIKE)];
    let bare = simulate(subtlety("-", &rotation, 20).to_string().as_bytes()).unwrap();
    for (talents, expected) in [
        ("--0050002", bare.dps),
        (
            "--0050032303002",
            simulate(
                subtlety("--0050032303", &rotation, 20)
                    .to_string()
                    .as_bytes(),
            )
            .unwrap()
            .dps,
        ),
    ] {
        let result = simulate(subtlety(talents, &rotation, 20).to_string().as_bytes()).unwrap();
        assert_eq!(result.dps, expected, "{talents}");
    }
}

/// "Reduces the Energy cost of your Cheap Shot and Garrote abilities by 10/20, and your
/// Garrote ability no longer requires you to be behind your target": a Garrote from
/// Stealth costs 50, less Poised's 10 and the talent's 10 a rank. Read at level 30,
/// where Garrote is rank 3 (8632).
#[test]
fn dirty_deeds_cheapens_garrote_a_rank() {
    for (rank, expected) in [(0, 40.0), (1, 30.0), (2, 20.0)] {
        let mut request = subtlety(&format!("--005{rank}"), &[cast(8632)], 20);
        request["level"] = json!(30);
        request["behind_target"] = json!(true);
        let stealth = json!({
            "action": {"castSpell": {"spellId": {"spellId": 1784}}},
            "doAtValue": {"const": {"val": "-1s"}}
        });
        let result = fight(&request, &[stealth]);
        assert_near(cost(&result, 8632), expected, 1e-9, "dirty deeds");
    }
}

/// "Increases the critical strike chance of your Ambush ability by 15/30/45%": Ambush
/// from Stealth crits that much oftener a rank. Read at level 30 (Ambush rank 2).
#[test]
fn improved_ambush_raises_ambush_crit_a_rank() {
    let share = |rank: u32| {
        let mut request = subtlety(&format!("--00500{rank}"), &[cast(AMBUSH)], 500);
        request["level"] = json!(30);
        request["gear"] = json!([DAGGER, DAGGER]);
        request["behind_target"] = json!(true);
        let stealth = json!({
            "action": {"castSpell": {"spellId": {"spellId": 1784}}},
            "doAtValue": {"const": {"val": "-1s"}}
        });
        let result = fight(&request, &[stealth]);
        let target = hit_action(&result, AMBUSH);
        number(&target["crits"]) / landed(target)
    };
    let untalented = share(0);
    for rank in 1..=3 {
        assert_near(
            share(rank) - untalented,
            0.15 * f64::from(rank),
            0.08,
            "improved ambush",
        );
    }
}

/// "Gives you a 33/67/100% chance to add an additional combo point to your target when
/// using your Ambush, Garrote, or Cheap Shot ability": beside a Garrote from Stealth,
/// Combo Points arrive past the one Garrote itself awards, at that rate a rank.
#[test]
fn initiative_adds_combo_points_to_garrote_a_rank() {
    for rank in 1..=3 {
        let mut request = subtlety(&format!("--0050032{rank}"), &[cast(8632)], 1000);
        request["level"] = json!(30);
        request["behind_target"] = json!(true);
        let stealth = json!({
            "action": {"castSpell": {"spellId": {"spellId": 1784}}},
            "doAtValue": {"const": {"val": "-1s"}}
        });
        let result = fight(&request, &[stealth]);
        // Every Combo Point in the ledger beside Garrote's own award is Initiative's.
        let granted: f64 = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|resource| {
                resource["type"] == "ResourceTypeComboPoints" && resource["id"]["spellId"] != 8632
            })
            .map(|resource| number(&resource["gain"]))
            .sum();
        // Garrote's own ledger counts its landed casts in its events.
        let landed = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["id"]["spellId"] == 8632)
            .map_or(0.0, |resource| number(&resource["events"]));
        assert_near(
            granted / landed,
            [0.0, 0.33, 0.67, 1.0][rank as usize],
            0.08,
            "initiative",
        );
    }
}

/// "Causes your attacks to ignore 3/6/9% of your target's Armor and increases the
/// damage dealt by your Rupture ability by 10/20/30%": Sinister Strike's hit range
/// rises against the armored target, and Rupture's tick (a bleed, which armor does
/// not reduce) scales by the damage bonus alone.
#[test]
fn serrated_blades_ignores_armor_and_strengthens_rupture_a_rank() {
    let condition: Value = serde_json::from_str(
        "{\"and\": {\"vals\": [{\"cmp\": {\"op\": \"OpGe\", \"lhs\": {\"currentComboPoints\": {}}, \"rhs\": {\"const\": {\"val\": \"5\"}}}}, {\"cmp\": {\"op\": \"OpLt\", \"lhs\": {\"currentTime\": {}}, \"rhs\": {\"const\": {\"val\": \"35s\"}}}}]}}",
    )
    .unwrap();
    // Read at level 30, where Sinister Strike is rank 5 (1760) and Rupture rank 2.
    let run = |rank: u32| {
        let mut request = subtlety(
            &format!("--005003230{rank}"),
            &[cast_if(RUPTURE, condition.clone()), cast(1760)],
            200,
        );
        request["level"] = json!(30);
        fight(&request, &[])
    };
    let ratio = |result: &Value, untalented: &Value, spell: u32| {
        number(&hit_action(result, spell)["hitRange"]["max"])
            / number(&hit_action(untalented, spell)["hitRange"]["max"])
    };
    // Rupture's ticks sit in the action tagged with the Combo Points it was cast at
    // (tag 5 here), as a tick range rather than a hit range.
    let tick = |result: &Value| {
        let action = player(result)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|action| action["id"]["spellId"] == RUPTURE && action["id"]["tag"] == 5)
            .unwrap()
            .clone();
        number(&action["targets"][0]["tickRange"]["max"])
    };
    let untalented = run(0);
    for rank in 1..=3 {
        let result = run(rank);
        let strike = ratio(&result, &untalented, 1760);
        assert!(
            strike > 1.003,
            "serrated blades armor rank {rank}: {strike}"
        );
        assert_near(
            tick(&result) / tick(&untalented),
            1.0 + 0.10 * f64::from(rank),
            0.01,
            "serrated blades rupture",
        );
    }
}

/// "Reduces the cooldown of your Vanish and Blind abilities by 45/90 sec": Vanish's
/// prepared cooldown falls a rank.
#[test]
fn elusiveness_shortens_vanishs_cooldown_a_rank() {
    for rank in 0..=2 {
        let prepared = super::warrior_tests::prepare_as(
            &subtlety(&format!("--0050032303{rank}"), &[cast(SINISTER_STRIKE)], 1),
            |_| {},
        );
        let vanish = prepared
            .player
            .spells
            .iter()
            .find(|spell| spell.class_spell.as_deref() == Some("vanish"))
            .unwrap();
        assert_eq!(
            vanish.cd.as_ref().unwrap().duration_ns,
            300_000_000_000 - i64::from(rank) * 45_000_000_000,
            "elusiveness rank {rank}"
        );
    }
}

/// Ghostly Strike is the talent spell: without the point it never casts, with it it
/// strikes.
#[test]
fn ghostly_strike_casts_only_with_the_talent() {
    let rotation = [cast(GHOSTLY_STRIKE), cast(SINISTER_STRIKE)];
    let without = fight(&subtlety("--0050032303", &rotation, 20), &[]);
    assert_eq!(number(&action(&without, GHOSTLY_STRIKE)["casts"]), 0.0);
    let with = fight(&subtlety("--005003230301", &rotation, 20), &[]);
    assert!(number(&action(&with, GHOSTLY_STRIKE)["casts"]) > 0.0);
}

/// "Adds 2 Combo Points to your target": Premeditation is the talent spell, and its
/// ledger beside a fight shows two Combo Points a cast.
#[test]
fn premeditation_casts_only_with_the_talent_and_adds_two_combo_points() {
    // Premeditation only casts from Stealth, and Stealth itself is a prepull action
    // (it does not cast in combat), so the fight starts stealthed.
    let rotation = [cast(PREMEDITATION), cast(SINISTER_STRIKE)];
    let stealth = json!({
        "action": {"castSpell": {"spellId": {"spellId": 1784}}},
        "doAtValue": {"const": {"val": "-1s"}}
    });
    let without = fight(&subtlety("--0050032", &rotation, 20), &[stealth.clone()]);
    assert_eq!(number(&action(&without, PREMEDITATION)["casts"]), 0.0);

    let with = fight(&subtlety("--005003201", &rotation, 20), &[stealth]);
    assert!(number(&action(&with, PREMEDITATION)["casts"]) > 0.0);
    assert_near(
        combo_grants(&with, PREMEDITATION) / number(&action(&with, PREMEDITATION)["casts"]),
        2.0,
        1e-9,
        "premeditation",
    );
}

/// Preparation finishes the other Rogue cooldowns: with it, Ghostly Strike (a 20
/// second cooldown) casts again sooner, so a minute holds more of them.
#[test]
fn preparation_resets_ghostly_strike() {
    let rotation = [
        cast(GHOSTLY_STRIKE),
        cast(PREPARATION),
        cast(SINISTER_STRIKE),
    ];
    let without = fight(&subtlety("--0050032313012", &rotation, 50), &[]);
    let with = fight(&subtlety("--005003231301201", &rotation, 50), &[]);
    let ghostly = |result: &Value| number(&action(result, GHOSTLY_STRIKE)["casts"]);
    assert!(
        ghostly(&with) > ghostly(&without),
        "{} against {}",
        ghostly(&with),
        ghostly(&without)
    );
}

/// Hemorrhage is the talent spell (it needs Serrated Blades at rank 3): without the
/// point it never casts, with it it strikes.
#[test]
fn hemorrhage_casts_only_with_the_talent() {
    let rotation = [cast(HEMORRHAGE), cast(SINISTER_STRIKE)];
    let without = fight(&subtlety("--0050032313012", &rotation, 20), &[]);
    assert_eq!(number(&action(&without, HEMORRHAGE)["casts"]), 0.0);
    let with = fight(&subtlety("--0050032313012001", &rotation, 20), &[]);
    assert!(number(&action(&with, HEMORRHAGE)["casts"]) > 0.0);
}

/// "Grants your Shank ability a 20% chance to add 2 Combo Points to the target and
/// cause your next Finishing Move to cost 10 less Energy", 20% a rank: Combo Points
/// arrive beside Shank at two points per proc, and at five ranks (every Shank) an
/// Eviscerate after Shank costs 25, not 35.
#[test]
fn boot_knife_feeds_combo_points_and_cheapens_the_finisher() {
    for rank in 1..=5 {
        let result = fight(
            &subtlety(
                &format!("--0051032313212011{rank}"),
                &[cast(SHANK_RANK_ONE)],
                50,
            ),
            &[],
        );
        // Every Combo Point in the ledger is Boot Knife's (Shank awards none itself).
        let granted: f64 = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|resource| resource["type"] == "ResourceTypeComboPoints")
            .map(|resource| number(&resource["gain"]))
            .sum();
        assert_near(
            granted / number(&hit_action(&result, SHANK)["casts"]),
            0.4 * f64::from(rank),
            0.15,
            "boot knife combo points",
        );
    }

    let rotation = [
        cast(SHANK_RANK_ONE),
        cast_if(
            EVISCERATE,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "4"}}
            }}),
        ),
        cast(SINISTER_STRIKE),
    ];
    for (rank, expected) in [(0, 35.0), (5, 25.0)] {
        // Read at level 42, where Eviscerate is rank 6 (8624).
        let mut request = subtlety(&format!("--0051032313212011{rank}"), &rotation, 100);
        request["level"] = json!(42);
        let result = fight(&request, &[]);
        assert_near(cost(&result, 8624), expected, 2.0, "boot knife finisher");
    }
}

/// Death Mark is the talent spell (it needs Preparation): without the point it never
/// casts, with it the stored damage comes back and the fight's damage rises.
#[test]
fn death_mark_casts_only_with_the_talent_and_stores_damage() {
    let rotation = [
        cast_if(
            DEATH_MARK,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "5"}}
            }}),
        ),
        cast(SINISTER_STRIKE),
    ];
    let casts_of = |result: &Response| {
        result
            .casts
            .iter()
            .filter(|cast| cast.spell_id == DEATH_MARK)
            .map(|cast| cast.casts)
            .sum::<u64>()
    };
    let without = simulate(
        subtlety("--00510323132120115", &rotation, 50)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(casts_of(&without), 0);

    let with = simulate(subtlety(SUBTLETY_40, &rotation, 50).to_string().as_bytes()).unwrap();
    assert!(casts_of(&with) > 0);
    assert!(
        with.dps.unwrap() > without.dps.unwrap(),
        "{} against {}",
        with.dps.unwrap(),
        without.dps.unwrap()
    );
}

/// The whole level 40 Subtlety build runs, and a talent this build never takes
/// (Heightened Senses, which the engine models nothing for) is still refused by name.
#[test]
fn whole_subtlety_build_runs_and_heightened_senses_is_still_refused() {
    let result = simulate(
        subtlety(SUBTLETY_40, &[cast(SINISTER_STRIKE)], 20)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(result.dps.is_some_and(|dps| dps > 0.0));

    let mut request = subtlety("--005103231321211151", &[cast(SINISTER_STRIKE)], 1);
    request["level"] = json!(41);
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert!(
        error.message.contains("Heightened Senses"),
        "{}",
        error.message
    );
}

/// Mutilate, the Assassination finisher-builder (1241584 at level 60).
const MUTILATE: u32 = 1241584;
/// Eviscerate as a level 60 Rogue knows it (11300).
const EVISCERATE_60: u32 = 11300;
/// Expose Armor as a level 60 Rogue knows it (11198).
const EXPOSE_ARMOR: u32 = 11198;
/// Kidney Shot as a level 60 Rogue knows it (8643).
const KIDNEY_SHOT: u32 = 8643;
/// Sinister Strike as a level 60 Rogue knows it (11294). At 60 only the known rank
/// resolves in a rotation; a lower rank's id casts nothing.
const SINISTER_STRIKE_60: u32 = 11294;

/// The level 60 Mutilate build ForeverDB compares (31 Assassination, 19 Combat,
/// 1 Subtlety), with the digit at one Assassination position replaced.
fn mutilate_build(position: usize, rank: char) -> String {
    let mut talents: Vec<char> = "00530311231251031-32030302020103-001".chars().collect();
    talents[position] = rank;
    talents.into_iter().collect()
}

/// Mutilate is the talent spell: without the point it never casts, with it it strikes
/// with both daggers.
#[test]
fn mutilate_casts_only_with_the_talent() {
    let rotation = [cast(MUTILATE), cast(SINISTER_STRIKE_60)];
    let casts_of = |talents: &str| {
        let mut request = past(60, talents, &rotation, 20);
        request["gear"] = json!([DAGGER, DAGGER]);
        simulate(request.to_string().as_bytes())
            .unwrap()
            .casts
            .iter()
            .filter(|cast| cast.spell_id == MUTILATE)
            .map(|cast| cast.casts)
            .sum::<u64>()
    };
    assert_eq!(casts_of(&mutilate_build(16, '0')), 0);
    assert!(casts_of(&mutilate_build(16, '1')) > 0);
}

/// "Your critical strikes from abilities that add Combo Points have a 33/66/100%
/// chance to add an additional Combo Point": the grants land under spell 14195 beside
/// Sinister Strike crits at that rate a rank.
#[test]
fn seal_fate_adds_combo_points_to_builder_crits_a_rank() {
    for rank in 1..=3 {
        // Lowering Seal Fate would drop Mutilate's tier gate, so Improved Poisons
        // takes the points back (the compared build spends them there anyway).
        let talents = format!(
            "00530311231{}510{}1-32030302020103-001",
            2 + (3 - rank),
            rank
        );
        let request = past(60, &talents, &[cast(SINISTER_STRIKE_60)], 500);
        let result = fight(&request, &[]);
        assert_near(
            combo_grants(&result, 14195)
                / number(&hit_action(&result, SINISTER_STRIKE_60)["crits"]),
            [0.0, 0.33, 0.67, 1.0][rank as usize],
            0.08,
            "seal fate",
        );
    }
}

/// "Your finishing moves have a 4/8/12/16/20% chance per Combo Point to restore 25
/// "Your finishing moves have a 4/8/12/16/20% chance per Combo Point to restore 25
/// Energy": the refunds land under spell 14179 beside five-Combo-Point Eviscerates, and
/// Energy per Eviscerate attempt scales with the rank (five times rank 1 at rank 5),
/// since the chance a rank is the only thing that changes between the builds.
#[test]
fn relentless_strikes_restores_energy_to_finishers_a_rank() {
    let rotation = [
        cast_if(
            EVISCERATE_60,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "5"}}
            }}),
        ),
        cast(SINISTER_STRIKE_60),
    ];
    let rate = |rank: u32| {
        // Lowering Relentless Strikes would drop Seal Fate's tier gate, so Improved
        // Poisons and Vile Poisons take the points back.
        let moved: u32 = 5 - rank;
        let talents = format!(
            "005303112{}1{}{}1031-32030302020103-001",
            3 + moved.saturating_sub(3),
            2 + moved.min(3),
            rank
        );
        let request = past(60, &talents, &rotation, 500);
        let response = simulate(request.to_string().as_bytes()).unwrap();
        let eviscerates: u64 = response
            .casts
            .iter()
            .filter(|cast| cast.spell_id == EVISCERATE_60)
            .map(|cast| cast.casts)
            .sum();
        let result = fight(&request, &[]);
        let restored = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["id"]["spellId"] == 14179)
            .map_or(0.0, |resource| number(&resource["gain"]));
        restored / eviscerates as f64
    };
    let rank_one = rate(1);
    assert!(rank_one > 0.0, "relentless strikes rank 1 restored nothing");
    for rank in 2..=5 {
        assert_near(
            rate(rank) / rank_one,
            f64::from(rank),
            0.2 * f64::from(rank),
            "relentless strikes",
        );
    }
}

/// "Reduces the Energy cost of your Expose Armor ability by 5/10, and refunds 1/2
/// Combo Point": an Expose Armor costs that much less a rank and gives that many
/// Combo Points back.
#[test]
fn improved_expose_armor_cheapens_expose_armor_and_refunds_combo_points() {
    // The refund hands Combo Points back on a full (five point) spend, so Expose Armor
    // waits for five.
    let rotation = [
        cast_if(
            EXPOSE_ARMOR,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "5"}}
            }}),
        ),
        cast(SINISTER_STRIKE_60),
    ];
    let run = |rank: u32| fight(&past(60, &format!("0053{rank}"), &rotation, 50), &[]);
    let base = cost(&run(0), EXPOSE_ARMOR);
    for rank in 1..=2 {
        let result = run(rank);
        assert_near(
            cost(&result, EXPOSE_ARMOR),
            base - 5.0 * f64::from(rank),
            1e-9,
            "improved expose armor cost",
        );
        // The refund hands Combo Points back under spell 14169 on a five point spend;
        // Expose Armor's own ledger counts its landed casts in its events.
        let ledger = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| {
                resource["type"] == "ResourceTypeComboPoints"
                    && resource["id"]["spellId"] == EXPOSE_ARMOR
            })
            .unwrap()
            .clone();
        assert_near(
            combo_grants(&result, 14169) / number(&ledger["events"]),
            f64::from(rank),
            1e-9,
            "improved expose armor refund",
        );
    }
}

/// "Enemies Stunned by your Kidney Shot ability take 5/10% increased damage": a build
/// whose rotation stuns with Kidney Shot out-damages the same build without the two
/// points.
#[test]
fn improved_kidney_shot_strengthens_damage_into_the_stun() {
    let rotation = [
        cast_if(
            KIDNEY_SHOT,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "5"}}
            }}),
        ),
        cast(SINISTER_STRIKE_60),
    ];
    // Both builds are the compared Assassination build without Seal Fate or Mutilate
    // (this rotation builds with Sinister Strike), differing only in the Kidney Shot
    // points.
    let dps = |talents: &str| {
        let mut request = past(60, talents, &rotation, 1000);
        request["gear"] = json!([DAGGER, DAGGER]);
        simulate(request.to_string().as_bytes())
            .unwrap()
            .dps
            .unwrap()
    };
    let without = dps("005303112312510-32030302020103-001");
    let with = dps("005303112312512-32030302020103-001");
    assert!(with > without, "{with} against {without}");
}

/// Talents a `forever-sim` fight at level 60 cannot show without poisons: Improved Gouge
/// lengthens Gouge, which the sim cannot cast; Endurance shortens Sprint's and Evasion's
/// cooldowns, and neither spell exists in the sim; Vile Poisons only moves Poisons when
/// named; Improved Sprint only removes movement effects on Sprint; Camouflage only moves
/// Stealth's speed and cooldown; Master of Deception only moves stealth detection. With no
/// poison named, builds with any of them are byte-identical to the same build without.
#[test]
fn level_sixty_talents_a_fight_cannot_show_do_not_move_it() {
    let rotation = [cast(SINISTER_STRIKE_60)];
    for (talents, bare) in [
        ("3--", "-"),
        ("-32032002", "-32032"),
        ("0053032123", "005303212"),
        ("-3200002", "-32000"),
        ("--00503", "--005"),
        ("--03", "--"),
    ] {
        let with = simulate(past(60, talents, &rotation, 20).to_string().as_bytes()).unwrap();
        let without = simulate(past(60, bare, &rotation, 20).to_string().as_bytes()).unwrap();
        assert_eq!(with.dps, without.dps, "{talents}");
    }
}

/// A named poison reaches the engine in `consumables.mhImbueId` and `ohImbueId`, and no
/// field leaves `consumables` absent.
#[test]
fn a_named_poison_reaches_the_engine_on_each_hand() {
    for (name, imbue_id) in [
        ("Instant Poison", 26891),
        ("Instant", 26891),
        ("Deadly Poison", 27186),
        ("Wound Poison", 27188),
    ] {
        let mut req = past(32, "-", &[], 1);
        req["imbue_mh"] = json!(name);
        req["imbue_oh"] = json!(name);
        let typed: translate::Request = serde_json::from_value(req).unwrap();
        let (proto, _) = typed.to_protojson().unwrap();
        let consumables = &proto["raid"]["parties"][0]["players"][0]["consumables"];
        assert_eq!(consumables["mhImbueId"], json!(imbue_id), "{name}");
        assert_eq!(consumables["ohImbueId"], json!(imbue_id), "{name}");
    }
    let typed: translate::Request = serde_json::from_value(past(32, "-", &[], 1)).unwrap();
    let (proto, _) = typed.to_protojson().unwrap();
    assert!(proto["raid"]["parties"][0]["players"][0]
        .get("consumables")
        .is_none());
}

/// A level 25 Combat build with Instant Poison on both weapons does more damage than without
/// (hitting with rank 1, 8680), a level 30 build runs with Deadly Poison in the off hand
/// (rank 1, 2818), and a level 32 build runs with Wound Poison (rank 1, 13218).
#[test]
fn instant_deadly_and_wound_poisons_run_at_their_learned_levels() {
    let has_metric = |result: &Value, spell: u32, metric: &str| {
        player(result)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|action| action["id"]["spellId"] == spell)
            .flat_map(|action| action["targets"].as_array().unwrap())
            .any(|target| number(&target[metric]) > 0.0)
    };
    let sim_dps = |req: &Value| simulate(req.to_string().as_bytes()).unwrap().dps.unwrap();

    let base_25 = json!({
        "class": "rogue", "spec": "combat", "level": 25, "gear": [SWORD, DAGGER],
        "talents_string": "-3203320012", "fight_length": 60,
        "rotation": "levelling", "iterations": 200
    });
    let mut poisoned_25 = base_25.clone();
    poisoned_25["imbue_mh"] = json!("Instant Poison");
    poisoned_25["imbue_oh"] = json!("Instant Poison");
    assert!(sim_dps(&poisoned_25) > sim_dps(&base_25));
    let instant_fight = fight(&poisoned_25, &[]);
    for rank in [8680, 8685, 8689, 11335, 11336, 11337] {
        assert_eq!(has_metric(&instant_fight, rank, "hits"), rank == 8680);
    }

    let base_30 = assassination(ASSASSINATION_30, &[cast(1760)], 200);
    let mut deadly_30 = base_30.clone();
    deadly_30["imbue_oh"] = json!("Deadly Poison");
    assert!(sim_dps(&deadly_30) > sim_dps(&base_30));
    let deadly_fight = fight(&deadly_30, &[]);
    for rank in [2818, 2819, 11353, 11354] {
        assert_eq!(has_metric(&deadly_fight, rank, "ticks"), rank == 2818);
    }

    let mut wound_32 = past(32, "-", &[], 100);
    wound_32["imbue_oh"] = json!("Wound Poison");
    assert!(has_metric(&fight(&wound_32, &[]), 13218, "hits"));
}

/// Damage rises with each rank of Vile Poisons (4/8/12/16/20%) and each rank of Improved
/// Poisons (+2/4/6/8/10% proc chance), and Venom raises poisoned Shank damage.
#[test]
fn vile_poisons_improved_poisons_and_venom_raise_damage_with_poisons() {
    let dps = |talents: &str, rotation: &[Value]| {
        let mut req = assassination(talents, rotation, 400);
        req["imbue_mh"] = json!("Instant Poison");
        req["imbue_oh"] = json!("Deadly Poison");
        simulate(req.to_string().as_bytes()).unwrap().dps.unwrap()
    };
    let mut last_vile = dps("0151032120--", &[]);
    let mut last_improved = dps("015103212000--", &[]);
    for rank in 1..=5 {
        let vile = dps(&format!("015103212{rank}--"), &[]);
        assert!(
            vile > last_vile,
            "Vile Poisons {rank}: {vile} <= {last_vile}"
        );
        last_vile = vile;
        let improved = dps(&format!("01510321200{rank}--"), &[]);
        assert!(
            improved > last_improved,
            "Improved Poisons {rank}: {improved} <= {last_improved}"
        );
        last_improved = improved;
    }
    assert!(
        dps("01510321201401--", &[cast(SHANK_RANK_ONE)])
            > dps("01510321201400--", &[cast(SHANK_RANK_ONE)])
    );
}

/// A captured addon spellbook never lists poison hit spells; a Rogue request with that
/// spellbook and a main-hand poison still runs and matches the same request without the
/// spellbook.
#[test]
fn a_captured_spellbook_still_runs_with_a_rogue_poison() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../fixtures/levels/combat-rogue-L38-shank-rank-1.request.json"
    ))
    .unwrap();
    let book = fixture["raid"]["parties"][0]["players"][0]["knownSpells"].clone();
    let dps = |poison: Option<&str>, spells: Option<&Value>| {
        let mut req = past(38, "-", &[], 200);
        if let Some(poison) = poison {
            req["imbue_mh"] = json!(poison);
        }
        if let Some(spells) = spells {
            req["known_spells"] = spells.clone();
        }
        simulate(req.to_string().as_bytes()).unwrap().dps.unwrap()
    };
    let bare = dps(None, Some(&book));
    let without_book = dps(Some("Instant Poison"), None);
    let with_book = dps(Some("Instant Poison"), Some(&book));
    assert!(with_book > bare, "{with_book} over {bare}");
    assert_eq!(with_book, without_book);
}
