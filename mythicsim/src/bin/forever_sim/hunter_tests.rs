use super::warrior_tests::{assert_near, prepare_as};
use super::*;
use forever_engine::contracts::prepared_v2::Effect;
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
fn compact_hunter_pet_is_refused_at_level_nine_and_accepted_at_ten() {
    let mut request = hunter("", Some("Cat"));
    request["level"] = json!(9);
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "level");

    request["level"] = json!(10);
    let prepared = prepare_as(&request, |_| {});
    assert_eq!(prepared.pets[0].name, "Cat");
    assert!(simulate(request.to_string().as_bytes()).is_ok());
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
    let run = |talents| {
        let request = hunter(talents, Some("Cat"));
        let result = simulate(request.to_string().as_bytes()).unwrap();
        serde_json::to_value(result).unwrap()
    };
    assert_eq!(run("0503211"), run("05"));
}

#[test]
fn compact_hunters_still_refuse_talents_outside_the_slice() {
    for (build, talent) in [
        ("5500000501", "Ferocity"),
        ("-001", "Lethal Attacks"),
        ("--1", "Improved Tracking"),
    ] {
        let error = simulate(hunter(build, Some("Cat")).to_string().as_bytes())
            .err()
            .unwrap();
        assert_eq!(error.code, "unsupported_talents");
        assert_eq!(error.message, format!("unsupported talents: {talent}"));
    }
}
