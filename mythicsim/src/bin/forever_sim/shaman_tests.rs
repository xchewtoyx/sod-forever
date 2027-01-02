//! Every rank of the Shaman talents `forever-sim` accepts, fought at level 26 and held against
//! ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read 1 January 2027).

use super::druid_tests::stats;
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, prepare_as,
    procs, rage, swinging, swings,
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

/// A Shaman talent outside the accepted set is still refused by name.
#[test]
fn unsupported_talents_are_still_refused_by_name() {
    let mut request = request("-05503020001", &[cast(LIGHTNING_BOLT)], 1);
    request["level"] = json!(30);
    let error = simulate(request.to_string().as_bytes()).err().unwrap();
    assert_eq!(error.code, "unsupported_talents");
    assert_eq!(error.message, "unsupported talents: Flurry");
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
