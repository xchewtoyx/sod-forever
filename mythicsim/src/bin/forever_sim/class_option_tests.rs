//! The armors and demons a Mage's or Warlock's request can choose, at a levelling level and at 60,
//! held against the client's spell rows (`data/spells.jsonl`).

use super::warrior_tests::{
    action, assert_near, cast, fight, landed, number, player, swinging, taken,
};
use super::*;
use serde_json::json;

fn caster(class: &str, level: u32, spell: u32, options: Value) -> Value {
    let mut request = json!({
        "class": class, "level": level, "rotation": [cast(spell)],
        "iterations": 100, "fight_length": 120
    });
    request
        .as_object_mut()
        .unwrap()
        .extend(options.as_object().unwrap().clone());
    request
}

/// What the options add to one of the character's stats before the fight.
pub(super) fn gained(class: &str, level: u32, options: &Value, stat: &str) -> f64 {
    let stat_of = |options: Value| {
        let request = caster(class, level, 0, options);
        let request: translate::Request = serde_json::from_value(request).unwrap();
        let armor = request.armor.is_some();
        let (request, auto_attack) = request.to_protojson().unwrap();
        let bytes = serde_json::to_vec(&request).unwrap();
        let prepared = forever_engine::levelling::prepare_with_sheet(&bytes, "forever-sim", auto_attack, false, false, armor).unwrap();
        number(&serde_json::to_value(&prepared.player).unwrap()["stats"][stat])
    };
    stat_of(options.clone()) - stat_of(json!({}))
}

#[test]
fn an_armor_gives_what_its_known_rank_says() {
    let mage = ["Arcane", "Fire", "Frost", "Nature", "Shadow"];
    for (class, armor, level, stats) in [
        (
            "mage",
            "Ice Armor",
            36,
            vec![("Armor", 290.0), ("FrostResistance", 6.0)],
        ),
        (
            "mage",
            "Frost Armor",
            60,
            vec![("Armor", 560.0), ("FrostResistance", 15.0)],
        ),
        (
            "warlock",
            "Demon Armor",
            31,
            vec![("Armor", 300.0), ("ShadowResistance", 6.0)],
        ),
        (
            "warlock",
            "demon armor",
            60,
            vec![("Armor", 570.0), ("ShadowResistance", 15.0)],
        ),
    ] {
        for (stat, expected) in stats {
            let gain = gained(class, level, &json!({"armor": armor}), stat);
            assert_near(gain, expected, 1e-9, &format!("{armor} {level} {stat}"));
        }
    }
    for (level, resistance) in [(36, 5.0), (60, 15.0)] {
        for school in mage {
            let stat = format!("{school}Resistance");
            let gain = gained("mage", level, &json!({"armor": "Mage Armor"}), &stat);
            assert_near(
                gain,
                resistance,
                1e-9,
                &format!("Mage Armor {level} {stat}"),
            );
        }
    }
}

#[test]
fn ice_and_demon_armor_soften_the_targets_swings() {
    for (class, armor, level, spell) in [
        ("mage", "Ice Armor", 36, 8406),
        ("mage", "Ice Armor", 60, 10181),
        ("warlock", "Demon Armor", 31, 1088),
        ("warlock", "Demon Armor", 60, 11661),
    ] {
        let hit = |options| {
            let result = fight(
                &swinging(caster(class, level, spell, options), 100.0, 2),
                &[],
            );
            number(&taken(&result)["damage"]) / landed(taken(&result))
        };
        let (bare, armored) = (hit(json!({})), hit(json!({"armor": armor})));
        assert!(
            armored < 0.95 * bare,
            "{armor} {level}: {armored} of {bare}"
        );
    }
}

/// "Allows 50% of your Mana regeneration to continue while casting", so a long fight fits more.
#[test]
fn mage_armor_pays_for_more_frostbolts() {
    for (level, frostbolt) in [(36, 8406), (60, 10181)] {
        let casts = |options: Value| {
            let mut request = caster("mage", level, frostbolt, options);
            request["fight_length"] = json!(300);
            number(&action(&fight(&request, &[]), frostbolt)["casts"])
        };
        let (bare, armored) = (casts(json!({})), casts(json!({"armor": "Mage Armor"})));
        assert!(armored > 1.1 * bare, "{level}: {armored} over {bare}");
    }
}

/// The damage each of the four demons did over all fights, by its own spell and by its swings.
fn demons(result: &Value) -> Vec<(String, Vec<(Value, f64)>)> {
    let pets = player(result)["pets"].as_array().unwrap();
    pets.iter()
        .map(|pet| {
            let actions = pet["actions"].as_array().unwrap().iter();
            let damage = actions
                .map(|action| {
                    (
                        action["id"].clone(),
                        number(&action["targets"][0]["damage"]),
                    )
                })
                .filter(|(_, damage)| *damage > 0.0)
                .collect();
            (pet["name"].as_str().unwrap().to_string(), damage)
        })
        .collect()
}

#[test]
fn the_summoned_demon_fights_and_no_other() {
    // The first level each demon can be summoned at, Firebolt's and Lash of Pain's known ranks.
    let cases = [
        (10, 695, "Imp", Some(7799), false),
        (10, 695, "Voidwalker", None, true),
        (20, 705, "Succubus", Some(7814), true),
        (30, 1088, "Felhunter", None, true),
        (60, 11661, "Imp", Some(11763), false),
        (60, 11661, "Voidwalker", None, true),
        (60, 11661, "Succubus", Some(11780), true),
        (60, 11661, "Felhunter", None, true),
    ];
    for (level, shadow_bolt, demon, spell, swings) in cases {
        let run = |options| fight(&caster("warlock", level, shadow_bolt, options), &[]);
        let alone = run(json!({}));
        assert!(demons(&alone).iter().all(|(_, damage)| damage.is_empty()));
        let result = run(json!({"summon": demon}));
        for (name, damage) in demons(&result) {
            if name != demon {
                assert!(damage.is_empty(), "{demon} {level}: {name}");
                continue;
            }
            let dealt = |id: &str, value: Value| damage.iter().any(|(key, _)| key[id] == value);
            assert_eq!(
                dealt("otherId", json!("OtherActionAttack")),
                swings,
                "{demon} {level}"
            );
            if let Some(spell) = spell {
                assert!(
                    dealt("spellId", json!(spell)),
                    "{demon} {level}: {damage:?}"
                );
            }
            let total: f64 = damage.iter().map(|(_, damage)| damage).sum();
            let own: f64 = player(&result)["actions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|action| number(&action["targets"][0]["damage"]))
                .sum();
            assert_near(
                number(&result["raidMetrics"]["dps"]["avg"]),
                (own + total) / 100.0 / 120.0,
                0.01,
                &format!("{demon} {level}: the Warlock's damage and the demon's"),
            );
        }
    }
}

fn bolt(level: u32, spell: u32, talents: &str, options: Value) -> (f64, Value) {
    let mut request = caster("warlock", level, spell, options);
    request["talents_string"] = json!(talents);
    let result = fight(&request, &[]);
    let bolt = action(&result, spell);
    (number(&bolt["damage"]) / landed(bolt), result)
}

/// "Imp: Increases your Shadow damage by 15%. Succubus/Incubus: Increases your Fire damage by 15%."
#[test]
fn a_sacrificed_demon_leaves_its_bonus_and_does_not_fight() {
    const SACRIFICE: &str = "-0055000001";
    // Shadow Bolt and Searing Pain.
    for (level, shadow, fire) in [(31, 1088, 17919), (60, 11661, 17923)] {
        for (demon, shadow_bonus, fire_bonus) in [("Imp", 1.15, 1.0), ("Succubus", 1.0, 1.15)] {
            for (spell, bonus) in [(shadow, shadow_bonus), (fire, fire_bonus)] {
                let out = json!({"summon": demon});
                let gone = json!({"summon": demon, "sacrifice_summon": true});
                let what = format!("{demon} {level} {spell}");
                let (bare, _) = bolt(level, spell, SACRIFICE, out);
                let (sacrificed, result) = bolt(level, spell, SACRIFICE, gone.clone());
                assert_near(sacrificed / bare, bonus, 0.02, &what);
                assert!(player(&result)["pets"].as_array().is_none_or(Vec::is_empty));
                // Without the talent the demon is only gone.
                let (untalented, _) = bolt(level, spell, "", gone);
                assert_near(untalented / bare, 1.0, 0.02, &what);
            }
        }
        // "Voidwalker: Restores 2% of your total Mana every 4 sec."
        let mana = |sacrifice: bool| {
            let options =
                json!({"summon": "Voidwalker", "sacrifice_summon": sacrifice, "fight_length": 300});
            number(&action(&bolt(level, shadow, SACRIFICE, options).1, shadow)["casts"])
        };
        assert!(mana(true) > 1.2 * mana(false), "Voidwalker {level}");
    }
}

/// "Your Demonic Sacrifice effect is no longer cancelled by summoning a different Demon pet.
/// Resummoning the sacrificed pet will still cancel the effect."
#[test]
fn a_pact_keeps_the_sacrificed_demons_bonus_beside_another() {
    const PACT: &str = "-0355233201000301201";
    for (level, spell) in [(40, 7641), (60, 11661)] {
        let (bare, _) = bolt(level, spell, PACT, json!({"summon": "Succubus"}));
        for (sacrificed, bonus) in [("Imp", 1.15), ("Succubus", 1.0)] {
            let options = json!({"summon": "Succubus", "pact_sacrifice": sacrificed});
            let (hit, result) = bolt(level, spell, PACT, options);
            assert_near(hit / bare, bonus, 0.02, &format!("{sacrificed} {level}"));
            assert!(demons(&result)
                .iter()
                .any(|(name, damage)| name == "Succubus" && !damage.is_empty()));
        }
    }
}

#[test]
fn refuses_an_unknown_or_unlearned_choice_by_name() {
    for (class, level, options, code, reason) in [
        (
            "mage",
            60,
            json!({"armor": "Molten Armor"}),
            "armor",
            "unknown ClassMage armor \"Molten Armor\"",
        ),
        (
            "warlock",
            60,
            json!({"armor": "Fel Armor"}),
            "armor",
            "unknown ClassWarlock armor \"Fel Armor\"",
        ),
        (
            "warlock",
            60,
            json!({"armor": "Mage Armor"}),
            "armor",
            "unknown ClassWarlock armor",
        ),
        (
            "warlock",
            60,
            json!({"summon": "Felguard"}),
            "summon",
            "unknown ClassWarlock summon \"Felguard\"",
        ),
        (
            "warlock",
            60,
            json!({"pact_sacrifice": "Doomguard"}),
            "pact_sacrifice",
            "\"Doomguard\"",
        ),
        (
            "mage",
            60,
            json!({"summon": "Imp"}),
            "summon",
            "unknown ClassMage summon \"Imp\"",
        ),
        (
            "rogue",
            60,
            json!({"armor": "Ice Armor"}),
            "armor",
            "unknown ClassRogue armor",
        ),
        (
            "mage",
            29,
            json!({"armor": "Ice Armor"}),
            "armor",
            "learned at level 30, the character is 29",
        ),
        (
            "mage",
            33,
            json!({"armor": "Mage Armor"}),
            "armor",
            "learned at level 34",
        ),
        (
            "warlock",
            19,
            json!({"armor": "Demon Armor"}),
            "armor",
            "learned at level 20",
        ),
        (
            "warlock",
            19,
            json!({"summon": "Succubus"}),
            "summon",
            "learned at level 20",
        ),
        (
            "warlock",
            29,
            json!({"pact_sacrifice": "Felhunter"}),
            "pact_sacrifice",
            "learned at level 30",
        ),
        (
            "mage",
            60,
            json!({"armor": "Mage Armor", "known_spells": [25304]}),
            "armor",
            "known_spells has no rank of \"Mage Armor\"",
        ),
        // Summon Imp is known, Summon Felhunter is not.
        (
            "warlock",
            60,
            json!({"summon": "Felhunter", "known_spells": [688]}),
            "summon",
            "known_spells has no rank of \"Felhunter\"",
        ),
        (
            "warlock",
            60,
            json!({"summon": "Imp", "pact_sacrifice": "Felhunter", "known_spells": [688]}),
            "pact_sacrifice",
            "known_spells has no rank of \"Felhunter\"",
        ),
        (
            "warlock",
            60,
            json!({"sacrifice_summon": true}),
            "sacrifice_summon",
            "needs a summon",
        ),
        (
            "shaman",
            60,
            json!({"imbue_mh": "Molten Weapon"}),
            "imbue_mh",
            "unknown ClassShaman imbue_mh \"Molten Weapon\"",
        ),
        (
            "shaman",
            60,
            json!({"imbue_oh": "Molten Weapon", "spec": "enhancement"}),
            "imbue_oh",
            "unknown ClassShaman imbue_oh \"Molten Weapon\"",
        ),
        (
            "mage",
            60,
            json!({"imbue_mh": "Rockbiter Weapon"}),
            "imbue_mh",
            "unknown ClassMage imbue_mh",
        ),
        (
            "shaman",
            26,
            json!({"imbue_mh": "Windfury Weapon"}),
            "imbue_mh",
            "learned at level 30, the character is 26",
        ),
        (
            "shaman",
            19,
            json!({"imbue_oh": "Frostbrand Weapon", "spec": "enhancement"}),
            "imbue_oh",
            "learned at level 20, the character is 19",
        ),
        (
            "shaman",
            60,
            json!({"imbue_mh": "Flametongue Weapon", "known_spells": [8017]}),
            "imbue_mh",
            "known_spells has no rank of \"Flametongue Weapon\"",
        ),
        (
            "shaman",
            60,
            json!({"imbue_oh": "Rockbiter Weapon", "spec": "enhancement", "known_spells": [8024]}),
            "imbue_oh",
            "known_spells has no rank of \"Rockbiter Weapon\"",
        ),
        (
            "shaman",
            26,
            json!({"imbue_mh": "Rockbiter Weapon", "spec": "elemental"}),
            "imbue_mh",
            "only for an enhancement shaman",
        ),
        (
            "shaman",
            26,
            json!({"imbue_mh": "Rockbiter Weapon", "spec": "restoration"}),
            "imbue_mh",
            "only for an enhancement shaman",
        ),
        (
            "shaman",
            26,
            json!({"imbue_oh": "Rockbiter Weapon", "spec": "elemental"}),
            "imbue_oh",
            "only for an enhancement shaman",
        ),
        (
            "shaman",
            26,
            json!({"imbue_oh": "Rockbiter Weapon", "spec": "restoration"}),
            "imbue_oh",
            "only for an enhancement shaman",
        ),
    ] {
        let request = caster(class, level, 0, options.clone());
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, code, "{options}");
        assert!(
            error.message.contains(reason),
            "{options}: {}",
            error.message
        );
    }
}

#[test]
fn refuses_invalid_rogue_poisons_by_name() {
    let check = |class: &str, lvl: u32, opt: Value, code: &str, why: &str| {
        let req = caster(class, lvl, 0, opt.clone());
        let err = simulate(req.to_string().as_bytes()).err().unwrap();
        assert_eq!(err.code, code, "{opt}");
        assert!(err.message.contains(why), "{opt}: {}", err.message);
    };
    let dw: &[u32] = &[1829, 2766];
    let bad = |lvl, hand: &str, poison: &str, gear: &[u32], why: &str| {
        let mut opt = json!({hand: poison});
        if !gear.is_empty() {
            opt["gear"] = json!(gear);
        }
        check("rogue", lvl, opt, hand, why);
    };
    let (mh, oh) = ("imbue_mh", "imbue_oh");
    check("mage", 60, json!({mh: "Instant Poison"}), mh, "ClassMage");
    bad(60, mh, "Mind-numbing Poison", &[], "unknown ClassRogue");
    bad(60, oh, "Crippling Poison", dw, "unknown ClassRogue");
    bad(60, mh, "Rockbiter Weapon", &[], "unknown ClassRogue");
    bad(19, mh, "Instant Poison", &[], "learned at level 20");
    bad(29, oh, "Deadly Poison", dw, "learned at level 30");
    bad(31, oh, "Wound Poison", dw, "learned at level 32");
    bad(30, mh, "Instant Poison", &[], "needs a main-hand weapon");
    bad(30, oh, "Deadly Poison", &[], "needs an off-hand weapon");
    bad(30, oh, "Deadly Poison", &[1829], "off-hand weapon");
    bad(60, oh, "Deadly Poison", &[1829, 17106], "off-hand weapon");
    // An unarmed Rogue with no poison still runs.
    let bare = json!({"class": "rogue", "level": 30, "rotation": [], "iterations": 10});
    assert!(simulate(bare.to_string().as_bytes()).is_ok());

    let sheet_req = |gear: &[u32], hand: &str, poison: &str| {
        let raw =
            serde_json::to_vec(&json!({"class": "rogue", "level": 30, "gear": gear})).unwrap();
        let sheet = sheet_response(&raw).unwrap().character_sheet.unwrap();
        json!({"class": "rogue", "level": 30, "characterSheet": sheet, "rotation": [], "iterations": 10, hand: poison})
    };
    let mh_err = simulate(sheet_req(&[], mh, "Instant Poison").to_string().as_bytes())
        .err()
        .unwrap();
    assert_eq!(mh_err.code, mh);
    assert!(mh_err.message.contains("needs a main-hand weapon"));
    assert!(simulate(
        sheet_req(&[1829], mh, "Instant Poison")
            .to_string()
            .as_bytes()
    )
    .is_ok());

    let oh_err = simulate(
        sheet_req(&[1829], oh, "Deadly Poison")
            .to_string()
            .as_bytes(),
    )
    .err()
    .unwrap();
    assert_eq!(oh_err.code, oh);
    assert!(oh_err.message.contains("needs an off-hand weapon"));
    assert!(simulate(sheet_req(dw, oh, "Deadly Poison").to_string().as_bytes()).is_ok());
}
