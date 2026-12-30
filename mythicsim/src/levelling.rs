//! Adapters for the sod-forever levelling CLI.

use crate::classes;
use crate::contracts::{prepared_v2::PreparedV2, request::field_by_number};
use crate::prepare::attack::{AutoAttackOptions, Weapon};
use crate::prepare::env::AgentFactory;
use crate::prepare::{self, character, items, levels, PrepareError, Refusal, Rules};
use serde_json::{json, Value};

pub struct TalentSlot {
    pub field: String,
    pub name: &'static str,
    pub max_ranks: Option<u32>,
}

/// Positional talent fields in the layout used by Forever preparation.
pub fn talent_layout(class: &str) -> Option<[Vec<TalentSlot>; 3]> {
    macro_rules! from_layout {
        ($layout:expr) => {
            $layout.map(|tree| {
                tree.iter()
                    .map(|talent| TalentSlot {
                        field: talent.field.into(),
                        name: talent.name,
                        max_ranks: Some(talent.max_ranks),
                    })
                    .collect()
            })
        };
    }
    use classes::*;
    Some(match class {
        "ClassWarrior" => from_layout!(warrior::prepare::talent_ranks::trees(Rules::Forever)),
        "ClassPaladin" => from_layout!(paladin::prepare::hotfix_113554::TREES),
        "ClassHunter" => from_layout!(hunter::prepare::FOREVER_TREES),
        "ClassRogue" => from_layout!(rogue::prepare::FOREVER_TREES),
        "ClassPriest" => proto_layout("proto.PriestTalents", priest::prepare::TALENT_TREE_SIZES),
        "ClassShaman" => from_layout!(shaman::prepare::layout::FOREVER_TREES),
        "ClassMage" => from_layout!(mage::prepare::FOREVER_TREES),
        "ClassWarlock" => proto_layout("proto.WarlockTalents", warlock::prepare::TALENT_TREE_SIZES),
        "ClassDruid" => from_layout!(druid::prepare::FOREVER_TREES),
        _ => return None,
    })
}

fn proto_layout(message: &str, sizes: [usize; 3]) -> [Vec<TalentSlot>; 3] {
    let mut number = 1;
    sizes.map(|size| {
        (0..size)
            .map(|_| {
                let (field, boolean) =
                    field_by_number(message, number).expect("talent field in pinned schema");
                number += 1;
                TalentSlot {
                    field,
                    name: "",
                    max_ranks: boolean.then_some(1),
                }
            })
            .collect()
    })
}

/// A level's base stats from the reference's tables, without race: strength, agility, stamina,
/// intellect and spirit, base health and mana, and crit percent per point.
pub struct LevelRow {
    pub attributes: [f64; 5],
    pub health: f64,
    pub mana: f64,
    pub crit_per_agility: f64,
    pub crit_per_intellect: f64,
}

fn sheet_equipment_item(id: i32) -> Option<items::Item> {
    items::database_item_under(id, Rules::Forever)
        .filter(|item| item.item_type != "ItemTypeUnknown")
}

/// Slot and weapon restrictions from ui/core/proto_utils/utils.ts enchantAppliesToItem.
/// An effect can cover several slots (for example, an arcanum on a head or legs).
fn enchant_fits(item: &items::Item, effect: &items::Enchant) -> bool {
    if item.item_type != effect.item_type && !effect.extra_types.contains(&item.item_type) {
        return false;
    }
    if item.item_type == "ItemTypeRanged" {
        return matches!(
            item.ranged_weapon_type.as_str(),
            "RangedWeaponTypeBow" | "RangedWeaponTypeCrossbow" | "RangedWeaponTypeGun"
        );
    }
    let kind = effect.enchant_type.as_str();
    (kind == "EnchantTypeShield") == (item.weapon_type == "WeaponTypeShield")
        && (kind == "EnchantTypeOffHand") == (item.weapon_type == "WeaponTypeOffHand")
        && (kind != "EnchantTypeTwoHand" || item.hand_type == "HandTypeTwoHand")
        && (kind != "EnchantTypeStaff" || item.weapon_type == "WeaponTypeStaff")
}

/// Split a sheet item into its usable ItemSpec and any modifiers that could not be
/// applied. Keep strict preparation unchanged for callers with an exported sheet.
pub fn sheet_item(id: u32, suffix: i32, enchant: i32) -> (Value, Option<Value>) {
    let mut item = json!({"id": id});
    let mut unknown = json!({"id": id});
    let equipped = i32::try_from(id).ok().and_then(sheet_equipment_item);
    if suffix != 0 {
        if equipped
            .as_ref()
            .is_some_and(|gear| items::resolve_suffix(gear.id, suffix, Rules::Forever).is_ok())
        {
            item["randomSuffix"] = json!(suffix);
        } else {
            unknown["randomSuffix"] = json!(suffix);
        }
    }
    if enchant != 0 {
        if equipped
            .zip(items::enchant(enchant))
            .is_some_and(|(gear, effect)| enchant_fits(&gear, &effect))
        {
            item["enchant"] = json!(enchant);
        } else {
            unknown["enchant"] = json!(enchant);
        }
    }
    let unresolved = unknown.get("randomSuffix").is_some() || unknown.get("enchant").is_some();
    (item, unresolved.then_some(unknown))
}

/// The `characterSheet` of the request's first player from its level's `row`, race, gear and
/// talents, with no buffs up, and the item ids the database lacks or gives no slot (shirts),
/// which count as empty slots.
/// `level_60` is the class's level 60 attributes without race.
pub fn character_sheet(
    mut request: Value,
    row: &LevelRow,
    level_60: [f64; 5],
) -> Result<(Value, Vec<i64>), PrepareError> {
    let player = request
        .pointer_mut("/raid/parties/0/players/0")
        .ok_or_else(|| PrepareError::Invalid("missing player".to_string()))?;
    let class = player["class"].as_str().unwrap_or_default();
    let race = player["race"].as_str().unwrap_or_default();
    let at_60 = character::base_stats(class, race, Rules::Forever).ok_or_else(|| {
        PrepareError::Refused(Refusal::new(
            "race",
            format!("no base stats for {race} {class}"),
        ))
    })?;
    // What the race adds is what it adds at 60.
    let base: [f64; 5] =
        std::array::from_fn(|i| row.attributes[i] + at_60[levels::ATTRIBUTES[i]] - level_60[i]);
    let level = player["level"].as_i64().unwrap_or_default();
    let (mut items, unknown): (Vec<Value>, Vec<Value>) = player["equipment"]["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .partition(|item| {
            let id = item["id"].as_i64().unwrap_or_default();
            id == 0 || i32::try_from(id).is_ok_and(|id| sheet_equipment_item(id).is_some())
        });
    let unknown = unknown
        .iter()
        .filter_map(|item| item["id"].as_i64())
        .collect();
    // A main-hand weapon takes its slot first, or it would replace a one-hander listed before it.
    items.sort_by_key(|item| {
        item["id"]
            .as_i64()
            .and_then(|id| i32::try_from(id).ok())
            .and_then(|id| items::database_item_under(id, Rules::Forever))
            .is_none_or(|item| item.hand_type != "HandTypeMainHand")
    });
    player["equipment"] = json!({ "items": items });
    let bytes = serde_json::to_vec(&request).map_err(|err| PrepareError::Fault(err.to_string()))?;
    let below_60 = level != i64::from(levels::MAX_LEVEL);
    let stats = prepare::player_stats(
        &bytes,
        |mut character| {
            character.sheet = Some(levels::Sheet {
                base,
                ..Default::default()
            });
            if below_60 {
                character.calibration = levels::Calibration {
                    crit_per_agility: Some(row.crit_per_agility),
                    crit_per_intellect: Some(row.crit_per_intellect),
                    base_health: Some(row.health),
                    base_mana: Some(row.mana),
                };
            }
            character
        },
        Rules::Forever,
    )?;
    let stat = |name: &str| stats[name].as_f64().unwrap_or_default();
    let spell_crit = [stat("SpellCritPercent"); 6];
    let sheet = json!({
        "level": level,
        "base": base,
        "attributes": levels::ATTRIBUTES.map(|attribute| stat(attribute.name())),
        "health": stat("Health"),
        "mana": stat("Mana"),
        "meleeCrit": stat("PhysicalCritPercent"),
        "spellCrit": spell_crit,
        "equipment": request["raid"]["parties"][0]["players"][0]["equipment"],
    });
    Ok((sheet, unknown))
}

/// Prepare a levelling request with an optional explicit book and melee fallback.
pub fn prepare_request(
    request: &[u8],
    scenario: &str,
    auto_attack: bool,
    explicit_spellbook: bool,
) -> Result<PreparedV2, PrepareError> {
    let factory: AgentFactory = if auto_attack {
        |sim, unit, player| {
            let agent = classes::prepare_agent(sim, unit, player)?;
            let auto = &sim.unit(unit).auto_attacks;
            if !(auto.auto_swing_melee && auto.mh.swing_speed > 0.0
                || auto.auto_swing_ranged && auto.ranged.swing_speed > 0.0)
            {
                let weapon = sim.mh_weapon(unit).map_or_else(Weapon::unarmed, |item| {
                    Weapon::from_item(item, sim.unit(unit).pseudo_stats.bonus_mh_dps)
                });
                sim.enable_auto_attacks(
                    unit,
                    AutoAttackOptions {
                        main_hand: weapon,
                        auto_swing_melee: true,
                        ..Default::default()
                    },
                );
            }
            Ok(agent)
        }
    } else {
        classes::prepare_agent
    };
    let value = prepare::prepare_json_with_agent(
        request,
        scenario,
        Rules::Forever,
        Default::default(),
        factory,
        explicit_spellbook,
    )?;
    serde_json::from_value(value)
        .map_err(|err| PrepareError::Invalid(format!("prepared output: {err}")))
}
