//! Every rank of the Shaman talents `forever-sim` accepts, fought at level 26 and held against
//! ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read 1 January 2027).

use super::druid_tests::stats;
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, prepare_as,
    procs, rage, swinging, swings, taken,
};
use super::*;
use serde_json::json;

/// Lightning Bolt rank 1, whose cast the rotation names at any level.
const LIGHTNING_BOLT: u32 = 403;
/// Lightning Bolt rank 4, a 2.5 second cast known by level 26.
const BOLT: u32 = 915;
/// The Earth Shock rank a level 26 Shaman casts.
const EARTH_SHOCK: u32 = 8046;
/// The Flame Shock rank a level 26 Shaman casts.
const FLAME_SHOCK: u32 = 8052;
const HEALING_WAVE: u32 = 331;
const STORMSTRIKE: u32 = 17364;
/// Heavy Flint Axe.
const AXE: u32 = 4019;
/// Flametongue Weapon's proc at level 26.
const FLAMETONGUE_HIT: u32 = 8029;

fn request(talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "shaman", "level": 26, "talents_string": talents,
        "fight_length": 60, "rotation": rotation, "iterations": iterations
    })
}

fn enhancement(talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "shaman", "level": 26, "spec": "enhancement", "gear": [AXE],
        "talents_string": talents, "fight_length": 60,
        "rotation": rotation, "iterations": iterations
    })
}

/// The mana one cast of a spell takes.
fn cost(result: &Value, spell: u32) -> f64 {
    let (spent, casts) = rage(result, spell);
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

/// Casts a spell in the first second and never again, so all its ticks run.
fn once(spell: u32) -> Value {
    cast_if(
        spell,
        json!({"cmp": {
            "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "1s"}}
        }}),
    )
}

/// What a spell's ticks did, which some spells report under a tag.
fn ticking(result: &Value, spell: u32) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|action| action["id"]["spellId"] == spell)
        .flat_map(|action| action["targets"].as_array().unwrap())
        .find(|target| target["ticks"].is_number())
        .unwrap()
}

/// "Reduces the mana cost of your Shock, Lightning Bolt, and Chain Lightning spells by
/// 2/4/6/8/10%".
#[test]
fn convection_cheapens_bolts_and_shocks() {
    let costs = |rank: u32| {
        let rotation = [cast(8042), cast(LIGHTNING_BOLT)];
        let result = fight(&request(&rank.to_string(), &rotation, 20), &[]);
        [LIGHTNING_BOLT, EARTH_SHOCK].map(|spell| cost(&result, spell))
    };
    let untalented = costs(0);
    for rank in 1..=5 {
        for (cost, full) in costs(rank).iter().zip(&untalented) {
            assert_near(
                cost / full,
                1.0 - 0.02 * f64::from(rank),
                1e-9,
                "convection",
            );
        }
    }
}

/// "Increases the damage done by your Lightning Bolt, Chain Lightning, and Earth Shock spells
/// by 1/2/3/4/5%".
#[test]
fn concussion_strengthens_bolts_and_shocks() {
    let run = |rank: u32| {
        let rotation = [cast(8042), cast(LIGHTNING_BOLT)];
        fight(&request(&format!("0{rank}"), &rotation, 500), &[])
    };
    let untalented = run(0);
    for rank in 1..=5 {
        let result = run(rank);
        for spell in [LIGHTNING_BOLT, EARTH_SHOCK] {
            for end in ["min", "max"] {
                let ratio = number(&hit_action(&result, spell)["hitRange"][end])
                    / number(&hit_action(&untalented, spell)["hitRange"][end]);
                assert_near(ratio, 1.0 + 0.01 * f64::from(rank), 0.002, "concussion");
            }
        }
    }
}

/// "Reduces the cast time of your Lightning Bolt and Chain Lightning spells by
/// 0.17/0.33/0.50 sec", read on the prepared bolt's cast.
#[test]
fn elemental_alacrity_hastens_lightning_bolt() {
    for (rank, cut) in [(0, 0), (1, 170), (2, 330), (3, 500)] {
        let prepared = prepare_as(&request(&format!("5500{rank}"), &[cast(BOLT)], 1), |_| {});
        let bolt = prepared
            .player
            .spells
            .iter()
            .find(|spell| {
                spell
                    .action_id
                    .as_ref()
                    .is_some_and(|id| id.spell_id == BOLT as i32)
                    && spell.default_cast.cast_time_ns > 0
            })
            .unwrap();
        assert_eq!(
            bolt.default_cast.cast_time_ns,
            (2500 - cut) * 1_000_000,
            "rank {rank}"
        );
    }
}

/// "Increases the damage done by your Fire Totems and by your Flame Shock and Fire Nova
/// spells by 5/10/15%, as well as increases the duration of your Flame Shock spell by
/// 3/6/9 sec": one more 3 second tick a rank.
#[test]
fn call_of_flame_strengthens_and_lengthens_flame_shock() {
    let run = |rank: u32| {
        let mut request = request(&format!("50000{rank}"), &[once(8050)], 20);
        request["fight_length"] = json!(30);
        fight(&request, &[])
    };
    let untalented = run(0);
    for rank in 1..=3 {
        let result = run(rank);
        for end in ["min", "max"] {
            let ratio = number(&hit_action(&result, FLAME_SHOCK)["hitRange"][end])
                / number(&hit_action(&untalented, FLAME_SHOCK)["hitRange"][end]);
            assert_near(ratio, 1.0 + 0.05 * f64::from(rank), 0.002, "call of flame");
        }
        let ticks = |result: &Value| {
            number(&ticking(result, FLAME_SHOCK)["ticks"])
                / number(&hit_action(result, FLAME_SHOCK)["casts"])
        };
        assert_near(
            ticks(&result) - ticks(&untalented),
            f64::from(rank),
            0.25,
            "flame shock ticks",
        );
    }
}

/// "Gives you a 10% chance to enter a Clearcasting state after casting any Fire, Frost, or
/// Nature damage spell. The Clearcasting state reduces the mana cost of your next damage
/// spell by 100%": a tenth of a long run's bolts are free, so the run's mana buys a tenth
/// more casts. Free casts record no mana event, so the share is read from total casts.
#[test]
fn elemental_focus_makes_a_tenth_of_bolts_free() {
    let spent_per_cast = |rank: u32| {
        let rotation = [cast(LIGHTNING_BOLT)];
        let result = fight(&request(&format!("550000{rank}"), &rotation, 500), &[]);
        let (spent, _) = rage(&result, LIGHTNING_BOLT);
        -spent / number(&action(&result, LIGHTNING_BOLT)["casts"])
    };
    assert_near(
        spent_per_cast(1) / spent_per_cast(0),
        0.9,
        0.01,
        "elemental focus",
    );
}

/// Over ten minutes both mana talents are worth damage, which a one minute fight can not
/// show.
#[test]
fn the_mana_talents_raise_damage_in_a_long_fight() {
    let dps = |talents: &str| {
        let mut request = request(talents, &[cast(6041)], 20);
        request["fight_length"] = json!(600);
        simulate(request.to_string().as_bytes())
            .unwrap()
            .dps
            .unwrap()
    };
    let untalented = dps("0000000");
    assert!(dps("5000000") > untalented, "convection");
    assert!(dps("5500001") > dps("5500000"), "elemental focus");
}

/// "Improves your chance to get a critical strike with all spells and attacks by
/// 1/2/3/4/5%".
#[test]
fn thundering_strikes_crits_more_often_with_spells_and_attacks() {
    let crits = |rank: u32| {
        let rotation = [cast(LIGHTNING_BOLT), cast(8042)];
        let mut request = enhancement(&format!("-0{rank}"), &rotation, 2000);
        request["fight_length"] = json!(120);
        let result = fight(&request, &[]);
        let share = |target: &Value, of: f64| 100.0 * number(&target["crits"]) / of;
        let swing = swings(&result, 1);
        let bolt = action(&result, LIGHTNING_BOLT);
        [
            share(swing, number(&swing["casts"])),
            share(bolt, landed(bolt)),
        ]
    };
    let untalented = crits(0);
    for rank in 1..=5 {
        for (index, crit) in crits(rank).into_iter().enumerate() {
            assert_near(
                crit - untalented[index],
                f64::from(rank),
                0.8,
                "thundering strikes",
            );
        }
    }
}

/// "Increases your Intellect by 2/4/6/8/10%". A stat is a whole number of points.
#[test]
fn ancestral_knowledge_raises_intellect() {
    let intellect = |rank: u32| stats(&enhancement(&format!("-00{rank}"), &[], 1))("Intellect");
    let untalented = intellect(0);
    for rank in 1..=5 {
        let whole = (untalented * (1.0 + 0.02 * f64::from(rank)) + 1e-9).floor();
        assert_eq!(intellect(rank), whole, "rank {rank}");
    }
}

/// "Increases your Attack Power by an amount equal to 33/66/100% of your Intellect".
#[test]
fn mental_dexterity_turns_intellect_into_attack_power() {
    let prepared = |rank: u32| stats(&enhancement(&format!("-0550{rank}"), &[], 1));
    let base = prepared(0);
    for (rank, share) in [(1, 0.33), (2, 0.66), (3, 1.0)] {
        let trained = prepared(rank);
        assert_near(
            trained("AttackPower") - base("AttackPower"),
            share * base("Intellect"),
            1e-9,
            "mental dexterity",
        );
        assert_eq!(trained("Intellect"), base("Intellect"), "rank {rank}");
    }
}

/// "Reduces the mana cost of your Shock and Lightning Shield spells by 45%".
#[test]
fn shamanistic_focus_cheapens_shocks() {
    let run = |rank: u32| {
        let result = fight(
            &enhancement(&format!("-0550300{rank}"), &[cast(8042)], 20),
            &[],
        );
        cost(&result, EARTH_SHOCK)
    };
    assert_near(run(1) / run(0), 0.55, 1e-9, "shamanistic focus");
}

/// "Increases the damage caused by your Flametongue Weapon and Frostbrand Weapon by
/// 5/10/15%", read on Flametongue's hits.
#[test]
fn elemental_weapons_strengthens_flametongue_hits() {
    let run = |rank: u32| {
        fight_as(&enhancement(&format!("-055030{rank}"), &[], 200), |proto| {
            proto["raid"]["parties"][0]["players"][0]["enhancementShaman"]["options"]
                ["classOptions"]["imbueMh"] = json!("FlametongueWeapon");
        })
    };
    let untalented = run(0);
    for rank in 1..=3 {
        let result = run(rank);
        for end in ["min", "max"] {
            let ratio = number(&hit_action(&result, FLAMETONGUE_HIT)["hitRange"][end])
                / number(&hit_action(&untalented, FLAMETONGUE_HIT)["hitRange"][end]);
            assert_near(
                ratio,
                1.0 + 0.05 * f64::from(rank),
                0.002,
                "elemental weapons",
            );
        }
    }
}

/// "Instantly strike for 100% weapon damage": the strike hits for a swing's worth, and
/// without the talent it never casts.
#[test]
fn stormstrike_hits_for_a_swing() {
    let run = |talents: &str| {
        let rotation = [cast(STORMSTRIKE), cast(8042)];
        fight(&enhancement(talents, &rotation, 200), &[])
    };
    let with = run("-055030210001-");
    let strike = hit_action(&with, STORMSTRIKE);
    assert!(number(&strike["casts"]) > 0.0);
    let swing = swings(&with, 1);
    for end in ["min", "max"] {
        let ratio = number(&strike["hitRange"][end]) / number(&swing["hitRange"][end]);
        assert_near(ratio, 1.0, 0.02, "stormstrike");
    }
    let without = run("-055030210000-");
    assert_eq!(number(&action(&without, STORMSTRIKE)["casts"]), 0.0);
}

/// "and increase the damage you deal to the target with your next Lightning Bolt, Chain
/// Lightning, or Earth Shock spell by 20%": the top of the spell's hit range rises by a
/// fifth while the debuff is up.
#[test]
fn stormstrike_boosts_the_next_bolt_and_shock() {
    for (named, landed_spell) in [(LIGHTNING_BOLT, LIGHTNING_BOLT), (8042, EARTH_SHOCK)] {
        let run = |talents: &str| {
            let rotation = [cast(STORMSTRIKE), cast(named)];
            fight(&enhancement(talents, &rotation, 200), &[])
        };
        let top = |result: &Value| number(&hit_action(result, landed_spell)["hitRange"]["max"]);
        let ratio = top(&run("-055030210001-")) / top(&run("-055030210000-"));
        assert_near(ratio, 1.2, 0.01, "stormstrike debuff");
    }
}

/// "Reduces the Mana cost of your healing spells by 2/4/6/8/10% and improves your chance
/// to hit by 1/2/3/4/5%".
#[test]
fn tidal_focus_cheapens_heals_and_adds_hit() {
    for rank in 0..=5 {
        let prepared = stats(&request(&format!("--0{rank}"), &[], 1));
        assert_near(
            prepared("PhysicalHitPercent"),
            f64::from(rank),
            1e-9,
            "tidal melee hit",
        );
        assert_near(
            prepared("SpellHitPercent"),
            f64::from(rank),
            1e-9,
            "tidal spell hit",
        );
    }
    let costs = |rank: u32| {
        let mut request = request(&format!("--0{rank}"), &[cast(HEALING_WAVE)], 20);
        request["spec"] = json!("restoration");
        let result = fight(&request, &[]);
        cost(&result, HEALING_WAVE)
    };
    let untalented = costs(0);
    for rank in 1..=5 {
        assert_near(
            costs(rank) / untalented,
            1.0 - 0.02 * f64::from(rank),
            1e-9,
            "tidal focus",
        );
    }
}

/// The level 26 Elemental build (17 points in the five Elemental talents) and the level 26
/// Enhancement build (17 points in the six Enhancement talents) run with no unsupported
/// talent.
#[test]
fn whole_level_26_builds_run() {
    let elemental = simulate(
        request("5500331", &[cast(LIGHTNING_BOLT), cast(8042)], 50)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(elemental
        .casts
        .iter()
        .any(|cast| cast.spell_id == LIGHTNING_BOLT && cast.casts > 0));
    let result = fight(
        &enhancement("-055030210001-", &[cast(STORMSTRIKE), cast(8042)], 50),
        &[],
    );
    assert!(number(&action(&result, STORMSTRIKE)["casts"]) > 0.0);
}

/// A named imbue reaches the engine where it reads it: the main hand in the class options,
/// the off hand beside them for Enhancement, and no field leaves both unset.
#[test]
fn a_named_imbue_reaches_the_engine_on_each_hand() {
    for (name, engine) in [
        ("Rockbiter Weapon", "RockbiterWeapon"),
        ("Flametongue", "FlametongueWeapon"),
        ("Frostbrand Weapon", "FrostbrandWeapon"),
    ] {
        let mut request = enhancement("-0550300", &[], 1);
        request["imbue_mh"] = json!(name);
        request["imbue_oh"] = json!(name);
        let request: translate::Request = serde_json::from_value(request).unwrap();
        let (proto, _) = request.to_protojson().unwrap();
        let options = &proto["raid"]["parties"][0]["players"][0]["enhancementShaman"]["options"];
        assert_eq!(options["classOptions"]["imbueMh"], json!(engine), "{name}");
        assert_eq!(options["imbueOh"], json!(engine), "{name}");
    }
    let mut request = enhancement("-0550300", &[], 1);
    request["level"] = json!(30);
    request["imbue_mh"] = json!("Windfury Weapon");
    let request: translate::Request = serde_json::from_value(request).unwrap();
    let (proto, _) = request.to_protojson().unwrap();
    let options = &proto["raid"]["parties"][0]["players"][0]["enhancementShaman"]["options"];
    assert_eq!(options["classOptions"]["imbueMh"], json!("WindfuryWeapon"));
    let request: translate::Request =
        serde_json::from_value(enhancement("-0550300", &[], 1)).unwrap();
    let (data, _) = request.to_protojson().unwrap();
    let player = &data["raid"]["parties"][0]["players"][0];
    assert_eq!(
        player["enhancementShaman"]["options"]["classOptions"],
        json!({})
    );
    assert!(player["enhancementShaman"]["options"]
        .get("imbueOh")
        .is_none());
}

/// At level 26 each imbue the build can know raises its damage, and each rank of Elemental
/// Weapons raises it again. Windfury Weapon is learned at 30, so it is refused here.
#[test]
fn each_known_imbue_raises_damage_with_elemental_weapons() {
    let dps = |imbue: Option<&str>, rank: u32| {
        let mut request = enhancement(&format!("-055030{rank}"), &[], 200);
        if let Some(imbue) = imbue {
            request["imbue_mh"] = json!(imbue);
        }
        simulate(request.to_string().as_bytes())
            .unwrap()
            .dps
            .unwrap()
    };
    let bare = dps(None, 0);
    assert_eq!(dps(None, 3), bare, "Elemental Weapons with no imbue");
    for imbue in [
        "Rockbiter Weapon",
        "Flametongue Weapon",
        "Frostbrand Weapon",
    ] {
        let mut last = dps(Some(imbue), 0);
        assert!(last > bare, "{imbue}: {last} over no imbue {bare}");
        for rank in 1..=3 {
            let trained = dps(Some(imbue), rank);
            assert!(trained > last, "{imbue} rank {rank}: {trained} over {last}");
            last = trained;
        }
    }
}

/// The imbue hit is the known rank's: at 26 Flametongue Weapon rank 3 (8030) hits with its
/// rank 3 proc (8029), as the spellbook ladder's highest rank for the level.
#[test]
fn a_level_26_flametongue_imbue_hits_with_its_known_rank() {
    let mut request = enhancement("-0550300", &[], 200);
    request["imbue_mh"] = json!("Flametongue Weapon");
    let result = fight(&request, &[]);
    // Rank 3's proc is 8029, and no other rank's proc lands a hit.
    for proc in [8026, 8028, 8029, 10445, 16343, 16344] {
        let landed = player(&result)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|action| action["id"]["spellId"] == proc)
            .flat_map(|action| action["targets"].as_array().unwrap())
            .any(|target| target["hitRange"].is_object());
        assert_eq!(landed, proc == FLAMETONGUE_HIT, "proc {proc}");
    }
    // Rank 3's fixed hit at level 26, where a lower rank's reads smaller.
    assert_near(
        number(&hit_action(&result, FLAMETONGUE_HIT)["hitRange"]["max"]),
        16.468,
        0.001,
        "flametongue rank 3 hit",
    );
}

/// A spellbook that lists only an older imbue rank gets that rank's effect, not the
/// level's: Rockbiter's attack power, Frostbrand's hit and Windfury's bonus all follow
/// the trained rank, while no spellbook keeps the level's rank.
#[test]
fn an_imbue_uses_the_trained_rank_not_the_levels() {
    let dps = |level: u32, imbue: &str, book: Option<u32>| {
        let mut request = json!({
            "class": "shaman", "level": level, "spec": "enhancement", "gear": [AXE],
            "talents_string": "-0550300", "fight_length": 60,
            "rotation": [], "iterations": 200, "imbue_mh": imbue
        });
        if let Some(spell) = book {
            request["known_spells"] = json!([spell]);
        }
        simulate(request.to_string().as_bytes())
            .unwrap()
            .dps
            .unwrap()
    };
    // Rockbiter rank 1 (8017) at 26, where the level knows rank 4 (10399).
    assert!(dps(26, "Rockbiter Weapon", Some(8017)) < dps(26, "Rockbiter Weapon", None));
    assert_near(
        dps(26, "Rockbiter Weapon", Some(10399)),
        dps(26, "Rockbiter Weapon", None),
        1e-9,
        "rockbiter trained rank 4",
    );
    // Frostbrand rank 1 (8033) at 40, where the level knows rank 3 (10456).
    assert!(dps(40, "Frostbrand Weapon", Some(8033)) < dps(40, "Frostbrand Weapon", None));
    // Windfury rank 1 (8232) at 50, where the level knows rank 3 (10486).
    assert!(dps(50, "Windfury Weapon", Some(8232)) < dps(50, "Windfury Weapon", None));
}

/// Every Shaman talent in `ui/core/talents/trees/shaman.json` (all 50) is accepted by
/// `forever-sim` without an `unsupported_talents` refusal.
#[test]
fn all_shaman_talents_are_accepted() {
    let trees: Value =
        serde_json::from_str(include_str!("../../../../ui/core/talents/trees/shaman.json")).unwrap();
    let mut checked = 0usize;
    for tree in trees.as_array().unwrap() {
        let tree_name = tree["name"].as_str().unwrap();
        for talent in tree["talents"].as_array().unwrap() {
            let name = talent["name"].as_str().unwrap();
            let id = talent["id"].as_u64().unwrap();
            let row = talent["location"]["rowIdx"].as_u64().unwrap();
            let req = json!({
                "class": "shaman", "level": 60, "iterations": 1,
                "rotation": [cast(LIGHTNING_BOLT)],
                "talents": [{"tree": tree_name, "talent": name, "id": id, "ranks": 1}],
            });
            match simulate(req.to_string().as_bytes()) {
                Ok(_) => {}
                Err(err) => {
                    assert!(row > 0, "tier-1 Shaman talent {name} ({id}) failed: {err:?}");
                    assert_ne!(err.code, "unsupported_talents", "{name} ({id}): {err:?}");
                    assert!(
                        !err.message.contains("unsupported talents"),
                        "{name} ({id}): {err:?}"
                    );
                }
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 50);
}

fn at_level(level: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "shaman", "level": level, "talents_string": talents,
        "fight_length": 60, "rotation": rotation, "iterations": iterations
    })
}

fn prepared_spell<'a>(
    prepared: &'a forever_engine::contracts::prepared_v2::PreparedV2,
    id: i32,
) -> &'a forever_engine::contracts::prepared_v2::Spell {
    prepared
        .player
        .spells
        .iter()
        .find(|s| s.action_id.as_ref().is_some_and(|a| a.spell_id == id && a.tag == 0))
        .unwrap()
}

fn tagged_action(result: &Value, spell: u32, tag: i64) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"]["spellId"] == spell && a["id"]["tag"].as_i64().unwrap_or(0) == tag)
        .map_or(&Value::Null, |a| &a["targets"][0])
}

/// "Reduces the cooldown of your Shock spells by 0.2/0.4/0.6/0.8/1.0 sec".
#[test]
fn reverberation_cuts_shock_cooldown() {
    for rank in 0..=5 {
        let prepared = prepare_as(&at_level(30, &format!("500{rank}"), &[cast(8046)], 1), |_| {});
        let want = (6000 - 200 * i64::from(rank)) * 1_000_000;
        for id in [8046, 8053, 8056] {
            assert_eq!(
                prepared_spell(&prepared, id).cd.as_ref().unwrap().duration_ns,
                want,
                "r{rank} {id}"
            );
        }
    }
    let casts = |rank: u32| {
        let mut req = at_level(30, &format!("500{rank}"), &[cast(8042)], 10);
        req["fight_length"] = json!(26);
        number(&action(&fight(&req, &[]), 8046)["casts"])
    };
    assert!(casts(5) > casts(0));
}

/// "Your Critical Strikes with direct damage spells increase your chance to get a Critical
/// Strike with melee attacks by 3/6/9% for 10 sec".
#[test]
fn elemental_devastation_raises_melee_crit_after_spell_crit() {
    let run = |rank: u32| {
        let mut req = json!({
            "class": "shaman", "level": 40, "spec": "enhancement", "gear": [AXE],
            "talents_string": format!("50{rank}"), "fight_length": 120,
            "rotation": [cast(8042)], "iterations": 400
        });
        req["gear"] = json!([AXE]);
        let prepared = prepare_as(&req, |_| {});
        let effect = prepared.effects.iter().find_map(|e| match e {
            forever_engine::contracts::prepared_v2::Effect::ElementalDevastation {
                melee_crit,
                ..
            } => Some(*melee_crit),
            _ => None,
        });
        assert_eq!(effect, (rank > 0).then_some(3.0 * f64::from(rank)));
        let result = fight(&req, &[]);
        let swing = swings(&result, 1);
        let crit = 100.0 * number(&swing["crits"]) / number(&swing["casts"]);
        (crit, procs(&result, 29178, 400.0))
    };
    let (mut last, base_procs) = run(0);
    assert_eq!(base_procs, 0.0);
    for rank in 1..=3 {
        let (crit, triggers) = run(rank);
        assert!(triggers > 0.5, "rank {rank}: {triggers} procs");
        assert!(crit > last, "rank {rank}: {crit} <= {last}");
        last = crit;
    }
}

/// "Reduces damage taken from Fire, Frost, and Nature effects by 3/7/10%".
#[test]
fn elemental_warding_reduces_elemental_damage_taken() {
    let physical = |rank: u32| {
        let req = swinging(at_level(30, &format!("5500000{rank}"), &[], 50), 100.0, 2);
        simulate(req.to_string().as_bytes()).unwrap().dtps.unwrap()
    };
    let phys0 = physical(0);
    assert!(phys0 > 0.0);
    let sapper = |rank: u32| {
        let cast_sapper = json!({"action": {"castSpell": {"spellId": {"itemId": 10646}}}});
        let req = at_level(60, &format!("5500000{rank}"), &[cast_sapper], 200);
        let result = fight_as(&req, |proto| {
            let p = &mut proto["raid"]["parties"][0]["players"][0];
            p["profession1"] = json!("Engineering");
            p["consumables"] = json!({"goblinSapper": true});
        });
        number(&player(&result)["dtps"]["avg"])
    };
    let fire0 = sapper(0);
    assert!(fire0 > 0.0);
    for (rank, share) in [(0, 1.0), (1, 0.97), (2, 0.93), (3, 0.90)] {
        let req = at_level(30, &format!("5500000{rank}"), &[], 1);
        let taken = &prepare_as(&req, |_| {}).player.pseudo_stats.school_damage_taken_multiplier;
        for school in [taken.fire, taken.frost, taken.nature] {
            assert_near(school, share, 1e-9, &format!("warding r{rank}"));
        }
        for other in [taken.physical, taken.arcane, taken.holy, taken.shadow] {
            assert_near(other, 1.0, 1e-9, &format!("warding other r{rank}"));
        }
        assert_near(physical(rank), phys0, 1e-9, &format!("physical dtps r{rank}"));
        assert_near(sapper(rank) / fire0, share, 1e-6, &format!("fire dtps r{rank}"));
    }
}

/// "Increases the damage done by your Fire Nova spell by 10/20% and reduces its cooldown by
/// 2/4 sec, and increases the duration of your Magma Totem by 10/20 sec"; Fire Nova uses the
/// trained rank's damage row, not rank 5 at every level.
#[test]
fn trial_by_fire_boosts_fire_nova_and_magma_totem_and_uses_trained_rank() {
    for (level, spell, book, expected_hit) in [
        (30, 408342, None, 58.0),
        (30, 408341, Some(408341), 35.0),
        (40, 408343, None, 134.0),
        (60, 408345, None, 245.0),
    ] {
        let mut req = at_level(level, "", &[cast(spell)], 10);
        if let Some(id) = book {
            req["known_spells"] = json!([id]);
        }
        let hit = number(&hit_action(&fight(&req, &[]), spell)["hitRange"]["max"]);
        assert_near(hit, expected_hit, 2.0, &format!("L{level} {spell}"));
    }
    let nova = |rank: u32| {
        let req = at_level(35, &format!("55023000{rank}"), &[cast(408343)], 50);
        let cd = prepared_spell(&prepare_as(&req, |_| {}), 408343)
            .cd
            .as_ref()
            .unwrap()
            .duration_ns;
        let res = fight(&req, &[]);
        (
            cd,
            number(&hit_action(&res, 408343)["hitRange"]["max"]),
            number(&action(&res, 408343)["casts"]),
        )
    };
    let (cd0, hit0, casts0) = nova(0);
    assert_eq!(cd0, 10_000_000_000);
    for rank in 1..=2 {
        let (cd, hit, casts) = nova(rank);
        assert_eq!(cd, (10 - 2 * i64::from(rank)) * 1_000_000_000, "r{rank}");
        assert_near(hit / hit0, 1.0 + 0.1 * f64::from(rank), 0.002, "fire nova hit");
        assert!(casts > casts0, "r{rank}: {casts} <= {casts0}");
    }
    for (rank, ticks) in [(0, 10), (1, 15), (2, 20)] {
        let req = at_level(35, &format!("55023000{rank}"), &[once(8190)], 10);
        assert_eq!(
            prepared_spell(&prepare_as(&req, |_| {}), 8190)
                .dot
                .as_ref()
                .unwrap()
                .base_tick_count,
            ticks,
            "magma prepared ticks r{rank}"
        );
        let res = fight(&req, &[]);
        let t = ticking(&res, 8190);
        let got = (number(&t["ticks"]) + number(&t["critTicks"]) + number(&t["misses"])) / 10.0;
        assert_near(got, f64::from(ticks), 0.01, &format!("magma ticks r{rank}"));
    }
}

/// "Increases the critical strike chance of your Lightning Bolt and Chain Lightning spells by
/// 5% and reduces their Mana cost by 50%".
#[test]
fn call_of_thunder_adds_crit_and_halves_lightning_mana() {
    let run = |talents: &str, spell: u32, iterations: u32| {
        let req = at_level(40, talents, &[cast(spell)], iterations);
        let result = fight(&req, &[]);
        let target = action(&result, spell);
        let crit = 100.0 * number(&target["crits"]) / landed(target);
        (cost(&result, spell), crit)
    };
    for spell in [6041, 930] {
        let (c0, crit0) = run("5500331021000", spell, 1000);
        let (c1, crit1) = run("5500331021001", spell, 1000);
        assert_near(c1 / c0, 0.5, 1e-9, &format!("cost {spell}"));
        assert_near(crit1 - crit0, 5.0, 1.0, &format!("crit {spell}"));
    }
    // Multiplicative with Convection 5/5 (0.9 * 0.5 = 0.45 of untalented).
    let (plain, _) = run("0505331021000", 6041, 10);
    let (both, _) = run("5500331021001", 6041, 10);
    assert_near(both / plain, 0.45, 1e-9, "convection * call of thunder");
}

/// "Gives your Lightning Bolt and Chain Lightning spells a 10/20/30% chance to cast a second,
/// similar spell on the same target at no additional cost that causes half damage and no
/// threat": count overloads against back-to-back landed casts at every rank.
#[test]
fn lightning_overload_procs_match_back_to_back_casts() {
    for (spell, per_rank) in [(6041, 0.10), (930, 0.10 / 3.0)] {
        for rank in 0..=3 {
            let mut req = at_level(40, &format!("5500331021001{rank}"), &[cast(spell)], 400);
            req["targets"] = json!(1);
            let result = fight(&req, &[]);
            let primary = tagged_action(&result, spell, 0);
            let overload = tagged_action(&result, spell, 6);
            let primary_landed = landed(primary);
            assert!(primary_landed > 1000.0, "{spell} r{rank}: {primary_landed}");
            // Passive proc spells report hits/crits/misses rather than casts.
            let overload_procs = landed(overload) + number(&overload["misses"]);
            let rate = overload_procs / primary_landed;
            let want = per_rank * f64::from(rank);
            let tol = if rank == 0 { 0.0 } else { 0.02 };
            assert_near(rate, want, tol, &format!("overload rate {spell} r{rank}"));
            if rank > 0 {
                assert_near(
                    number(&overload["hitRange"]["max"]) / number(&primary["hitRange"]["max"]),
                    0.5,
                    0.02,
                    "overload half damage",
                );
                assert_eq!(number(&overload["threat"]), 0.0, "overload zero threat");
            }
        }
    }
}

/// "Increases the critical strike damage bonus of your Searing and Magma Totems and your Fire,
/// Frost, and Nature spells by 20/40/60/80/100%".
#[test]
fn elemental_fury_raises_spell_crit_damage_bonus() {
    for rank in 0..=5 {
        let req = at_level(45, &format!("55003310220013{rank}"), &[cast(10391)], 500);
        let result = fight(&req, &[]);
        let bolt = tagged_action(&result, 10391, 0);
        let ratio = number(&bolt["critRange"]["max"]) / number(&bolt["hitRange"]["max"]);
        assert_near(ratio, 1.5 + 0.1 * f64::from(rank), 0.01, &format!("fury r{rank}"));
    }
}

/// "Gain mastery over Lightning, reducing the cast time of your Lightning Bolt spell by 0.5
/// sec, and removing the cooldown from your Chain Lightning spell. Lasts 15 sec." (2 min CD).
#[test]
fn lightning_mastery_hastens_bolt_and_removes_chain_cooldown() {
    for (level, bolt, chain) in [(40, 6041, 930), (60, 15208, 10605)] {
        let without = at_level(level, "5500331022001350", &[cast(16166), cast(chain)], 5);
        assert_eq!(number(&action(&fight(&without, &[]), 16166)["casts"]), 0.0);
        let mut with_chain = at_level(level, "5500331022001351", &[cast(16166), cast(chain)], 5);
        with_chain["fight_length"] = json!(15);
        let cd = prepared_spell(&prepare_as(&with_chain, |_| {}), 16166)
            .cd
            .as_ref()
            .unwrap()
            .duration_ns;
        assert_eq!(cd, 120_000_000_000, "L{level} 2 min CD");
        let res_chain = fight(&with_chain, &[]);
        assert_eq!(number(&action(&res_chain, 16166)["casts"]), 5.0);
        let cl_with = number(&action(&res_chain, chain)["casts"]) / 5.0;
        let mut no_chain = without.clone();
        no_chain["fight_length"] = json!(15);
        let cl_without = number(&action(&fight(&no_chain, &[]), chain)["casts"]) / 5.0;
        assert!(cl_with >= 5.0 && cl_without <= 3.0, "L{level}: {cl_with} vs {cl_without}");
        let mut with_bolt = at_level(level, "5500331022001351", &[cast(16166), cast(bolt)], 5);
        with_bolt["fight_length"] = json!(15);
        let mut no_bolt = at_level(level, "5500331022001350", &[cast(bolt)], 5);
        no_bolt["fight_length"] = json!(15);
        let lb_with = number(&tagged_action(&fight(&with_bolt, &[]), bolt, 0)["casts"]);
        let lb_without = number(&tagged_action(&fight(&no_bolt, &[]), bolt, 0)["casts"]);
        assert!(lb_with > lb_without, "L{level} LB: {lb_with} <= {lb_without}");
    }
}

/// Eye of the Storm (no Shaman pushback), Earthbound (no Earthbind Totem or movement) and
/// Elemental Reach (no compact distance input) change no damage or damage taken at any rank;
/// Elemental Reach still raises the prepared spell range by 3/6 yards.
#[test]
fn no_effect_elemental_talents_change_no_damage() {
    let run = |talents: &str| {
        let req = swinging(at_level(40, talents, &[cast(6041), cast(930)], 50), 50.0, 2);
        let res = simulate(req.to_string().as_bytes()).unwrap();
        (res.dps, res.dtps)
    };
    let base = run("550033102");
    for talents in [
        "5500331021", "5500331022", "5500331023",
        "55003310201",
    ] {
        assert_eq!(run(talents), base, "{talents}");
    }
    let reach_base = run("5500331021");
    for talents in ["550033102101", "550033102102"] {
        assert_eq!(run(talents), reach_base, "{talents}");
    }
    for (rank, extra) in [(0, 0.0), (1, 3.0), (2, 6.0)] {
        let req = at_level(40, &format!("55003310210{rank}"), &[cast(6041), cast(930)], 1);
        let prepared = prepare_as(&req, |_| {});
        assert_eq!(prepared_spell(&prepared, 6041).max_range, 30.0 + extra);
        assert_eq!(prepared_spell(&prepared, 930).max_range, 30.0 + extra);
    }
}

/// Legal level 30 (21 points) and level 40 (31 points, reaching Lightning Mastery) Elemental
/// builds run cleanly from the CLI request format.
#[test]
fn whole_elemental_builds_run_at_30_and_40() {
    let l30 = simulate(
        at_level(30, "55003310210001", &[cast(8053), cast(915)], 50)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(l30.dps.unwrap() > 0.0);
    let l40 = simulate(
        at_level(40, "5500331022001351", &[cast(16166), cast(930), cast(6041)], 50)
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert!(l40.dps.unwrap() > l30.dps.unwrap());
    assert!(l40.casts.iter().any(|c| c.spell_id == 16166 && c.casts > 0));
}

fn enh_at(level: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "shaman", "level": level, "spec": "enhancement", "gear": [AXE],
        "talents_string": talents, "fight_length": 60,
        "rotation": rotation, "iterations": iterations
    })
}

fn recast_when_down(spell: u32) -> Value {
    cast_if(
        spell,
        json!({"not": {"val": {"auraIsActive": {"auraId": {"spellId": spell}}}}}),
    )
}

/// "Increases the damage done by your Lightning Shield orbs by 5/10/15%".
#[test]
fn improved_lightning_shield_raises_orb_damage() {
    let run = |rank: u32| {
        let req = swinging(
            enh_at(40, &format!("-05500{rank}"), &[recast_when_down(8134)], 100),
            50.0,
            1,
        );
        number(&hit_action(&fight(&req, &[]), 26369)["hitRange"]["max"])
    };
    let base = run(0);
    assert!(base > 0.0);
    for rank in 1..=3 {
        assert_near(
            run(rank) / base,
            1.0 + 0.05 * f64::from(rank),
            0.002,
            &format!("improved lightning shield r{rank}"),
        );
    }
}

/// "Increases your chance to dodge by an additional 2/4/6%".
#[test]
fn anticipation_adds_dodge_and_cuts_damage_taken() {
    let run = |rank: u32| {
        let req = swinging(enh_at(30, &format!("-05503000{rank}"), &[], 400), 100.0, 1);
        let dodge_stat = stats(&req)("DodgePercent");
        let res = fight(&req, &[]);
        let swing = taken(&res);
        let dodge_rate = 100.0 * number(&swing["dodges"]) / number(&swing["casts"]);
        let dtps = number(&player(&res)["dtps"]["avg"]);
        (dodge_stat, dodge_rate, dtps)
    };
    let (stat0, rate0, mut last_dtps) = run(0);
    for rank in 1..=3 {
        let (stat, rate, dtps) = run(rank);
        assert_near(stat - stat0, 2.0 * f64::from(rank), 1e-6, "anticipation stat");
        assert_near(rate - rate0, 2.0 * f64::from(rank), 0.7, "anticipation rate");
        assert!(dtps < last_dtps, "r{rank}: {dtps} >= {last_dtps}");
        last_dtps = dtps;
    }
}

/// "Increases your Stamina by 2/4/6/8/10%".
#[test]
fn toughness_raises_stamina_and_health() {
    for level in [30, 60] {
        let read = |rank: u32| {
            let s = stats(&enh_at(level, &format!("-055030200{rank}"), &[], 1));
            (s("Stamina"), s("Health"))
        };
        let (stam0, mut last_hp) = read(0);
        for rank in 1..=5 {
            let (stam, hp) = read(rank);
            let want = (stam0 * (1.0 + 0.02 * f64::from(rank)) + 1e-9).floor();
            assert_eq!(stam, want, "L{level} r{rank}");
            assert!(hp > last_hp, "L{level} r{rank}: {hp} <= {last_hp}");
            last_hp = hp;
        }
    }
}

/// "Increases your attack speed by 6/12/18/24/30% for your next 3 swings after dealing a
/// melee critical strike": check speed multiplier, swing count growth and Flurry procs against
/// melee crits including back-to-back Stormstrike and Windfury Weapon hits.
#[test]
fn flurry_procs_on_crits_and_hastens_swings() {
    let run = |rank: u32| {
        let mut req = enh_at(40, &format!("-0550302000{rank}1"), &[cast(STORMSTRIKE)], 300);
        req["imbue_mh"] = json!("Windfury Weapon");
        let speed = prepare_as(&req, |_| {}).effects.iter().find_map(|e| match e {
            forever_engine::contracts::prepared_v2::Effect::Flurry {
                melee_speed_multiplier,
                ..
            } => Some(*melee_speed_multiplier),
            _ => None,
        });
        assert_eq!(speed, (rank > 0).then_some(1.0 + 0.06 * f64::from(rank)));
        let res = fight(&req, &[]);
        let white = swings(&res, 1);
        let ss = hit_action(&res, STORMSTRIKE);
        let wf = action(&res, 439440);
        let crits = number(&white["crits"]) + number(&ss["crits"]) + number(&wf["crits"]);
        (number(&white["casts"]), procs(&res, 16257, 300.0), crits)
    };
    let (mut last_swings, procs0, _) = run(0);
    assert_eq!(procs0, 0.0);
    for rank in 1..=5 {
        let (casts, gained, crits) = run(rank);
        assert!(casts > last_swings, "r{rank}: {casts} <= {last_swings}");
        // Every melee crit grants or refreshes Flurry; count matches total melee crits.
        assert!(
            gained > 0.90 * crits && gained <= crits + 2.0,
            "r{rank}: flurry procs {gained:.0} vs melee crits {crits:.0}"
        );
        last_swings = casts;
    }
}

/// "Gives a chance to parry enemy melee attacks, reduces all threat generated by your attacks
/// by 30% while Rockbiter Weapon is not active, and increases all threat generated by 30%
/// while Rockbiter Weapon is active".
#[test]
fn spirit_weapons_enables_parry_and_flips_threat_with_rockbiter() {
    let run = |rank: u32, rockbiter: bool| {
        let mut req = swinging(
            enh_at(40, &format!("-0550303100310{rank}"), &[], 200),
            100.0,
            1,
        );
        if rockbiter {
            req["imbue_mh"] = json!("Rockbiter Weapon");
        }
        let res = fight(&req, &[]);
        let parries = number(&taken(&res)["parries"]);
        let dtps = number(&player(&res)["dtps"]["avg"]);
        let tps = number(&player(&res)["threat"]["avg"]);
        (parries, dtps, tps)
    };
    let threat = |rank: u32, rockbiter: bool| {
        let mut req = enh_at(40, &format!("-0550303100310{rank}"), &[], 200);
        req["targets"] = json!(1);
        if rockbiter {
            req["imbue_mh"] = json!("Rockbiter Weapon");
        }
        number(&player(&fight(&req, &[]))["threat"]["avg"])
    };
    let (p0, dtps0, _) = run(0, false);
    let (p1, dtps1, _) = run(1, false);
    assert_eq!(p0, 0.0);
    assert!(p1 > 0.0 && dtps1 < dtps0, "parry: {p1}, dtps {dtps1} vs {dtps0}");
    assert_near(
        threat(1, false) / threat(0, false),
        0.70,
        1e-6,
        "spirit weapons threat without rockbiter",
    );
    // Effect 2 (86%) multiplies effect 1 (0.70): 0.70 * 1.86 = 1.302.
    assert_near(
        threat(1, true) / threat(0, true),
        1.302,
        1e-6,
        "spirit weapons threat with rockbiter",
    );
}

/// "Increases your spell damage and healing by up to 15/30% of your Intellect".
#[test]
fn mental_quickness_turns_intellect_into_spell_damage_and_healing() {
    let base = stats(&enh_at(40, "-055030310031000", &[], 1));
    let hit = |rank: u32| {
        let req = enh_at(40, &format!("-05503031003100{rank}"), &[cast(6041)], 50);
        number(&hit_action(&fight(&req, &[]), 6041)["hitRange"]["max"])
    };
    let hps = |rank: u32| {
        let req = resto_at(40, &format!("-05503031003100{rank}"), &[cast(8010)], 50);
        simulate(req.to_string().as_bytes()).unwrap().hps.unwrap()
    };
    let mut last_hit = hit(0);
    let mut last_hps = hps(0);
    for (rank, share) in [(1, 0.15), (2, 0.30)] {
        let trained = stats(&enh_at(40, &format!("-05503031003100{rank}"), &[], 1));
        assert_near(
            trained("SpellDamage") - base("SpellDamage"),
            share * base("Intellect"),
            1e-9,
            &format!("mental quickness damage r{rank}"),
        );
        assert_near(
            trained("HealingPower") - base("HealingPower"),
            share * base("Intellect"),
            1e-9,
            &format!("mental quickness healing r{rank}"),
        );
        let h = hit(rank);
        assert!(h > last_hit, "r{rank}: {h} <= {last_hit}");
        last_hit = h;
        let heal = hps(rank);
        assert!(heal > last_hps, "healing r{rank}: {heal} <= {last_hps}");
        last_hps = heal;
    }
}

/// "When you Stormstrike, you have a 50/100% chance to gain 50% mana regeneration while
/// casting spells for 15 sec, and Stormstrike's cooldown has a 50/100% chance to reset each
/// time you Dodge or Parry".
#[test]
fn improved_stormstrike_procs_regen_and_resets_cooldown() {
    let still = |rank: u32| {
        let req = enh_at(40, &format!("-055030310031000{rank}"), &[cast(STORMSTRIKE)], 200);
        let res = fight(&req, &[]);
        // Tag 0 is the Stormstrike cast itself (which triggers OnCastComplete even on a miss).
        let casts = number(&tagged_action(&res, STORMSTRIKE, 0)["casts"]);
        let aura = procs(&res, 1238931, 200.0);
        let (mana, _) = rage(&res, 1238931);
        (aura / casts, mana)
    };
    for (rank, rate) in [(0, 0.0), (1, 0.5), (2, 1.0)] {
        let (got, mana) = still(rank);
        let tol = if rank == 1 { 0.06 } else { 1e-6 };
        assert_near(got, rate, tol, &format!("imp ss regen rate r{rank}"));
        assert_eq!(mana > 0.0, rank > 0, "imp ss mana r{rank}: {mana}");
    }
    let reset_casts = |rank: u32| {
        let req = swinging(
            enh_at(45, &format!("-055030313031010{rank}"), &[cast(STORMSTRIKE)], 200),
            50.0,
            1,
        );
        number(&action(&fight(&req, &[]), STORMSTRIKE)["casts"])
    };
    let (c0, c1, c2) = (reset_casts(0), reset_casts(1), reset_casts(2));
    assert!(c0 < c1 && c1 < c2, "imp ss resets: {c0} < {c1} < {c2}");
}

/// "Increases your chance to hit with spells by 1/3/5/7/9% and when you deal damage with a
/// melee attack, you have a ?% chance (based on weapon speed) to reduce the cast time and
/// Mana cost of your next Lightning Bolt spell by 20% and to increase its damage by
/// 3/6/9/12/15%. Stacks up to 5 times. Lasts 30 sec."
#[test]
fn maelstrom_weapon_procs_on_melee_and_boosts_lightning_bolt() {
    let base_hit = stats(&enh_at(45, "-05503031005101200", &[], 1))("SpellHitPercent");
    let bolt_at_5 = cast_if(
        10391,
        json!({"cmp": {
            "op": "OpGe",
            "lhs": {"auraNumStacks": {"auraId": {"spellId": 408505}}},
            "rhs": {"const": {"val": "5"}}
        }}),
    );
    let plain_bolt = number(
        &hit_action(
            &fight(&enh_at(45, "-05503031005101200", &[cast(10391)], 50), &[]),
            10391,
        )["hitRange"]["max"],
    );
    let mut last_bolts = 0.0;
    for (rank, spell_hit, ppm, dmg_per_stack) in [
        (1, 1.0, 6.0, 0.03),
        (2, 3.0, 7.0, 0.06),
        (3, 5.0, 8.0, 0.09),
        (4, 7.0, 9.0, 0.12),
        (5, 9.0, 10.0, 0.15),
    ] {
        let talents = format!("-0550303100510120{rank}");
        let got_hit = stats(&enh_at(45, &talents, &[], 1))("SpellHitPercent");
        assert_near(got_hit - base_hit, spell_hit, 1e-9, &format!("mw hit r{rank}"));
        let mut req = enh_at(45, &talents, &[bolt_at_5.clone(), cast(STORMSTRIKE)], 300);
        req["imbue_mh"] = json!("Windfury Weapon");
        let res = fight(&req, &[]);
        let bolts = number(&action(&res, 10391)["casts"]);
        assert!(bolts > last_bolts, "mw bolts r{rank}: {bolts} <= {last_bolts}");
        last_bolts = bolts;
        // Five stacks make Lightning Bolt free (0 mana) and boost its damage by 5 * dmg_per_stack
        // (and 1.2x more on top when Stormstrike's debuff is up, so min is un-Stormstruck or max
        // is Stormstruck; check exact ratio without Stormstrike).
        let (spent, _) = rage(&res, 10391);
        assert_eq!(spent, 0.0, "mw 5-stack free r{rank}");
        let mut solo = enh_at(45, &talents, &[bolt_at_5.clone()], 100);
        solo["imbue_mh"] = json!("Windfury Weapon");
        let boosted = number(&hit_action(&fight(&solo, &[]), 10391)["hitRange"]["max"]);
        assert_near(
            boosted / plain_bolt,
            1.0 + 5.0 * dmg_per_stack,
            0.01,
            &format!("mw 5-stack dmg r{rank}"),
        );
        // Back-to-back melee hits (white + Stormstrike + Windfury Weapon) produce procs matching
        // PPM * weapon_speed(2.3) / 60 per landed melee hit; five stacks are spent per bolt cast.
        let landed_melee = landed(swings(&res, 1))
            + landed(hit_action(&res, STORMSTRIKE))
            + landed(action(&res, 439440));
        let expected_stacks = landed_melee * (ppm * 2.3 / 60.0);
        let gained_stacks = procs(&res, 408505, 300.0);
        assert_near(
            gained_stacks / expected_stacks,
            1.0,
            0.08,
            &format!("mw proc rate r{rank}: {gained_stacks:.0} vs {expected_stacks:.0}"),
        );
    }
}

/// "Increases your attack speed by 30% for 25 sec" (3 min CD).
#[test]
fn rage_of_the_farseer_hastens_swings_on_cooldown() {
    let run = |rank: u32| {
        let mut req = enh_at(45, &format!("-05503031005101205{rank}"), &[cast(425336)], 10);
        req["fight_length"] = json!(25);
        if rank == 1 {
            assert_eq!(
                prepared_spell(&prepare_as(&req, |_| {}), 425336)
                    .cd
                    .as_ref()
                    .unwrap()
                    .duration_ns,
                180_000_000_000
            );
        }
        let res = fight(&req, &[]);
        (
            number(&action(&res, 425336)["casts"]),
            number(&swings(&res, 1)["casts"]),
        )
    };
    let (c0, s0) = run(0);
    let (c1, s1) = run(1);
    assert_eq!(c0, 0.0);
    assert_eq!(c1, 10.0);
    assert_near(s1 / s0, 1.30, 0.08, "rage of the farseer swing speed");
}

/// Earth's Grasp, Guardian Totems and Improved Ghost Wolf affect unmodelled spells and change
/// neither damage nor damage taken at any rank.
#[test]
fn no_effect_enhancement_talents_change_no_damage() {
    let run = |talents: &str| {
        let req = swinging(enh_at(35, talents, &[cast(STORMSTRIKE)], 50), 50.0, 2);
        let res = simulate(req.to_string().as_bytes()).unwrap();
        (res.dps, res.dtps)
    };
    let base = run("-055030310001");
    for talents in [
        "-155030310001", "-255030310001",
        "-055130310001", "-055230310001",
        "-0550303100011", "-0550303100012",
    ] {
        assert_eq!(run(talents), base, "{talents}");
    }
}

/// Legal level 30 (21 points) and level 40 (31 points, reaching Rage of the Farseer)
/// Enhancement builds run cleanly from the CLI request format.
#[test]
fn whole_enhancement_builds_run_at_30_and_40() {
    let mut l30 = enh_at(30, "-055030310031", &[cast(STORMSTRIKE), cast(8042)], 50);
    l30["imbue_mh"] = json!("Windfury Weapon");
    let r30 = simulate(l30.to_string().as_bytes()).unwrap();
    assert!(r30.dps.unwrap() > 0.0);
    assert!(r30.casts.iter().any(|c| c.spell_id == STORMSTRIKE && c.casts > 0));
    let mut l40 = enh_at(
        40,
        "-054030310051012051",
        &[cast(425336), cast(STORMSTRIKE), cast(8042)],
        50,
    );
    l40["imbue_mh"] = json!("Windfury Weapon");
    let r40 = simulate(l40.to_string().as_bytes()).unwrap();
    assert!(r40.dps.unwrap() > r30.dps.unwrap());
    assert!(r40.casts.iter().any(|c| c.spell_id == 425336 && c.casts > 0));
}

/// "Allows 17/33/50% of your Mana regeneration to continue while casting".
#[test]
fn mindfulness_continues_spirit_regen_while_casting() {
    let mut last_casts = 0.0;
    for (rank, expected) in [0.0, 0.17, 0.33, 0.50].into_iter().enumerate() {
        let mut req = at_level(30, &format!("--05{rank}"), &[cast(915)], 10);
        req["fight_length"] = json!(180);
        let regen = prepare_as(&req, |_| {}).player.pseudo_stats.spirit_regen_rate_casting;
        assert_near(regen, expected, 1e-6, &format!("mindfulness r{rank}"));
        let casts = number(&action(&fight(&req, &[]), 915)["casts"]);
        if rank > 0 {
            assert!(casts > last_casts, "mindfulness casts r{rank}: {casts} <= {last_casts}");
        }
        last_casts = casts;
    }
}

/// "Reduces the threat generated by your spells by 5/10/15%".
#[test]
fn natural_grace_reduces_spell_threat() {
    let threat = |rank: u32| {
        let req = at_level(30, &format!("--050{rank}"), &[cast(915)], 50);
        number(&player(&fight(&req, &[]))["threat"]["avg"])
    };
    let base = threat(0);
    assert!(base > 0.0);
    for rank in 1..=3 {
        assert_near(
            threat(rank) / base,
            1.0 - 0.05 * f64::from(rank),
            1e-6,
            &format!("natural grace r{rank}"),
        );
    }
}

/// "Reduces the Mana cost of your totems and any spells that summon or move them by
/// 5/10/15/20/25%".
#[test]
fn totemic_focus_reduces_totem_mana_cost() {
    let totem_cost = |rank: u32| {
        let req = at_level(30, &format!("--0500{rank}"), &[once(6364)], 1);
        cost(&fight(&req, &[]), 6364)
    };
    let base = totem_cost(0);
    assert!(base > 0.0);
    for rank in 1..=5 {
        assert_near(
            totem_cost(rank) / base,
            1.0 - 0.05 * f64::from(rank),
            0.02,
            &format!("totemic focus r{rank}"),
        );
    }
}

/// "Increases your maximum health by 2/4%" (at both levelling and level 60).
#[test]
fn improved_reincarnation_raises_max_health() {
    for level in [30, 60] {
        let health = |rank: u32| stats(&at_level(level, &format!("--05000{rank}"), &[], 1))("Health");
        let base = health(0);
        for rank in 1..=2 {
            assert_near(
                health(rank) / base,
                1.0 + 0.02 * f64::from(rank),
                0.002,
                &format!("improved reincarnation L{level} r{rank}"),
            );
        }
    }
}

/// "3 globes of water. When a spell, melee, or ranged attack hits the caster or when one of
/// the caster's spells gets a critical result, 2% of maximum mana is restored" (3.5 s ICD).
#[test]
fn water_shield_restores_mana_on_crits_and_hits_taken() {
    let max_mana = stats(&at_level(35, "--053020001", &[], 1))("Mana");
    let ws = recast_when_down(408510);
    let mut crit_req = at_level(35, "--053020001", &[ws.clone(), cast(915)], 50);
    crit_req["fight_length"] = json!(120);
    let res_crit = fight(&crit_req, &[]);
    let (gain_crit, procs_crit) = rage(&res_crit, 408511);
    assert!(procs_crit > 0.0, "water shield spell crit procs");
    assert_near(gain_crit / procs_crit, 0.02 * max_mana, 1.0, "water shield crit mana");
    assert_eq!(rage(&fight(&at_level(35, "--053020000", &[ws.clone(), cast(915)], 10), &[]), 408511).0, 0.0);

    let hit_req = swinging(at_level(35, "--053020001", &[ws], 20), 20.0, 1);
    let (gain_hit, procs_hit) = rage(&fight(&hit_req, &[]), 408511);
    assert!(procs_hit > 0.0, "water shield hit-taken procs");
    assert_near(gain_hit / procs_hit, 0.02 * max_mana, 1.0, "water shield hit mana");
}

/// "Summons a Mana Tide Totem ... restores 110/166/246/363 mana every 3 seconds" by trained
/// rank (party buff driver activates Mana Tide Totem (External) in long fights).
#[test]
fn mana_tide_totem_adds_mana_by_trained_rank() {
    let run = |level: u32, rank: u32, spell: u32| {
        let rot = [json!({"action": {"autocastOtherCooldowns": {}}}), cast(spell)];
        let mut req = at_level(level, &format!("--05305200000{rank}"), &rot, 10);
        req["fight_length"] = json!(180);
        let prepared = prepare_as(&req, |_| {});
        let source = prepared
            .player
            .mp5_sources
            .iter()
            .find(|s| s.aura.as_deref() == Some("Mana Tide Totem (External)"));
        let (mp5, sid) = source.map_or((0.0, 0), |s| (s.mp5, s.action_id.spell_id as u32));
        let res = fight(&req, &[]);
        let mana = if sid > 0 { rage(&res, sid).0 } else { 0.0 };
        (mp5, mana, number(&action(&res, spell)["casts"]))
    };
    let (mp5_40_0, m40_0, c40_0) = run(40, 0, 6041);
    let (mp5_40_1, m40_1, c40_1) = run(40, 1, 6041);
    let (mp5_60_0, m60_0, c60_0) = run(60, 0, 15208);
    let (mp5_60_1, m60_1, c60_1) = run(60, 1, 15208);
    assert_eq!((mp5_40_0, m40_0, mp5_60_0, m60_0), (0.0, 0.0, 0.0, 0.0));
    // Level 40 trains rank 2 (166/3s = 276.67 MP5); level 60 trains rank 4 (363/3s = 605 MP5).
    assert_near(mp5_40_1, 166.0 * 5.0 / 3.0, 0.5, "L40 mana tide mp5");
    assert_near(mp5_60_1, 363.0 * 5.0 / 3.0, 0.5, "L60 mana tide mp5");
    assert!(m40_1 > 0.0 && c40_1 > c40_0, "L40 mana tide: {m40_1}, {c40_1} vs {c40_0}");
    assert!(m60_1 > m40_1 * 2.0 && c60_1 > c60_0, "L60 vs L40 mana tide: {m60_1} vs {m40_1}");

    // With only rank 1 (16190) in known_spells, both Elemental external and Restoration self-cast
    // use rank 1 (110 mana / 3s = 183.33 MP5) instead of the level's rank.
    for (level, bolt, heal) in [(40, 6041, 8010), (60, 15208, 10468)] {
        for (tide_id, expected_tick) in [(16190, 110.0), (17354, 166.0)] {
            let mut ele = at_level(
                level,
                "--053052000001",
                &[json!({"action": {"autocastOtherCooldowns": {}}}), cast(bolt)],
                5,
            );
            ele["fight_length"] = json!(180);
            ele["known_spells"] = json!([tide_id, bolt]);
            let prepared = prepare_as(&ele, |_| {});
            let src = prepared
                .player
                .mp5_sources
                .iter()
                .find(|s| s.aura.as_deref() == Some("Mana Tide Totem (External)"))
                .unwrap();
            assert_eq!(src.action_id.spell_id as u32, tide_id);
            assert_near(src.mp5, expected_tick * 5.0 / 3.0, 0.5, &format!("ele L{level} {tide_id}"));

            let mut resto = resto_at(level, "--053052000001", &[cast(tide_id), cast(heal)], 5);
            resto["fight_length"] = json!(180);
            resto["known_spells"] = json!([tide_id, heal]);
            let prepared = prepare_as(&resto, |_| {});
            let src = prepared
                .player
                .mp5_sources
                .iter()
                .find(|s| s.aura.as_deref() == Some("Mana Tide Totem (Self)"))
                .unwrap();
            assert_eq!(src.action_id.spell_id as u32, tide_id);
            assert_near(src.mp5, expected_tick * 5.0 / 3.0, 0.5, &format!("resto L{level} {tide_id}"));
        }
    }
}

/// "When activated, your next Nature spell with a casting time less than 10 sec. becomes an
/// instant cast spell" (3 min CD).
#[test]
fn natures_swiftness_makes_next_bolt_instant() {
    let run = |rank: u32| {
        let mut req = at_level(40, &format!("--0530520311000{rank}"), &[cast(16188), cast(6041)], 5);
        req["fight_length"] = json!(7);
        if rank == 1 {
            assert_eq!(
                prepared_spell(&prepare_as(&req, |_| {}), 16188)
                    .cd
                    .as_ref()
                    .unwrap()
                    .duration_ns,
                180_000_000_000
            );
        }
        let res = fight(&req, &[]);
        (
            number(&action(&res, 16188)["casts"]),
            number(&action(&res, 6041)["casts"]),
        )
    };
    let (ns0, lb0) = run(0);
    let (ns1, lb1) = run(1);
    assert_eq!(ns0, 0.0);
    assert_eq!(ns1, 5.0);
    assert!(lb1 > lb0, "nature's swiftness extra bolt: {lb1} vs {lb0}");
}

/// Ancestral Healing, Healing Focus, Tidal Mastery, Healing Way and Riptide affect healing
/// spells (or non-critting Lightning Shield orbs) and change neither DPS nor DTPS at any rank.
#[test]
fn no_effect_restoration_talents_change_no_damage() {
    let run = |level: u32, talents: &str| {
        let rot = [recast_when_down(8134), cast(6041)];
        let req = swinging(at_level(level, talents, &rot, 30), 50.0, 2);
        let res = simulate(req.to_string().as_bytes()).unwrap();
        (res.dps, res.dtps)
    };
    let b35 = run(35, "--053052");
    for talents in [
        "--0530521", "--0530522", "--0530523",
        "--05305201", "--05305202", "--05305203",
        "--0530520001", "--0530520002", "--0530520003", "--0530520004", "--0530520005",
    ] {
        assert_eq!(run(35, talents), b35, "{talents}");
    }
    let b40 = run(40, "--0533520011");
    for talents in ["--0533520011001", "--0533520011002", "--0533520011003"] {
        assert_eq!(run(40, talents), b40, "{talents}");
    }
    assert_eq!(run(45, "--0533523315013001"), run(45, "--053352331501300"));
}

fn resto_at(level: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "shaman", "spec": "restoration", "level": level, "talents_string": talents,
        "fight_length": 60, "rotation": rotation, "iterations": iterations
    })
}

fn heal_target(result: &Value, spell: u32) -> &Value {
    &player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"]["spellId"] == spell)
        .unwrap()["targets"][1]
}

fn mean_heal(result: &Value, spell: u32) -> f64 {
    let t = heal_target(result, spell);
    let casts = number(&t["hits"]) + number(&t["crits"]);
    (number(&t["healing"]) + number(&t["overhealing"])) / casts
}

/// "Reduces the casting time of your Healing Wave spell by 0.1/0.2/0.3/0.4/0.5 sec."
#[test]
fn improved_healing_wave_shortens_healing_wave_only() {
    for (level, hw, lhw) in [(30, 939, 8008), (60, 10396, 10468)] {
        let base_hw = prepared_spell(&prepare_as(&resto_at(level, "--0", &[cast(hw)], 1), |_| {}), hw as i32)
            .default_cast.cast_time_ns;
        let base_lhw = prepared_spell(&prepare_as(&resto_at(level, "--0", &[cast(lhw)], 1), |_| {}), lhw as i32)
            .default_cast.cast_time_ns;
        for rank in 0..=5 {
            let prep = prepare_as(&resto_at(level, &format!("--{rank}"), &[cast(hw)], 1), |_| {});
            assert_eq!(
                prepared_spell(&prep, hw as i32).default_cast.cast_time_ns,
                base_hw - i64::from(rank) * 100_000_000,
                "L{level} HW r{rank}"
            );
            assert_eq!(
                prepared_spell(&prep, lhw as i32).default_cast.cast_time_ns,
                base_lhw,
                "L{level} LHW r{rank}"
            );
        }
    }
}

/// "Increases the effect of your Mana Spring Totem by 5/10/15/20/25% and increases the effect
/// of your Healing Stream Totem by 10/20/30/40/50%."
#[test]
fn restorative_totems_boosts_mana_spring_and_healing_stream() {
    let mp5 = |rank: u32| {
        let prep = prepare_as(&resto_at(60, &format!("--0530520000{rank}"), &[cast(10497)], 1), |_| {});
        prep.player.mp5_sources.iter()
            .find(|s| s.aura.as_deref() == Some("Mana Spring Totem (Self)"))
            .unwrap().mp5
    };
    let hst_tick = |rank: u32| {
        let res = fight(&resto_at(60, &format!("--0530520000{rank}"), &[once(10463)], 10), &[]);
        let t = ticking(&res, 10463);
        number(&t["noncritHealingTicks"]["total"]) / number(&t["noncritHealingTicks"]["count"])
    };
    let (base_mp5, base_hst) = (mp5(0), hst_tick(0));
    for rank in 0..=5 {
        assert_near(mp5(rank) / base_mp5, 1.0 + 0.05 * f64::from(rank), 1e-6, &format!("ms r{rank}"));
        assert_near(hst_tick(rank) / base_hst, 1.0 + 0.10 * f64::from(rank), 1e-6, &format!("hst r{rank}"));
    }
}

/// "Increases the effectiveness of your healing spells by 2/4/6/8/10% and reduces the cast
/// time of Healing Wave and Chain Heal by 0.1/0.2/0.3/0.4/0.5 sec."
#[test]
fn purification_boosts_healing_and_cuts_cast_times() {
    let run = |rank: u32| {
        let tal = format!("--55305200050000{rank}");
        let prep = prepare_as(&resto_at(60, &tal, &[cast(10396)], 1), |_| {});
        let hw_ct = prepared_spell(&prep, 10396).default_cast.cast_time_ns;
        let ch_ct = prepared_spell(&prep, 10623).default_cast.cast_time_ns;
        let lhw_ct = prepared_spell(&prep, 10468).default_cast.cast_time_ns;
        let lhw_heal = mean_heal(&fight(&resto_at(60, &tal, &[cast(10468)], 400), &[]), 10468);
        (hw_ct, ch_ct, lhw_ct, lhw_heal)
    };
    let (hw0, ch0, lhw0, heal0) = run(0);
    // 5/5 Improved Healing Wave already cut HW from 3.0s to 2.5s; Purification stacks with it.
    assert_eq!((hw0, ch0, lhw0), (2_500_000_000, 2_500_000_000, 1_500_000_000));
    for rank in 0..=5 {
        let (hw, ch, lhw, heal) = run(rank);
        assert_eq!(hw, hw0 - i64::from(rank) * 100_000_000, "HW ct r{rank}");
        assert_eq!(ch, ch0 - i64::from(rank) * 100_000_000, "CH ct r{rank}");
        assert_eq!(lhw, lhw0, "LHW ct r{rank}");
        assert_near(heal / heal0, 1.0 + 0.02 * f64::from(rank), 0.015, &format!("heal r{rank}"));
    }
}

/// "Increases your target's armor value by 8/17/25% for 15 sec after getting a critical effect
/// from one of your healing spells." Every back-to-back heal crit triggers Ancestral Fortitude
/// immediately (1:1 count) and lowers physical DTPS.
#[test]
fn ancestral_healing_procs_on_every_heal_crit_and_reduces_dtps() {
    let run = |rank: u32, crit_bonus: f64| {
        let mut req = swinging(
            resto_at(60, &format!("--053020{rank}"), &[cast(10468)], 100),
            1000.0,
            2,
        );
        req["fight_length"] = json!(20);
        let res = fight_as(&req, |proto| {
            if crit_bonus > 0.0 {
                let mut stats = [0.0; 14];
                stats[13] = 14.0 * crit_bonus;
                proto["raid"]["parties"][0]["players"][0]["bonusStats"] = json!({"stats": stats});
            }
        });
        let crits = number(&heal_target(&res, 10468)["crits"]);
        let buffs = procs(&res, 16177, 100.0);
        let dtps = number(&player(&res)["dtps"]["avg"]);
        (crits, buffs, dtps)
    };
    let (c0, b0, d0) = run(0, 200.0);
    assert!(c0 > 100.0 && b0 == 0.0);
    let mut last_dtps = d0;
    for rank in 1..=3 {
        let (crits, buffs, dtps) = run(rank, 200.0);
        assert_eq!(buffs, crits, "ancestral healing 1:1 on back-to-back crits r{rank}");
        assert!(dtps < last_dtps, "dtps r{rank}: {dtps} >= {last_dtps}");
        last_dtps = dtps;
    }
    // Non-swinging HPS is unchanged across ranks.
    let base_hps = simulate(resto_at(60, "--0530200", &[cast(10468)], 50).to_string().as_bytes())
        .unwrap().hps;
    for rank in 1..=3 {
        let got = simulate(resto_at(60, &format!("--053020{rank}"), &[cast(10468)], 50).to_string().as_bytes())
            .unwrap().hps;
        assert_eq!(got, base_hps, "non-swinging hps r{rank}");
    }
}

/// "Gives your healing spells a 23/47/70% chance to not lose casting time when you take damage."
#[test]
fn healing_focus_resists_pushback_on_heals_only() {
    let mut last_casts = 0.0;
    for (rank, resist) in [0.0, 0.23, 0.47, 0.70].into_iter().enumerate() {
        let tal = format!("--0530200{rank}");
        let prep = prepare_as(&resto_at(60, &tal, &[once(10396)], 1), |_| {});
        assert_near(prepared_spell(&prep, 10396).pushback_resist, resist, 1e-6, "HW resist");
        assert_near(prepared_spell(&prep, 10468).pushback_resist, resist, 1e-6, "LHW resist");
        assert_near(prepared_spell(&prep, 15208).pushback_resist, 0.0, 1e-6, "LB resist");
        let req = swinging(resto_at(60, &tal, &[once(10396)], 1500), 10.0, 5);
        let res = fight_as(&req, |proto| {
            proto["encounter"]["duration"] = json!(3.2);
        });
        let landed = landed(heal_target(&res, 10396));
        if rank > 0 {
            assert!(landed > last_casts, "pushback r{rank}: {landed} <= {last_casts}");
        }
        last_casts = landed;
    }
}

/// "Increases the critical effect chance of your healing spells by 1/2/3/4/5%."
#[test]
fn tidal_mastery_raises_heal_crit_rank_by_rank() {
    let crit_pct = |rank: u32| {
        let res = fight(&resto_at(60, &format!("--053052000{rank}"), &[cast(10468)], 1500), &[]);
        let t = heal_target(&res, 10468);
        100.0 * number(&t["crits"]) / landed(t)
    };
    let base = crit_pct(0);
    for rank in 1..=5 {
        assert_near(crit_pct(rank) - base, f64::from(rank), 0.7, &format!("tidal mastery r{rank}"));
    }
}

/// "Increases the amount healed by your Healing Wave spell by 8/17/25%" (multiplicative with
/// Purification).
#[test]
fn healing_way_boosts_healing_wave_multiplicatively() {
    let hw = |tal: &str| mean_heal(&fight(&resto_at(60, tal, &[cast(10396)], 600), &[]), 10396);
    let lhw = |tal: &str| mean_heal(&fight(&resto_at(60, tal, &[cast(10468)], 300), &[]), 10468);
    let base_hw = hw("--0530520005500");
    let base_lhw = lhw("--0530520005500");
    for (rank, bonus) in [(1, 0.08), (2, 0.17), (3, 0.25)] {
        let tal = format!("--053052000550{rank}");
        assert_near(hw(&tal) / base_hw, 1.0 + bonus, 0.015, &format!("hw r{rank}"));
        assert_near(lhw(&tal) / base_lhw, 1.0, 0.015, &format!("lhw r{rank}"));
    }
    assert_near(hw("--053052000550305") / base_hw, 1.25 * 1.10, 0.02, "hw + purification");
}

/// "Heals a friendly target for 445 over 15 sec, and increases the effectiveness of your Chain
/// Heal casts directly on that target by 50%."
#[test]
fn riptide_ticks_and_boosts_chain_heal() {
    let no_rip = fight(&resto_at(40, "--5530520015013000", &[once(408521), cast(1064)], 200), &[]);
    assert!(player(&no_rip)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|a| a["id"]["spellId"] != 408521));
    let base_ch = mean_heal(&no_rip, 1064);

    let mut rip_req = resto_at(40, "--5530520015013001", &[once(408521)], 50);
    rip_req["fight_length"] = json!(20);
    let rip = fight(&rip_req, &[]);
    let t = ticking(&rip, 408521);
    let casts = number(&action(&rip, 408521)["casts"]);
    let ticks = (number(&t["ticks"]) + number(&t["critTicks"])) / casts;
    assert_near(ticks, 6.0, 1e-6, "riptide application + 5 ticks");

    let mut ch_req = resto_at(40, "--5530520015013001", &[once(408521), cast(1064)], 400);
    ch_req["fight_length"] = json!(10);
    let boosted_ch = mean_heal(&fight(&ch_req, &[]), 1064);
    assert_near(boosted_ch / base_ch, 1.50, 0.02, "riptide +50% chain heal");
}

/// Legal Restoration Shaman builds at level 30 (21 points) and level 40 (31 points, reaching
/// Riptide) run from the CLI and report positive healing per second.
#[test]
fn whole_restoration_builds_run_at_30_and_40() {
    let l30 = resto_at(30, "--5530200015", &[cast(8008), cast(939)], 50);
    let r30 = simulate(l30.to_string().as_bytes()).unwrap();
    assert!(r30.hps.unwrap() > 0.0);
    assert!(r30.casts.iter().any(|c| c.spell_id == 8008 && c.casts > 0));
    let l40 = resto_at(40, "--5530200015313111", &[cast(408521), cast(1064), cast(8010)], 50);
    let r40 = simulate(l40.to_string().as_bytes()).unwrap();
    assert!(r40.hps.unwrap() > r30.hps.unwrap());
    assert!(r40.casts.iter().any(|c| c.spell_id == 408521 && c.casts > 0));
    assert!(r40.casts.iter().any(|c| c.spell_id == 1064 && c.casts > 0));
}
