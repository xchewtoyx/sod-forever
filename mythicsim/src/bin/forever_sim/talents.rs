use super::{translate::key, Error};
use forever_engine::levelling::talent_layout;
use serde::Deserialize;

const SUPPORTED: &[u32] = &[
    105815, // Wand Specialization, without wand attacks (docs/mechanics.md)
    105813, // Improved Channeling, without Mage pushback (docs/mechanics.md)
    105802, // Arcane Resilience
    105812, // Arcane Subtlety
    105811, // Magic Absorption, resistances only (docs/mechanics.md)
    105810, // Arcane Concentration
    105809, // Missile Barrage
    105808, // Arcane Geometry, without range checks (docs/mechanics.md)
    105807, // Arcane Impact
    105806, // Arcane Blast
    105805, // Arcane Shielding, Mage Armor only (docs/mechanics.md)
    105804, // Improved Counterspell, without silence (docs/mechanics.md)
    105803, // Arcane Meditation
    113627, // Arcane Wrath
    105801, // Presence of Mind
    105800, // Arcane Mind
    105799, // Arcane Instability
    105798, // Arcane Power
    105796, // Incineration
    105795, // Accelerant
    105794, // Ignite
    105793, // Flame Throwing, without a starting distance input (docs/mechanics.md)
    105792, // Impact, without a stun mechanic (docs/mechanics.md)
    105789, // Burning Soul, without Mage pushback (docs/mechanics.md)
    105791, // Improved Flamestrike
    105790, // Pyroblast
    105797, // Improved Fire Blast
    105788, // Improved Scorch
    105787, // Improved Fire Ward, without Fire Ward (docs/mechanics.md)
    105786, // Heating Up
    105785, // Master of Elements
    105784, // Critical Mass
    105783, // Blast Wave, without its daze (docs/mechanics.md)
    105782, // Fire Power
    105781, // Combustion
    105779, // Improved Frostbolt
    105778, // Precision
    105777, // Ice Shards
    105775, // Improved Frost Nova
    105776, // Permafrost, whose slow holds nothing (docs/mechanics.md)
    105772, // Frost Channeling
    105770, // Arctic Reach, whose range no fight tests (docs/mechanics.md)
    105769, // Ice Block, which no Mage casts (docs/mechanics.md)
    105780, // Frost Warding, without its Frost Ward (docs/mechanics.md)
    105774, // Frostbite
    105771, // Improved Blizzard, without its slow (docs/mechanics.md)
    105767, // Ice Lance
    105768, // Shatter
    105765, // Improved Cone of Cold
    105766, // Cold Snap
    105764, // Fingers of Frost
    105763, // Winter's Chill
    105762, // Ice Barrier
    105921, // Improved Life Tap
    105925, // Suppression
    105924, // Improved Corruption
    105923, // Grim Reach, without range checks (docs/mechanics.md)
    105922, // Soul Harvest, without Drain Soul or kills (docs/mechanics.md)
    105920, // Improved Drains, Drain Life only (docs/mechanics.md)
    105919, // Improved Bane of Agony
    105918, // Fel Concentration, without channel pushback (docs/mechanics.md)
    105916, // Amplify Curse, Bane of Agony only (docs/mechanics.md)
    105917, // Pandemic, without Drain Soul (docs/mechanics.md)
    110876, // Malevolence, without Drain Soul (docs/mechanics.md)
    105914, // Nightfall, without Drain Soul (docs/mechanics.md)
    105913, // Curse of Exhaustion, without the spell or target movement (docs/mechanics.md)
    105912, // Siphon Life
    105911, // Soul Siphon, without Drain Soul (docs/mechanics.md)
    105910, // Shadow Mastery, without Drain Soul or Drain Mana (docs/mechanics.md)
    105909, // Wrack
    105905, // Improved Health Funnel, without Health Funnel (docs/mechanics.md)
    105908, // Improved Imp, without Fire Shield (docs/mechanics.md)
    105907, // Demonic Embrace
    105906, // Unholy Power
    105902, // Demonic Aegis
    105904, // Improved Voidwalker, without its affected spells (docs/mechanics.md)
    105903, // Fel Vitality
    105899, // Demonic Energies, without pet healing (docs/mechanics.md)
    105901, // Improved Sayaad, Lash of Pain only (docs/mechanics.md)
    105900, // Demonic Sacrifice
    105898, // Master Summoner, without summoning casts (docs/mechanics.md)
    105897, // Decimation, without a compact CLI execute phase (docs/mechanics.md)
    105895, // Fel Domination, without summoning casts (docs/mechanics.md)
    105896, // Demonic Brand
    105894, // Improved Felhunter, without its affected spells (docs/mechanics.md)
    105892, // Soul Link
    105893, // Demonic Knowledge
    105891, // Master Demonologist
    105890, // Demonic Pact
    105881, // Destructive Reach, without radius and a starting distance input (docs/mechanics.md)
    105889, // Improved Shadow Bolt
    105888, // Bane
    105885, // Molten Skin
    105887, // Cataclysm
    105886, // Aftermath, without Conflagrate's daze (docs/mechanics.md)
    105883, // Ruin
    105884, // Shadowburn, without Soul Shards (docs/mechanics.md)
    105882, // Intensity, without Warlock pushback (docs/mechanics.md)
    105879, // Agonizing Flames
    105880, // Conflagrate
    105878, // Pyroclasm, without its stun (docs/mechanics.md)
    105876, // Bane of Havoc
    105877, // Fire and Brimstone
    105875, // Shadow and Flame, without Soul Shards (docs/mechanics.md)
    105874, // Incinerate
    104960, // Deadly Aspects
    104976, // Endurance Training, pet health only (FOREVER.md)
    104975, // Focused Fire
    104974, // Improved Aspect of the Monkey, without Aspect of the Monkey (FOREVER.md)
    104972, // Improved Revive Pet, without Revive Pet (FOREVER.md)
    104973, // Pathfinding, without Aspect of the Cheetah or Pack (FOREVER.md)
    104970, // Bestial Swiftness, without its movement bonus (FOREVER.md)
    104969, // Unleashed Fury
    104968, // Improved Mend Pet, without Mend Pet (docs/mechanics.md)
    104967, // Ferocity
    104966, // Summon Hawk
    104965, // Spirit Bond, without health regeneration (docs/mechanics.md)
    104964, // Intimidation
    104963, // Bestial Discipline
    104962, // Frenzy
    104961, // Bestial Wrath
    105013, // Hawk Eye, without a compact starting distance input (docs/mechanics.md)
    105012, // Improved Concussive Shot, without Concussive Shot (docs/mechanics.md)
    105011, // Lethal Attacks
    110870, // Improved Stings, Serpent Sting only (docs/mechanics.md)
    105009, // Efficiency
    105008, // Careful Aim
    105005, // Rapid Killing, Rapid Fire cooldown only (docs/mechanics.md)
    105006, // Improved Arcane Shot
    105007, // Lone Wolf
    105004, // Trueshot Aura
    105002, // Mortal Shots
    104999, // Rapid Recuperation, Serpent Sting proc only (docs/mechanics.md)
    105001, // Barrage
    105000, // Scatter Shot, without disorient (docs/mechanics.md)
    104998, // Ranged Weapon Specialization
    104997, // Sniper Shot, without its temporary range buff (docs/mechanics.md)
    104996, // Improved Tracking
    104995, // Deflection
    104994, // Entrapment, whose root has no effect (docs/mechanics.md)
    104993, // Savage Strikes
    104992, // Survivalist
    104990, // Improved Wing Clip, whose root has no effect (docs/mechanics.md)
    104991, // Clever Traps, damage only (docs/mechanics.md)
    104987, // Surefooted, hit only (docs/mechanics.md)
    104986, // Deterrence, without a cast (docs/mechanics.md)
    104988, // Survival Tactics
    110861, // Predator's Edge
    104989, // Counterattack, without a cast (docs/mechanics.md)
    104983, // Resourcefulness
    104985, // Expose Prey
    110860, // Survivalist's Discipline, trap cooldowns (docs/mechanics.md)
    104981, // Strider Kick
    110859, // Lightning Reflexes
    104984, // Lacerating Strikes
    105958, // Improved Heroic Strike
    105957, // Deflection
    105956, // Improved Rend
    105955, // Improved Charge
    105954, // Improved Tactical Mastery
    105952, // Improved Overpower
    105951, // Anger Management
    105950, // Deep Wounds
    105949, // Spearing Strike
    105948, // Two-Handed Weapon Specialization
    105947, // Impale
    110524, // Bloodthrill
    105945, // Sweeping Strikes
    105944, // Weaponmaster
    110858, // Improved Slam
    105942, // Improved Hamstring
    105941, // Mortal Strike
    105938, // Booming Voice
    105939, // Cruelty
    110857, // Lingering Rage
    105937, // Unbridled Wrath
    105953, // Furious Precision
    105935, // Piercing Howl
    105934, // Blood Craze
    105931, // Enrage
    105933, // Dual Wield Specialization
    113636, // Reckless Swings
    105932, // Improved Execute
    105978, // Improved Berserker Rage
    105927, // Death Wish
    113569, // Gore Drinker, without its healing (docs/mechanics.md)
    105926, // Improved Intercept
    105977, // Improved Whirlwind
    105928, // Flurry
    105930, // Bloodthirst, without its movement speed (docs/mechanics.md)
    105974, // Improved Bloodrage
    105976, // Shield Specialization
    113570, // Iron Will, which no encounter tests (docs/mechanics.md)
    105975, // Anticipation
    105969, // Improved Revenge
    105972, // Improved Thunder Clap
    105970, // Last Stand
    105971, // Master of Defense
    105967, // Improved Disarm, whose Disarm weakens nothing (docs/mechanics.md)
    110856, // Defiance
    105968, // Improved Sunder Armor
    105966, // Vanguard, for a Charge before the pull (docs/mechanics.md)
    105963, // Improved Shield Bash, whose silence stops nothing (docs/mechanics.md)
    105964, // Improved Shield Wall
    105965, // Concussion Blow, whose stun stops nothing (docs/mechanics.md)
    105961, // Focused Rage
    105962, // Bastion
    105959, // Shield Slam
    104923, // Starlight Wrath
    104924, // Genesis
    104925, // Moonglow
    104931, // Moon and Stars
    104927, // Nature's Majesty
    104929, // Nature's Reach
    104926, // Improved Entangling Roots, whose spell no Druid casts (docs/mechanics.md)
    104928, // Nature's Splendor
    104930, // Insect Swarm
    104932, // Vengeance
    104933, // Improved Starfire, whose stun stops nothing (docs/mechanics.md)
    110844, // Overgrowth, whose spell no Druid casts (docs/mechanics.md)
    104934, // Nature's Grace
    104935, // Eclipse
    104936, // Dreamstate, which needs an ally to Innervate (docs/mechanics.md)
    104937, // Moonkin Form
    104957, // Nature's Focus
    104958, // Heart of the Wild
    104922, // Naturalist
    104920, // Reflection
    104919, // Natural Shapeshifter
    104917, // Subtlety
    104916, // Gift of Nature
    104918, // Bloom
    104915, // Tranquil Spirit
    104914, // Improved Rejuvenation
    104912, // Swiftmend
    104921, // Nature's Swiftness
    104911, // Living Spirit
    104909, // Improved Tranquility
    104913, // Improved Regrowth
    104910, // Wild Growth
    104938, // Ferocity
    104939, // Furor
    104943, // Feral Swiftness
    104940, // Feral Instinct
    104941, // Brutal Impact
    104942, // Thick Hide
    104945, // Shredding Attacks
    104948, // Savage Fury
    104944, // Feral Charge
    104946, // Sharpened Claws
    104952, // Predatory Strikes
    104949, // Lacerate
    104951, // Predatory Discipline
    104947, // Blood Frenzy
    104955, // Leader of the Pack
    104950, // Natural Instinct
    104953, // Rend and Tear
    104954, // Natural Reaction
    104956, // Primal Bite
    113563, // Shifting Power
    105335, // Spiritual Focus, without pushback on its heals (docs/mechanics.md)
    113630, // Divine Strength
    105333, // Healing Light
    110871, // Reverence
    105334, // Improved Seals
    105327, // Purifying Power
    105325, // Divine Favor
    105329, // Illumination
    105704, // Holy Conduit
    105324, // Divine Precision
    110873, // Infusion of Light
    105330, // Oath of Light
    110872, // Consecrated Ground
    105323, // Holy Shock
    113631, // Boundless Light
    105321, // Holy Power
    105320, // Light's Vigil
    105332, // Divine Intellect
    105638, // Precision
    105707, // Deflection
    105706, // Benediction
    105705, // Improved Judgement
    105703, // Conviction
    105701, // Sanctified Judgement
    105702, // Vindication
    105331, // Unyielding Faith, which no encounter tests (docs/mechanics.md)
    105696, // Seal of Command
    105699, // Pursuit of Justice, for a player who never moves (docs/mechanics.md)
    105698, // Eye for an Eye
    105700, // Sacred Arbiter
    105697, // Two-Handed Weapon Specialization
    113629, // Turn Evil, whose Turn Undead no Paladin casts (docs/mechanics.md)
    105694, // Repentance, which no Paladin casts (docs/mechanics.md)
    105693, // Vengeance
    110882, // Champion of the Light
    105692, // Unsealed Wrath
    104773, // Convection
    104772, // Concussion
    104769, // Elemental Devastation
    104767, // Reverberation
    104771, // Elemental Alacrity
    104770, // Call of Flame
    104768, // Elemental Focus
    104765, // Elemental Warding
    104764, // Trial by Fire
    104763, // Eye of the Storm, without Shaman pushback (docs/mechanics.md)
    104762, // Earthbound, without Earthbind Totem or movement (docs/mechanics.md)
    104761, // Elemental Reach, without a starting distance input (docs/mechanics.md)
    104760, // Call of Thunder
    104759, // Lightning Overload
    104766, // Elemental Fury
    104758, // Lightning Mastery
    104757, // Earth's Grasp, without Stoneclaw or Earthbind Totem (docs/mechanics.md)
    104753, // Thundering Strikes
    104755, // Mental Dexterity
    104756, // Ancestral Knowledge
    104754, // Guardian Totems, without Stoneskin, Windwall or Grounding Totem (docs/mechanics.md)
    104751, // Improved Lightning Shield
    104749, // Shamanistic Focus
    104750, // Elemental Weapons
    104748, // Anticipation
    104746, // Toughness
    104747, // Flurry
    104743, // Stormstrike
    104752, // Improved Ghost Wolf, without Ghost Wolf (docs/mechanics.md)
    104745, // Spirit Weapons
    104744, // Mental Quickness
    104742, // Improved Stormstrike
    104741, // Maelstrom Weapon
    104740, // Rage of the Farseer
    104739, // Improved Healing Wave
    104729, // Tidal Focus
    104734, // Mindfulness
    104736, // Natural Grace
    104735, // Totemic Focus
    104737, // Improved Reincarnation
    104731, // Ancestral Healing
    104733, // Healing Focus
    104732, // Water Shield
    104738, // Tidal Mastery
    104730, // Restorative Totems
    104728, // Mana Tide Totem
    104727, // Healing Way
    104726, // Nature's Swiftness
    104725, // Purification
    104724, // Riptide
    105832, // Blackout, without stuns
    105824, // Silence, without enemy casts
    105829, // Shadow Reach
    105818, // Darkness
    105819, // Devouring Contagion, mana cost only
    105817, // Shadowform
    105823, // Dark Inspiration
    110854, // Early Demise
    105828, // Improved Psychic Scream, without fear
    105849, // Twin Disciplines
    110853, // Power in Light
    105848, // Silent Resolve
    110852, // Holy Precision
    105837, // Mental Strength
    105842, // Mental Agility
    105843, // Meditation
    105841, // Improved Inner Fire, armor only without charge depletion (docs/mechanics.md)
    105838, // Improved Mana Burn, without Mana Burn (docs/mechanics.md)
    105839, // Soul Warding
    105834, // Penance
    105835, // Renewed Hope
    105840, // Divine Aegis
    105836, // Power Infusion
    105867, // Twilight Focus
    105866, // Improved Renew
    110855, // Holy Specialization
    105864, // Spell Warding
    105863, // Divine Fury
    105862, // Holy Nova
    105861, // Blessed Recovery
    105860, // Inspiration
    105859, // Holy Reach, range only without a starting distance input (docs/mechanics.md)
    105858, // Improved Healing
    105857, // Searing Light
    105856, // Holy Binding
    105855, // Litany of Light
    105854, // Spirit of Redemption, player never dies (docs/mechanics.md)
    105853, // Spiritual Guidance
    105852, // Spiritual Healing
    105851, // Prayer of Mending
    105846, // Improved Power Word: Shield
    105845, // Martyrdom, without Focused Casting
    105844, // Inner Focus
    105850, // Wand Specialization, without wand attacks (docs/mechanics.md)
    110851, // Shadow Focus
    105833, // Spirit Tap, without a kill (docs/mechanics.md)
    105831, // Improved Mind Blast
    105830, // Improved Shadow Word: Pain
    105826, // Mind Flay
    105825, // Improved Mind Flay
    105820, // Vampiric Embrace, healing only (docs/mechanics.md)
    105821, // Shadow Weaving
    105708, // Coup de Grace
    105741, // Efficient Strikes
    113398, // Lightning Reflexes
    105719, // Puncturing Wounds
    105738, // Deflection
    105737, // Precision
    105735, // Riposte
    105759, // Composure
    108100, // Flawless Execution
    105726, // Weapon Expertise
    105730, // Aggression
    113635, // Dual Wield Specialization
    105728, // Blade Flurry
    105727, // Hack and Slash
    105740, // Flash of Steel
    105724, // Adrenaline Rush
    105722, // Malice
    105723, // Remorseless Attacks, after a kill only (docs/mechanics.md)
    105721, // Ruthlessness
    105739, // Improved Slice and Dice
    105720, // Vigor
    105718, // Blood Splatter
    105716, // Lethality
    105715, // Cold Blood
    105713, // Improved Poisons, poisons only (docs/mechanics.md)
    105712, // Venom
    105760, // Opportunity
    105745, // Dirty Deeds
    105757, // Dirty Tricks, Sap and Blind only (docs/mechanics.md)
    105749, // Improved Ambush
    105755, // Initiative
    105752, // Serrated Blades
    105753, // Elusiveness
    105754, // Ghostly Strike
    110867, // Quick Getaway, Sap only (docs/mechanics.md)
    105743, // Premeditation
    105746, // Preparation
    105748, // Hemorrhage
    105750, // Boot Knife
    110866, // Death Mark
    105742, // Improved Gouge
    105717, // Improved Expose Armor
    105714, // Vile Poisons, poisons only (docs/mechanics.md)
    113633, // Relentless Strikes
    105711, // Improved Kidney Shot
    105710, // Seal Fate
    105709, // Mutilate
    105732, // Improved Sprint, movement only (docs/mechanics.md)
    105736, // Endurance
    105761, // Master of Deception, stealth detection only (docs/mechanics.md)
    105756, // Camouflage, stealth only (docs/mechanics.md)
];

#[derive(Deserialize)]
pub(super) struct Row {
    tree: String,
    talent: String,
    id: u32,
    ranks: u32,
}

#[derive(Deserialize)]
struct Tree {
    name: String,
    talents: Vec<Talent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Talent {
    id: u32,
    name: String,
    field_name: String,
    max_points: u32,
    location: Location,
    prereq_location: Option<Location>,
    #[serde(default)]
    prerequisites: Vec<Prerequisite>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Location {
    row_idx: u32,
    col_idx: u32,
}

#[derive(Deserialize)]
struct Prerequisite(u32, u32, #[serde(default)] u8);

macro_rules! tree_data {
    ($class:literal) => {
        include_str!(concat!(
            "../../../../ui/core/talents/trees/",
            $class,
            ".json"
        ))
    };
}

fn trees(class: &str) -> Result<Vec<Tree>, Error> {
    let data = match class {
        "ClassWarrior" => tree_data!("warrior"),
        "ClassPaladin" => tree_data!("paladin"),
        "ClassHunter" => tree_data!("hunter"),
        "ClassRogue" => tree_data!("rogue"),
        "ClassPriest" => tree_data!("priest"),
        "ClassShaman" => tree_data!("shaman"),
        "ClassMage" => tree_data!("mage"),
        "ClassWarlock" => tree_data!("warlock"),
        "ClassDruid" => tree_data!("druid"),
        _ => return Err(Error::new("class", format!("no talent data for {class}"))),
    };
    serde_json::from_str(data).map_err(|err| Error::new("talents", err.to_string()))
}

fn empty_build(data: &[Tree]) -> Vec<Vec<Option<u32>>> {
    data.iter()
        .map(|tree| vec![None; tree.talents.len()])
        .collect()
}

pub(super) fn encode(
    class: &str,
    level: u32,
    head_start: u32,
    rows: &[Row],
) -> Result<String, Error> {
    if rows.is_empty() {
        return Ok(String::new());
    }
    let data = trees(class)?;
    let mut build = empty_build(&data);
    for row in rows {
        let tree_name = key(&row.tree);
        let talent_name = key(&row.talent);
        let mut candidates = data.iter().enumerate().flat_map(|(index, tree)| {
            tree.talents
                .iter()
                .enumerate()
                .map(move |(slot, talent)| (index, slot, tree, talent))
        });
        let found = candidates
            .clone()
            .find(|(_, _, _, talent)| row.id != 0 && row.id == talent.id)
            .or_else(|| {
                candidates.find(|(_, _, tree, talent)| {
                    key(&tree.name) == tree_name && key(&talent.name) == talent_name
                })
            });
        let Some((tree, slot, _, talent)) = found else {
            return Err(Error::new(
                "talents",
                format!(
                    "unknown {class} talent {} / {} ({})",
                    row.tree, row.talent, row.id
                ),
            ));
        };
        if build[tree][slot].replace(row.ranks).is_some() {
            return Err(Error::new(
                "talents",
                format!("duplicate talent {}", talent.name),
            ));
        }
    }
    validate(class, level, head_start, &data, &build)
}

pub(super) fn decode(class: &str, level: u32, head_start: u32, raw: &str) -> Result<String, Error> {
    if raw.is_empty() {
        return Ok(String::new());
    }
    let data = trees(class)?;
    let mut build = empty_build(&data);
    for (index, digits) in raw.split('-').enumerate() {
        let tree = data
            .get(index)
            .ok_or_else(|| Error::new("talents", "too many talent trees"))?;
        for (slot, digit) in digits.chars().enumerate() {
            let talent = tree.talents.get(slot).ok_or_else(|| {
                Error::new("talents", format!("too many talents in {}", tree.name))
            })?;
            let rank = digit.to_digit(10).ok_or_else(|| {
                Error::new(
                    "talents",
                    format!("invalid rank {digit:?} for {}", talent.name),
                )
            })?;
            build[index][slot] = Some(rank);
        }
    }
    validate(class, level, head_start, &data, &build)
}

fn check_rank(talent: &Talent, rank: u32) -> Result<(), Error> {
    let max = talent.max_points.min(9);
    if rank > max {
        return Err(Error::new(
            "talents",
            format!("{} has {rank} ranks, maximum is {max}", talent.name),
        ));
    }
    Ok(())
}

fn check_prerequisites(tree: &Tree, ranks: &[Option<u32>], talent: &Talent) -> Result<(), Error> {
    let mut alternatives = Vec::new();
    let mut met_alternative = false;
    for &Prerequisite(id, rank, required) in &talent.prerequisites {
        let (index, parent) = tree
            .talents
            .iter()
            .enumerate()
            .find(|(_, t)| t.id == id)
            .ok_or_else(|| {
                Error::new(
                    "talents",
                    format!("missing prerequisite data for {}", talent.name),
                )
            })?;
        if parent.location.row_idx > talent.location.row_idx {
            continue;
        }
        let met = ranks[index].unwrap_or(0) >= rank;
        if required != 0 {
            if !met {
                return Err(Error::new(
                    "talents",
                    format!("{} requires {} at rank {rank}", talent.name, parent.name),
                ));
            }
        } else {
            met_alternative |= met;
            alternatives.push(format!("{} at rank {rank}", parent.name));
        }
    }
    if alternatives.is_empty() && talent.prerequisites.is_empty() {
        if let Some(location) = &talent.prereq_location {
            let (index, parent) = tree
                .talents
                .iter()
                .enumerate()
                .find(|(_, t)| &t.location == location)
                .ok_or_else(|| {
                    Error::new(
                        "talents",
                        format!("missing prerequisite data for {}", talent.name),
                    )
                })?;
            met_alternative = parent.location.row_idx <= talent.location.row_idx
                && ranks[index].unwrap_or(0) >= parent.max_points;
            alternatives.push(format!("{} at rank {}", parent.name, parent.max_points));
        }
    }
    if !alternatives.is_empty() && !met_alternative {
        return Err(Error::new(
            "talents",
            format!("{} requires {}", talent.name, alternatives.join(" or ")),
        ));
    }
    Ok(())
}

fn validate(
    class: &str,
    level: u32,
    head_start: u32,
    data: &[Tree],
    build: &[Vec<Option<u32>>],
) -> Result<String, Error> {
    let unsupported = data
        .iter()
        .zip(build)
        .flat_map(|(tree, ranks)| allocated(tree, ranks))
        .filter(|(talent, _)| !SUPPORTED.contains(&talent.id))
        .map(|(talent, _)| talent.name.as_str())
        .collect::<Vec<_>>();
    let refusal = (!unsupported.is_empty())
        .then(|| format!("unsupported talents: {}", unsupported.join(", ")));
    let spent = match check_legal(class, level, head_start, data, build) {
        Ok(spent) => spent,
        Err(mut error) => {
            if let Some(refusal) = refusal {
                error.message.push_str("; ");
                error.message.push_str(&refusal);
            }
            return Err(error);
        }
    };
    if let Some(refusal) = refusal {
        return Err(Error::new("unsupported_talents", refusal));
    }
    if spent == 0 {
        return Ok(String::new());
    }
    encode_for_engine(class, data, build)
}

fn check_legal(
    class: &str,
    level: u32,
    head_start: u32,
    data: &[Tree],
    build: &[Vec<Option<u32>>],
) -> Result<u32, Error> {
    for (tree, ranks) in data.iter().zip(build) {
        for (talent, rank) in allocated(tree, ranks) {
            check_rank(talent, rank)?;
        }
    }
    let spent: u32 = build.iter().flatten().flatten().sum();
    let budget = (level - 9 + head_start).min(51);
    if spent > budget {
        return Err(Error::new(
            "talents",
            format!("level {level} talent budget is {budget} points, build spends {spent}"),
        ));
    }
    for (tree, ranks) in data.iter().zip(build) {
        for (talent, _) in allocated(tree, ranks) {
            let row = talent.location.row_idx;
            let needed = 5 * row;
            let earlier: u32 = allocated(tree, ranks)
                .filter(|(other, _)| other.location.row_idx < row)
                .map(|(_, rank)| rank)
                .sum();
            if earlier < needed {
                let reason = if class == "ClassPriest" && tree.name == "Discipline" && row == 2 {
                    // The named gate also counts Improved Power Word: Shield, but it cannot unlock itself.
                    format!("{}: Priest Discipline tier 3 gate", talent.name)
                } else {
                    format!("{}: tier {} of {}", talent.name, row + 1, tree.name)
                };
                return Err(Error::new(
                    "talents",
                    format!("{reason} requires {needed} points in earlier tiers, has {earlier}"),
                ));
            }
            check_prerequisites(tree, ranks, talent)?;
        }
    }
    Ok(spent)
}

fn allocated<'a>(
    tree: &'a Tree,
    ranks: &'a [Option<u32>],
) -> impl Iterator<Item = (&'a Talent, u32)> {
    tree.talents
        .iter()
        .zip(ranks)
        .filter_map(|(talent, rank)| rank.filter(|&rank| rank > 0).map(|rank| (talent, rank)))
}

fn encode_for_engine(
    class: &str,
    data: &[Tree],
    build: &[Vec<Option<u32>>],
) -> Result<String, Error> {
    let layout = talent_layout(class).ok_or_else(|| Error::new("class", "no talent layout"))?;
    let mut digits = layout.each_ref().map(|tree| vec!['0'; tree.len()]);
    for (index, (tree, ranks)) in data.iter().zip(build).enumerate() {
        for (talent, rank) in allocated(tree, ranks) {
            let field = key(&talent.field_name);
            let name = key(&talent.name);
            let slot = layout[index]
                .iter()
                .position(|slot| {
                    let engine_field = key(&slot.field);
                    engine_field == field || engine_field == name || key(slot.name) == name
                })
                .ok_or_else(|| {
                    Error::new("talents", format!("no engine position for {}", talent.name))
                })?;
            digits[index][slot] = char::from_digit(rank, 10).unwrap();
        }
    }
    Ok(digits
        .map(|digits| {
            digits
                .into_iter()
                .collect::<String>()
                .trim_end_matches('0')
                .to_owned()
        })
        .join("-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uses_forever_positions_by_name_or_id() {
        let rows: Vec<Row> = serde_json::from_value(json!([
            {"tree": "Frost", "talent": "Precision", "id": 0, "ranks": 3}
        ]))
        .unwrap();
        assert_eq!(encode("ClassMage", 12, 0, &rows).unwrap(), "--003");
        let rows: Vec<Row> = serde_json::from_value(json!([
            {"tree": "", "talent": "", "id": 105924, "ranks": 5}
        ]))
        .unwrap();
        assert_eq!(encode("ClassWarlock", 14, 0, &rows).unwrap(), "005--");
    }

    #[test]
    fn rejects_unknown_talents_and_invalid_ranks() {
        for (talent, ranks) in [("Not a talent", 1), ("Precision", 4)] {
            let rows: Vec<Row> = serde_json::from_value(json!([
                {"tree": "Frost", "talent": talent, "id": 0, "ranks": ranks}
            ]))
            .unwrap();
            assert_eq!(
                encode("ClassMage", 12, 0, &rows).unwrap_err().code,
                "talents"
            );
        }
        assert_eq!(encode("ClassMage", 12, 0, &[]).unwrap(), "");
    }

    #[test]
    fn falls_back_to_name_when_a_nonzero_id_is_unknown() {
        let input = json!({
            "class": "Mage", "level": 12, "known_spells": [205], "iterations": 1,
            "talents": [{"tree": "Frost", "talent": "Precision", "id": u32::MAX, "ranks": 3}]
        });
        assert!(super::super::simulate(input.to_string().as_bytes()).is_ok());
    }

    #[test]
    fn prevents_bestial_wrath_from_unlocking_its_own_prerequisite() {
        let error = decode("ClassHunter", 43, 0, "5523200505001041").unwrap_err();
        assert_eq!(error.code, "talents");
        assert!(
            error
                .message
                .contains("Intimidation requires Bestial Swiftness at rank 1"),
            "{}",
            error.message
        );
        assert!(decode("ClassHunter", 43, 0, "5523201505001041").is_ok());
    }

    #[test]
    fn enforces_same_tier_prerequisites() {
        let error = decode("ClassPriest", 21, 0, "--550000001").unwrap_err();
        assert_eq!(error.code, "talents");
        assert!(error
            .message
            .contains("Improved Mind Flay requires Mind Flay at rank 1"));
        assert!(decode("ClassPriest", 21, 0, "--550000011").is_ok());
    }

    #[test]
    fn reports_illegal_builds_before_unsupported_talents() {
        for (class, level, raw, reason) in [
            ("Mage", 12, "--05", "budget"),
            ("Mage", 20, "--0001", "Ice Shards: tier 2"),
            (
                "Mage",
                30,
                "--0535000320200001",
                "Fingers of Frost requires Ice Lance at rank 1",
            ),
            ("Mage", 14, "--004", "Precision has 4 ranks, maximum is 3"),
            ("Priest", 20, "50200001", "Priest Discipline tier 3 gate"),
            ("Priest", 20, "5020000003", "Priest Discipline tier 3 gate"),
        ] {
            let input = json!({"class": class, "level": level, "talents_string": raw});
            let error = super::super::simulate(input.to_string().as_bytes())
                .err()
                .unwrap();
            assert_eq!(error.code, "talents");
            assert!(error.message.contains(reason), "{}", error.message);
        }
    }

    #[test]
    fn rejects_malformed_talent_strings() {
        for raw in ["---1", "--0000000000000000001", "--00x"] {
            let input = json!({"class": "mage", "level": 20, "talents_string": raw});
            let error = super::super::simulate(input.to_string().as_bytes())
                .err()
                .unwrap();
            assert_eq!(error.code, "talents");
        }
    }

    #[test]
    fn does_not_refuse_zero_rank_unsupported_talents() {
        for input in [
            json!({"class": "Priest", "level": 14, "talents_string": "00000000"}),
            json!({"class": "Priest", "level": 14, "talents": [
                {"tree": "Discipline", "talent": "Mental Agility", "id": 0, "ranks": 0}
            ]}),
            json!({"class": "Mage", "level": 10, "talents_string": ""}),
        ] {
            assert!(super::super::simulate(input.to_string().as_bytes()).is_ok());
        }
    }

    #[test]
    fn head_start_adds_to_the_talent_budget() {
        let mut request = json!({"class": "mage", "level": 14, "talents_string": "--051"});
        for head_start in [None, Some(0), Some(1), Some(5)] {
            if let Some(head_start) = head_start {
                request["talent_head_start"] = json!(head_start);
            }
            let result = super::super::simulate(request.to_string().as_bytes());
            if head_start.unwrap_or(0) == 0 {
                assert_eq!(
                    result.err().unwrap().message,
                    "level 14 talent budget is 5 points, build spends 6"
                );
            } else {
                assert!(result.is_ok(), "{head_start:?}");
            }
        }
    }

    #[test]
    fn rejects_a_head_start_outside_zero_to_five_by_name() {
        for head_start in [-1, 6, i64::MAX] {
            let input = json!({"class": "mage", "level": 14, "talent_head_start": head_start});
            let error = super::super::simulate(input.to_string().as_bytes())
                .err()
                .unwrap();
            assert_eq!(error.code, "talent_head_start");
            assert_eq!(error.message, "talent_head_start must be 0..=5");
        }
    }

    #[test]
    fn head_start_never_takes_the_budget_past_51() {
        let data = trees("ClassMage").unwrap();
        for points in [51, 52] {
            let mut left = points;
            let raw = data
                .iter()
                .map(|tree| {
                    tree.talents
                        .iter()
                        .map(|talent| {
                            let rank = talent.max_points.min(left);
                            left -= rank;
                            rank.to_string()
                        })
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("-");
            assert_eq!(left, 0);
            let result = decode("ClassMage", 58, 5, &raw);
            if points == 51 {
                assert!(result.is_ok(), "{result:?}");
            } else {
                let error = result.unwrap_err();
                assert!(
                    error
                        .message
                        .contains("talent budget is 51 points, build spends 52"),
                    "{}",
                    error.message
                );
            }
        }
    }

    #[test]
    fn discipline_tier_three_accepts_ten_earlier_points() {
        assert!(
            super::super::simulate(br#"{"class":"Priest","level":20,"talents_string":"50500001"}"#)
                .is_ok()
        );
    }

    #[test]
    fn every_talent_of_every_class_has_an_engine_position() {
        let classes = [
            "ClassWarrior",
            "ClassPaladin",
            "ClassHunter",
            "ClassRogue",
            "ClassPriest",
            "ClassShaman",
            "ClassMage",
            "ClassWarlock",
            "ClassDruid",
        ];
        let mut missing = Vec::new();
        for class in classes {
            let data = trees(class).unwrap();
            let mut seen = std::collections::HashSet::new();
            for (tree_index, tree) in data.iter().enumerate() {
                for (slot_index, talent) in tree.talents.iter().enumerate() {
                    let mut build = empty_build(&data);
                    build[tree_index][slot_index] = Some(1);
                    match encode_for_engine(class, &data, &build) {
                        Ok(encoded) => {
                            assert!(
                                seen.insert(encoded.clone()),
                                "{class} {} collides on engine encoding {encoded:?}",
                                talent.name
                            );
                        }
                        Err(error) => {
                            missing.push(format!("{class}: {}", error.message));
                        }
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "missing engine positions:\n{}",
            missing.join("\n")
        );
    }
}
