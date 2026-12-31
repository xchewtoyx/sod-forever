use super::warrior_tests::{assert_near, cast, cast_if, prepare_as};
use super::*;
use forever_engine::contracts::prepared_v2::{Effect, PreparedV2, Spell};
use serde_json::json;

fn hunter(talents: &str, pet: Option<&str>) -> Value {
    let mut request = json!({
        "class": "hunter", "race": "Orc", "level": 60, "spec": "beast mastery",
        "gear": [25], "talents_string": talents, "fight_length": 15, "iterations": 3
    });
    if let Some(pet) = pet {
        request["pet"] = json!(pet);
    }
    request
}

#[test]
fn compact_hunters_can_take_a_pet_but_have_none_by_default() {
    let prepare = |family| prepare_as(&hunter("", family), |_| {});
    assert!(prepare(None).pets.is_empty());
    for (option, name) in [("cat", "Cat"), ("Wind Serpent", "Wind Serpent")] {
        let pet = &prepare(Some(option)).pets[0];
        assert_eq!(pet.name, name);
        assert!(pet.focus.is_some());
    }

    let without = simulate(hunter("", None).to_string().as_bytes()).unwrap();
    let with = simulate(hunter("", Some("Cat")).to_string().as_bytes()).unwrap();
    assert!(with.dps.unwrap() > without.dps.unwrap());
}

#[test]
fn compact_pet_refuses_unknown_families_and_wrong_classes() {
    for (request, message) in [
        (hunter("", Some("Core Hound")), "unknown ClassHunter pet"),
        (hunter("", Some("")), "unknown ClassHunter pet"),
        (
            json!({"class": "warlock", "level": 60, "pet": "Cat"}),
            "unknown ClassWarlock pet",
        ),
    ] {
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "pet");
        assert!(error.message.contains(message), "{}", error.message);
    }
}

#[test]
fn deadly_aspects_adds_two_percent_proc_chance_per_rank_to_each_aspect() {
    for rank in 0..=5 {
        let prepared = prepare_as(&hunter(&rank.to_string(), None), |_| {});
        let mut aspects = 0;
        for effect in &prepared.effects {
            let (label, proc, chance, haste) = match effect {
                Effect::AspectOfTheHawk {
                    proc_aura,
                    proc_chance,
                    haste_multiplier,
                    ..
                } => ("Quick Shots", proc_aura, proc_chance, haste_multiplier),
                Effect::AspectOfTheBeast {
                    proc_aura,
                    proc_chance,
                    haste_multiplier,
                    ..
                } => ("Quick Strikes", proc_aura, proc_chance, haste_multiplier),
                _ => continue,
            };
            aspects += 1;
            assert_eq!(proc.as_deref(), (rank > 0).then_some(label));
            if rank == 0 {
                assert_eq!((*chance, *haste), (None, None));
            } else {
                assert_near(chance.unwrap(), 0.02 * f64::from(rank), 1e-9, label);
                assert_near(haste.unwrap(), 1.30, 1e-9, label);
                let aura = prepared
                    .player
                    .auras
                    .iter()
                    .find(|aura| aura.label == label)
                    .unwrap();
                assert_eq!(aura.duration_ns, 12_000_000_000, "{label}");
            }
        }
        assert_eq!(aspects, 2);
    }
}

#[test]
fn endurance_training_adds_three_percent_pet_health_per_rank() {
    let prepare = |rank| prepare_as(&hunter(&format!("0{rank}"), Some("Cat")), |_| {});
    let base = prepare(0);
    let base_health = base.pets[0].stats["Health"];
    assert!(base_health > 0.0);
    for rank in 1..=5 {
        let trained = prepare(rank);
        let health = trained.pets[0].stats["Health"];
        assert_near(
            health / base_health,
            1.0 + 0.03 * f64::from(rank),
            1e-9,
            "pet health",
        );
        assert_eq!(trained.player.stats["Health"], base.player.stats["Health"]);
    }
}

#[test]
fn focused_fire_adds_one_percent_damage_per_rank_to_both_hunter_and_pet() {
    for pet in [None, Some("Cat")] {
        let prepare = |rank| prepare_as(&hunter(&format!("05{rank}"), pet), |_| {});
        let base = prepare(0);
        for rank in 1..=2 {
            let trained = prepare(rank);
            let want = if pet.is_some() {
                1.0 + 0.01 * f64::from(rank)
            } else {
                1.0
            };
            assert_near(
                trained.player.pseudo_stats.damage_dealt_multiplier
                    / base.player.pseudo_stats.damage_dealt_multiplier,
                want,
                1e-9,
                "hunter damage",
            );
            if pet.is_some() {
                assert_near(
                    trained.pets[0].pseudo_stats.damage_dealt_multiplier
                        / base.pets[0].pseudo_stats.damage_dealt_multiplier,
                    want,
                    1e-9,
                    "pet damage",
                );
            }
        }
    }
}

#[test]
fn unleashed_fury_adds_three_percent_pet_damage_per_rank() {
    let prepare = |rank| prepare_as(&hunter(&format!("5500000{rank}"), Some("Cat")), |_| {});
    let base = prepare(0);
    for rank in 1..=5 {
        let trained = prepare(rank);
        assert_near(
            trained.pets[0].pseudo_stats.damage_dealt_multiplier
                / base.pets[0].pseudo_stats.damage_dealt_multiplier,
            1.0 + 0.03 * f64::from(rank),
            1e-9,
            "pet damage",
        );
        assert_eq!(
            trained.player.pseudo_stats.damage_dealt_multiplier,
            base.player.pseudo_stats.damage_dealt_multiplier,
        );
    }
}

#[test]
fn utility_talents_are_accepted_without_changing_the_fight() {
    let run = |talents: &str| {
        let request = hunter(talents, Some("Cat"));
        let result = simulate(request.to_string().as_bytes()).unwrap();
        serde_json::to_value(result).unwrap()
    };
    assert_eq!(run("0503211"), run("05"));
    for rank in 1..=2 {
        assert_eq!(run(&format!("55000015050{rank}")), run("5500001505"));
        assert_eq!(run(&format!("55000015{rank}")), run("55000015"));
    }
}

fn spell(prepared: &PreparedV2, id: i32) -> &Spell {
    prepared
        .player
        .spells
        .iter()
        .find(|spell| {
            spell
                .action_id
                .as_ref()
                .is_some_and(|action| action.spell_id == id && action.tag == 0)
        })
        .unwrap()
}

fn hunter_logs(mut prepared: PreparedV2) -> String {
    prepared.sim.iterations = 1;
    prepared.sim.debug_first_iteration = true;
    match simulate_prepared_gated(&prepared).unwrap() {
        Gated::Simulated(report) => report.result["logs"].as_str().unwrap().to_owned(),
        Gated::Refused(refusals) => panic!("{refusals:?}"),
    }
}

fn event_times(logs: &str, event: &str) -> Vec<f64> {
    logs.lines()
        .filter(|line| line.contains(event))
        .map(|line| line[1..].split_once(']').unwrap().0.parse().unwrap())
        .collect()
}

#[test]
fn ferocity_adds_two_points_of_pet_and_hawk_crit_per_rank() {
    let prepare = |rank| prepare_as(&hunter(&format!("550000150{rank}1"), Some("Cat")), |_| {});
    let base = prepare(0);
    for rank in 1..=5 {
        let trained = prepare(rank);
        let bonus = 2.0 * f64::from(rank);
        for stat in ["PhysicalCritPercent", "SpellCritPercent"] {
            assert_near(
                trained.pets[0].stats[stat] - base.pets[0].stats[stat],
                bonus,
                1e-9,
                stat,
            );
            assert_eq!(trained.player.stats.get(stat), base.player.stats.get(stat));
        }
        let Effect::SummonHawk { hawk_spells, .. } = trained
            .effects
            .iter()
            .find(|effect| matches!(effect, Effect::SummonHawk { .. }))
            .unwrap()
        else {
            unreachable!()
        };
        for &slot in hawk_spells {
            assert_near(
                trained.player.spells[slot].bonus_crit_percent
                    - base.player.spells[slot].bonus_crit_percent,
                bonus,
                1e-9,
                "hawk crit",
            );
        }
    }
}

#[test]
fn summon_hawk_uses_its_four_spell_ranks() {
    for (level, id, damage) in [
        (25, 1293241, 24.0),
        (36, 1293525, 35.0),
        (48, 1293526, 64.0),
        (60, 1293527, 81.0),
    ] {
        let mut request = hunter("55000005001", None);
        request["level"] = json!(level);
        let prepared = prepare_as(&request, |_| {});
        let Effect::SummonHawk {
            spell_id,
            base_damage,
            attack_power_share,
            hawk_spells,
            hawk_duration_ns,
            ..
        } = prepared
            .effects
            .iter()
            .find(|effect| matches!(effect, Effect::SummonHawk { .. }))
            .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(
            (*spell_id, *base_damage, *hawk_duration_ns),
            (id, damage, 18_000_000_000)
        );
        assert_near(*attack_power_share, 0.04, 1e-9, "hawk dive");
        assert_eq!(hawk_spells.len(), 2);
    }
}

#[test]
fn two_hawks_overlap_and_share_arcane_shots_six_second_cooldown() {
    let mut request = hunter("55000015001", None);
    request["fight_length"] = json!(22);
    request["rotation"] = json!([
        cast_if(
            1293527,
            json!({"cmp": {
                "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "7s"}}
            }})
        ),
        {"action": {"move": {"rangeFromTarget": {"const": {"val": "15"}}}}},
        cast(14287)
    ]);
    let prepared = prepare_as(&request, |_| {});
    let cd = spell(&prepared, 1293527).cd.as_ref().unwrap();
    assert_eq!(cd.duration_ns, 6_000_000_000);
    assert_eq!(Some(cd), spell(&prepared, 14287).cd.as_ref());
    let logs = hunter_logs(prepared);
    assert_eq!(
        event_times(&logs, "Casting {SpellID: 1293527}"),
        [0.0, 6.0],
        "{logs}"
    );
    assert_eq!(
        event_times(&logs, "Casting {SpellID: 14287}"),
        [12.0, 18.0],
        "{logs}"
    );
    let first = event_times(&logs, "{SpellID: 1293527, Tag: 1} tick");
    let second = event_times(&logs, "{SpellID: 1293527, Tag: 2} tick");
    assert!(
        first.iter().any(|time| 6.0 < *time && *time < 12.0),
        "{logs}"
    );
    assert!(
        second.iter().any(|time| 6.0 < *time && *time < 12.0),
        "{logs}"
    );
}

#[test]
fn bestial_discipline_improves_pet_focus_and_hunter_casting_regen() {
    let prepare = |rank| {
        prepare_as(
            &hunter(&format!("5500001505000{rank}"), Some("Cat")),
            |_| {},
        )
    };
    let base = prepare(0);
    for rank in 1..=2 {
        let trained = prepare(rank);
        let rank = f64::from(rank);
        assert_near(
            trained.pets[0].focus.as_ref().unwrap().regen_per_tick
                / base.pets[0].focus.as_ref().unwrap().regen_per_tick,
            1.0 + 0.1 * rank,
            1e-9,
            "pet focus regeneration",
        );
        assert_near(
            trained.player.mana.regen_per_second_casting
                - base.player.mana.regen_per_second_casting,
            0.25 * rank * base.player.mana.spirit_regen_per_second,
            1e-9,
            "casting mana regeneration",
        );
    }
}

#[test]
fn frenzy_has_a_twenty_percent_chance_per_rank_to_haste_the_pet() {
    for rank in 1..=5 {
        let prepared = prepare_as(
            &hunter(&format!("55000015050212{rank}"), Some("Cat")),
            |_| {},
        );
        assert!(prepared.effects.iter().any(|effect| matches!(effect,
            Effect::Frenzy { aura, proc_chance, speed_multiplier, .. }
            if *proc_chance == f64::from(rank) / 5.0 && *speed_multiplier == 1.3
                && prepared.pets[0].auras.iter().any(|a| a.label == *aura && a.duration_ns == 8_000_000_000)
        )));
    }
}

#[test]
fn intimidation_and_bestial_wrath_buff_only_the_pet() {
    let mut request = hunter("5500001505021251", Some("Cat"));
    request["fight_length"] = json!(23);
    request["rotation"] = json!([cast(19577), cast(19574)]);
    let prepared = prepare_as(&request, |_| {});
    for (id, label, duration, cooldown) in [
        (19577, "Intimidation", 15, 60),
        (19574, "Bestial Wrath", 18, 120),
    ] {
        assert_eq!(
            spell(&prepared, id).cd.as_ref().unwrap().duration_ns,
            cooldown * 1_000_000_000
        );
        assert!(prepared.pets[0]
            .auras
            .iter()
            .any(|a| a.label == label && a.duration_ns == duration * 1_000_000_000));
        assert!(prepared.player.auras.iter().all(|a| a.label != label));
    }
    assert!(prepared.effects.iter().any(|effect| matches!(
        effect,
        Effect::Intimidation {
            spell_id: 19577,
            crit_bonus: 100.0,
            ..
        }
    )));
    assert!(prepared.effects.iter().any(|effect| matches!(
        effect,
        Effect::BestialWrath {
            spell_id: 19574,
            damage_multiplier: 1.5,
            ..
        }
    )));
    let logs = hunter_logs(prepared);
    for (id, limit) in [(19577, 15.0), (19574, 23.0)] {
        let gained = event_times(&logs, &format!("Aura gained: {{SpellID: {id}}}"));
        let faded = event_times(&logs, &format!("Aura faded: {{SpellID: {id}}}"));
        assert_eq!((gained.len(), faded.len()), (1, 1), "{logs}");
        if id == 19574 {
            assert_eq!(faded[0] - gained[0], 18.0);
        } else {
            assert!(faded[0] - gained[0] < limit, "{logs}");
        }
    }
}

#[test]
fn hawk_eye_adds_two_yards_of_range_per_rank() {
    let prepare = |rank| prepare_as(&hunter(&format!("-{rank}"), None), |_| {});
    let base = prepare(0);
    for rank in 1..=3 {
        let trained = prepare(rank);
        let yards = 2.0 * f64::from(rank);
        assert_eq!(
            trained.melee.ranged.max_range,
            base.melee.ranged.max_range + yards
        );
        assert_eq!(
            spell(&trained, 14287).max_range,
            spell(&base, 14287).max_range + yards
        );
    }
}

#[test]
fn improved_concussive_shot_is_accepted_without_changing_the_fight() {
    let run = |rank| {
        let request = hunter(&format!("-0{rank}"), None);
        serde_json::to_value(simulate(request.to_string().as_bytes()).unwrap()).unwrap()
    };
    let base = run(0);
    for rank in 1..=5 {
        assert_eq!(run(rank), base);
    }
}

#[test]
fn lethal_attacks_adds_one_point_of_crit_per_rank() {
    for level in [25, 60] {
        let prepare = |rank| {
            let mut request = hunter(&format!("-00{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=5 {
            let trained = prepare(rank);
            for stat in ["PhysicalCritPercent", "SpellCritPercent"] {
                assert_near(
                    trained.player.stats[stat] - base.player.stats[stat],
                    f64::from(rank),
                    1e-9,
                    &format!("L{level} {stat} at rank {rank}"),
                );
            }
        }
    }
}

#[test]
fn improved_stings_increases_serpent_sting_damage_by_six_thirteen_twenty_percent() {
    let prepare = |rank| prepare_as(&hunter(&format!("-005{rank}"), None), |_| {});
    let multiplier = |prepared: &PreparedV2| {
        spell(prepared, 13555)
            .dot
            .as_ref()
            .unwrap()
            .periodic_damage_multiplier
    };
    let base = multiplier(&prepare(0));
    for (rank, factor) in [(1, 1.06), (2, 1.13), (3, 1.20)] {
        assert_near(
            multiplier(&prepare(rank)) / base,
            factor,
            1e-9,
            "Serpent Sting",
        );
    }
}

#[test]
fn efficiency_reduces_mana_cost_of_shots_stings_and_melee_by_three_percent_per_rank() {
    let prepare = |rank| prepare_as(&hunter(&format!("-0050{rank}"), None), |_| {});
    let modifier = |prepared: &PreparedV2, id| {
        spell(prepared, id)
            .cost
            .as_ref()
            .unwrap()
            .additive_percent_modifier
    };
    let base = prepare(0);
    for rank in 1..=5 {
        let trained = prepare(rank);
        for (id, label) in [
            (14287, "Arcane Shot"),
            (13555, "Serpent Sting"),
            (14266, "Raptor Strike"),
        ] {
            assert_near(
                modifier(&trained, id) - modifier(&base, id),
                -0.03 * f64::from(rank),
                1e-9,
                label,
            );
        }
        assert_eq!(
            modifier(&trained, 14322),
            modifier(&base, 14322),
            "Aspect of the Hawk"
        );
    }
}

#[test]
fn careful_aim_adds_twenty_percent_of_intellect_to_both_attack_powers_per_rank() {
    let prepare = |rank| prepare_as(&hunter(&format!("-00500{rank}"), None), |_| {});
    let base = prepare(0);
    for rank in 1..=5 {
        let trained = prepare(rank);
        let intellect = trained.player.stats["Intellect"];
        assert!(intellect > 0.0);
        for stat in ["AttackPower", "RangedAttackPower"] {
            assert_near(
                trained.player.stats[stat] - base.player.stats[stat],
                0.2 * f64::from(rank) * intellect,
                1e-9,
                stat,
            );
        }
    }
}

#[test]
fn rapid_killing_cuts_rapid_fire_cooldown_by_one_minute_per_rank() {
    for rank in 0..=2 {
        let prepared = prepare_as(&hunter(&format!("-005050{rank}"), None), |_| {});
        assert_eq!(
            spell(&prepared, 3045).cd.as_ref().unwrap().duration_ns,
            (300 - 60 * rank) * 1_000_000_000
        );
    }
}

#[test]
fn improved_arcane_shot_shortens_only_arcane_shots_shared_cooldown_per_rank() {
    for rank in 0..=5 {
        let prepared = prepare_as(&hunter(&format!("55000015001-0050500{rank}"), None), |_| {});
        let arcane = spell(&prepared, 14287).cd.as_ref().unwrap();
        let hawk = spell(&prepared, 1293527).cd.as_ref().unwrap();
        assert_eq!(arcane.timer, hawk.timer);
        assert_eq!(arcane.duration_ns, 6_000_000_000 - 300_000_000 * rank);
        assert_eq!(hawk.duration_ns, 6_000_000_000);
    }
}

#[test]
fn lone_wolf_adds_fifteen_percent_damage_only_without_an_active_pet() {
    for (pet, factor) in [(None, 1.15), (Some("Cat"), 1.0)] {
        let multiplier = |rank| {
            prepare_as(&hunter(&format!("-00505000{rank}"), pet), |_| {})
                .player
                .pseudo_stats
                .damage_dealt_multiplier
        };
        assert_near(multiplier(1) / multiplier(0), factor, 1e-9, "Lone Wolf");
    }
}

#[test]
fn compact_hunters_still_refuse_talents_outside_the_slice() {
    for (build, talent) in [
        ("5500000501-0550500001", "Trueshot Aura"),
        ("-05500500001", "Mortal Shots"),
        ("--1", "Improved Tracking"),
    ] {
        let error = simulate(hunter(build, Some("Cat")).to_string().as_bytes())
            .err()
            .unwrap();
        assert_eq!(error.code, "unsupported_talents");
        assert_eq!(error.message, format!("unsupported talents: {talent}"));
    }
}
