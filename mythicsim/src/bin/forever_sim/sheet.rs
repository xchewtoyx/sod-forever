//! `forever-sim sheet`: a character sheet from the reference's per-level tables.

use super::translate::{number_at, LEVEL_STATS};
use super::Error;
use forever_engine::levelling::{character_sheet, LevelRow};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Gear {
    Id(u32),
    Item {
        id: u32,
        #[serde(default, rename = "randomSuffix", alias = "random_suffix")]
        suffix: i32,
        #[serde(default)]
        enchant: i32,
    },
}

/// Only the sheet command accepts modifier objects. The sim keeps its ID-only input.
#[derive(Deserialize)]
struct SheetRequest {
    gear: Option<Vec<Gear>>,
    #[serde(flatten)]
    request: super::translate::Request,
}

pub(super) fn translate(input: &[u8]) -> Result<(Value, Vec<Value>), Error> {
    let SheetRequest { gear, request } =
        serde_json::from_slice(input).map_err(|error| Error::new("request", error.to_string()))?;
    let (mut proto, _) = request.to_protojson()?;
    let mut unknown = Vec::new();
    let mut items = Vec::new();
    for gear in gear.unwrap_or_default() {
        match gear {
            Gear::Id(id) => items.push(json!({"id": id})),
            Gear::Item {
                id,
                suffix,
                enchant,
            } => {
                let (item, missing) = forever_engine::levelling::sheet_item(id, suffix, enchant);
                items.push(item);
                unknown.extend(missing);
            }
        }
    }
    proto["raid"]["parties"][0]["players"][0]["equipment"]["items"] = Value::Array(items);
    Ok((proto, unknown))
}

const BASE_STATS: &str = include_str!("../../../../sim/core/base_stats.go");

/// The class's entry in one of the Go table `variable`s, from after its key.
fn class_entry<'a>(source: &'a str, variable: &str, class: &str) -> Option<&'a str> {
    let (_, table) = source.split_once(variable)?;
    let (_, entry) = table.split_once(&format!("proto.Class_{class}:"))?;
    Some(entry)
}

/// The class's measured row at `level` in base_stats.go, which Go's `init()` keeps over the one
/// level_stats.go would add.
fn measured(class: &str, level: u32) -> Option<LevelRow> {
    let entry = class_entry(BASE_STATS, "var ClassBaseStats =", class)?;
    let (entry, _) = entry.split_once("\n\t},")?;
    let (_, row) = entry.split_once(&format!("\n\t\t{level}: {{"))?;
    let (row, _) = row.split_once("\n\t\t},")?;
    let stat = |name: &str| -> Option<f64> {
        let (_, value) = row.split_once(&format!("stats.{name}:"))?;
        value.split_once(',')?.0.trim().parse().ok()
    };
    let crit = |variable: &str| -> Option<f64> {
        let line = class_entry(BASE_STATS, variable, class)?.lines().next()?;
        let (_, value) = line.split_once(&format!("{level}: "))?;
        value.split([',', '}']).next()?.parse().ok()
    };
    Some(LevelRow {
        attributes: [
            stat("Strength")?,
            stat("Agility")?,
            stat("Stamina")?,
            stat("Intellect")?,
            stat("Spirit")?,
        ],
        health: stat("Health")?,
        mana: stat("Mana")?,
        crit_per_agility: crit("var CritPerAgiAtLevel =")?,
        crit_per_intellect: crit("var CritPerIntAtLevel =")?,
    })
}

fn level_row(class: &str, level: u32) -> Option<LevelRow> {
    if let Some(row) = measured(class, level) {
        return Some(row);
    }
    let entry = class_entry(LEVEL_STATS, "var classicLevels =", class)?;
    let (entry, _) = entry.split_once("\n\t},")?;
    let stat = |name: &str| {
        let (_, values) = entry.split_once(&format!("{name}:"))?;
        number_at(values, "[51]float64{", level.checked_sub(10)? as usize)
    };
    Some(LevelRow {
        attributes: [
            stat("strength")?,
            stat("agility")?,
            stat("stamina")?,
            stat("intellect")?,
            stat("spirit")?,
        ],
        health: stat("health")?,
        mana: stat("mana").unwrap_or_default(),
        crit_per_agility: stat("meleeCrit").unwrap_or_default(),
        crit_per_intellect: stat("spellCrit").unwrap_or_default(),
    })
}

/// The sheet of a protojson request's player, and the item ids counted as empty.
pub(super) fn build(request: Value) -> Result<(Value, Vec<i64>), Error> {
    let player = &request["raid"]["parties"][0]["players"][0];
    let class = player["class"].as_str().unwrap_or_default().to_string();
    let level = player["level"].as_u64().unwrap_or_default() as u32;
    let rows = level_row(&class, level).zip(level_row(&class, 60));
    let (row, row_60) = rows.ok_or_else(|| {
        Error::new(
            "character_sheet",
            format!("missing level stats for {class} at {level}"),
        )
    })?;
    Ok(character_sheet(request, &row, row_60.attributes)?)
}

#[cfg(test)]
mod tests {
    use super::super::translate::Request;
    use super::*;

    #[test]
    fn sheet_preserves_numeric_gear_and_rejects_unrecognized_fields() {
        let mut request = json!({"class":"warrior", "level":20, "gear":[2037]});
        let expected = sheet(request.clone()).0;
        let response =
            super::super::sheet_response(&serde_json::to_vec(&request).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(response).unwrap(),
            json!({
                "characterSheet":expected, "unknownItems":[], "error":null
            })
        );
        request["gear"][0] = json!({"id":2037, "enchnt":1503});
        assert!(translate(&serde_json::to_vec(&request).unwrap()).is_err());
    }

    fn with_item(item: Value) -> Value {
        let request = json!({"class":"warrior", "race":"Orc", "level":60, "gear":[item]});
        super::super::sheet_response(&serde_json::to_vec(&request).unwrap())
            .unwrap()
            .character_sheet
            .unwrap()
    }

    #[test]
    fn sheet_counts_the_client_suffix() {
        // Potent Boots of the Sorcerer, as in forever_random_enchantments.
        let plain = with_item(json!(15171));
        let rolled = with_item(json!({"id":15171, "randomSuffix":12745}));
        for (index, gain) in [(2usize, 7.0), (3, 12.0)] {
            assert_eq!(
                rolled["attributes"][index],
                plain["attributes"][index].as_f64().unwrap() + gain
            );
        }
        assert_eq!(rolled["equipment"]["items"][0]["randomSuffix"], 12745);
    }

    #[test]
    fn sheet_counts_the_hotfixed_enchant() {
        // Lesser Arcanum of Constitution, client 1.60.1.71427.
        let plain = with_item(json!(12640));
        let enchanted = with_item(json!({"id":12640, "enchant":1503}));
        assert_eq!(
            enchanted["health"],
            plain["health"].as_f64().unwrap() + 150.0
        );
        assert_eq!(enchanted["equipment"]["items"][0]["enchant"], 1503);
    }

    #[test]
    fn sheet_checks_extra_slots_and_weapon_restrictions() {
        // One valid and one invalid placement per effect.
        for (effect, valid, invalid) in [
            (1503, 9407, 15171), // arcanum on legs, not feet
            (15, 15171, 12640),  // armor kit on feet, not head
            (723, 35, 25),       // two-handed weapon
            (255, 1200, 7555),   // shield
            (7659, 7555, 1200),  // held in off hand
            (30, 2504, 11287),   // bow, not wand
        ] {
            let check = |id| forever_engine::levelling::sheet_item(id, 0, effect).1;
            assert_eq!(check(valid), None, "effect {effect}");
            assert_eq!(
                check(invalid),
                Some(json!({"id":invalid, "enchant":effect}))
            );
        }
    }

    #[test]
    fn unresolved_modifiers_leave_the_rest_of_the_item_intact() {
        let check = |item, missing, kept| {
            let request = json!({"class":"warrior", "level":20, "gear":[item]});
            let result =
                super::super::sheet_response(&serde_json::to_vec(&request).unwrap()).unwrap();
            assert_eq!(result.unknown_modifiers, [missing]);
            assert_eq!(
                result.character_sheet.unwrap()["equipment"]["items"][0],
                kept
            );
        };
        check(
            json!({"id":15171, "random_suffix":12745, "enchant":999999}),
            json!({"id":15171,"enchant":999999}),
            json!({"id":15171,"randomSuffix":12745}),
        );
        check(
            json!({"id":15171, "randomSuffix":12745, "enchant":1503}),
            json!({"id":15171,"enchant":1503}),
            json!({"id":15171,"randomSuffix":12745}),
        );
        // This roll exists, but the helmet cannot roll it.
        check(
            json!({"id":12640, "randomSuffix":12745, "enchant":1503}),
            json!({"id":12640,"randomSuffix":12745}),
            json!({"id":12640,"enchant":1503}),
        );
        check(
            json!({"id":15171, "randomSuffix":999999}),
            json!({"id":15171,"randomSuffix":999999}),
            json!({"id":15171}),
        );
        check(
            json!({"id":999999, "enchant":1503}),
            json!({"id":999999,"enchant":1503}),
            Value::Null,
        );
    }

    fn sheet(request: Value) -> (Value, Vec<i64>) {
        let request: Request = serde_json::from_value(request).unwrap();
        build(request.to_protojson().unwrap().0).unwrap()
    }

    #[test]
    fn measured_rows_stand_over_the_level_table() {
        let measured = level_row("ClassWarrior", 25).unwrap();
        assert_eq!(measured.attributes, [54.0, 39.0, 50.0, 23.0, 28.0]);
        assert_eq!(
            (measured.health, measured.crit_per_agility),
            (274.0, 0.1111)
        );
        assert_eq!(
            level_row("ClassMage", 60).unwrap().crit_per_intellect,
            0.0168
        );
        assert!(super::measured("ClassMage", 10).is_none());
        for level in 10..=60 {
            assert!(level_row("ClassDruid", level).is_some());
        }
    }

    #[test]
    fn race_and_gear_move_the_sheet_and_unknown_items_count_as_empty() {
        let warrior = |race, gear: &[u32]| {
            sheet(json!({"class": "warrior", "race": race, "level": 20, "gear": gear}))
        };
        let (human, _) = warrior("Human", &[]);
        let (orc, _) = warrior("Orc", &[]);
        assert_eq!(orc["base"][0], human["base"][0].as_f64().unwrap() + 3.0);
        assert_eq!(orc["base"][2], human["base"][2].as_f64().unwrap() + 2.0);
        // 15 health a point of stamina.
        assert_eq!(
            orc["health"],
            human["health"].as_f64().unwrap() + 2.0 * 15.0
        );
        // 6096 is a shirt, which the database gives no slot.
        let (geared, unknown) = warrior("Human", &[2037, 999_999, 6096]);
        assert_eq!(unknown, [999_999, 6096]);
        assert_eq!(geared["equipment"]["items"], json!([{"id": 2037}]));
        assert_eq!(geared["base"], human["base"]);
        assert_eq!(geared, warrior("Human", &[2037]).0);
        assert!(geared["health"].as_f64() > human["health"].as_f64());
    }

    #[test]
    fn a_one_hander_listed_first_keeps_its_slot() {
        // 935 is a one-hand sword, 885 a main-hand axe.
        let stamina = |gear: &[u32]| {
            sheet(json!({"class": "warrior", "level": 20, "gear": gear})).0["attributes"][2]
                .as_f64()
                .unwrap()
        };
        assert_eq!(stamina(&[935, 885]), stamina(&[885, 935]));
        assert!(stamina(&[935, 885]) > stamina(&[885]));
    }

    fn sheet_and_sim(class: &str, race: &str) -> (Value, impl Fn(&str) -> f64) {
        let request: Request = serde_json::from_value(
            json!({"class": class, "race": race, "level": 20, "gear": [2037]}),
        )
        .unwrap();
        let (mut request, auto_attack) = request.to_protojson().unwrap();
        let (sheet, _) = build(request.clone()).unwrap();
        request["raid"]["parties"][0]["players"][0]["characterSheet"] = sheet.clone();
        let prepared = forever_engine::levelling::prepare_request(
            &serde_json::to_vec(&request).unwrap(),
            "sheet",
            auto_attack,
            false,
        )
        .unwrap();
        let stats = prepared.player.stats.clone();
        (sheet, move |name| {
            stats.get(name).copied().unwrap_or_default()
        })
    }

    #[test]
    fn the_engine_prepares_the_stats_the_sheet_states() {
        let (sheet, sim) = sheet_and_sim("warrior", "Tauren");
        for (name, stated) in [
            ("Stamina", &sheet["attributes"][2]),
            ("Health", &sheet["health"]),
            ("PhysicalCritPercent", &sheet["meleeCrit"]),
        ] {
            let stated = stated.as_f64().unwrap();
            assert!((sim(name) - stated).abs() < 1e-6, "{name}: {stated}");
        }
    }

    #[test]
    fn the_sheet_leaves_the_class_buffs_to_the_sim() {
        let (sheet, sim) = sheet_and_sim("priest", "Undead");
        let stated = |value: &Value| value.as_f64().unwrap();
        // Power Word: Fortitude is up in the sim only, and the solved base health is unmoved.
        assert!(sim("Stamina") > stated(&sheet["attributes"][2]));
        let base = stated(&sheet["health"]) - 15.0 * stated(&sheet["attributes"][2]);
        assert!((sim("Health") - 15.0 * sim("Stamina") - base).abs() < 1e-6);
    }
}
