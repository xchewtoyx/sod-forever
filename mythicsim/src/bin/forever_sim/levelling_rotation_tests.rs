use super::*;
use serde_json::json;

fn run(request: Value) -> Response {
    simulate(request.to_string().as_bytes()).unwrap_or_else(|error| panic!("{request}: {error:?}"))
}

fn spells(result: &Response) -> Vec<u32> {
    result.casts.iter().map(|cast| cast.spell_id).collect()
}

#[test]
fn levelling_rotations_at_level_20() {
    let mage = run(json!({
        "class": "mage", "spec": "frost", "level": 20, "talents_string": "--0533",
        "rotation": "levelling", "fight_length": 30, "execute_phase": true, "iterations": 1, "seed": 42
    }));
    assert_eq!(spells(&mage), [2137, 7322]);

    let pack = run(json!({
        "class": "mage", "spec": "frost", "level": 20, "talents_string": "--0533",
        "rotation": "levelling", "fight_length": 30, "execute_phase": true, "iterations": 1, "seed": 42,
        "targets": 2
    }));
    assert_eq!(spells(&pack), [122, 1449, 7322]);

    let warlock = run(json!({
        "class": "warlock", "spec": "affliction", "level": 20, "talents_string": "2502",
        "rotation": "levelling", "fight_length": 30, "iterations": 1, "seed": 42
    }));
    assert_eq!(spells(&warlock), [1014, 1094, 6222]);
}

#[test]
fn levelling_beast_mastery_at_level_30() {
    let gear = json!([
        252512, 7731, 2278, 13108, 7374, 286985, 286989, 20090, 9624, 284403, 285190, 270052,
        273037, 274084
    ]);
    let hunter = run(json!({
        "class": "hunter", "spec": "beast mastery", "level": 30, "talents_string": "55000015001",
        "rotation": "levelling", "fight_length": 30, "iterations": 5, "seed": 42, "gear": gear
    }));
    assert!(hunter.dps.is_some_and(|dps| dps > 0.0));
    // Aspect of the Hawk, Serpent Sting, Arcane Shot, Aimed Shot and Summon Hawk at level 30 ranks.
    assert_eq!(spells(&hunter), [0, 13551, 14283, 14319, 20900, 1293241]);

    let pack = run(json!({
        "class": "hunter", "spec": "beast mastery", "level": 30, "talents_string": "55000015001",
        "rotation": "levelling", "fight_length": 30, "iterations": 5, "seed": 42, "gear": gear,
        "targets": 3
    }));
    assert!(
        spells(&pack).contains(&2643),
        "Multi-Shot from 18: {:?}",
        spells(&pack)
    );
    assert!(
        !spells(&pack).contains(&13813),
        "no Explosive Trap before 34"
    );
    assert!(!spells(&pack).contains(&1510), "no Volley before 40");

    // Explosive Trap needs five yards and the shots need twelve, so the preset leaves it out:
    // over 120 seconds against a pack it must not cast at all.
    let long_pack = run(json!({
        "class": "hunter", "spec": "beast mastery", "level": 34, "talents_string": "55000015001",
        "rotation": "levelling", "fight_length": 120, "iterations": 1, "seed": 42, "gear": gear,
        "targets": 3
    }));
    assert!(
        spells(&long_pack).contains(&2643),
        "Multi-Shot in a long pack"
    );
    assert!(
        !spells(&long_pack).contains(&13813),
        "no Explosive Trap at shot range"
    );
}

#[test]
fn levelling_beast_mastery_gates_shots_by_level() {
    let gear = json!([
        252512, 7731, 2278, 13108, 7374, 286985, 286989, 20090, 9624, 284403, 285190, 270052,
        273037, 274084
    ]);
    let hunter = run(json!({
        "class": "hunter", "spec": "beast mastery", "level": 20,
        "rotation": "levelling", "fight_length": 30, "iterations": 5, "seed": 42, "gear": gear
    }));
    // Aimed Shot rank 1 from 20, but no Summon Hawk before its talent at 25.
    assert_eq!(spells(&hunter), [0, 13550, 14282, 14318, 19434]);
}

#[test]
fn levelling_refuses_other_hunter_specs() {
    for spec in ["marksmanship", "survival"] {
        let request =
            json!({"class": "hunter", "spec": spec, "level": 30, "rotation": "levelling"});
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "rotation");
        assert!(
            error.message.contains("no levelling rotation"),
            "{}",
            error.message
        );
    }
}

#[test]
fn levelling_frost_talent_spells_and_ranks_at_40_and_60() {
    for (level, frostbolt, lance, barrier, cone) in [
        (40, 8408, 1240044, 11426, 8492),
        (60, 10181, 1240047, 13033, 10161),
    ] {
        let mut request = json!({
            "class": "mage", "spec": "dps", "level": level, "talents_string": "--053032330100031241",
            "rotation": "levelling", "fight_length": 30, "iterations": 20
        });
        let solo = run(request.clone());
        assert_eq!(spells(&solo), [frostbolt, barrier, lance], "L{level}");
        request["targets"] = json!(2);
        request["fight_length"] = json!(12);
        request["iterations"] = json!(1);
        let pack = run(request);
        let casts_of = |id| {
            pack.casts
                .iter()
                .find(|cast| cast.spell_id == id)
                .map_or(0, |cast| cast.casts)
        };
        assert_eq!(casts_of(12472), 1, "L{level} Cold Snap");
        assert_eq!(casts_of(cone), 2, "L{level} Cone of Cold after Cold Snap");
    }
}

#[test]
fn levelling_affliction_talent_spells_and_ranks_at_40_and_60() {
    for (level, expected) in [
        (40, [7641, 7648, 7651, 11665, 11687, 11711, 18879]),
        (60, [11661, 11668, 11672, 11689, 11700, 11713, 18881]),
    ] {
        let mut request = json!({
            "class": "warlock", "spec": "dps", "level": level, "talents_string": "25522000105211041",
            "rotation": "levelling", "fight_length": 30, "iterations": 40
        });
        let result = run(request.clone());
        assert_eq!(spells(&result), expected, "L{level}");
        request["talents_string"] = json!("");
        let without_talents = spells(&run(request));
        assert!(
            !without_talents.contains(&expected[0]),
            "L{level} Shadow Bolt without Nightfall"
        );
        assert!(
            !without_talents.contains(&expected[6]),
            "L{level} Siphon Life without its talent"
        );
    }
}

#[test]
fn levelling_obeys_explicit_spellbooks() {
    let mut request = json!({
        "class": "mage", "level": 20, "rotation": "levelling", "iterations": 1, "known_spells": [116]
    });
    assert_eq!(spells(&run(request.clone())), [116]);
    request["known_spells"] = json!([8408]);
    assert!(spells(&run(request)).is_empty());
}

#[test]
fn levelling_delays_drain_life_and_cold_snap_until_the_guide_levels() {
    for (mut request, first_level, spell) in [
        (
            json!({"class": "warlock", "talents_string": "2502", "fight_length": 30}),
            30,
            709,
        ),
        (
            json!({"class": "mage", "talents_string": "--053032331000001", "fight_length": 8, "targets": 2}),
            34,
            12472,
        ),
    ] {
        request["rotation"] = json!("levelling");
        request["iterations"] = json!(1);
        request["level"] = json!(first_level - 1);
        assert!(!spells(&run(request.clone())).contains(&spell));
        request["level"] = json!(first_level);
        assert!(spells(&run(request)).contains(&spell));
    }
}

#[test]
fn levelling_refuses_other_specs_without_replacing_their_default_rotation() {
    for (class, spec) in [
        ("mage", "arcane"),
        ("mage", "fire"),
        ("warlock", "destruction"),
        ("warrior", "dps"),
    ] {
        let mut request =
            json!({"class": class, "spec": spec, "level": 20, "rotation": "levelling"});
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "rotation");
        assert!(error.message.contains("no levelling rotation"));
        request.as_object_mut().unwrap().remove("rotation");
        assert_eq!(spells(&run(request)), [0]);
    }
}
