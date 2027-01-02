use super::{talents, Error};
use forever_engine::contracts::request::{enum_name, Message};
use serde::Deserialize;
use serde_json::{json, Value};

pub(super) const LEVEL_STATS: &str = include_str!("../../../../sim/core/level_stats.go");
const LEVELLING: &str = include_str!("../../../../cmd/wowsimcli/cmd/levelling.go");

type Spec = (&'static str, &'static [&'static str]);

struct Class {
    name: &'static str,
    default_race: &'static str,
    specs: &'static [Spec],
}

const CLASSES: &[Class] = &[
    Class {
        name: "ClassWarrior",
        default_race: "RaceHuman",
        specs: &[
            ("dpsWarrior", &["dps", "arms", "fury"]),
            ("protectionWarrior", &["protection", "tank"]),
        ],
    },
    Class {
        name: "ClassPaladin",
        default_race: "RaceHuman",
        specs: &[
            ("retributionPaladin", &["retribution", "ret", "dps"]),
            ("protectionPaladin", &["protection", "tank"]),
            ("holyPaladin", &["holy", "healer"]),
        ],
    },
    Class {
        name: "ClassHunter",
        default_race: "RaceHuman",
        specs: &[(
            "hunter",
            &["dps", "beast mastery", "marksmanship", "survival"],
        )],
    },
    Class {
        name: "ClassRogue",
        default_race: "RaceHuman",
        specs: &[("rogue", &["dps", "assassination", "combat", "subtlety"])],
    },
    Class {
        name: "ClassPriest",
        default_race: "RaceHuman",
        specs: &[
            ("dpsPriest", &["dps", "shadow"]),
            ("healerPriest", &["healer", "discipline", "holy"]),
        ],
    },
    Class {
        name: "ClassShaman",
        default_race: "RaceOrc",
        specs: &[
            ("elementalShaman", &["elemental"]),
            ("enhancementShaman", &["enhancement"]),
            ("restorationShaman", &["restoration", "healer"]),
        ],
    },
    Class {
        name: "ClassMage",
        default_race: "RaceHuman",
        specs: &[("mage", &["dps", "arcane", "fire", "frost"])],
    },
    Class {
        name: "ClassWarlock",
        default_race: "RaceHuman",
        specs: &[(
            "warlock",
            &["dps", "affliction", "demonology", "destruction"],
        )],
    },
    Class {
        name: "ClassDruid",
        default_race: "RaceNightElf",
        specs: &[
            ("balanceDruid", &["balance"]),
            ("feralCatDruid", &["feral", "cat", "feral cat"]),
            ("feralBearDruid", &["bear", "tank", "feral bear"]),
            ("restorationDruid", &["restoration", "healer"]),
        ],
    },
];

pub(super) fn key(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Each target's melee swing at the player. The caller supplies every number: nothing here knows
/// what a mob hits for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TargetSwing {
    /// Damage before the player's armor, avoidance and block.
    min_damage: f64,
    max_damage: f64,
    /// Seconds between swings.
    speed: f64,
    /// Attack power: each point adds 0.052% of `min_damage` to the swing, whatever its `speed`.
    #[serde(default)]
    attack_power: f64,
}

/// A Mage's or Warlock's choice: the names a request can use, the engine's, the level it is learned
/// at and its ranks, one of which `known_spells` must list.
/// Molten Armor, Fel Armor and the Felguard have engine names but do nothing, so they are not here.
type Choice = (&'static [&'static str], &'static str, u32, &'static [u32]);

const MAGE_ARMORS: &[Choice] = &[
    (
        &["Ice Armor", "Frost Armor"],
        "MageArmorFrostArmor",
        30,
        &[7302, 7320, 10219, 10220],
    ),
    (
        &["Mage Armor"],
        "MageArmorMageArmor",
        34,
        &[6117, 22782, 22783],
    ),
];
const WARLOCK_ARMORS: &[Choice] = &[(
    &["Demon Armor"],
    "DemonArmor",
    20,
    &[706, 1086, 11733, 11734, 11735],
)];
const PRIEST_ARMORS: &[Choice] = &[(
    &["Inner Fire"],
    "InnerFire",
    12,
    &[588, 7128, 602, 1006, 10951, 10952],
)];
const DEMONS: &[Choice] = &[
    (&["Imp"], "Imp", 1, &[688]),
    (&["Voidwalker"], "Voidwalker", 10, &[697]),
    (&["Succubus"], "Succubus", 20, &[712]),
    (&["Felhunter"], "Felhunter", 30, &[691]),
];

/// The Shaman weapon imbues, with ForeverDB's learned levels and spell ranks
/// (https://foreverdb.net/data/classes.json).
const SHAMAN_IMBUES: &[Choice] = &[
    (
        &["Rockbiter", "Rockbiter Weapon"],
        "RockbiterWeapon",
        1,
        &[8017, 8018, 8019, 10399, 16314, 16315, 16316],
    ),
    (
        &["Flametongue", "Flametongue Weapon"],
        "FlametongueWeapon",
        10,
        &[8024, 8027, 8030, 16339, 16341, 16342],
    ),
    (
        &["Frostbrand", "Frostbrand Weapon"],
        "FrostbrandWeapon",
        20,
        &[8033, 8038, 10456, 16355, 16356],
    ),
    (
        &["Windfury", "Windfury Weapon"],
        "WindfuryWeapon",
        30,
        &[8232, 8235, 10486, 16362],
    ),
];

/// The Rogue weapon poisons, with the client rows' learned levels
/// (`classes/rogue/prepare/poisons.rs`). Poisons are crafted consumables, never listed in an
/// exported spellbook, so `known_spells` does not gate them and level decides. Each engine
/// value is the consumable imbue ID.
const ROGUE_IMBUES: &[Choice] = &[
    (&["Instant", "Instant Poison"], "26891", 20, &[]),
    (&["Deadly", "Deadly Poison"], "27186", 30, &[]),
    (&["Wound", "Wound Poison"], "27188", 32, &[]),
];

const HUNTER_PETS: &[&str] = &[
    "Cat",
    "WindSerpent",
    "Wolf",
    "Bat",
    "Bear",
    "Owl",
    "Boar",
    "CarrionBird",
    "Crab",
    "Crocolisk",
    "Gorilla",
    "Hyena",
    "Raptor",
    "Scorpid",
    "Spider",
    "Tallstrider",
    "Turtle",
];

/// The most targets the engine fights at once (`core::fight::MAX_TARGETS`).
const MAX_TARGETS: u32 = 5;

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Rotation {
    Preset(Preset),
    List(Vec<Value>),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Preset {
    Levelling,
}

#[derive(Deserialize)]
pub(super) struct Request<R = Rotation> {
    class: String,
    race: Option<String>,
    level: u32,
    spec: Option<String>,
    talents: Option<Vec<talents::Row>>,
    talents_string: Option<String>,
    #[serde(default)]
    talent_head_start: i64,
    pub(super) known_spells: Option<Vec<u32>>,
    pub(super) gear: Option<Vec<u32>>,
    /// The sheet `forever-sim sheet` returned for this class, race, level and talents.
    #[serde(rename = "characterSheet", alias = "character_sheet")]
    pub(super) character_sheet: Option<Value>,
    target_level: Option<u32>,
    #[serde(default)]
    pub(super) target_freezable: bool,
    fight_length: Option<u32>,
    iterations: Option<u32>,
    seed: Option<u64>,
    rotation: Option<R>,
    targets: Option<u32>,
    debuffs: Option<Vec<String>>,
    target_swing: Option<TargetSwing>,
    /// Whether the player stands behind the target, where it can't parry or block.
    #[serde(default)]
    behind_target: bool,
    /// Whether the target's health falls evenly to nothing over the fight, so the last fifth is
    /// Execute's. Without it the target stays at full health.
    #[serde(default)]
    execute_phase: bool,
    /// The armor spell a Mage, Priest or Warlock has up, none when left out.
    pub(super) armor: Option<String>,
    /// The demon a Warlock has out, none when left out.
    summon: Option<String>,
    /// The tamed pet a Hunter has out, none when left out.
    pet: Option<String>,
    /// Whether `summon` was sacrificed before the pull, for Demonic Sacrifice.
    #[serde(default)]
    sacrifice_summon: bool,
    /// The other demon sacrificed before the pull, for Demonic Pact.
    pact_sacrifice: Option<String>,
    /// The imbue on the main hand weapon (a Shaman Enhancement imbue or a Rogue poison), none when
    /// left out.
    imbue_mh: Option<String>,
    /// The imbue on the off hand weapon (a Shaman Enhancement imbue or a Rogue poison), none when
    /// left out.
    imbue_oh: Option<String>,
}

impl Request {
    pub(super) fn from_json(input: &[u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(input).map_err(|error| {
            #[derive(Deserialize)]
            struct PresetRequest {
                rotation: Preset,
            }
            if let Ok(PresetRequest {
                rotation: Preset::Levelling,
            }) = serde_json::from_slice(input)
            {
                return error;
            }
            // Preserve the error and its byte position for the legacy array form.
            serde_json::from_slice::<Request<Vec<Value>>>(input)
                .err()
                .unwrap_or(error)
        })
    }

    /// Whether the request sets up its targets, and so reads threat and damage taken back.
    pub(super) fn describes_targets(&self) -> bool {
        self.targets.is_some() || self.target_swing.is_some()
    }

    /// The engine's class options, including defaults only for the named preset, plus a
    /// Shaman's off-hand imbue and a Rogue's poison consumables when requested.
    fn class_options(
        &self,
        class: &str,
        spec: &str,
        levelling: bool,
        known_spells: Option<&[u32]>,
    ) -> Result<(Value, Option<&'static str>, Option<Value>), Error> {
        let (armors, demons): (_, &[Choice]) = match class {
            "ClassMage" => (MAGE_ARMORS, &[]),
            "ClassPriest" => (PRIEST_ARMORS, &[]),
            "ClassWarlock" => (WARLOCK_ARMORS, DEMONS),
            _ => (&[][..], &[]),
        };
        let (armor, summon) = match (levelling, class) {
            (true, "ClassMage") => (Some("Ice Armor"), None),
            (true, "ClassWarlock") => (
                Some("Demon Armor"),
                Some(if self.level < 20 {
                    "Voidwalker"
                } else {
                    "Succubus"
                }),
            ),
            _ => (None, None),
        };
        let mut options = json!({});
        for (field, option, requested, default, choices) in [
            (
                "armor",
                if class == "ClassMage" {
                    "defaultMageArmor"
                } else {
                    "armor"
                },
                &self.armor,
                armor,
                armors,
            ),
            ("summon", "summon", &self.summon, summon, demons),
            (
                "pact_sacrifice",
                "pactSacrifice",
                &self.pact_sacrifice,
                None,
                demons,
            ),
        ] {
            let Some(value) = requested.as_deref().or(default) else {
                continue;
            };
            let refuse = |reason: String| Err(Error::new(field, reason));
            let Some((_, name, level, ranks)) = choices
                .iter()
                .find(|(names, ..)| names.iter().any(|name| key(name) == key(value)))
            else {
                return refuse(format!("unknown {class} {field} {value:?}"));
            };
            if self.level < *level {
                if requested.is_none() {
                    continue;
                }
                return refuse(format!(
                    "{value:?} is learned at level {level}, the character is {}",
                    self.level
                ));
            }
            if let Some(known) = known_spells {
                if !ranks.iter().any(|rank| known.contains(rank)) {
                    if requested.is_none() {
                        continue;
                    }
                    return refuse(format!("known_spells has no rank of {value:?}"));
                }
            }
            options[option] = json!(name);
        }
        let default_pet = (levelling && class == "ClassHunter").then_some("Cat");
        if let Some(pet) = self.pet.as_deref().or(default_pet) {
            let name = key(pet);
            let family = HUNTER_PETS
                .iter()
                .find(|family| class == "ClassHunter" && key(family) == name)
                .ok_or_else(|| Error::new("pet", format!("unknown {class} pet {pet:?}")))?;
            options["petType"] = json!(family);
            options["petUptime"] = json!(1.0);
            options["petAttackSpeed"] = json!("Two");
        }
        if self.sacrifice_summon {
            if self.summon.is_none() {
                return Err(Error::new(
                    "sacrifice_summon",
                    "sacrifice_summon needs a summon",
                ));
            }
            options["sacrificeSummon"] = json!(true);
        }
        let imbues: &[Choice] = match class {
            "ClassShaman" => SHAMAN_IMBUES,
            "ClassRogue" => ROGUE_IMBUES,
            _ => &[],
        };
        let mut imbue_oh = None;
        let mut consumables = serde_json::Map::new();
        for (field, requested) in [("imbue_mh", &self.imbue_mh), ("imbue_oh", &self.imbue_oh)] {
            let Some(value) = requested.as_deref() else {
                continue;
            };
            let refuse = |reason: String| Err(Error::new(field, reason));
            let Some((_, name, level, ranks)) = imbues
                .iter()
                .find(|(names, ..)| names.iter().any(|name| key(name) == key(value)))
            else {
                return refuse(format!("unknown {class} {field} {value:?}"));
            };
            if self.level < *level {
                return refuse(format!(
                    "{value:?} is learned at level {level}, the character is {}",
                    self.level
                ));
            }
            if let Some(known) = known_spells {
                if !ranks.is_empty() && !ranks.iter().any(|rank| known.contains(rank)) {
                    return refuse(format!("known_spells has no rank of {value:?}"));
                }
            }
            if class == "ClassRogue" {
                let id: i32 = name.parse().expect("rogue poison imbue ID");
                let target = if field == "imbue_oh" {
                    "ohImbueId"
                } else {
                    "mhImbueId"
                };
                consumables.insert(target.into(), json!(id));
            } else {
                if spec != "enhancementShaman" {
                    let hand = if field == "imbue_oh" {
                        "an off-hand"
                    } else {
                        "a main-hand"
                    };
                    return refuse(format!(
                        "{hand} imbue is only for an enhancement shaman, not {spec:?}"
                    ));
                }
                if field == "imbue_oh" {
                    imbue_oh = Some(*name);
                } else {
                    options["imbueMh"] = json!(name);
                }
            }
        }
        let consumables = (!consumables.is_empty()).then_some(Value::Object(consumables));
        Ok((options, imbue_oh, consumables))
    }

    /// Refuse a Rogue poison on a hand that holds no weapon.
    /// Checked after `sheet::wear` so equipment coming from `characterSheet` is read too.
    pub(super) fn check_imbue_weapons(&self, proto: &Value) -> Result<(), Error> {
        let player = &proto["raid"]["parties"][0]["players"][0];
        let mh = player["consumables"].get("mhImbueId").is_some();
        let oh = player["consumables"].get("ohImbueId").is_some();
        if !mh && !oh {
            return Ok(());
        }
        let (has_mh, has_oh) = forever_engine::levelling::has_weapons(&player["equipment"])?;
        if mh && !has_mh {
            return Err(Error::new(
                "imbue_mh",
                "a main-hand imbue needs a main-hand weapon",
            ));
        }
        if oh && !has_oh {
            return Err(Error::new(
                "imbue_oh",
                "an off-hand imbue needs an off-hand weapon",
            ));
        }
        Ok(())
    }

    fn levelling_rotation(&self, class: &str, talents: &str) -> Result<Value, Error> {
        let spec = self.spec.as_deref().unwrap_or("dps");
        let (apl, later_spell, minimum_level) = match (class, key(spec).as_str()) {
            ("ClassPriest", "shadow" | "dps") if talents.bytes().any(|c| c > b'0') => (
                include_str!("../../../presets/priest/dps/levelling.apl.json"),
                19280, // Devouring Plague
                20,
            ),
            ("ClassMage", "frost" | "dps") => (
                include_str!("../../../presets/mage/dps/levelling.apl.json"),
                12472, // Cold Snap
                34,
            ),
            ("ClassWarlock", "affliction" | "dps") => (
                include_str!("../../../presets/warlock/dps/levelling.apl.json"),
                11700, // Drain Life
                30,
            ),
            ("ClassHunter", "beastmastery" | "dps") => (
                include_str!("../../../presets/hunter/dps/levelling.apl.json"),
                0,
                0,
            ),
            ("ClassRogue", "combat" | "dps") => (
                include_str!("../../../presets/rogue/dps/levelling.apl.json"),
                0,
                0,
            ),
            _ => {
                return Err(Error::new(
                    "rotation",
                    format!("no levelling rotation for {} spec {spec:?}", self.class),
                ))
            }
        };
        let mut rotation: Value = serde_json::from_str(apl).map_err(|error| {
            Error::new(
                "rotation",
                format!("invalid embedded levelling preset: {error}"),
            )
        })?;
        if self.level < minimum_level {
            if let Some(actions) = rotation["priorityList"].as_array_mut() {
                actions.retain(|line| {
                    line.pointer("/action/castSpell/spellId/spellId")
                        .and_then(Value::as_u64)
                        != Some(later_spell)
                });
            }
        }
        if class == "ClassPriest" {
            let layout = forever_engine::levelling::talent_layout(class).unwrap();
            let shadow = talents.split('-').nth(2).unwrap_or_default();
            let points = |name: &str| {
                let index = layout[2]
                    .iter()
                    .position(|slot| slot.field == name)
                    .unwrap();
                shadow
                    .chars()
                    .nth(index)
                    .and_then(|c| c.to_digit(10))
                    .unwrap_or(0)
            };
            for line in rotation["priorityList"].as_array_mut().unwrap().iter_mut() {
                if line["action"]["multidot"].is_object() {
                    let duration = 18 + 3 * points("improved_shadow_word_pain");
                    line["action"]["condition"]["cmp"]["rhs"]["const"]["val"] =
                        json!(format!("{duration}s"));
                }
            }
            for list in ["prepullActions", "priorityList"] {
                rotation[list].as_array_mut().unwrap().retain(|line| {
                    match line["action"]["castSpell"]["spellId"]["spellId"].as_u64() {
                        Some(18807) => self.level >= 22 && points("mind_flay") > 0,
                        Some(15286) => {
                            self.level >= 27
                                && self.targets.unwrap_or(1) > 1
                                && points("vampiric_embrace") > 0
                        }
                        Some(1309636) => self.execute_phase && self.level >= 32,
                        Some(15473) => self.level >= 42 && points("shadowform") > 0,
                        _ => true,
                    }
                });
            }
        }
        if class == "ClassRogue" {
            // The guide's Shank rule is "won't overflow your bar": rank two with no
            // Flash of Steel nets 20 Energy, so the preset casts below 80. Each Flash of
            // Steel point adds 3 to what a cast brings back, so the same rule lowers the
            // threshold by 3 a point (65 with five). Each Vigor point adds 5 to the bar
            // itself, so it raises the threshold by 5 a point. Combat is the second tree
            // and Flash of Steel its eighteenth talent in the decoded string; Vigor is
            // Assassination's seventh.
            let flash = talents
                .split('-')
                .nth(1)
                .and_then(|tree| tree.chars().nth(17))
                .and_then(|digit| digit.to_digit(10))
                .unwrap_or(0);
            let vigor = talents
                .split('-')
                .next()
                .and_then(|tree| tree.chars().nth(6))
                .and_then(|digit| digit.to_digit(10))
                .unwrap_or(0);
            if flash > 0 || vigor > 0 {
                if let Some(actions) = rotation["priorityList"].as_array_mut() {
                    for line in actions.iter_mut() {
                        if line
                            .pointer("/action/castSpell/spellId/spellId")
                            .and_then(Value::as_u64)
                            == Some(1329549)
                        {
                            line["action"]["condition"]["cmp"]["rhs"]["const"]["val"] =
                                json!((80 - 3 * flash + 5 * vigor).to_string());
                        }
                    }
                }
            }
            // The guide's level for each step: Shank from 24 (1329283; the preset names
            // rank 2, 1329549), Blade Flurry from 32 and Adrenaline Rush from 42. Their
            // spells are registered at any level, so the preset lines have to go before.
            for (spell, level) in [(1329549, 24), (13877, 32), (13750, 42)] {
                if self.level < level {
                    if let Some(actions) = rotation["priorityList"].as_array_mut() {
                        actions.retain(|line| {
                            line.pointer("/action/castSpell/spellId/spellId")
                                .and_then(Value::as_u64)
                                != Some(spell)
                        });
                    }
                }
            }
        }
        Ok(rotation)
    }

    pub(super) fn to_protojson(&self) -> Result<(Value, bool), Error> {
        let class_key = key(&self.class);
        let class = CLASSES
            .iter()
            .find(|class| key(class.name) == class_key || key(&class.name[5..]) == class_key)
            .ok_or_else(|| Error::new("class", format!("unknown class {:?}", self.class)))?;
        let race = match &self.race {
            Some(race) => {
                let race_key = key(race);
                (1..)
                    .map_while(|number| enum_name("proto.Race", number))
                    .find(|name| key(name) == race_key || key(&name[4..]) == race_key)
                    .ok_or_else(|| Error::new("race", format!("unknown race {race:?}")))?
            }
            None => class.default_race,
        };
        let spec = match &self.spec {
            Some(spec) => {
                let spec_key = key(spec);
                class
                    .specs
                    .iter()
                    .find(|(field, aliases)| {
                        key(field) == spec_key || aliases.iter().any(|alias| key(alias) == spec_key)
                    })
                    .ok_or_else(|| {
                        Error::new("spec", format!("unknown {} spec {spec:?}", class.name))
                    })?
                    .0
            }
            None => class.specs[0].0,
        };
        if !(10..=60).contains(&self.level) {
            return Err(Error::new("level", "level must be 10..=60"));
        }
        let target_level = self.target_level.unwrap_or(self.level);
        let armor = target_level
            .checked_sub(10)
            .and_then(|index| number_at(LEVELLING, "var mobArmor = [...]float64{", index as usize))
            .ok_or_else(|| Error::new("target_level", "target level must be 10..=62"))?;
        let fight_length = self.fight_length.unwrap_or(30);
        if fight_length == 0 {
            return Err(Error::new("fight_length", "fight length must be positive"));
        }
        let iterations = self.iterations.unwrap_or(100);
        if iterations == 0 || iterations > i32::MAX as u32 {
            return Err(Error::new(
                "iterations",
                "iterations must fit in a positive int32",
            ));
        }
        let head_start = u32::try_from(self.talent_head_start)
            .ok()
            .filter(|levels| *levels <= 5)
            .ok_or_else(|| Error::new("talent_head_start", "talent_head_start must be 0..=5"))?;
        let talents = match (&self.talents, &self.talents_string) {
            (Some(_), Some(_)) => {
                return Err(Error::new(
                    "talents",
                    "provide talents or talents_string, not both",
                ))
            }
            (None, Some(raw)) => talents::decode(class.name, self.level, head_start, raw)?,
            (Some(rows), None) => talents::encode(class.name, self.level, head_start, rows)?,
            (None, None) => String::new(),
        };
        let spells = self.known_spells.as_deref().unwrap_or_default();
        if spells.iter().any(|&id| id == 0 || id > i32::MAX as u32) {
            return Err(Error::new(
                "known_spells",
                "spell IDs must fit in a positive int32",
            ));
        }
        let (rotation, auto_attack, levelling) = match &self.rotation {
            Some(Rotation::Preset(Preset::Levelling)) => {
                (self.levelling_rotation(class.name, &talents)?, false, true)
            }
            rotation => {
                let mut actions = match rotation {
                    Some(Rotation::List(actions)) => actions.clone(),
                    _ => spells
                        .iter()
                        .map(|&spell| json!({"action": {"castSpell": {"spellId": {"spellId": spell}}}}))
                        .collect::<Vec<_>>(),
                };
                if class.name == "ClassWarrior" {
                    actions.iter_mut().for_each(tag_whirlwind);
                }
                (
                    json!({"type": "TypeAPL", "priorityList": actions}),
                    actions.is_empty(),
                    false,
                )
            }
        };
        let equipment: Vec<_> = self
            .gear
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|id| json!({"id": id}))
            .collect();
        let mut player = json!({
            "name": "Levelling",
            "class": class.name, "race": race, "level": self.level,
            "talentsString": talents, "inFrontOfTarget": !self.behind_target,
            "equipment": {"items": equipment},
            "rotation": rotation
        });
        let mut levelling_book = self.known_spells.as_ref().filter(|_| levelling).cloned();
        if let Some(book) = &mut levelling_book {
            book.retain(|&id| {
                forever_engine::levelling::trainer_spell_level(id)
                    .is_none_or(|level| level <= self.level)
            });
        }
        let known_spells = levelling_book.as_deref().or(self.known_spells.as_deref());
        let (class_options, imbue_oh, consumables) =
            self.class_options(class.name, spec, levelling, known_spells)?;
        let mut spec_options = json!({"classOptions": class_options});
        let shadow_levelling = levelling && class.name == "ClassPriest";
        if shadow_levelling && self.level >= 12 {
            spec_options["classOptions"]["armor"] = json!("InnerFire");
        }
        if let Some(imbue_oh) = imbue_oh {
            spec_options["imbueOh"] = json!(imbue_oh);
        }
        player[spec] = json!({"options": spec_options});
        if let Some(consumables) = consumables {
            player["consumables"] = consumables;
        }
        if let Some(spells) = known_spells {
            player["knownSpells"] = json!(spells);
        }
        if self.level < 60 {
            let mut sheet = sheet(class.name, self.level)?;
            // The engine takes the sheet's crit as the whole of it, talents included, and solves
            // crit per agility and intellect from the rest. A crit talent left out here would
            // cancel itself out.
            let points = |tree: usize, talent: usize| {
                let digits = talents.split('-').nth(tree)?;
                Some(f64::from(digits.chars().nth(talent)?.to_digit(10)?))
            };
            let (melee, spell) = match class.name {
                "ClassWarrior" => (points(1, 1).unwrap_or(0.0), 0.0), // Cruelty
                "ClassDruid" => {
                    let majesty = 2.0 * points(0, 4).unwrap_or(0.0); // Nature's Majesty
                    (majesty, majesty)
                }
                "ClassHunter" => {
                    let lethal_attacks = points(1, 2).unwrap_or(0.0);
                    (lethal_attacks, lethal_attacks)
                }
                "ClassPaladin" => {
                    let conviction = 2.0 * points(2, 3).unwrap_or(0.0); // Conviction
                    (conviction, conviction)
                }
                "ClassRogue" => {
                    let malice = points(0, 2).unwrap_or(0.0); // Malice
                    (malice, malice)
                }
                _ => (0.0, 0.0),
            };
            if class.name == "ClassHunter" {
                // Calibration treats the default sheet's health as the total after talents.
                let survivalist = points(2, 4).unwrap_or(0.0);
                sheet["health"] =
                    json!(sheet["health"].as_f64().unwrap_or(0.0) * (1.0 + 0.02 * survivalist));
                let reflexes = points(2, 16).unwrap_or(0.0);
                if reflexes > 0.0 {
                    let multiplier = 1.0 + 0.03 * reflexes;
                    sheet["attributes"][1] =
                        json!(sheet["attributes"][1].as_f64().unwrap_or(0.0) * multiplier);
                    sheet["meleeCrit"] =
                        json!(sheet["meleeCrit"].as_f64().unwrap_or(0.0) * multiplier);
                }
            }
            if class.name == "ClassShaman" {
                // Calibration treats the default sheet's health as the total after talents.
                let reincarnation = points(2, 5).unwrap_or(0.0);
                if reincarnation > 0.0 {
                    sheet["health"] = json!(
                        sheet["health"].as_f64().unwrap_or(0.0) * (1.0 + 0.02 * reincarnation)
                    );
                }
            }
            if class.name == "ClassWarlock" {
                // Calibration treats the default sheet's mana as the total after talents.
                let vitality = points(1, 6).unwrap_or(0.0);
                sheet["mana"] =
                    json!(sheet["mana"].as_f64().unwrap_or(0.0) * (1.0 + 0.05 * vitality));
            }
            sheet["meleeCrit"] = json!(sheet["meleeCrit"].as_f64().unwrap_or(0.0) + melee);
            let schools = sheet["spellCrit"].as_array_mut().into_iter().flatten();
            for crit in schools {
                *crit = json!(crit.as_f64().unwrap_or(0.0) + spell);
            }
            player["characterSheet"] = sheet;
        }
        let mut stats = [0.0; 31];
        stats[30] = armor;
        let mut raid = json!({"parties": [{"players": [player]}]});
        if shadow_levelling {
            raid["buffs"]["prayerOfFortitude"] = json!(true);
        }
        for debuff in self.debuffs.iter().flatten() {
            match key(debuff).as_str() {
                "huntersmark" => raid["debuffs"]["huntersMark"] = json!(true),
                _ => return Err(Error::new("debuffs", format!("unknown debuff {debuff:?}"))),
            }
        }
        let mut target = json!({"level": target_level, "stats": stats});
        if let Some(swing) = &self.target_swing {
            if swing.min_damage <= 0.0 || swing.max_damage < swing.min_damage {
                return Err(Error::new(
                    "target_swing",
                    "target_swing min_damage must be positive and max_damage no less than it",
                ));
            }
            if !(0.1..=60.0).contains(&swing.speed) {
                return Err(Error::new(
                    "target_swing",
                    "target_swing speed must be 0.1..=60 seconds",
                ));
            }
            if !(0.0..).contains(&swing.attack_power) {
                return Err(Error::new(
                    "target_swing",
                    "target_swing attack_power must be no less than 0",
                ));
            }
            raid["tanks"] = json!([{"type": "Player", "index": 0}]);
            target["tankIndex"] = json!(0);
            target["minBaseDamage"] = json!(swing.min_damage);
            // The engine rolls from the minimum to this share above it.
            target["damageSpread"] = json!(swing.max_damage / swing.min_damage - 1.0);
            target["swingSpeed"] = json!(swing.speed);
            target["stats"][17] = json!(swing.attack_power);
        }
        let targets = self.targets.unwrap_or(1);
        if !(1..=MAX_TARGETS).contains(&targets) {
            return Err(Error::new(
                "targets",
                format!("targets must be 1..={MAX_TARGETS}"),
            ));
        }
        let mut encounter =
            json!({"duration": fight_length, "targets": vec![target; targets as usize]});
        if self.execute_phase {
            // The share of the fight below each health the engine can ask about.
            for percent in [20, 25, 35, 45, 90] {
                encounter[format!("executeProportion{percent}")] =
                    json!(f64::from(percent) / 100.0);
            }
        }
        Ok((
            json!({
                "raid": raid,
                "encounter": encounter,
            "simOptions": {"iterations": iterations, "randomSeed": self.seed.unwrap_or(42) as i64}
            }),
            auto_attack,
        ))
    }
}

/// The engine casts Whirlwind as its main hand strike, tag 1, and has no spell under the bare ID, so
/// an action or condition that names 1680 alone would be dropped without an error.
fn tag_whirlwind(value: &mut Value) {
    // Read as the engine reads it, so `spell_id` or a quoted number counts too.
    let whirlwind = Message::from_json_text("proto.ActionID", &value.to_string())
        .is_ok_and(|id| id.i32("spell_id") == 1680 && id.i32("tag") == 0);
    match value {
        Value::Object(fields) => {
            if whirlwind {
                fields.insert("tag".into(), json!(1));
            }
            fields.values_mut().for_each(tag_whirlwind);
        }
        Value::Array(items) => items.iter_mut().for_each(tag_whirlwind),
        _ => {}
    }
}

pub(super) fn number_at(source: &str, start: &str, index: usize) -> Option<f64> {
    let (_, numbers) = source.split_once(start)?;
    let (numbers, _) = numbers.split_once('}')?;
    numbers.split(',').nth(index)?.trim().parse().ok()
}

fn sheet(class: &str, level: u32) -> Result<Value, Error> {
    let error = || {
        Error::new(
            "character_sheet",
            format!("missing level stats for {class} at {level}"),
        )
    };
    let (_, table) = LEVEL_STATS
        .split_once(&format!("proto.Class_{class}: {{"))
        .ok_or_else(error)?;
    let (table, _) = table.split_once("\n\t},").ok_or_else(error)?;
    let stat = |name: &str| {
        let (_, values) = table.split_once(&format!("{name}:"))?;
        number_at(values, "[51]float64{", (level - 10) as usize)
    };
    let mut attributes = [0.0; 5];
    for (attribute, name) in
        attributes
            .iter_mut()
            .zip(["strength", "agility", "stamina", "intellect", "spirit"])
    {
        *attribute = stat(name).ok_or_else(error)?;
    }
    let contribution =
        |attribute: f64, per_point| attribute.min(20.0) + per_point * (attribute - 20.0).max(0.0);
    let health = stat("health").ok_or_else(error)? + contribution(attributes[2], 10.0);
    let mana = stat("mana").map_or(0.0, |mana| mana + contribution(attributes[3], 15.0));
    let melee_crit = stat("meleeCrit").unwrap_or_default() * attributes[1];
    let spell_crit = stat("spellCrit").unwrap_or_default() * attributes[3];
    let spell_crits = [spell_crit; 6];
    Ok(json!({
        "level": level, "base": attributes, "attributes": attributes,
        "health": health, "mana": mana, "meleeCrit": melee_crit, "spellCrit": spell_crits,
        "equipment": {"items": []}
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translate(value: Value) -> (Value, Value, bool) {
        let request: Request = serde_json::from_value(value).unwrap();
        let (data, auto_attack) = request.to_protojson().unwrap();
        let player = data.pointer("/raid/parties/0/players/0").unwrap().clone();
        (data, player, auto_attack)
    }

    #[test]
    fn translates_all_classes_and_specs() {
        for (class, spec, field) in [
            ("warrior", "fury", "dpsWarrior"),
            ("ClassWarrior", "protection", "protectionWarrior"),
            ("paladin", "ret", "retributionPaladin"),
            ("paladin", "protection", "protectionPaladin"),
            ("paladin", "holy", "holyPaladin"),
            ("hunter", "Beast Mastery", "hunter"),
            ("rogue", "combat", "rogue"),
            ("priest", "shadow", "dpsPriest"),
            ("priest", "holy", "healerPriest"),
            ("shaman", "elemental", "elementalShaman"),
            ("shaman", "enhancement", "enhancementShaman"),
            ("shaman", "restoration", "restorationShaman"),
            ("mage", "frost", "mage"),
            ("warlock", "affliction", "warlock"),
            ("druid", "balance", "balanceDruid"),
            ("druid", "feral-cat", "feralCatDruid"),
            ("druid", "feral-bear", "feralBearDruid"),
            ("druid", "restoration", "restorationDruid"),
        ] {
            let (data, player, _) = translate(json!({"class": class, "spec": spec, "level": 20}));
            assert_eq!(
                player[field]["options"]["classOptions"],
                json!({}),
                "{class}/{spec}"
            );
            assert_eq!(player["characterSheet"]["level"], 20);
            forever_engine::contracts::request::Request::from_json(data.to_string().as_bytes())
                .unwrap();
        }
    }

    #[test]
    fn translates_defaults_and_explicit_spells() {
        let (data, player, auto) = translate(json!({
            "class": "mage", "race": "RaceHuman", "level": 20, "known_spells": [7322, 837], "gear": [25]
        }));
        assert!(!auto);
        assert_eq!(player["knownSpells"], json!([7322, 837]));
        assert_eq!(player["equipment"]["items"], json!([{"id": 25}]));
        assert_eq!(player["characterSheet"]["equipment"]["items"], json!([]));
        assert_eq!(
            player.pointer("/rotation/priorityList/0/action/castSpell/spellId/spellId"),
            Some(&json!(7322))
        );
        assert_eq!(
            player.pointer("/rotation/priorityList/1/action/castSpell/spellId/spellId"),
            Some(&json!(837))
        );
        assert_eq!(
            data.pointer("/encounter/targets/0/stats/30"),
            Some(&json!(852.0))
        );
        assert_eq!(data["encounter"]["duration"], 30);
        assert_eq!(data["simOptions"]["iterations"], 100);
        assert_eq!(data["simOptions"]["randomSeed"], 42);
        assert_eq!(
            player["characterSheet"]["base"],
            player["characterSheet"]["attributes"]
        );
    }

    #[test]
    fn explicit_empty_book_does_not_become_implicit() {
        let (_, explicit, auto) =
            translate(json!({"class": "mage", "level": 20, "known_spells": []}));
        assert!(auto);
        assert_eq!(explicit["knownSpells"], json!([]));
        assert_eq!(explicit["rotation"]["priorityList"], json!([]));
        let (_, implicit, auto) = translate(json!({"class": "mage", "level": 60}));
        assert!(auto);
        assert!(implicit.get("knownSpells").is_none());
        assert!(implicit.get("characterSheet").is_none());
        let result =
            super::super::simulate(br#"{"class":"mage","level":20,"known_spells":[]}"#).unwrap();
        assert!(result.casts.iter().all(|cast| cast.spell_id == 0));
        assert!(!result.casts.is_empty());
        for level in [20, 60] {
            let request = json!({
                "class": "mage", "level": level, "iterations": 1,
                "rotation": [{"action": {"castSpell": {"spellId": {"spellId": 7322}}}}]
            });
            let implicit = super::super::simulate(request.to_string().as_bytes()).unwrap();
            assert!(implicit.casts.iter().any(|cast| cast.spell_id != 0));
            let mut explicit = request;
            explicit["known_spells"] = json!([]);
            let result = super::super::simulate(explicit.to_string().as_bytes());
            if let Ok(result) = result {
                assert!(result.casts.iter().all(|cast| cast.spell_id == 0));
            }
        }
    }

    #[test]
    fn uses_raw_apl_and_raw_talents_unchanged() {
        let apl = json!([{"action": {"castSpell": {"spellId": {"spellId": 205}}}}]);
        let (_, player, auto) = translate(json!({
            "class": "mage", "level": 12, "talents_string": "--003", "rotation": apl
        }));
        assert!(!auto);
        assert_eq!(player["rotation"]["priorityList"], apl);
        assert_eq!(player["talentsString"], "--003");
    }

    #[test]
    fn accepts_fire_talents_in_either_input() {
        for request in [
            json!({"class": "mage", "level": 27, "talents_string": "-5550000001-002"}),
            json!({"class": "mage", "level": 27, "talents": [
                {"tree": "Fire", "talent": "Incineration", "id": 105796, "ranks": 5},
                {"tree": "Fire", "talent": "Accelerant", "id": 105795, "ranks": 5},
                {"tree": "Fire", "talent": "Ignite", "id": 105794, "ranks": 5},
                {"tree": "Fire", "talent": "Improved Scorch", "id": 105788, "ranks": 1},
                {"tree": "Frost", "talent": "Precision", "id": 105778, "ranks": 2}
            ]}),
        ] {
            let request: Request = serde_json::from_value(request).unwrap();
            let (proto, _) = request.to_protojson().unwrap();
            let player = &proto["raid"]["parties"][0]["players"][0];
            assert_eq!(player["talentsString"], "-5550000001-002");
        }
    }

    #[test]
    fn refuses_all_unsupported_talents_by_name() {
        let request: Request = serde_json::from_value(json!({
            "class": "paladin", "level": 10, "talents_string": "-11"
        }))
        .unwrap();
        let error = request.to_protojson().unwrap_err();
        assert_eq!(error.code, "talents");
        assert!(error.message.contains("budget"));
        assert!(error.message.contains("Redoubt"));
        for request in [
            json!({"class": "paladin", "level": 29, "talents_string": "-11"}),
            json!({"class": "paladin", "level": 29, "talents": [
                {"tree": "Protection", "talent": "Divine Intellect", "id": 105332, "ranks": 1},
                {"tree": "Protection", "talent": "Redoubt", "id": 105626, "ranks": 1}
            ]}),
        ] {
            let request: Request = serde_json::from_value(request).unwrap();
            let error = request.to_protojson().unwrap_err();
            assert_eq!(error.code, "unsupported_talents");
            assert_eq!(error.message, "unsupported talents: Redoubt");
        }
    }
}

#[cfg(test)]
#[test]
fn shadow_priority_at_every_level_and_talent_combination() {
    // Exercise the preset directly, including combinations that the point budget
    // would reject upstream. The three toggles are Flay, Embrace and Shadowform.
    for level in 10..=60 {
        for targets in 1..=MAX_TARGETS {
            let input: Request = serde_json::from_value(json!({
                "class":"priest", "spec":"shadow", "level":level, "targets":targets, "execute_phase":true
            }))
            .unwrap();
            for flags in 0..8 {
                for pain in 0..=2 {
                    let flay = flags & 1;
                    let embrace = (flags >> 1) & 1;
                    let form = flags >> 2;
                    let build = format!("--1000{pain}00{flay}00{embrace}00000{form}");
                    let apl = input.levelling_rotation("ClassPriest", &build).unwrap();
                    let mut expected = vec![];
                    if level >= 42 && form == 1 {
                        expected.push(15473);
                    }
                    expected.extend([10901, 10947, 10894]);
                    if level >= 20 {
                        expected.push(19280);
                    }
                    if targets > 1 && level >= 27 && embrace == 1 {
                        expected.push(15286);
                    }
                    if level >= 32 {
                        expected.push(1309636);
                    }
                    expected.extend([10894, 10947]);
                    if level >= 22 && flay == 1 {
                        expected.push(18807);
                    }
                    let mut actual = vec![];
                    for key in ["prepullActions", "priorityList"] {
                        for line in apl[key].as_array().unwrap() {
                            let action = &line["action"];
                            let cast = if action["multidot"].is_object() {
                                assert_eq!(
                                    action["condition"]["cmp"]["rhs"]["const"]["val"],
                                    format!("{}s", 18 + 3 * pain)
                                );
                                &action["multidot"]
                            } else {
                                &action["castSpell"]
                            };
                            actual.push(cast["spellId"]["spellId"].as_u64().unwrap());
                        }
                    }
                    assert_eq!(
                        actual, expected,
                        "level {level}, {targets} targets, {build}"
                    );
                }
            }
        }
    }
}
