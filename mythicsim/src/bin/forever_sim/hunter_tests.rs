use super::warrior_tests::{assert_near, cast, cast_if, player, prepare_as};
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

fn move_to_shot_range() -> Value {
    json!({"action": {"move": {"rangeFromTarget": {"const": {"val": "12"}}}}})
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

fn auto_shot(prepared: &PreparedV2) -> &Spell {
    prepared
        .player
        .spells
        .iter()
        .find(|spell| {
            spell
                .action_id
                .as_ref()
                .is_some_and(|id| id.other_id == "OtherActionShoot")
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
fn trueshot_aura_adds_the_ranked_ranged_attack_power() {
    for (level, bonus) in [(25, 15.0), (32, 30.0), (40, 45.0), (50, 65.0), (60, 90.0)] {
        let prepare = |rank| {
            let mut request = hunter(&format!("-055050000{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {})
        };
        let (base, trained) = (prepare(0), prepare(1));
        assert_near(
            trained.player.stats["RangedAttackPower"] - base.player.stats["RangedAttackPower"],
            bonus,
            1e-9,
            &format!("level {level}"),
        );
        assert_eq!(
            trained.player.stats["AttackPower"],
            base.player.stats["AttackPower"]
        );
    }
}

#[test]
fn mortal_shots_increases_ranged_crit_damage_per_rank() {
    for level in [42, 60] {
        let prepare = |rank| {
            let mut request = hunter(&format!("-3550552000{rank}"), None);
            request["level"] = json!(level);
            request["gear"] = json!([25, 2504]);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=5 {
            let trained = prepare(rank);
            for (before, after) in [
                (auto_shot(&base), auto_shot(&trained)),
                (spell(&base, 2643), spell(&trained, 2643)),
            ] {
                assert_near(
                    after.crit_multiplier_additive - before.crit_multiplier_additive,
                    0.06 * f64::from(rank),
                    1e-9,
                    &format!("level {level}, {:?}", after.action_id),
                );
            }
            assert_eq!(
                trained.player.stats["PhysicalCritPercent"],
                base.player.stats["PhysicalCritPercent"]
            );
        }
    }
}

#[test]
fn rapid_recuperation_grants_casting_regen_after_serpent_sting() {
    for (level, sting) in [(42, 13553), (60, 13555)] {
        for rank in 0..=2 {
            let mut request = hunter(&format!("-35505520000{rank}"), None);
            request["level"] = json!(level);
            request["gear"] = json!([25, 2504]);
            request["rotation"] = json!([move_to_shot_range(), cast(sting)]);
            let prepared = prepare_as(&request, |_| {});
            let regen = prepared.effects.iter().find_map(|effect| match effect {
                Effect::RapidRecuperation { regen, .. } => Some(*regen),
                _ => None,
            });
            assert_eq!(regen, (rank > 0).then_some(0.25 * f64::from(rank)));
            let aura = prepared
                .player
                .auras
                .iter()
                .find(|aura| aura.label == "Rapid Recuperation");
            assert_eq!(
                aura.map(|aura| aura.duration_ns),
                (rank > 0).then_some(15_000_000_000)
            );
            let logs = hunter_logs(prepared);
            let mut hits = event_times(&logs, &format!("{{SpellID: {sting}}} Hit for"));
            hits.extend(event_times(
                &logs,
                &format!("{{SpellID: {sting}}} Crit for"),
            ));
            hits.sort_by(f64::total_cmp);
            let gained = event_times(&logs, "Aura gained: {SpellID: 1242512}");
            assert!(!hits.is_empty(), "{logs}");
            if rank == 0 {
                assert!(gained.is_empty(), "{logs}");
            } else {
                assert_near(gained[0] - hits[0], 0.01, 1e-9, "Serpent Sting proc");
            }
        }
    }
}

#[test]
fn barrage_increases_aimed_multi_and_volley_damage_per_rank() {
    for (level, aimed, volley) in [(42, 20901, 1510), (60, 20904, 14295)] {
        let prepare = |rank| {
            let mut request = hunter(&format!("-355055200000{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=3 {
            let trained = prepare(rank);
            for id in [aimed, 2643, volley] {
                assert_near(
                    spell(&trained, id).damage_multiplier_additive
                        - spell(&base, id).damage_multiplier_additive,
                    0.05 * f64::from(rank),
                    1e-9,
                    &format!("level {level}, spell {id}"),
                );
            }
        }
    }
}

#[test]
fn ranged_weapon_specialization_increases_ranged_weapon_damage_per_rank() {
    for (level, aimed, sting) in [(45, 20902, 13553), (60, 20904, 13555)] {
        let prepare = |rank| {
            let mut request = hunter(&format!("-35505520000000{rank}"), None);
            request["level"] = json!(level);
            request["gear"] = json!([25, 2504]);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=5 {
            let trained = prepare(rank);
            for (before, after) in [
                (auto_shot(&base), auto_shot(&trained)),
                (spell(&base, 2643), spell(&trained, 2643)),
                (spell(&base, aimed), spell(&trained, aimed)),
            ] {
                assert_near(
                    after.damage_multiplier / before.damage_multiplier,
                    1.0 + 0.01 * f64::from(rank),
                    1e-9,
                    &format!("level {level}, {:?}", after.action_id),
                );
            }
            assert_eq!(
                spell(&trained, sting).damage_multiplier,
                spell(&base, sting).damage_multiplier
            );
        }
    }
}

#[test]
fn sniper_shot_uses_the_level_appropriate_rank() {
    for (level, id, damage) in [
        (40, 1310687, 320.0),
        (48, 1310785, 450.0),
        (60, 1310786, 590.0),
    ] {
        let mut request = hunter("-2550552001500001", None);
        request["level"] = json!(level);
        request["gear"] = json!([25, 2504]);
        let untrained = hunter("-255055200150000", None);
        assert!(!prepare_as(&untrained, |_| {})
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::SniperShot { .. })));
        request["rotation"] = json!([move_to_shot_range(), cast(id as u32)]);
        let prepared = prepare_as(&request, |_| {});
        assert!(prepared.effects.iter().any(|effect| matches!(effect, Effect::SniperShot { spell_id, flat_bonus } if (*spell_id, *flat_bonus) == (id, damage))));
        let sniper = spell(&prepared, id);
        assert_eq!(sniper.default_cast.cast_time_ns, 4_000_000_000);
        assert_eq!(sniper.cd.as_ref().unwrap().duration_ns, 15_000_000_000);
        assert_eq!(sniper.cost.as_ref().unwrap().base_cost, 365);
        assert_eq!((sniper.min_range, sniper.max_range), (10.5, 49.0));
        let result = simulate(request.to_string().as_bytes()).unwrap();
        assert!(result.dps.unwrap() > 0.0);
        assert!(result.casts.iter().any(|cast| cast.spell_id == id as u32));
    }
}

#[test]
fn efficiency_reduces_scatter_shot_mana_cost_by_three_percent_per_rank() {
    let cost_modifier = |rank| {
        let mut request = hunter(&format!("-0550{rank}505000001"), None);
        request["gear"] = json!([25, 2504]);
        let prepared = prepare_as(&request, |_| {});
        spell(&prepared, 19503)
            .cost
            .as_ref()
            .unwrap()
            .additive_percent_modifier
    };
    assert_eq!(cost_modifier(0), 1.0);
    for rank in 1..=5 {
        assert_near(
            cost_modifier(rank),
            1.0 - 0.03 * f64::from(rank),
            1e-9,
            "Scatter Shot",
        );
    }
}

#[test]
fn scatter_shot_is_a_short_ranged_weapon_attack_only_when_trained() {
    for level in [30, 60] {
        let request = |rank| {
            let mut request = hunter(&format!("-0550550000000{rank}"), None);
            request["level"] = json!(level);
            request["gear"] = json!([25, 2504]);
            request["rotation"] = json!([move_to_shot_range(), cast(19503)]);
            request
        };
        let prepared = prepare_as(&request(1), |_| {});
        let scatter = spell(&prepared, 19503);
        assert_eq!((scatter.min_range, scatter.max_range), (0.0, 15.0));
        assert_eq!(scatter.cd.as_ref().unwrap().duration_ns, 30_000_000_000);
        assert_eq!(
            scatter.cost.as_ref().unwrap().base_cost,
            (8.0 * prepared.player.mana.base) as i32 / 100
        );
        assert!(prepared.effects.iter().any(|effect| matches!(
            effect, Effect::ScatterShot { spell_id: 19503, weapon_damage_fraction } if *weapon_damage_fraction == 0.5
        )));
        let result = simulate(request(1).to_string().as_bytes()).unwrap();
        assert!(result.dps.unwrap() > 0.0);
        assert!(result.casts.iter().any(|cast| cast.spell_id == 19503));
        let untrained = simulate(request(0).to_string().as_bytes()).unwrap();
        assert!(untrained.casts.iter().all(|cast| cast.spell_id != 19503));
    }
}

#[test]
fn scatter_shot_does_not_stop_later_auto_shots() {
    let mut request = hunter("-05500505000001", None);
    request["gear"] = json!([25, 2504]);
    request["rotation"] = json!([
        move_to_shot_range(),
        cast_if(
            19503,
            json!({"cmp": {
                "op": "OpGe", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "5s"}}
            }})
        )
    ]);
    let logs = hunter_logs(prepare_as(&request, |_| {}));
    let scatter = event_times(&logs, "Casting {SpellID: 19503}");
    assert_eq!(scatter.len(), 1, "{logs}");
    let autos = event_times(&logs, "Casting {OtherID: 4}");
    assert!(autos.iter().any(|&time| time < scatter[0]), "{logs}");
    assert!(autos.iter().any(|&time| time > scatter[0]), "{logs}");
}

#[test]
fn improved_tracking_adds_one_percent_hunter_damage_per_rank_to_trackable_targets() {
    for level in [25, 60] {
        for (mob_type, trackable) in [
            (None, true),
            (Some("MobTypeBeast"), true),
            (Some("MobTypeMechanical"), false),
        ] {
            let prepare = |rank| {
                let mut request = hunter(&format!("--{rank}"), None);
                request["level"] = json!(level);
                prepare_as(&request, |proto| {
                    if let Some(mob_type) = mob_type {
                        proto["encounter"]["targets"][0]["mobType"] = json!(mob_type);
                    }
                })
            };
            let base = prepare(0).player.attack_table.damage_dealt_multiplier;
            for rank in 1..=5 {
                let trained = prepare(rank).player.attack_table.damage_dealt_multiplier;
                let bonus = if trackable {
                    f64::from(rank) / 100.0
                } else {
                    0.0
                };
                assert_near(trained / base, 1.0 + bonus, 1e-9, "Improved Tracking");
            }
        }
    }
}

#[test]
fn improved_tracking_buffs_hunter_attacks_but_not_hawk_swings() {
    let damage = |rank, mechanical, owner_multiplier| {
        let mut request = hunter(&format!("55000005001--{rank}"), None);
        request["iterations"] = json!(1);
        request["seed"] = json!(42);
        request["rotation"] = json!([cast(1293527), cast(14266)]);
        let mut prepared = prepare_as(&request, |proto| {
            if mechanical {
                proto["encounter"]["targets"][0]["mobType"] = json!("MobTypeMechanical");
            }
        });
        prepared.player.attack_table.damage_dealt_multiplier *= owner_multiplier;
        let Gated::Simulated(report) = simulate_prepared_gated(&prepared).unwrap() else {
            panic!("the Hunter fight was refused");
        };
        let actions = player(&report.result)["actions"].as_array().unwrap();
        [14266, 1293527].map(|spell| {
            let damage: f64 = actions
                .iter()
                .filter(|action| action["id"]["spellId"] == spell && action["id"]["tag"] == 1)
                .filter_map(|action| action["targets"][0]["damage"].as_f64())
                .sum();
            assert!(damage > 0.0, "no landed attacks for {spell}");
            damage
        })
    };

    for mechanical in [false, true] {
        let [hunter, hawk] = damage(0, mechanical, 1.0);
        let [tracked_hunter, tracked_hawk] = damage(5, mechanical, 1.0);
        let hunter_bonus = if mechanical { 1.0 } else { 1.05 };
        assert_near(tracked_hunter / hunter, hunter_bonus, 1e-9, "Raptor Strike");
        assert_near(tracked_hawk / hawk, 1.0, 1e-9, "hawk swing");

        let [_, buffed_hawk] = damage(5, mechanical, 1.2);
        assert_near(buffed_hawk / hawk, 1.2, 1e-9, "hawk swing with owner bonus");
    }
}

#[test]
fn deflection_is_accepted_but_compact_hunters_cannot_receive_target_swings() {
    for level in [25, 60] {
        let run = |rank, swinging| {
            let mut request = hunter(&format!("--0{rank}"), None);
            request["level"] = json!(level);
            if swinging {
                request["target_swing"] = json!({"min_damage": 10, "max_damage": 10, "speed": 2});
            }
            simulate(request.to_string().as_bytes())
        };
        let base = serde_json::to_value(run(0, false).unwrap()).unwrap();
        for rank in 0..=5 {
            assert_eq!(
                serde_json::to_value(run(rank, false).unwrap()).unwrap(),
                base
            );
            let error = run(rank, true).err().unwrap();
            assert_eq!(error.code, "unrepresented");
            assert_eq!(
                error.message,
                "player aura \"Defensive State - Trigger\" reacts to the target's swings"
            );
        }
    }
}

#[test]
fn savage_strikes_adds_two_points_of_melee_ability_crit_per_rank() {
    for (level, raptor, mongoose) in [(25, 14262, 1495), (60, 14266, 14271)] {
        let prepare = |rank| {
            let mut request = hunter(&format!("--500{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=2 {
            let trained = prepare(rank);
            let raptor_hit = |prepared: &PreparedV2| {
                prepared
                    .player
                    .spells
                    .iter()
                    .find(|spell| {
                        spell
                            .action_id
                            .as_ref()
                            .is_some_and(|id| id.spell_id == raptor && id.tag == 1)
                    })
                    .unwrap()
                    .bonus_crit_percent
            };
            let bonus = 2.0 * f64::from(rank);
            assert_near(
                raptor_hit(&trained) - raptor_hit(&base),
                bonus,
                1e-9,
                "Raptor Strike",
            );
            assert_near(
                spell(&trained, mongoose).bonus_crit_percent
                    - spell(&base, mongoose).bonus_crit_percent,
                bonus,
                1e-9,
                "Mongoose Bite",
            );
            assert_eq!(
                auto_shot(&trained).bonus_crit_percent,
                auto_shot(&base).bonus_crit_percent
            );
            assert_eq!(
                trained.player.stats["PhysicalCritPercent"],
                base.player.stats["PhysicalCritPercent"]
            );
        }
    }
}

#[test]
fn survivalist_adds_two_percent_max_health_per_rank() {
    for level in [25, 60] {
        let health = |rank| {
            let mut request = hunter(&format!("--5000{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {}).player.stats["Health"]
        };
        let base = health(0);
        for rank in 1..=5 {
            assert_near(
                health(rank) / base,
                1.0 + 0.02 * f64::from(rank),
                1e-9,
                "Survivalist",
            );
        }
    }
}

#[test]
fn clever_traps_adds_fifteen_percent_damage_per_rank_to_damaging_traps() {
    for (level, immolation, explosive) in [(36, 14303, 13813), (60, 14305, 14317)] {
        let prepare = |rank| {
            let mut request = hunter(&format!("--550000{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=2 {
            let trained = prepare(rank);
            let multiplier = 1.0 + 0.15 * f64::from(rank);
            for id in [immolation, explosive] {
                let before = spell(&base, id);
                let after = spell(&trained, id);
                assert_near(
                    after.damage_multiplier / before.damage_multiplier,
                    multiplier,
                    1e-9,
                    "trap damage",
                );
                assert_eq!(
                    after.dot.as_ref().unwrap().base_tick_count,
                    before.dot.as_ref().unwrap().base_tick_count
                );
            }
            assert_eq!(
                auto_shot(&trained).damage_multiplier,
                auto_shot(&base).damage_multiplier
            );
        }
    }
}

#[test]
fn surefooted_adds_one_point_of_physical_and_spell_hit_per_rank() {
    for level in [25, 60] {
        let prepare = |rank| {
            let mut request = hunter(&format!("--5500000{rank}"), None);
            request["level"] = json!(level);
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=3 {
            let trained = prepare(rank);
            for stat in ["PhysicalHitPercent", "SpellHitPercent"] {
                assert_near(
                    trained.player.stats[stat] - base.player.stats[stat],
                    f64::from(rank),
                    1e-9,
                    stat,
                );
            }
        }
    }
}

#[test]
fn survival_utility_talents_are_accepted_without_changing_the_fight() {
    for (level, trap, wing_clip) in [(36, 14303, 2974), (60, 14305, 14268)] {
        for (prefix, max, spell_id) in [
            ("--55", 5, Some(trap)),
            ("--55000", 3, Some(wing_clip)),
            ("--55000000", 1, None),
        ] {
            let run = |rank| {
                let mut request = hunter(&format!("{prefix}{rank}"), None);
                request["level"] = json!(level);
                if let Some(id) = spell_id {
                    request["rotation"] = json!([cast(id)]);
                }
                let result = simulate(request.to_string().as_bytes()).unwrap();
                assert!(result.dps.unwrap() > 0.0, "L{level} {prefix}{rank}");
                serde_json::to_value(result).unwrap()
            };
            let base = run(0);
            for rank in 1..=max {
                assert_eq!(run(rank), base, "L{level} {prefix}{rank}");
            }
        }
    }
}

fn later_survival(level: u32, talents: &str) -> Value {
    let mut request = hunter(talents, None);
    request["level"] = json!(level);
    request["spec"] = json!("survival");
    request["gear"] = json!([25, 2092]);
    request
}

#[test]
fn compact_hunters_still_refuse_invalid_talents() {
    for (ranks, message) in [
        ("300", "Survival Tactics has 3 ranks, maximum is 2"),
        (
            "000010001",
            "Lacerating Strikes requires Expose Prey at rank 2",
        ),
    ] {
        let request = later_survival(60, &format!("--555253231{ranks}"));
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "talents");
        assert!(error.message.contains(message), "{}", error.message);
    }
}

#[test]
fn survival_tactics_and_discipline_change_only_traps() {
    for (level, traps, mongoose) in [
        (50, [14304, 14316, 1499], 14270),
        (60, [14305, 14317, 1499], 14271),
    ] {
        let prepare = |tactics, discipline| {
            let request = later_survival(level, &format!("--555253231{tactics}0000{discipline}"));
            prepare_as(&request, |_| {})
        };
        let base = prepare(0, 0);
        for rank in 1..=2 {
            let tactics = prepare(rank, 0);
            let discipline = prepare(0, rank);
            for id in traps {
                let before = spell(&base, id);
                assert_near(
                    spell(&tactics, id).bonus_hit_percent - before.bonus_hit_percent,
                    5.0 * f64::from(rank),
                    1e-9,
                    "trap hit",
                );
                assert_near(
                    spell(&discipline, id).cd_multiplier,
                    1.0 - 0.20 * f64::from(rank),
                    1e-9,
                    "trap cooldown",
                );
            }
            assert_eq!(
                spell(&tactics, mongoose).bonus_hit_percent,
                spell(&base, mongoose).bonus_hit_percent
            );
            assert_eq!(
                spell(&discipline, mongoose).cd_multiplier,
                spell(&base, mongoose).cd_multiplier
            );
        }
    }
}

#[test]
fn predators_edge_changes_melee_crit_damage_and_off_hand_damage_only() {
    for (level, mongoose, raptor, wing_clip) in
        [(55, 14270, 14265, 14267), (60, 14271, 14266, 14268)]
    {
        let prepare = |rank| {
            let request = later_survival(level, &format!("55000005001--5502502310{rank}00001"));
            prepare_as(&request, |_| {})
        };
        let base = prepare(0);
        for rank in 1..=5 {
            let trained = prepare(rank);
            for (before, after) in base.player.spells.iter().zip(&trained.player.spells) {
                assert_eq!(before.action_id, after.action_id);
                let share = 0.06 * f64::from(rank);
                let crit = match after.action_id.as_ref() {
                    Some(id) if id.spell_id == raptor && id.tag == 1 => {
                        share + share * (1.0 + share)
                    }
                    Some(id)
                        if [mongoose, 1317257, wing_clip, raptor].contains(&id.spell_id)
                            && id.tag == 0 =>
                    {
                        share
                    }
                    _ => 0.0,
                };
                let off_hand = after
                    .proc_mask
                    .iter()
                    .any(|mask| mask == "ProcMaskMeleeOHAuto");
                assert_near(
                    after.crit_multiplier_additive - before.crit_multiplier_additive,
                    crit,
                    1e-9,
                    &format!("crit damage {:?}", after.action_id),
                );
                assert_near(
                    after.damage_multiplier,
                    before.damage_multiplier
                        * if off_hand {
                            1.0 + 0.10 * f64::from(rank)
                        } else {
                            1.0
                        },
                    1e-9,
                    &format!("off hand {:?}", after.action_id),
                );
            }
            assert!(trained.player.spells.iter().any(|spell| spell
                .proc_mask
                .iter()
                .any(|mask| mask == "ProcMaskMeleeOHAuto")));
        }
    }
}

#[test]
fn resourcefulness_reduces_costs_and_procs_only_from_ability_crits() {
    for (level, trap, mongoose, arcane) in [(50, 14304, 14270, 14285), (60, 14305, 14271, 14287)] {
        let prepare = |rank| {
            let request = later_survival(level, &format!("55000005001--550250221000{rank}001"));
            prepare_as(&request, |_| {})
        };
        let modifier = |prepared: &PreparedV2, id| {
            spell(prepared, id)
                .cost
                .as_ref()
                .unwrap()
                .additive_percent_modifier
        };
        let base = prepare(0);
        for rank in 1..=2 {
            let trained = prepare(rank);
            for id in [trap, mongoose, 1317257] {
                assert_near(
                    modifier(&trained, id) - modifier(&base, id),
                    -0.30 * f64::from(rank),
                    1e-9,
                    "mana cost",
                );
            }
            assert_eq!(modifier(&trained, arcane), modifier(&base, arcane));
            let (aura, chance, regen, spells) = trained
                .effects
                .iter()
                .find_map(|effect| match effect {
                    Effect::Resourcefulness {
                        aura,
                        proc_chance,
                        regen,
                        spells,
                        ..
                    } => Some((aura, *proc_chance, *regen, spells)),
                    _ => None,
                })
                .unwrap();
            assert_eq!((chance, regen), (0.5 * f64::from(rank), 0.5));
            assert_eq!(
                trained
                    .player
                    .auras
                    .iter()
                    .find(|a| &a.label == aura)
                    .unwrap()
                    .duration_ns,
                30_000_000_000
            );
            let ids: Vec<_> = spells
                .iter()
                .map(|&slot| {
                    trained.player.spells[slot]
                        .action_id
                        .as_ref()
                        .unwrap()
                        .spell_id
                })
                .collect();
            for id in [mongoose, arcane, 1317257] {
                assert!(ids.contains(&id));
            }
            for id in [0, trap, 1293527] {
                assert!(!ids.contains(&id));
            }
        }
    }
}

#[test]
fn strider_kick_uses_a_normalized_main_hand_swing_and_shares_the_shot_timer() {
    const KICK: i32 = 1317257;
    for (level, aimed) in [(50, 20902), (60, 20904)] {
        let request = |rank| {
            let mut request = later_survival(level, &format!("--550250231000000{rank}"));
            request["rotation"] = json!([cast(KICK as u32)]);
            request["fight_length"] = json!(6);
            request
        };
        let untrained = simulate(request(0).to_string().as_bytes()).unwrap();
        assert!(untrained
            .casts
            .iter()
            .all(|cast| cast.spell_id != KICK as u32));
        let mut prepared = prepare_as(&request(1), |proto| {
            proto["encounter"]["targets"][0]["stats"][30] = json!(0);
        });
        let timer = spell(&prepared, KICK).cd.as_ref().unwrap();
        assert_eq!(timer.duration_ns, 8_000_000_000);
        for id in [aimed, 2643] {
            let shot_timer = spell(&prepared, id).cd.as_ref().unwrap();
            assert_eq!(shot_timer.timer, timer.timer);
            assert_eq!(shot_timer.duration_ns, 6_000_000_000);
        }
        let aura = prepared
            .player
            .auras
            .iter()
            .find(|a| a.label == "Strider Kick")
            .unwrap();
        assert_eq!(aura.duration_ns, 3_000_000_000);
        assert!(aura
            .exclusive_memberships
            .iter()
            .any(|effect| effect.category == "ActiveMovementSpeed" && effect.priority == 0.30));
        prepared
            .player
            .stats
            .insert("PhysicalCritPercent".into(), 0.0);
        prepared
            .player
            .stats
            .insert("PhysicalHitPercent".into(), 100.0);
        prepared.melee.in_front_of_target = false;
        prepared.melee.defender_dodge = 0.0;
        let weapon = &mut prepared.melee.main_hand;
        weapon.base_damage_min = 30.0;
        weapon.base_damage_max = 30.0;
        weapon.swing_speed = 3.0;
        weapon.normalized_swing_speed = 1.7;
        let expected = 30.0 + 1.7 * prepared.player.stats["AttackPower"] / 14.0;
        let logs = hunter_logs(prepared);
        let base = logs.lines().find_map(|line| {
            if !line.contains("{SpellID: 1317257} [DEBUG]") {
                return None;
            }
            let (_, damage) = line.split_once("BaseDamage:")?;
            damage.split_once(',')?.0.parse::<f64>().ok()
        });
        assert_near(
            base.unwrap_or_else(|| panic!("{logs}")),
            expected,
            0.051,
            "normalized kick damage",
        );
    }
}

#[test]
fn lightning_reflexes_adds_agility_attack_power_and_physical_crit() {
    for level in [50, 60] {
        let stats = |rank| {
            let request = later_survival(level, &format!("--5502502312212221{rank}"));
            prepare_as(&request, |_| {}).player.stats
        };
        let base = stats(0);
        for rank in 1..=5 {
            let trained = stats(rank);
            let factor = 1.0 + 0.03 * f64::from(rank);
            let agility_gain = trained["Agility"] - base["Agility"];
            assert_eq!(trained["Agility"], (base["Agility"] * factor).floor());
            assert_near(
                trained["AttackPower"] - base["AttackPower"],
                agility_gain,
                1e-9,
                "melee AP",
            );
            assert_near(
                trained["RangedAttackPower"] - base["RangedAttackPower"],
                agility_gain * 2.0,
                1e-9,
                "ranged AP",
            );
            assert!(trained["PhysicalCritPercent"] > base["PhysicalCritPercent"]);
            assert_eq!(trained["SpellCritPercent"], base["SpellCritPercent"]);
        }
    }
}

#[test]
fn hunters_mark_opens_mongoose_bite_and_only_a_landed_bite_bleeds() {
    for (level, mongoose, mark) in [(50, 14270, 14324), (60, 14271, 14325)] {
        let request = |expose, bleed, marked| {
            let mut request = later_survival(level, &format!("--5552532310000{expose}000{bleed}"));
            request["rotation"] = json!([cast(mongoose)]);
            request["fight_length"] = json!(120);
            if marked {
                request["debuffs"] = json!(["Hunter's Mark"]);
            }
            request
        };
        for rank in 1..=2 {
            let trained = prepare_as(&request(rank, 0, true), |_| {});
            assert!(trained.effects.iter().any(|effect| matches!(effect,
                Effect::ExposePrey { proc_chance, marked: true, .. } if *proc_chance == 0.05 * f64::from(rank))));
            assert!(trained
                .player
                .auras
                .iter()
                .any(|aura| aura.label == "Defensive State" && aura.duration_ns == 10_000_000_000));
        }
        for (expose, bleed, marked, bite_cast, bleed_cast) in [
            (2, 1, true, true, true),
            (2, 1, false, false, false),
            (2, 0, true, true, false),
            (0, 0, true, false, false),
        ] {
            let request = request(expose, bleed, marked);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            assert_eq!(
                result.casts.iter().any(|cast| cast.spell_id == mongoose),
                bite_cast
            );
            assert_eq!(
                result.casts.iter().any(|cast| cast.spell_id == 1310536),
                bleed_cast
            );
        }
        let prepared = prepare_as(&request(2, 1, true), |_| {});
        let dot = spell(&prepared, 1310536).dot.as_ref().unwrap();
        assert_eq!(
            (dot.base_tick_count, dot.base_tick_length_ns),
            (7, 3_000_000_000)
        );
        assert!(prepared.effects.iter().any(|effect| matches!(
            effect,
            Effect::MongooseBite {
                lacerating_share: Some(0.4),
                ..
            }
        )));
        assert!(prepared.target.auras.iter().any(|aura| {
            aura.active
                && aura.tag.as_deref() == Some("HuntersMark")
                && aura
                    .action_id
                    .as_ref()
                    .is_some_and(|id| id.spell_id == mark)
        }));
        let logs = hunter_logs(prepared);
        let windows = event_times(&logs, "Aura gained: {SpellID: 1310726}");
        let bites = event_times(&logs, &format!("Casting {{SpellID: {mongoose}}}"));
        let bleeds = event_times(&logs, "Casting {SpellID: 1310536}");
        assert!(
            matches!((windows.first(), bites.first(), bleeds.first()),
                (Some(window), Some(bite), Some(bleed)) if window <= bite && bite <= bleed),
            "{logs}"
        );
    }
}

#[test]
fn compact_debuffs_are_optional_but_unknown_names_are_refused() {
    let mut request = later_survival(60, "");
    let run = |request: &Value| simulate(request.to_string().as_bytes());
    let base = serde_json::to_value(run(&request).unwrap()).unwrap();
    request["debuffs"] = json!([]);
    assert_eq!(serde_json::to_value(run(&request).unwrap()).unwrap(), base);
    request["debuffs"] = json!(["Not a debuff"]);
    let error = run(&request).err().unwrap();
    assert_eq!(error.code, "debuffs");
    assert!(error.message.contains("Not a debuff"));
}

#[test]
fn counterattack_has_no_effect_without_incoming_swings() {
    for level in [50, 60] {
        let run = |rank| {
            let request = later_survival(level, &format!("--55525323100{rank}"));
            serde_json::to_value(simulate(request.to_string().as_bytes()).unwrap()).unwrap()
        };
        assert_eq!(run(1), run(0));
    }
}
