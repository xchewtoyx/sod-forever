//! What `forever-sim` tells a Druid, and every rank of the Druid talents it accepts, fought at a
//! levelling level and at 60 and held against ForeverDB's per-rank text
//! (<https://foreverdb.net/data/classes.json>, read 28 December 2026).

use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, procs, rage,
    swinging, taken,
};
use super::*;
use serde_json::json;

const CAT_FORM: u32 = 768;
const SHRED: u32 = 9830;
const HEALING_TOUCH: u32 = 9889;

fn druid(spec: &str, spells: &[u32], extra: Value) -> Response {
    let mut request = json!({
        "class": "druid", "spec": spec, "level": 60, "iterations": 100, "fight_length": 60,
        "rotation": spells.iter().map(|id| {
            json!({"action": {"castSpell": {"spellId": {"spellId": id}}}})
        }).collect::<Vec<_>>()
    });
    request
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    simulate(request.to_string().as_bytes()).unwrap()
}

#[test]
fn shred_lands_only_from_behind_the_target() {
    let hits = |extra| {
        druid("feral-cat", &[CAT_FORM, SHRED], extra)
            .casts
            .iter()
            .filter(|cast| cast.spell_id == SHRED)
            .map(|cast| cast.hits)
            .sum::<u64>()
    };
    assert_eq!(hits(json!({})), 0);
    assert_eq!(hits(json!({"behind_target": false})), 0);
    assert!(hits(json!({"behind_target": true})) > 0);
}

#[test]
fn healing_is_reported_only_for_a_player_that_heals() {
    let healer = druid("restoration", &[HEALING_TOUCH], json!({}));
    assert!(healer.hps.unwrap() > 0.0);
    let cat = druid("feral-cat", &[CAT_FORM], json!({}));
    assert!(!serde_json::to_string(&cat).unwrap().contains("hps"));
}

/// A level with the ranks of the damage spells known there.
#[derive(Clone, Copy)]
struct Case {
    level: u32,
    starfire: u32,
    wrath: u32,
    moonfire: u32,
}

const CASES: [Case; 2] = [
    Case {
        level: 30,
        starfire: 8949,
        wrath: 5179,
        moonfire: 8927,
    },
    Case {
        level: 60,
        starfire: 9876,
        wrath: 9912,
        moonfire: 9835,
    },
];

fn talented(level: u32, spec: &str, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "druid", "spec": spec, "level": level, "talents_string": talents,
        "rotation": rotation, "iterations": iterations, "fight_length": 20
    })
}

/// A Balance Druid casting one spell.
fn casting(level: u32, talents: &str, spell: u32, iterations: u32) -> Value {
    talented(level, "balance", talents, &[cast(spell)], iterations)
}

/// Casts the spell in the first second and never again, so all its ticks run.
pub(super) fn once(spell: u32) -> Value {
    let mut entry = cast(spell);
    entry["action"]["condition"] = json!({"cmp": {
        "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "1s"}}
    }});
    entry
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

fn average(range: &Value) -> f64 {
    number(&range["total"]) / number(&range["count"])
}

/// A percentage of the landed hits that were critical, or of the casts that missed.
fn crits(target: &Value) -> f64 {
    100.0 * number(&target["crits"]) / landed(target)
}

fn misses(target: &Value) -> f64 {
    100.0 * number(&target["misses"]) / number(&target["casts"])
}

/// "Reduces the cast time of your Wrath and Starfire spells by 0.1/0.2/0.3/0.4/0.5 sec and the
/// Mana cost of your Wrath spell by 10/20/30/40/50%", from 2 and 3.5 sec.
#[test]
fn starlight_wrath_is_faster_and_cheapens_wrath_only() {
    for case in &CASES {
        for (spell, seconds, cheaper) in [(case.wrath, 2.0, 0.1), (case.starfire, 3.5, 0.0)] {
            let run = |rank: u32| {
                let result = fight(&casting(case.level, &rank.to_string(), spell, 50), &[]);
                let target = action(&result, spell);
                let (spent, casts) = rage(&result, spell);
                // The time counts the cast each of the 50 fights ends in the middle of.
                let started = number(&target["casts"]) + 50.0;
                let time = number(&target["castTimeMs"]) / started / 1000.0;
                (time, -spent / casts)
            };
            let untalented = run(0);
            for rank in 0..=5 {
                let what = format!("L{} {spell} rank {rank}", case.level);
                let (time, cost) = run(rank);
                assert_near(time, seconds - 0.1 * f64::from(rank), 1e-6, &what);
                let share = 1.0 - cheaper * f64::from(rank);
                assert_near(cost, untalented.1 * share, 1e-6, &what);
            }
        }
    }
}

/// "Increases the damage and healing done by your periodic spells and effects by 2/4/6/8/10%",
/// which since 25 November 2026 reaches Hurricane and Tranquility.
#[test]
fn genesis_raises_ticks_of_damage_and_healing() {
    const RAKE: [(u32, u32); 2] = [(30, 1822), (60, 9904)];
    for rank in 0..=5 {
        let more = 1.0 + 0.02 * f64::from(rank);
        let talents = format!("0{rank}");
        for case in &CASES {
            let tick = |talents: &str| {
                let result = fight(&casting(case.level, talents, case.moonfire, 50), &[]);
                average(&ticking(&result, case.moonfire)["tickRange"])
            };
            let what = format!("L{} Moonfire rank {rank}", case.level);
            assert_near(tick(&talents) / tick(""), more, 1e-6, &what);

            for heal in [774, 8936, 740] {
                let tick = |talents: &str| {
                    let rotation = [cast(heal)];
                    let request = talented(case.level, "restoration", talents, &rotation, 50);
                    average(&ticking(&fight(&request, &[]), heal)["noncritHealingTicks"])
                };
                let what = format!("L{} {heal} rank {rank}", case.level);
                assert_near(tick(&talents) / tick(""), more, 1e-6, &what);
            }
        }
        for (level, rake) in RAKE {
            let run = |talents: &str| {
                let rotation = [cast(CAT_FORM), cast(rake)];
                fight(&talented(level, "feral-cat", talents, &rotation, 50), &[])
            };
            let (with, without) = (run(&talents), run(""));
            let (with, without) = (action(&with, rake), action(&without, rake));
            let what = format!("L{level} Rake rank {rank}");
            let ticks = average(&with["tickRange"]) / average(&without["tickRange"]);
            assert_near(ticks, more, 1e-6, &what);
            let hits = average(&with["hitRange"]) / average(&without["hitRange"]);
            assert_near(hits, 1.0, 1e-6, &what);
        }
        // Hurricane, whose first rank is learned at 40, and the spell each of its ticks casts.
        for (level, hurricane, tick) in [(40, 16914, 1_278_965), (60, 17402, 1_278_759)] {
            let hit = |talents: &str| {
                let result = fight(&casting(level, talents, hurricane, 50), &[]);
                average(&action(&result, tick)["hitRange"])
            };
            let what = format!("L{level} Hurricane rank {rank}");
            assert_near(hit(&talents) / hit(""), more, 1e-6, &what);
        }
    }
}

/// "Reduces the Mana cost of your damaging spells by 8/17/25%".
#[test]
fn moonglow_cuts_the_cost_of_damaging_spells() {
    for case in &CASES {
        for spell in [case.wrath, case.starfire, case.moonfire] {
            let cost = |rank: u32| {
                let talents = format!("05{rank}");
                let result = fight(&casting(case.level, &talents, spell, 10), &[]);
                let (spent, casts) = rage(&result, spell);
                -spent / casts
            };
            for (rank, cut) in [(1, 0.08), (2, 0.17), (3, 0.25)] {
                let what = format!("L{} {spell} rank {rank}", case.level);
                assert_near(cost(rank), cost(0) * (1.0 - cut), 1e-6, &what);
            }
        }
    }
}

/// "Increases the damage and critical strike chance of your Moonfire spell by 5/10% and gives your
/// Starfire spell a 50/100% chance not to lose casting time from taking damage."
#[test]
fn moon_and_stars_raises_moonfire_and_steadies_starfire() {
    for case in &CASES {
        let moonfire = |rank: u32| {
            let talents = format!("500{rank}");
            let result = fight(&casting(case.level, &talents, case.moonfire, 4000), &[]);
            let hit = action(&result, case.moonfire);
            let tick = average(&ticking(&result, case.moonfire)["tickRange"]);
            (average(&hit["hitRange"]), tick, crits(hit))
        };
        // Casts of a target that swings every second, so every cast is hit two or three times.
        let casts = |rank: u32, spell: u32, swings: bool| {
            let mut request = casting(case.level, &format!("500{rank}"), spell, 1000);
            if swings {
                request = swinging(request, 10.0, 1);
            }
            number(&action(&fight(&request, &[]), spell)["casts"])
        };
        let untalented = moonfire(0);
        let steady = casts(0, case.starfire, false);
        let pushed = casts(0, case.starfire, true);
        assert!(pushed < 0.6 * steady, "L{}", case.level);
        for rank in 1..=2 {
            let what = format!("L{} rank {rank}", case.level);
            let more = 0.05 * f64::from(rank);
            let (hit, tick, crit) = moonfire(rank);
            assert_near(hit / untalented.0, 1.0 + more, 0.003, &what);
            assert_near(tick / untalented.1, 1.0 + more, 1e-6, &what);
            // About 50,000 casts a rank.
            assert_near(crit - untalented.2, 100.0 * more, 0.6, &what);

            // Half the hits still cost time at the first rank and none do at the second.
            let kept = casts(rank, case.starfire, true);
            match rank {
                1 => assert!(1.3 * pushed < kept && kept < 0.9 * steady, "{what}"),
                _ => assert_near(kept, steady, 1e-6, &what),
            }
            // Wrath has no such protection.
            let wrath = casts(rank, case.wrath, true);
            assert_near(wrath, casts(0, case.wrath, true), 1e-6, &what);
        }
    }
}

/// "Increases your critical strike chance with spells and melee attacks by 2/4%."
#[test]
fn natures_majesty_crits_more_often_with_spells_and_swings() {
    for case in &CASES {
        let run = |rank: u32| {
            let talents = format!("5000{rank}");
            let result = fight(&casting(case.level, &talents, case.wrath, 5000), &[]);
            let spell = crits(action(&result, case.wrath));
            let request = talented(case.level, "feral-cat", &talents, &[cast(CAT_FORM)], 5000);
            let result = fight(&request, &[]);
            let actions = player(&result)["actions"].as_array().unwrap();
            let swing = actions
                .iter()
                .find(|action| action["id"]["otherId"] == "OtherActionAttack")
                .map(|action| &action["targets"][0])
                .unwrap();
            let swing = 100.0 * number(&swing["crits"]) / number(&swing["casts"]);
            (spell, swing)
        };
        let untalented = run(0);
        for rank in 1..=2 {
            let what = format!("L{} rank {rank}", case.level);
            let (spell, swing) = run(rank);
            // 50,000 Wraths and 100,000 swings a rank.
            assert_near(spell - untalented.0, 2.0 * f64::from(rank), 0.5, &what);
            assert_near(swing - untalented.1, 2.0 * f64::from(rank), 0.5, &what);
        }
    }
}

/// "Increases the range of your offensive Balance spells by 10/20% and improves your chance to hit
/// by 2/4%." Starfire reaches 30 yards.
#[test]
fn natures_reach_casts_from_further_and_misses_less() {
    for case in &CASES {
        let run = |rank: u32, distance: u32| {
            let mut request = casting(case.level, &format!("50000{rank}"), case.starfire, 5000);
            request["target_level"] = json!(case.level + 2);
            fight_as(&request, |proto| {
                proto["raid"]["parties"][0]["players"][0]["distanceFromTarget"] = json!(distance);
            })
        };
        let near = |rank| misses(action(&run(rank, 20), case.starfire));
        for rank in 0..=2 {
            let what = format!("L{} rank {rank}", case.level);
            assert_near(near(0) - near(rank), 2.0 * f64::from(rank), 0.5, &what);
            let casts = |yards| number(&action(&run(rank, yards), case.starfire)["casts"]);
            assert!(casts(30 + 3 * rank) > 0.0, "{what}");
            assert_near(casts(31 + 3 * rank), 0.0, 0.0, &what);
        }
    }
}

/// "Increases the duration of your Moonfire and Rejuvenation spells by 3 sec, your Regrowth spell
/// by 6 sec", each ticking every 3 sec. It needs both ranks of Nature's Majesty.
#[test]
fn natures_splendor_adds_ticks_of_damage_and_healing() {
    for case in &CASES {
        for (spec, spell, ticks, longer) in [
            ("balance", case.moonfire, 4.0, 5.0),
            ("restoration", 774, 4.0, 5.0),
            ("restoration", 8936, 7.0, 9.0),
        ] {
            for (talents, expected) in [("50302", ticks), ("50302001", longer)] {
                let mut request = talented(case.level, spec, talents, &[once(spell)], 200);
                request["fight_length"] = json!(40);
                let result = fight(&request, &[]);
                let target = action(&result, spell);
                let landed = number(&target["casts"]) - number(&target["misses"]);
                let what = format!("L{} {spell} {talents}", case.level);
                let ticking = ticking(&result, spell);
                let ticks = number(&ticking["ticks"]) + number(&ticking["critTicks"]);
                assert_near(ticks / landed, expected, 1e-6, &what);
            }
        }
    }
}

/// "Increases the damage done by your Entangling Roots by 25/50/75%." No Druid here has that
/// spell, so the points are accepted and change nothing until it exists.
#[test]
fn improved_entangling_roots_changes_nothing_without_its_spell() {
    for case in &CASES {
        let run = |rank: u32| {
            let talents = format!("550000{rank}");
            simulate(
                casting(case.level, &talents, case.wrath, 20)
                    .to_string()
                    .as_bytes(),
            )
            .unwrap()
            .dps
        };
        for rank in 1..=3 {
            assert_eq!(run(rank), run(0), "L{} rank {rank}", case.level);
        }
    }
}

/// Builds of these talents alone, and a build with a talent `forever-sim` does not check yet.
#[test]
fn accepts_the_early_balance_talents() {
    for (case, talents) in CASES.iter().zip(["55302231", "55322231"]) {
        let spells = [case.moonfire, case.starfire];
        let rotation = [once(case.moonfire), cast(case.starfire)];
        let request = talented(case.level, "balance", talents, &rotation, 20);
        let result = simulate(request.to_string().as_bytes()).unwrap();
        for spell in spells {
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(casts.any(|cast| cast.spell_id == spell), "{spell}");
        }
    }
}

/// The later talents' two levels: Moonkin Form needs 40.
const LATE: [Case; 2] = [
    Case {
        level: 40,
        starfire: 8950,
        wrath: 5180,
        moonfire: 8929,
    },
    CASES[1],
];
/// Robes of Dark Summons, a chest with 84 armor and no agility.
const ROBE: u32 = 280_057;
const ECLIPSE: u32 = 408_255;

fn active(aura: u32) -> Value {
    json!({"auraIsActive": {"auraId": {"spellId": aura}}})
}

/// Before this many seconds, so every cast begun is finished in the 20 a fight lasts.
fn before(seconds: u32) -> Value {
    json!({"cmp": {
        "op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": format!("{seconds}s")}}
    }})
}

/// "Decreasing their chance to hit with attacks by 2% and causing 48 Nature damage over 12 sec",
/// a tick every 2 seconds, and 15, 20, 25 and 31 a tick from the trained ranks
/// (<https://foreverdb.net/data/simdata.json>). Genesis raises the ticks and Nature's Splendor
/// adds one.
#[test]
fn insect_swarm_ticks_for_its_rank() {
    for (level, spell, tick) in [
        (25, 5570, 8.0),
        (30, 24974, 15.0),
        (40, 24975, 20.0),
        (50, 24976, 25.0),
        (60, 24977, 31.0),
    ] {
        // Nature's Splendor's one point goes to Improved Entangling Roots in the first build.
        for (talents, more, ticks) in [
            ("503222101", 1.0, 6.0),
            ("503222011", 1.0, 7.0),
            ("550220011", 1.1, 7.0),
        ] {
            let what = format!("L{level} {talents}");
            let request = talented(level, "balance", talents, &[once(spell)], 200);
            let result = fight(&request, &[]);
            let target = action(&result, spell);
            let landed = number(&target["casts"]) - number(&target["misses"]);
            let all = number(&target["ticks"]) + number(&target["critTicks"]);
            assert_near(average(&target["tickRange"]), tick * more, 1e-6, &what);
            assert_near(all / landed, ticks, 1e-6, &what);
        }
    }
    // The hit chance has no part in a swinging target's blows, which is refused, not ignored.
    let request = talented(60, "balance", "503222011", &[cast(24977)], 10);
    let request = swinging(request, 10.0, 1).to_string();
    let refused = simulate(request.as_bytes()).err().unwrap().message;
    assert!(refused.contains("changes the target's swings"), "{refused}");
}

/// "Increases the critical strike damage bonus of your Arcane and Nature spells by
/// 20/40/60/80/100%", from half the hit.
#[test]
fn vengeance_raises_the_crit_bonus() {
    for case in &LATE {
        for spell in [case.wrath, case.starfire, case.moonfire] {
            for rank in 0..=5 {
                let talents = format!("553220010{rank}");
                let result = fight(&casting(case.level, &talents, spell, 2000), &[]);
                let target = action(&result, spell);
                let bonus = average(&target["critRange"]) / average(&target["hitRange"]) - 1.0;
                let what = format!("L{} {spell} rank {rank}", case.level);
                assert_near(bonus, 0.5 * (1.0 + 0.2 * f64::from(rank)), 0.02, &what);
            }
        }
    }
}

/// "All non-periodic spell criticals grace you with a blessing of nature, increasing your
/// spellcasting speed and reducing your global cooldown by 10% for 3 sec."
#[test]
fn natures_grace_quickens_casts_after_a_crit() {
    for case in &LATE {
        // Every spell that lands is a crit.
        let run = |talents: &str, spell: u32| {
            let rotation = [cast_if(spell, before(8))];
            let request = talented(case.level, "balance", talents, &rotation, 100);
            fight_as(&request, |proto| {
                let player = &mut proto["raid"]["parties"][0]["players"][0];
                if case.level < 60 {
                    player["characterSheet"]["spellCrit"] = json!(vec![200.0; 6]);
                } else {
                    let mut stats = [0.0; 14];
                    stats[13] = 14.0 * 200.0;
                    player["bonusStats"] = json!({"stats": stats});
                }
            })
        };
        for spell in [case.starfire, case.moonfire] {
            let (with, without) = (run("5532223000001", spell), run("5532223", spell));
            // The first cast has no crit before it, and a miss lets the 3 seconds run out.
            let time = |result: &Value| {
                let target = action(result, spell);
                let casts = number(&target["casts"]);
                let slow = 100.0 + number(&target["misses"]);
                (number(&target["castTimeMs"]) / 1000.0, casts, slow)
            };
            let what = format!("L{} {spell}", case.level);
            let base = if spell == case.starfire { 3.0 } else { 1.5 };
            // Moonfire's time is its global cooldown, which loses 10% and then to the haste.
            let quick = if spell == case.starfire {
                3.0 / 1.1
            } else {
                1.35 / 1.1
            };
            let (seconds, casts, _) = time(&without);
            assert_near(seconds / casts, base, 1e-6, &what);
            let (seconds, casts, slow) = time(&with);
            let least = (100.0 * base + (casts - 100.0) * quick) / casts;
            let most = (slow * base + (casts - slow) * quick) / casts;
            assert!(
                least - 1e-5 < seconds / casts && seconds / casts < most + 1e-5,
                "{what} {least} {} {most}",
                seconds / casts
            );
        }
    }
}

/// "All non-periodic spell criticals": a direct heal's crit too, and not a heal over time's.
#[test]
fn natures_grace_hears_direct_heals() {
    for (level, healing_touch, regrowth, rejuvenation) in
        [(40, 6778, 8940, 3627), (60, HEALING_TOUCH, 9858, 9841)]
    {
        let run = |spell: u32| {
            let rotation = [cast(spell)];
            let talents = "5532223000001";
            let request = talented(level, "restoration", talents, &rotation, 500);
            let result = fight(&request, &[]);
            let target = &player(&result)["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|action| action["id"]["spellId"] == spell)
                .unwrap()["targets"][1];
            (procs(&result, 16886, 500.0), number(&target["crits"]))
        };
        for spell in [healing_touch, regrowth] {
            let (procs, crits) = run(spell);
            assert!(
                crits > 50.0 && procs > 0.8 * crits,
                "L{level} {spell}: {procs} {crits}"
            );
        }
        assert_near(run(rejuvenation).0, 0.0, 1e-9, "Rejuvenation");
    }
}

/// "Increases the critical strike chance of your Wrath spell by 7/13/20%, and your Wrath spell
/// reduces the cast time of your next 2 Starfire spells by 0.17/0.33/0.50 sec. Stores up to 4
/// charges."
#[test]
fn eclipse_crits_with_wrath_and_quickens_starfire() {
    for case in &LATE {
        let crit = |rank: u32| {
            let talents = format!("5532223000000{rank}");
            let result = fight(&casting(case.level, &talents, case.wrath, 4000), &[]);
            crits(action(&result, case.wrath))
        };
        let untalented = crit(0);
        for (rank, more, cut) in [(1, 7.0, 0.17), (2, 13.0, 0.33), (3, 20.0, 0.5)] {
            let what = format!("L{} rank {rank}", case.level);
            let talents = format!("5532223000000{rank}");
            assert_near(crit(rank) - untalented, more, 0.8, &what);

            // One Wrath, then three, then Starfire while a charge is left.
            for (seconds, charges) in [(1, 2.0), (4, 4.0)] {
                let rotation = [
                    cast_if(case.wrath, before(seconds)),
                    cast_if(case.starfire, active(ECLIPSE)),
                ];
                let request = talented(case.level, "balance", &talents, &rotation, 500);
                let result = fight(&request, &[]);
                let starfire = action(&result, case.starfire);
                let time = number(&starfire["castTimeMs"]) / number(&starfire["casts"]) / 1000.0;
                assert_near(time, 3.0 - cut, 1e-6, &what);
                let each = number(&starfire["casts"]) / 500.0;
                assert!(each <= charges && each > 0.9 * charges, "{what} {each}");
            }
        }
    }
}

/// "Increasing Arcane and Nature damage done by 10%, Omen of Clarity's chance to trigger by 100%,
/// Armor contribution from items by 360%, and all party or raid members within 45 yards have
/// their Critical Strike chance increased by 3%." A Balance Druid with the talent fights in the
/// form from the start.
#[test]
fn moonkin_form_raises_damage_crit_armor_and_omen() {
    const WITH: &str = "5532223110001051";
    const WITHOUT: &str = "553222311000105";
    for case in &LATE {
        for spell in [case.starfire, case.wrath, case.moonfire] {
            let run = |talents: &str| fight(&casting(case.level, talents, spell, 5000), &[]);
            let (with, without) = (run(WITH), run(WITHOUT));
            let (more, base) = (action(&with, spell), action(&without, spell));
            let what = format!("L{} {spell}", case.level);
            let hits = average(&more["hitRange"]) / average(&base["hitRange"]);
            let omen = |result: &Value| procs(result, 16870, 5000.0);
            assert_near(hits, 1.1, 0.003, &what);
            assert_near(crits(more) - crits(base), 3.0, 0.8, &what);
            let rolls = |target: &Value| number(&target["casts"]);
            let share = omen(&with) / rolls(more) / (omen(&without) / rolls(base));
            assert_near(share, 2.0, 0.15, &what);
        }
        let insect_swarm = if case.level < 60 { 24975 } else { 24977 };
        for spell in [case.moonfire, insect_swarm] {
            let tick = |talents: &str| {
                let rotation = [once(spell)];
                let request = talented(case.level, "balance", talents, &rotation, 50);
                let result = fight(&request, &[]);
                average(&ticking(&result, spell)["tickRange"])
            };
            let what = format!("L{} {spell} tick", case.level);
            assert_near(tick(WITH) / tick(WITHOUT), 1.1, 1e-6, &what);
        }
        // Armor shows in what a swing of 1000 does: A / (A + C) is stopped.
        let armor = |talents: &str, gear: &[u32]| {
            let mut request = talented(case.level, "balance", talents, &[], 50);
            request["gear"] = json!(gear);
            request["target_swing"] =
                json!({"min_damage": 1000, "max_damage": 1000.001, "speed": 1});
            let hit = average(&taken(&fight(&request, &[]))["hitRange"]);
            (1000.0 / hit - 1.0) * 5500.0
        };
        let robe = |talents: &str| armor(talents, &[]) - armor(talents, &[ROBE]);
        assert_near(
            robe(WITH) / robe(WITHOUT),
            4.6,
            1e-3,
            &format!("L{}", case.level),
        );
    }
}

/// Whole legal builds of the sixteen Balance talents run at a levelling level and at 60, each with
/// a rotation that casts everything the talents touch.
#[test]
fn whole_balance_builds_run() {
    for (level, talents) in [
        (40, "5532223110001051"),
        (60, "5532223110001051"),
        (60, "5532220115001351"),
        (60, "5532220115221351"),
    ] {
        let case = &LATE[usize::from(level == 60)];
        let insect_swarm = if level < 60 { 24975 } else { 24977 };
        let moonfire = json!({"not": {"val": {"dotIsActive": {"spellId": {"spellId": case.moonfire, "tag": 1}}}}});
        let rotation = [
            once(insect_swarm),
            cast_if(case.moonfire, moonfire),
            cast_if(case.starfire, active(ECLIPSE)),
            cast(case.wrath),
        ];
        let request = talented(level, "balance", talents, &rotation, 50);
        let result = simulate(request.to_string().as_bytes()).unwrap();
        let mut spells = vec![case.moonfire, insect_swarm, case.wrath];
        if talents.as_bytes()[13] > b'0' {
            spells.push(case.starfire);
        }
        for spell in spells {
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(
                casts.any(|cast| cast.spell_id == spell),
                "L{level} {talents} {spell}"
            );
        }
    }
}

/// "Your Starfire spell has a 8/15% chance to stun its target", "Increases the maximum number of
/// targets you may have affected by Entangling Roots by 1/2" and "When you cast Innervate on a
/// target other than yourself, you gain 20/40/60/80/100% of the effect as well." A stunned target
/// swings on, no Druid here has Entangling Roots, and there is no ally to cast Innervate on.
#[test]
fn talents_without_their_mechanic_change_nothing() {
    for case in &LATE {
        let run = |talents: &str| {
            let rotation = [cast(29166), cast(case.starfire)];
            let request = talented(case.level, "balance", talents, &rotation, 100);
            let result = simulate(swinging(request, 10.0, 2).to_string().as_bytes()).unwrap();
            (result.dps, result.dtps)
        };
        let builds = [
            ("5532223", vec!["55322230001", "55322230002"]),
            ("5532223", vec!["553222300001", "553222300002"]),
            (
                "5532223110001",
                vec![
                    "553222311000101",
                    "553222311000102",
                    "553222311000103",
                    "553222311000104",
                    "553222311000105",
                ],
            ),
        ];
        for (base, ranks) in builds {
            for talents in ranks {
                assert_eq!(run(talents), run(base), "L{} {talents}", case.level);
            }
        }
    }
}

/// The ranks of the heals trained at 30 and at 60, and the Bear Form known there.
const HEALS: [(u32, u32, u32, u32, u32); 2] = [
    (30, 5189, 8940, 2090, 5487),
    (60, HEALING_TOUCH, 9858, 9841, 9634),
];

/// The player's stats as the fight starts.
pub(super) fn stats(request: &Value) -> impl Fn(&str) -> f64 {
    let request: translate::Request = serde_json::from_value(request.clone()).unwrap();
    let (explicit, armor) = (request.known_spells.is_some(), request.armor.is_some());
    let (request, auto_attack) = request
        .to_protojson()
        .unwrap_or_else(|error| panic!("{}", error.message));
    let bytes = serde_json::to_vec(&request).unwrap();
    let stats = forever_engine::levelling::prepare_with_sheet(&bytes, "stats", auto_attack, explicit, false, armor)
        .unwrap()
        .player
        .stats
        .clone();
    move |name| stats[name]
}

/// What a spell healed, overhealing included: the healer's heals land on the second target.
fn healed(result: &Value, spell: u32) -> f64 {
    let target = &player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["id"]["spellId"] == spell)
        .unwrap()["targets"][1];
    number(&target["healing"]) + number(&target["overhealing"])
}

/// "Gives your Arcane and Nature spells a 14/28/42/56/70% chance to not lose casting time when you
/// take damage." The fight ends 0.2 sec after the cast would, and a hit costs up to 0.5.
#[test]
fn natures_focus_keeps_arcane_and_nature_casts() {
    for (case, (_, healing_touch, regrowth, ..)) in CASES.iter().zip(HEALS) {
        for (spec, spell, seconds) in [
            ("balance", case.wrath, 2.2),
            ("balance", case.starfire, 3.7),
            ("restoration", regrowth, 2.2),
            ("restoration", healing_touch, 3.7),
        ] {
            // At most one swing lands in the fight.
            let finished = |rank: u32| {
                let talents = format!("--{rank}{}", 5 - rank);
                let request = talented(case.level, spec, &talents, &[once(spell)], 5000);
                let result = fight_as(&swinging(request, 10.0, 5), |proto| {
                    proto["encounter"]["duration"] = json!(seconds);
                });
                let actions = player(&result)["actions"].as_array().unwrap();
                let targets = actions
                    .iter()
                    .filter(|action| action["id"]["spellId"] == spell)
                    .flat_map(|action| action["targets"].as_array().unwrap());
                let landed: f64 = targets.map(|t| landed(t) + number(&t["misses"])).sum();
                landed / 5000.0
            };
            let untalented = finished(0);
            assert!(untalented < 0.75, "L{} {spell} {untalented}", case.level);
            for rank in 1..=5 {
                let kept = (finished(rank) - untalented) / (1.0 - untalented);
                let what = format!("L{} {spell} rank {rank}", case.level);
                assert_near(kept, 0.14 * f64::from(rank), 0.04, &what);
            }
        }
    }
}

/// "Increases your Intellect by 2/4/6/8/10%. In addition, while in Bear Form or Dire Bear Form your
/// Stamina is increased by 4/8/12/16/20% and while in Cat Form your Strength is increased by
/// 2/4/6/8/10%." A stat is a whole number of points.
#[test]
fn heart_of_the_wild_raises_intellect_and_each_forms_stat() {
    for level in [30, 60] {
        for (spec, strength, stamina) in [
            ("balance", 0.0, 0.0),
            ("restoration", 0.0, 0.0),
            ("feral-cat", 0.02, 0.0),
            ("feral-bear", 0.0, 0.04),
        ] {
            let stats = |rank: u32| stats(&talented(level, spec, &format!("--0{rank}"), &[], 1));
            let untalented = stats(0);
            for rank in 1..=5 {
                let talented = stats(rank);
                for (stat, more) in [
                    ("Intellect", 0.02),
                    ("Strength", strength),
                    ("Stamina", stamina),
                ] {
                    let more = 1.0 + more * f64::from(rank);
                    let whole = (untalented(stat) * more + 1e-9).floor();
                    let what = format!("L{level} {spec} {stat} rank {rank}");
                    assert_eq!(talented(stat), whole, "{what}");
                }
            }
        }
        // The cat's Strength reaches its swings.
        let swings = |talents: &str| {
            let request = talented(level, "feral-cat", talents, &[cast(CAT_FORM)], 50);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            result.dps.unwrap()
        };
        assert!(swings("--05") > swings(""), "L{level}");
    }
}

/// "Reduces the cast time of your Healing Touch and Wild Growth spells by 0.1/0.2/0.3/0.4/0.5 sec
/// and increases all damage you deal by 2/4/6/8/10%." Wild Growth is a later talent.
#[test]
fn naturalist_quickens_healing_touch_and_raises_all_damage() {
    for (case, (_, healing_touch, regrowth, ..)) in CASES.iter().zip(HEALS) {
        let time = |rank: u32, spell: u32| {
            let rotation = [cast_if(spell, before(8))];
            let talents = format!("--50{rank}");
            let request = talented(case.level, "restoration", &talents, &rotation, 50);
            let result = fight(&request, &[]);
            let target = action(&result, spell);
            number(&target["castTimeMs"]) / number(&target["casts"]) / 1000.0
        };
        let damage = |rank: u32, spec: &str, spell: u32| {
            let request = talented(case.level, spec, &format!("--50{rank}"), &[cast(spell)], 50);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            result.dps.unwrap()
        };
        for rank in 0..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let less = 0.1 * f64::from(rank);
            assert_near(time(rank, healing_touch), 3.5 - less, 1e-6, &what);
            assert_near(time(rank, regrowth), 2.0, 1e-6, &what);
            for (spec, spell) in [
                ("balance", case.wrath),
                ("balance", case.moonfire),
                ("feral-cat", CAT_FORM),
            ] {
                let share = damage(rank, spec, spell) / damage(0, spec, spell);
                let what = format!("{what} {spell}");
                assert_near(share, 1.0 + 0.02 * f64::from(rank), 1e-6, &what);
            }
        }
    }
}

/// "Allows 17/33/50% of your Mana regeneration to continue while casting."
#[test]
fn reflection_keeps_mana_regeneration_while_casting() {
    for case in &CASES {
        // A tick of regeneration inside the five seconds after a cast, and one outside them.
        let tick = |rank: u32, casting: u32| {
            let rotation = [cast_if(case.wrath, before(8))];
            let talents = format!("--500{rank}");
            let request = talented(case.level, "balance", &talents, &rotation, 50);
            let result = fight(&request, &[]);
            let regen = player(&result)["resources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|resource| {
                    resource["id"]["otherId"] == "OtherActionManaRegen"
                        && resource["id"]["tag"] == casting
                })
                .unwrap();
            number(&regen["gain"]) / number(&regen["events"])
        };
        for (rank, share) in [(0, 0.0), (1, 0.17), (2, 0.33), (3, 0.5)] {
            let what = format!("L{} rank {rank}", case.level);
            assert_near(tick(rank, 1), share * tick(rank, 2), 1e-6, &what);
        }
    }
}

/// "Reduces the mana cost of all shapeshifting by 10/20/30%."
#[test]
fn natural_shapeshifter_cheapens_every_form() {
    let cost = |level: u32, spec: &str, talents: &str, form: u32| {
        let result = fight(&talented(level, spec, talents, &[cast(form)], 10), &[]);
        let mana = player(&result)["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|spent| spent["id"]["spellId"] == form && spent["type"] == "ResourceTypeMana")
            .unwrap();
        number(&mana["gain"]) / number(&mana["events"])
    };
    for (level, spec, balance, form) in [
        (30, "feral-cat", "", CAT_FORM),
        (30, "feral-bear", "", 5487),
        (60, "feral-cat", "", CAT_FORM),
        (60, "feral-bear", "", 9634),
        (60, "balance", "5532223110001051", 24858),
    ] {
        let cost = |rank: u32| cost(level, spec, &format!("{balance}--5000{rank}"), form);
        for rank in 0..=3 {
            let what = format!("L{level} {form} rank {rank}");
            assert_near(
                cost(rank) / cost(0),
                1.0 - 0.1 * f64::from(rank),
                1e-6,
                &what,
            );
        }
    }
}

/// "Reduces the threat generated by your Nature and Arcane spells by 10/20/30%."
#[test]
fn subtlety_cuts_the_threat_of_nature_and_arcane_spells() {
    for (case, (_, healing_touch, _, rejuvenation, _)) in CASES.iter().zip(HEALS) {
        for (spec, spell, cut) in [
            ("balance", case.wrath, 0.1),
            ("balance", case.starfire, 0.1),
            ("balance", case.moonfire, 0.1),
            ("restoration", healing_touch, 0.1),
            ("restoration", rejuvenation, 0.1),
            ("feral-cat", CAT_FORM, 0.0), // The cat's own swings.
        ] {
            let threat = |rank: u32| {
                let talents = format!("--55000{rank}");
                let request = talented(case.level, spec, &talents, &[cast(spell)], 50);
                let result = fight(&request, &[]);
                let actions = player(&result)["actions"].as_array().unwrap();
                let targets = actions
                    .iter()
                    .flat_map(|action| action["targets"].as_array().unwrap());
                targets.map(|t| number(&t["threat"])).sum::<f64>()
            };
            let untalented = threat(0);
            assert!(untalented > 0.0);
            for rank in 1..=3 {
                let what = format!("L{} {spell} rank {rank}", case.level);
                let share = threat(rank) / untalented;
                assert_near(share, 1.0 - cut * f64::from(rank), 1e-6, &what);
            }
        }
    }
}

/// "Increases the effect of all your healing spells by 2/4/6/8/10%", Tranquility's too, which the
/// talent's client row names (<https://foreverdb.net/data/simdata.json>).
#[test]
fn gift_of_nature_raises_every_heal() {
    for (level, healing_touch, regrowth, rejuvenation, _) in HEALS {
        let tranquility = if level < 60 { 740 } else { 9863 };
        for spell in [healing_touch, regrowth, rejuvenation, tranquility] {
            let healed = |rank: u32| {
                let talents = format!("--550000{rank}");
                let request = talented(level, "restoration", &talents, &[cast(spell)], 50);
                healed(&fight(&request, &[]), spell)
            };
            for rank in 1..=5 {
                let what = format!("L{level} {spell} rank {rank}");
                let more = 1.0 + 0.02 * f64::from(rank);
                assert_near(healed(rank) / healed(0), more, 1e-6, &what);
            }
        }
    }
}

/// "When your Rejuvenation or Regrowth spell expires due to its duration, the target is instantly
/// healed for an amount equal to 100% of your Spirit." Nothing here dispels a heal.
#[test]
fn bloom_heals_for_spirit_when_a_heal_over_time_ends() {
    const BLOOM: u32 = 1_328_622;
    for (level, healing_touch, regrowth, rejuvenation, _) in HEALS {
        for (spell, blooms) in [(regrowth, 1.0), (rejuvenation, 1.0), (healing_touch, 0.0)] {
            let run = |talents: &str| {
                let mut request = talented(level, "restoration", talents, &[once(spell)], 200);
                request["fight_length"] = json!(40);
                let result = fight(&request, &[]);
                let actions = player(&result)["actions"].as_array().unwrap();
                let bloom = actions
                    .iter()
                    .find(|action| action["id"]["spellId"] == BLOOM)
                    .map_or(json!({}), |action| action["targets"][1].clone());
                let (hits, crits) = (number(&bloom["hits"]), number(&bloom["crits"]));
                let healed = number(&bloom["healing"]) + number(&bloom["overhealing"]);
                // A crit heals for half as much again.
                let spirit = stats(&request)("Spirit");
                (hits + crits, healed, spirit * (hits + 1.5 * crits))
            };
            let what = format!("L{level} {spell}");
            assert_eq!(run("--55").0, 0.0, "{what}");
            let (count, healed, expected) = run("--55000001");
            assert_near(count / 200.0, blooms, 1e-6, &what);
            assert_near(healed, expected, 1e-3, &what);
        }
    }
}

/// Whole legal builds of these talents, alone and with Balance's, run at a levelling level and at
/// 60 as a healer, a caster, a cat and a bear.
#[test]
fn whole_early_restoration_builds_run() {
    for (level, talents) in [(30, "--55533"), (60, "55302231--55533351")] {
        let at = usize::from(level == 60);
        let (case, (_, healing_touch, regrowth, rejuvenation, bear)) = (&CASES[at], HEALS[at]);
        for (spec, spells) in [
            ("restoration", vec![rejuvenation, regrowth, healing_touch]),
            ("balance", vec![case.moonfire, case.wrath]),
            ("feral-cat", vec![CAT_FORM]),
            ("feral-bear", vec![bear]),
        ] {
            let (last, first) = spells.split_last().unwrap();
            let mut rotation: Vec<_> = (1..)
                .step_by(2)
                .zip(first)
                .map(|(second, &spell)| cast_if(spell, before(second)))
                .collect();
            rotation.push(cast(*last));
            let request = talented(level, spec, talents, &rotation, 20);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            assert!(result.dps > Some(0.0) || result.hps > Some(0.0));
            for spell in spells {
                let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
                let cast = casts.any(|cast| cast.spell_id == spell);
                assert!(cast, "L{level} {spec} {spell}");
            }
        }
    }
}

const REJUVENATION: [(u32, u32); 2] = [(40, 3627), (60, 9841)];
const WILD_GROWTH: [(u32, u32); 2] = [(40, 408_120), (60, 1_238_215)];
const SWIFTMEND: u32 = 18562;
const NATURES_SWIFTNESS: u32 = 17116;

/// Seconds a spell's casts took, on average.
fn seconds(result: &Value, spell: u32) -> f64 {
    let target = action(result, spell);
    number(&target["castTimeMs"]) / number(&target["casts"]) / 1000.0
}

/// "Reduces the mana cost of your Healing Touch and Tranquility spells by 2/4/6/8/10%."
#[test]
fn tranquil_spirit_cheapens_healing_touch_and_tranquility() {
    for (level, healing_touch, tranquility, regrowth) in
        [(30, 5189, 740, 8940), (60, HEALING_TOUCH, 9863, 9858)]
    {
        for (spell, less) in [(healing_touch, 0.02), (tranquility, 0.02), (regrowth, 0.0)] {
            let cost = |rank: u32| {
                let talents = format!("--55500000{rank}");
                let request = talented(level, "restoration", &talents, &[once(spell)], 10);
                let (spent, casts) = rage(&fight(&request, &[]), spell);
                spent / casts
            };
            for rank in 1..=5 {
                let what = format!("L{level} {spell} rank {rank}");
                let share = 1.0 - less * f64::from(rank);
                assert_near(cost(rank) / cost(0), share, 1e-6, &what);
            }
        }
    }
}

/// "Increases the effect of your Rejuvenation spell by 5/10/15%."
#[test]
fn improved_rejuvenation_raises_rejuvenation_only() {
    for (level, rejuvenation, regrowth) in [(30, 2090, 8940), (60, 9841, 9858)] {
        for (spell, more) in [(rejuvenation, 0.05), (regrowth, 0.0)] {
            let tick = |rank: u32| {
                let talents = format!("--555000000{rank}");
                let request = talented(level, "restoration", &talents, &[cast(spell)], 50);
                average(&ticking(&fight(&request, &[]), spell)["noncritHealingTicks"])
            };
            for rank in 1..=3 {
                let what = format!("L{level} {spell} rank {rank}");
                let share = 1.0 + more * f64::from(rank);
                assert_near(tick(rank) / tick(0), share, 1e-6, &what);
            }
        }
    }
}

/// "Instantly heals a target with your active Rejuvenation or Regrowth effect for an amount equal
/// to the full duration of the periodic effect", and the effect runs on. Gift of Nature is in the
/// ticks it copies.
#[test]
fn swiftmend_heals_for_a_whole_heal_over_time() {
    for (level, rejuvenation, regrowth) in [(30, 2090, 8940), (60, 9841, 9858)] {
        for (spell, ticks) in [(rejuvenation, 4.0), (regrowth, 7.0)] {
            for talents in ["--55500000001", "--05500050001"] {
                let mut swiftmend = cast(SWIFTMEND);
                swiftmend["action"]["condition"] = json!({"and": {"vals": [
                    before(8), {"auraIsActive": {"auraId": {"spellId": spell}}}
                ]}});
                let rotation = [once(spell), swiftmend];
                let mut request = talented(level, "restoration", talents, &rotation, 200);
                request["fight_length"] = json!(30);
                let result = fight(&request, &[]);
                let what = format!("L{level} {spell} {talents}");
                let dot = ticking(&result, spell);
                let lasted = number(&dot["ticks"]) + number(&dot["critTicks"]);
                assert_eq!(lasted, 200.0 * ticks, "{what}");
                let whole = average(&dot["noncritHealingTicks"]) * ticks;
                let actions = player(&result)["actions"].as_array().unwrap();
                let heal = actions
                    .iter()
                    .find(|action| action["id"]["spellId"] == SWIFTMEND)
                    .unwrap();
                let (hits, crits) = (
                    number(&heal["targets"][1]["hits"]),
                    number(&heal["targets"][1]["crits"]),
                );
                assert_eq!(hits + crits, 200.0, "{what}");
                let expected = whole * (hits + 1.5 * crits);
                assert_near(healed(&result, SWIFTMEND) / expected, 1.0, 1e-6, &what);
            }
        }
    }
}

/// "When activated, your next Nature spell becomes an instant cast spell", every 3 minutes. The
/// client row's mask names Wrath beside the heals; Starfire is Arcane.
#[test]
fn natures_swiftness_makes_only_the_next_nature_cast_instant() {
    // Naturalist 5/5 is its prerequisite, and takes 0.5 sec off Healing Touch and Wild Growth.
    let talents = "--5553335100013001";
    let cases = [
        ("restoration", HEALING_TOUCH, 3.0),
        ("restoration", 9858, 2.0),
        ("restoration", WILD_GROWTH[1].1, 2.5),
        ("balance", 9912, 2.0),
        ("balance", 9876, 3.5),
    ];
    for (spec, spell, cast_time) in cases {
        let time = |rotation: &[Value]| {
            seconds(
                &fight(&talented(60, spec, talents, rotation, 20), &[]),
                spell,
            )
        };
        let what = format!("{spell}");
        assert_near(time(&[once(spell)]), cast_time, 1e-6, &what);
        // An instant cast still takes the 1.5 sec global cooldown.
        let first = if spell == 9876 { cast_time } else { 1.5 };
        let swift = once(NATURES_SWIFTNESS);
        assert_near(time(&[swift.clone(), once(spell)]), first, 1e-6, &what);
        // The second cast takes its full time again: Wild Growth waits for its cooldown.
        let until = if spell == WILD_GROWTH[1].1 { 8 } else { 2 };
        let both = time(&[swift, cast_if(spell, before(until))]);
        let casts = if spell == 9876 { 1.0 } else { 2.0 };
        assert_near(
            both,
            (first + cast_time * (casts - 1.0)) / casts,
            1e-6,
            &what,
        );
    }
    // A spell that is already instant leaves it for the next cast.
    let rotation = [
        once(NATURES_SWIFTNESS),
        once(9841),
        cast_if(HEALING_TOUCH, before(2)),
    ];
    let result = fight(&talented(60, "restoration", talents, &rotation, 20), &[]);
    assert_near(
        seconds(&result, HEALING_TOUCH),
        1.5,
        1e-6,
        "after Rejuvenation",
    );
    // Used whenever it is ready, it quickens two casts in 200 seconds.
    let used = |rotation: &[Value]| {
        let mut request = talented(60, "restoration", talents, rotation, 10);
        request["fight_length"] = json!(200);
        number(&action(&fight(&request, &[]), NATURES_SWIFTNESS)["casts"]) / 10.0
    };
    assert_near(
        used(&[cast(NATURES_SWIFTNESS), cast(5185)]),
        2.0,
        1e-6,
        "uses",
    );
}

/// "Increases your Spirit by 5/10/15%", to a whole number of points.
#[test]
fn living_spirit_raises_spirit() {
    for level in [40, 60] {
        let spirit = |rank: u32| {
            let talents = format!("--555000005000{rank}");
            stats(&talented(level, "restoration", &talents, &[], 1))("Spirit")
        };
        for rank in 1..=3 {
            let whole = (spirit(0) * (1.0 + 0.05 * f64::from(rank)) + 1e-9).floor();
            assert_eq!(spirit(rank), whole, "L{level} rank {rank}");
        }
    }
}

/// "Reduces threat caused by Tranquility by 50/100% and its cooldown by 30/60%", from 5 minutes.
#[test]
fn improved_tranquility_cuts_its_threat_and_cooldown() {
    for (level, tranquility) in [(40, 8918), (60, 9863)] {
        for (rank, casts) in [(0, 1.0), (1, 2.0), (2, 3.0)] {
            let talents = format!("--5550000050000{rank}");
            let run = |spell: u32| {
                let mut request = talented(level, "restoration", &talents, &[cast(spell)], 10);
                request["fight_length"] = json!(250);
                let result = fight(&request, &[]);
                let actions = player(&result)["actions"].as_array().unwrap();
                let heal = actions
                    .iter()
                    .find(|action| action["id"]["spellId"] == spell)
                    .unwrap();
                let target = &heal["targets"][1];
                (
                    number(&heal["targets"][0]["casts"]) / 10.0,
                    number(&target["threat"]) / number(&target["healing"]),
                )
            };
            let what = format!("L{level} rank {rank}");
            let (cast, threat) = run(tranquility);
            assert_near(cast, casts, 1e-6, &what);
            assert_near(threat, 1.0 - 0.5 * f64::from(rank), 1e-6, &what);
            assert_near(run(774).1, 1.0, 1e-6, &what);
        }
    }
}

/// "Increases the critical effect chance of your Regrowth spell by 10/20/30/40/50%."
#[test]
fn improved_regrowth_adds_crit_to_regrowth_only() {
    for (level, regrowth, healing_touch) in [(40, 8941, 6778), (60, 9858, HEALING_TOUCH)] {
        for (spell, more) in [(regrowth, 10.0), (healing_touch, 0.0)] {
            let crit = |rank: u32| {
                let talents = format!("--55500000430030{rank}");
                let request = talented(level, "restoration", &talents, &[once(spell)], 5000);
                let result = fight(&request, &[]);
                let actions = player(&result)["actions"].as_array().unwrap();
                let heal = actions
                    .iter()
                    .find(|action| action["id"]["spellId"] == spell)
                    .unwrap();
                crits(&heal["targets"][1])
            };
            for rank in 1..=5 {
                let what = format!("L{level} {spell} rank {rank}");
                assert_near(crit(rank) - crit(0), more * f64::from(rank), 3.0, &what);
            }
        }
    }
}

/// "Heals the target and their party for 280 over 7 sec", 40 a tick on each of the five, most at
/// first; a 3 sec cast every 6 sec. All five are counted on the one player healed.
#[test]
fn wild_growth_heals_a_party_of_five() {
    for (level, spell) in WILD_GROWTH {
        let run = |talents: &str, rotation: &[Value]| {
            fight(&talented(level, "restoration", talents, rotation, 20), &[])
        };
        let talents = "--5503330053003001";
        let result = run(talents, &[once(spell)]);
        let dot = ticking(&result, spell);
        let ticks = number(&dot["ticks"]) + number(&dot["critTicks"]);
        assert_eq!(ticks, 20.0 * 35.0, "L{level}");
        assert_near(seconds(&result, spell), 3.0, 1e-6, "cast");
        if level == 40 {
            // The trained rank's own 40 a tick, on average: no gear here has healing power.
            assert_near(average(&dot["noncritHealingTicks"]), 40.0, 0.5, "tick");
        }
    }
    // Naturalist takes 0.1 sec a rank off its cast and Gift of Nature adds 2% a rank.
    let spell = WILD_GROWTH[1].1;
    for rank in 0..=5 {
        let run = |talents: &str| {
            let request = talented(60, "restoration", talents, &[once(spell)], 20);
            let result = fight(&request, &[]);
            (seconds(&result, spell), healed(&result, spell))
        };
        let what = format!("rank {rank}");
        let (time, _) = run(&format!("--55{rank}3335153003001"));
        assert_near(time, 3.0 - 0.1 * f64::from(rank), 1e-6, &what);
        let (_, more) = run(&format!("--555333{rank}153003001"));
        let (_, untalented) = run("--5553330153003001");
        assert_near(more / untalented, 1.0 + 0.02 * f64::from(rank), 1e-6, &what);
    }
}

/// Whole legal builds: ForeverDB's best Restoration build at 60, and its talents a level 40 has
/// points for.
#[test]
fn whole_restoration_builds_run() {
    for (at, (level, talents)) in [
        (40, "--0551005103113051"),
        (60, "552022011--0553005103113051"),
    ]
    .into_iter()
    .enumerate()
    {
        let (rejuvenation, wild_growth) = (REJUVENATION[at].1, WILD_GROWTH[at].1);
        let (regrowth, healing_touch) = [(8941, 6778), (9858, HEALING_TOUCH)][at];
        let up = |spell: u32| json!({"auraIsActive": {"auraId": {"spellId": spell}}});
        let rotation = [
            cast(NATURES_SWIFTNESS),
            cast_if(SWIFTMEND, up(rejuvenation)),
            cast_if(rejuvenation, json!({"not": {"val": up(rejuvenation)}})),
            cast(wild_growth),
            cast_if(regrowth, json!({"not": {"val": up(regrowth)}})),
            cast(healing_touch),
        ];
        let request = talented(level, "restoration", talents, &rotation, 20);
        let result = simulate(request.to_string().as_bytes()).unwrap();
        assert!(result.hps > Some(0.0));
        for spell in [
            NATURES_SWIFTNESS,
            SWIFTMEND,
            rejuvenation,
            wild_growth,
            regrowth,
            healing_touch,
        ] {
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(casts.any(|cast| cast.spell_id == spell), "L{level} {spell}");
        }
    }
}

/// The ranks of the cat's and the bear's abilities trained at a level.
struct Beast {
    level: u32,
    claw: u32,
    rake: u32,
    shred: u32,
    maul: u32,
    swipe: u32,
    bear_form: u32,
}

const BEASTS: [Beast; 2] = [
    Beast {
        level: 30,
        claw: 3029,
        rake: 1822,
        shred: 6800,
        maul: 6809,
        swipe: 780,
        bear_form: 5487,
    },
    Beast {
        level: 60,
        claw: 9850,
        rake: 9904,
        shred: SHRED,
        maul: 9881,
        swipe: 9908,
        bear_form: 9634,
    },
];

/// A cat behind the target, or a bear in front of three.
fn beast(level: u32, talents: &str, rotation: &[Value], bear: bool, iterations: u32) -> Value {
    let spec = if bear { "feral-bear" } else { "feral-cat" };
    let mut request = talented(level, spec, talents, rotation, iterations);
    request["behind_target"] = json!(!bear);
    request["targets"] = json!(if bear { 3 } else { 1 });
    request
}

/// The type of resource a spell spent, and how much a time.
fn cost(result: &Value, spell: u32) -> f64 {
    let resources = player(result)["resources"].as_array().unwrap();
    let spent = resources.iter().find(|resource| {
        resource["id"]["spellId"] == spell && resource["type"] != "ResourceTypeComboPoints"
    });
    let spent = spent.unwrap();
    -number(&spent["gain"]) / number(&spent["events"])
}

/// "Reduces the cost of your Maul, Primal Bite, Swipe, Claw, and Rake abilities by 1/2/3/4/5 Rage
/// or Energy", and Shredding Attacks "the Energy cost of your Shred ability by 6/12/18".
#[test]
fn ferocity_and_shredding_attacks_cheapen_their_abilities() {
    for b in &BEASTS {
        let poised = if b.level < 32 { 0.0 } else { 10.0 };
        for (spell, bear, full, ferocity) in [
            // The first cast at 60 costs 10 less, from Poised.
            (b.claw, false, 45.0 - poised, 1.0),
            (b.rake, false, 40.0 - poised, 1.0),
            (b.shred, false, 60.0 - poised, 0.0),
            (b.maul, true, 15.0, 1.0),
            (b.swipe, true, 20.0, 1.0),
        ] {
            let what = format!("L{} {spell}", b.level);
            // One cast a fight from the cat's full Energy, so the same casts miss at every rank
            // and give the same share of their Energy back. A bear has to wait for its Rage.
            let cost = |talents: &str| {
                let rotation = [if bear { cast(spell) } else { once(spell) }];
                let request = beast(b.level, talents, &rotation, bear, 100);
                cost(&fight(&request, &[]), spell)
            };
            let untalented = cost("");
            if bear {
                assert_near(untalented, full, 1e-6, &what);
            }
            for rank in 1..=5 {
                let less = 1.0 - ferocity * f64::from(rank) / full;
                let what = format!("{what} Ferocity {rank}");
                assert_near(cost(&format!("-{rank}")) / untalented, less, 1e-6, &what);
            }
            for rank in 1..=3 {
                let shred = if spell == b.shred { 6.0 } else { 0.0 };
                let less = 1.0 - shred * f64::from(rank) / full;
                let what = format!("{what} Shredding Attacks {rank}");
                // Beside Furor and Feral Swiftness, Feral Instinct and Thick Hide.
                let talents = format!("-052303{rank}");
                assert_near(cost(&talents) / untalented, less, 1e-6, &what);
            }
        }
    }
}

/// A trainer teaches Poised at level 32: a cat's first Energy ability costs 10 less.
#[test]
fn poised_starts_at_level_32() {
    let claw = BEASTS[0].claw;
    for (level, discount) in [(30, 0.0), (31, 0.0), (32, 10.0), (33, 10.0)] {
        // Ferocity's 5 Energy is a larger share of a cheaper Claw, whatever share of them miss.
        let cost = |talents: &str| {
            let request = beast(level, talents, &[once(claw)], false, 100);
            cost(&fight(&request, &[]), claw)
        };
        let share = 1.0 - cost("-5") / cost("");
        assert_near(share, 5.0 / (45.0 - discount), 1e-6, &format!("L{level}"));
    }
}

/// What a spell's hits did on average, to every target.
fn hit(result: &Value, spell: u32) -> f64 {
    let actions = player(result)["actions"].as_array().unwrap();
    let hits: Vec<_> = actions
        .iter()
        .filter(|action| action["id"]["spellId"] == spell)
        .flat_map(|action| action["targets"].as_array().unwrap())
        .map(|target| &target["hitRange"])
        .filter(|range| range.is_object())
        .collect();
    let sum = |field: &str| hits.iter().map(|range| number(&range[field])).sum::<f64>();
    sum("total") / sum("count")
}

/// "Increases the damage caused by your Claw, Rake, Shred, Maul, and Swipe abilities by 5/10%",
/// Rake's ticks too, and Feral Instinct "damage done by your Swipe ability by 10/20/30%".
#[test]
fn savage_fury_and_feral_instinct_raise_their_abilities() {
    for b in &BEASTS {
        for (spell, bear) in [
            (b.claw, false),
            (b.rake, false),
            (b.shred, false),
            (b.maul, true),
            (b.swipe, true),
        ] {
            let run = |talents: &str| {
                let result = fight(&beast(b.level, talents, &[cast(spell)], bear, 100), &[]);
                let tick = if spell == b.rake {
                    average(&ticking(&result, spell)["tickRange"])
                } else {
                    1.0
                };
                (hit(&result, spell), tick)
            };
            let (hit, tick) = run("");
            for rank in 1..=2 {
                let what = format!("L{} {spell} Savage Fury {rank}", b.level);
                let more = 1.0 + 0.05 * f64::from(rank);
                let raised = run(&format!("-0523000{rank}"));
                let instinct = if spell == b.swipe { 1.3 } else { 1.0 };
                // Percentages on the same hit add up.
                let expected = if spell == b.swipe { more + 0.3 } else { more };
                assert_near(raised.0 / hit, expected.max(instinct), 1e-3, &what);
                if spell == b.rake {
                    assert_near(raised.1 / tick, more, 1e-3, &what);
                }
            }
            for rank in 1..=3 {
                let what = format!("L{} {spell} Feral Instinct {rank}", b.level);
                let more = if spell == b.swipe { 0.1 } else { 0.0 };
                let raised = run(&format!("-050{rank}")).0 / hit;
                assert_near(raised, 1.0 + more * f64::from(rank), 1e-3, &what);
            }
        }
        // Swipe reaches all three targets.
        let result = fight(&beast(b.level, "", &[cast(b.swipe)], true, 100), &[]);
        let actions = player(&result)["actions"].as_array().unwrap();
        let swipe = actions
            .iter()
            .find(|action| action["id"]["spellId"] == b.swipe);
        let targets = swipe.unwrap()["targets"].as_array().unwrap();
        let swiped = targets
            .iter()
            .filter(|target| number(&target["hits"]) > 0.0);
        assert_eq!(swiped.count(), 3, "L{}", b.level);
    }
}

/// "Increases your critical strike chance while in Bear Form, Dire Bear Form, or Cat Form by 3/6%."
#[test]
fn sharpened_claws_adds_crit_in_forms_only() {
    for (b, case) in BEASTS.iter().zip(&CASES) {
        for (spec, spell, more) in [
            ("feral-cat", b.claw, 3.0),
            ("feral-bear", b.maul, 3.0),
            ("balance", case.wrath, 0.0),
        ] {
            let crit = |rank: u32| {
                let talents = format!("-550000000{rank}");
                let request = talented(b.level, spec, &talents, &[cast(spell)], 4000);
                crits(action(&fight(&request, &[]), spell))
            };
            for rank in 1..=2 {
                let what = format!("L{} {spec} rank {rank}", b.level);
                assert_near(crit(rank) - crit(0), more * f64::from(rank), 0.8, &what);
            }
        }
    }
}

/// "While in Bear Form, Cat Form, Dire Bear Form, or Moonkin Form, you gain 1/2/3 additional base
/// Armor per level [...] This amount can be further increased by multipliers from those forms", and
/// Feral Swiftness "increases your chance to Dodge by 2/4%", in any form or none.
#[test]
fn thick_hide_and_feral_swiftness_answer_a_swinging_target() {
    const MOONKIN: &str = "5532223110001051";
    for (level, spec, balance, armor) in [
        (30, "feral-cat", "", 1.0),
        (30, "feral-bear", "", 2.8),
        (30, "balance", "", 0.0),
        (30, "restoration", "", 0.0),
        (60, "feral-cat", "", 1.0),
        (60, "feral-bear", "", 4.6),
        (60, "balance", "", 0.0),
        (60, "balance", MOONKIN, 4.6),
        (60, "restoration", "", 0.0),
        // A healer who has learned Moonkin Form stays out of it.
        (60, "restoration", MOONKIN, 0.0),
    ] {
        let request = |talents: &str, iterations: u32| {
            let talents = format!("{balance}{talents}");
            let request = talented(level, spec, &talents, &[], iterations);
            swinging(request, 100.0, 1)
        };
        let what = format!("L{level} {spec} {balance}");
        let (before, untalented) = (
            stats(&request("-5", 1))("Armor"),
            fight(&request("-5", 1000), &[]),
        );
        let share = |result: &Value, outcome: &str| {
            let swings = taken(result);
            number(&swings[outcome]) / number(&swings["casts"])
        };
        for rank in 1..=3 {
            let more = stats(&request(&format!("-50000{rank}"), 1))("Armor") - before;
            let expected = armor * f64::from(rank * level);
            assert_near(more, expected, 1.0, &format!("{what} Thick Hide {rank}"));
        }
        if armor > 0.0 {
            let hits = |result: &Value| average(&taken(result)["hitRange"]);
            let thick = fight(&request("-500003", 1000), &[]);
            assert!(hits(&thick) < hits(&untalented), "{what} {}", hits(&thick));
        }
        for rank in 1..=2 {
            let quick = fight(&request(&format!("-50{rank}"), 1000), &[]);
            let more = share(&quick, "dodges") - share(&untalented, "dodges");
            let what = format!("{what} Feral Swiftness {rank}");
            assert_near(more, 0.02 * f64::from(rank), 0.005, &what);
        }
    }
}

/// "Gives you a 20/40/60/80/100% chance to gain 10 Rage when shapeshifting into Bear Form [...]
/// Shapeshifting into Cat Form restores 20/40/60/80/100% of the Energy you had when last in Cat
/// Form", and none without it. Each Druid here shifts back into the form it is in.
#[test]
fn furor_keeps_energy_and_gives_rage_on_a_shift() {
    for b in &BEASTS {
        let shift = |form: u32, bear: bool, rank: u32| {
            // Once, a second into the fight, so with the cat's Energy full.
            let second = json!({"and": {"vals": [
                {"not": {"val": before(1)}}, before(2)
            ]}});
            let rotation = [cast_if(form, second)];
            let request = beast(b.level, &format!("-0{rank}"), &rotation, bear, 1000);
            let result = fight(&request, &[]);
            let resources = player(&result)["resources"].as_array().unwrap();
            let kind = ["ResourceTypeEnergy", "ResourceTypeRage"][usize::from(bear)];
            let of_form =
                |resource: &&Value| resource["id"]["spellId"] == form && resource["type"] == kind;
            let changed = resources.iter().find(of_form);
            changed.map_or(0.0, |resource| number(&resource["gain"]) / 1000.0)
        };
        // The bear also drops the Rage its first swings gave it.
        let dropped = shift(b.bear_form, true, 0);
        for rank in 0..=5 {
            let what = format!("L{} Furor {rank}", b.level);
            let kept = 100.0 + shift(CAT_FORM, false, rank);
            assert_near(kept, 20.0 * f64::from(rank), 1e-6, &what);
            let rage = shift(b.bear_form, true, rank) - dropped;
            assert_near(rage, 2.0 * f64::from(rank), 0.5, &what);
        }
    }
}

/// Brutal Impact and Feral Charge wait on stuns, Bash, Pounce and movement (`docs/mechanics.md`).
#[test]
fn brutal_impact_and_feral_charge_change_nothing() {
    for b in &BEASTS {
        for (spell, bear) in [(b.claw, false), (b.maul, true)] {
            let run = |talents: &str| {
                let request = beast(b.level, talents, &[cast(spell)], bear, 100);
                fight(&request, &[])["raidMetrics"]["dps"]["avg"].clone()
            };
            // Beside talents that don't touch these: Furor, and Feral Instinct's Swipe.
            assert_eq!(run("-0523200010"), run("-05230"), "L{} {spell}", b.level);
        }
    }
}

/// Whole legal builds of these talents, alone and with Restoration's, as a cat and as a bear.
#[test]
fn whole_early_feral_builds_run() {
    for (b, talents) in BEASTS.iter().zip(["-5502003212", "-5523233212-555303"]) {
        for (spells, bear) in [
            ([b.rake, b.shred, b.claw], false),
            ([b.maul, b.swipe, b.maul], true),
        ] {
            let mut rotation = vec![cast_if(spells[0], before(5)), cast(spells[1])];
            if !bear {
                rotation[1] = cast_if(spells[1], before(12));
                rotation.push(cast(spells[2]));
            }
            let mut request = beast(b.level, talents, &rotation, bear, 50);
            request["fight_length"] = json!(30);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            assert!(result.dps > Some(0.0));
            for spell in spells {
                let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
                assert!(
                    casts.any(|cast| cast.spell_id == spell),
                    "L{} {spell}",
                    b.level
                );
            }
        }
    }
}

/// Two levels that have every Feral talent, with the ranks trained there.
const LATE_BEASTS: [Beast; 2] = [
    Beast {
        level: 40,
        claw: 5201,
        rake: 1823,
        shred: 8992,
        maul: 8972,
        swipe: 769,
        bear_form: 9634,
    },
    Beast { ..BEASTS[1] },
];

const PREDATORY_STRIKES: usize = 10;
const LACERATE: usize = 11;
const PREDATORY_DISCIPLINE: usize = 12;
const BLOOD_FRENZY: usize = 13;
const LEADER_OF_THE_PACK: usize = 14;
const NATURAL_INSTINCT: usize = 15;
const REND_AND_TEAR: usize = 16;
const NATURAL_REACTION: usize = 17;
const PRIMAL_BITE: usize = 18;
const SHIFTING_POWER: usize = 19;

/// A Feral build with these ranks by talent, on the 15 points that open the fourth tier: Ferocity,
/// Furor, Feral Swiftness and Feral Instinct.
fn feral(ranks: &[(usize, u32)]) -> String {
    let mut build = [0; 20];
    build[..4].copy_from_slice(&[5, 5, 2, 3]);
    for &(talent, rank) in ranks {
        build[talent] = rank;
    }
    let digits: String = build.iter().map(u32::to_string).collect();
    format!("-{digits}")
}

/// The same on the 25 points that open the sixth: Shredding Attacks, Savage Fury, Sharpened Claws
/// and Predatory Strikes besides.
fn late_feral(ranks: &[(usize, u32)]) -> String {
    let mut all = vec![(6, 3), (7, 2), (9, 2), (PREDATORY_STRIKES, 3)];
    all.extend(ranks);
    feral(&all)
}

/// While a spell's bleed is, or isn't, on the target.
fn bleeding(spell: u32, up: bool) -> Value {
    let dot = json!({"dotIsActive": {"spellId": {"spellId": spell}}});
    if up {
        dot
    } else {
        json!({"not": {"val": dot}})
    }
}

/// What all of a player's actions landed as critical strikes, ticks aside.
fn all_crits(result: &Value) -> f64 {
    let actions = player(result)["actions"].as_array().unwrap();
    let targets = actions
        .iter()
        .flat_map(|action| action["targets"].as_array().unwrap());
    targets.map(|target| number(&target["crits"])).sum()
}

/// The player's own swings.
fn white(result: &Value) -> &Value {
    let actions = player(result)["actions"].as_array().unwrap();
    let swing = actions
        .iter()
        .find(|action| action["id"]["otherId"] == "OtherActionAttack");
    &swing.unwrap()["targets"][0]
}

/// "Increases your melee Attack Power in Cat Form, Bear Form, and Dire Bear Form by 50/100/150% of
/// your level."
#[test]
fn predatory_strikes_adds_attack_power_in_forms_only() {
    for level in [30, 60] {
        for (spec, more) in [
            ("feral-cat", 0.5),
            ("feral-bear", 0.5),
            ("balance", 0.0),
            ("restoration", 0.0),
        ] {
            let power = |rank: u32| {
                let talents = feral(&[(PREDATORY_STRIKES, rank)]);
                stats(&talented(level, spec, &talents, &[], 1))("AttackPower")
            };
            for rank in 1..=3 {
                let what = format!("L{level} {spec} rank {rank}");
                let expected = more * f64::from(rank * level);
                assert_near(power(rank) - power(0), expected, 1e-6, &what);
            }
        }
    }
}

/// "Lacerates the enemy target, making them bleed for 20 damage over 15 sec plus 20% weapon damage
/// per existing application of Lacerate on the target [...] stacks up to 5 times", 30, 50, 60 and
/// 75 damage at the ranks trained at 34, 42, 50 and 58. A druid without the talent has none.
#[test]
fn lacerate_bleeds_and_hits_by_its_stacks() {
    const HIT: u32 = 414_647;
    for (level, spell, bleed) in [
        (30, 1_328_617, 20.0),
        (36, 1_328_616, 30.0),
        (42, 414_644, 50.0),
        (50, 1_235_826, 60.0),
        (60, 1_235_827, 75.0),
    ] {
        let run = |talents: &str, most: u32| {
            let stacks = json!({"cmp": {"op": "OpLt",
                "lhs": {"auraNumStacks": {
                    "sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": spell}
                }},
                "rhs": {"const": {"val": most.to_string()}}
            }});
            let rotation = [cast_if(spell, stacks)];
            let mut request = beast(level, talents, &rotation, true, 1000);
            request["fight_length"] = json!(90);
            fight(&request, &[])
        };
        let what = format!("L{level}");
        for (most, share) in [(1, 0.2), (5, 0.6)] {
            let result = run(&feral(&[(7, 2), (LACERATE, 1)]), most);
            let tick = &ticking(&result, spell)["tickRange"];
            let (small, large) = (number(&tick["min"]), number(&tick["max"]));
            assert_near(small, bleed / 5.0, 1e-6, &what);
            assert_near(large, bleed / 5.0 * f64::from(most), 1e-6, &what);
            // One to five stacks average three.
            let weapon = average(&white(&result)["hitRange"]);
            let part = average(&action(&result, HIT)["hitRange"]) / weapon;
            assert_near(part, share, 0.02 * share, &what);
        }
        assert!(action(&run(&feral(&[(7, 2)]), 5), HIT).is_null(), "{what}");
    }
}

/// "Your Ferocious Bite ability no longer converts extra Energy into damage, but still deals extra
/// damage based on your excess Energy."
#[test]
fn predatory_discipline_keeps_the_excess_energy() {
    for (b, bite) in LATE_BEASTS.iter().zip([22827, 22829]) {
        let run = |talents: &str| {
            // One bite, at the first combo point a claw gives.
            let ready = json!({"and": {"vals": [before(2), {"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}}, "rhs": {"const": {"val": "1"}}
            }}]}});
            let rotation = [cast_if(bite, ready), once(b.claw)];
            let result = fight(&beast(b.level, talents, &rotation, false, 1000), &[]);
            (hit(&result, bite), cost(&result, bite), result)
        };
        let (without, with) = (run(&feral(&[])), run(&feral(&[(PREDATORY_DISCIPLINE, 1)])));
        let what = format!("L{} {bite}", b.level);
        assert_near(with.0, without.0, 1e-6, &what);
        // Misses pay a fifth of the cost, so a bite's 35 Energy averages a little less.
        assert!(with.1 > 30.0 && with.1 <= 35.0, "{what} {}", with.1);
        assert!(without.1 > with.1, "{what} {}", without.1);
        let landed = landed(action(&without.2, bite));
        assert!(landed > 800.0, "{what} {landed}");
    }
}

/// "Gives you a 50/100% chance to gain an additional 5 Rage any time you get a critical strike
/// while in Bear Form [...] your non-periodic critical strikes from Cat Form abilities that
/// generate Combo Points have a 50/100% chance to add an additional Combo Point."
#[test]
fn blood_frenzy_answers_critical_strikes() {
    const PROC: u32 = 16959;
    for b in &BEASTS {
        for (spell, bear, each) in [
            (b.claw, false, 1.0),
            (b.shred, false, 1.0),
            (b.rake, false, 1.0),
            (b.maul, true, 5.0),
            (b.swipe, true, 5.0),
        ] {
            for rank in 0..=2 {
                let talents = feral(&[(9, 2), (BLOOD_FRENZY, rank)]);
                let result = fight(&beast(b.level, &talents, &[cast(spell)], bear, 1000), &[]);
                let what = format!("L{} {spell} rank {rank}", b.level);
                let (gained, times) = rage(&result, PROC);
                // A swing's critical strike counts for the bear; the cat's abilities alone do.
                let crits = if bear {
                    all_crits(&result)
                } else {
                    number(&action(&result, spell)["crits"])
                };
                assert!(crits > 200.0, "{what} {crits}");
                assert_near(times / crits, 0.5 * f64::from(rank), 0.05, &what);
                assert_near(gained, each * times, 1e-6, &what);
            }
        }
    }
}

/// "While in Cat Form, Bear Form, or Dire Bear Form, the Leader of the Pack increases the Critical
/// Strike chance of all party or raid members within 45 yards by 3%."
#[test]
fn leader_of_the_pack_adds_crit_in_forms_only() {
    for (b, case) in BEASTS.iter().zip(&CASES) {
        for (spec, spell, more) in [
            ("feral-cat", b.claw, 3.0),
            ("feral-bear", b.maul, 3.0),
            ("balance", case.wrath, 0.0),
        ] {
            let crit = |rank: u32| {
                let talents = feral(&[(7, 2), (PREDATORY_STRIKES, 3), (LEADER_OF_THE_PACK, rank)]);
                let request = talented(b.level, spec, &talents, &[cast(spell)], 6000);
                crits(action(&fight(&request, &[]), spell))
            };
            let what = format!("L{} {spec}", b.level);
            assert_near(crit(1) - crit(0), more, 0.8, &what);
        }
    }
}

/// "Increases the critical strike damage bonus of your melee abilities by 10/20% and increases your
/// spell healing by 12/25% of your Intellect."
#[test]
fn natural_instinct_raises_crits_and_healing() {
    let talents = |rank: u32| feral(&[(7, 2), (PREDATORY_STRIKES, 3), (NATURAL_INSTINCT, rank)]);
    for b in &LATE_BEASTS {
        for (spell, bear) in [
            (b.claw, false),
            (b.shred, false),
            (b.rake, false),
            (b.maul, true),
            (b.swipe, true),
        ] {
            for rank in 0..=2 {
                let rotation = [cast(spell)];
                let request = beast(b.level, &talents(rank), &rotation, bear, 4000);
                let result = fight(&request, &[]);
                let what = format!("L{} {spell} rank {rank}", b.level);
                let bonus =
                    |target: &Value| average(&target["critRange"]) / average(&target["hitRange"]);
                let expected = 2.0 + 0.1 * f64::from(rank);
                assert_near(bonus(action(&result, spell)), expected, 0.02, &what);
                assert_near(bonus(white(&result)), 2.0, 0.02, &what);
            }
        }
        for spec in ["restoration", "balance"] {
            let of = |rank: u32| stats(&talented(b.level, spec, &talents(rank), &[], 1));
            for (rank, share) in [(1, 0.12), (2, 0.25)] {
                let more = of(rank)("HealingPower") - of(0)("HealingPower");
                let what = format!("L{} {spec} rank {rank}", b.level);
                assert_near(more, share * of(0)("Intellect"), 1.0, &what);
            }
        }
    }
    let heal = |rank: u32| {
        let request = talented(60, "restoration", &talents(rank), &[cast(9841)], 50);
        average(&ticking(&fight(&request, &[]), 9841)["noncritHealingTicks"])
    };
    assert!(heal(0) < heal(1) && heal(1) < heal(2));
}

/// "Increases damage done by your melee abilities on Bleeding targets by 3/6/9/12/15%."
#[test]
fn rend_and_tear_raises_abilities_on_a_bleeding_target() {
    const RIP: [u32; 2] = [9493, 9896];
    const LACERATES: [u32; 2] = [1_328_616, 1_235_827];
    for ((b, rip), lacerate) in LATE_BEASTS.iter().zip(RIP).zip(LACERATES) {
        for (bleed, spell, bear) in [
            (b.rake, b.claw, false),
            (b.rake, b.shred, false),
            (rip, b.claw, false),
            (lacerate, b.maul, true),
            (lacerate, b.swipe, true),
            // Nothing bleeds.
            (0, b.claw, false),
            (0, b.maul, true),
        ] {
            let run = |rank: u32| {
                let mut rotation = vec![cast(spell)];
                if bleed == rip {
                    rotation = vec![
                        cast_if(rip, bleeding(rip, false)),
                        cast_if(spell, bleeding(rip, true)),
                        cast_if(b.shred, bleeding(rip, false)),
                    ];
                } else if bleed != 0 {
                    rotation = vec![
                        cast_if(bleed, bleeding(bleed, false)),
                        cast_if(spell, bleeding(bleed, true)),
                    ];
                }
                let talents = late_feral(&[(LACERATE, 1), (REND_AND_TEAR, rank)]);
                let mut request = beast(b.level, &talents, &rotation, bear, 500);
                request["fight_length"] = json!(40);
                request["targets"] = json!(1);
                let result = fight(&request, &[]);
                let swing = average(&white(&result)["hitRange"]);
                (hit(&result, spell), swing)
            };
            let (hit, swing) = run(0);
            for rank in 1..=5 {
                let what = format!("L{} {spell} on {bleed} rank {rank}", b.level);
                let more = if bleed == 0 { 0.0 } else { 0.03 };
                let raised = run(rank);
                assert_near(raised.0 / hit, 1.0 + more * f64::from(rank), 0.012, &what);
                assert_near(raised.1 / swing, 1.0, 0.012, &what);
            }
        }
    }
}

/// "Increases your dodge chance by 2/4/6/8/10%, and gives you a 20/40/60/80/100% chance to gain 5
/// Rage each time you dodge."
#[test]
fn natural_reaction_dodges_and_gives_rage() {
    for b in &LATE_BEASTS {
        for bear in [false, true] {
            let run = |rank: u32| {
                let talents = late_feral(&[(NATURAL_REACTION, rank)]);
                let request = beast(b.level, &talents, &[], bear, 2000);
                let mut request = swinging(request, 10.0, 1);
                request["targets"] = json!(1);
                let result = fight(&request, &[]);
                let swings = taken(&result);
                let dodges = number(&swings["dodges"]);
                let (gained, times) = rage(&result, 417_053);
                (dodges / number(&swings["casts"]), times / dodges, gained)
            };
            let (dodge, _, none) = run(0);
            assert_eq!(none, 0.0);
            for rank in 1..=5 {
                let what = format!("L{} bear {bear} rank {rank}", b.level);
                let (more, procs, gained) = run(rank);
                assert_near(more - dodge, 0.02 * f64::from(rank), 0.007, &what);
                // Only a bear has Rage to gain.
                let chance = if bear { 0.2 * f64::from(rank) } else { 0.0 };
                assert_near(procs, chance, 0.03, &what);
                assert_eq!(gained > 0.0, bear, "{what}");
            }
        }
    }
}

/// "Bite the target, dealing 100% normal damage plus 42", 62 and 77 at the ranks trained at 50 and
/// 60, "and generating a high amount of threat": 2.1 times its damage (Blizzard, 4 December 2026).
#[test]
fn primal_bite_adds_its_flat_damage() {
    for (level, spell, flat) in [
        (40, 407_995, 42.0),
        (50, 1_238_069, 62.0),
        (60, 1_238_070, 77.0),
    ] {
        let request = |bite: u32| {
            let earlier = [
                (LACERATE, 1),
                (PREDATORY_DISCIPLINE, 1),
                (LEADER_OF_THE_PACK, 1),
            ];
            let mut ranks = earlier.to_vec();
            ranks.extend([(NATURAL_INSTINCT, 2), (PRIMAL_BITE, bite)]);
            beast(level, &late_feral(&ranks), &[cast(spell)], true, 4000)
        };
        // Without armor, so that what is left of the hit is the row's.
        let result = fight_as(&request(1), |proto| {
            for target in proto["encounter"]["targets"].as_array_mut().unwrap() {
                target["stats"][30] = json!(0.0);
            }
        });
        let what = format!("L{level}");
        let (bite, swing) = (action(&result, spell), white(&result));
        let more = average(&bite["hitRange"]) - average(&swing["hitRange"]);
        assert_near(more, flat, 2.0, &what);
        let threat = |target: &Value| number(&target["threat"]) / number(&target["damage"]);
        assert_near(threat(bite) / threat(swing), 2.1, 1e-6, &what);
        assert_near(cost(&result, spell), 20.0, 5.0, &what);
        let without = fight(&request(0), &[]);
        assert!(action(&without, spell).is_null(), "{what}");
    }
}

/// "Instantly convert ? Mana into ? Energy", 40 of it every 8 seconds in the live client. "Shifting
/// Power's cost is reduced by effects that reduce the cost of Shapeshifting."
#[test]
fn shifting_power_turns_mana_into_energy() {
    const POWER: u32 = 1_322_605;
    for b in &LATE_BEASTS {
        let run = |power: u32, restoration: &str| {
            let mut ranks = vec![(LACERATE, 1), (PREDATORY_DISCIPLINE, 1), (BLOOD_FRENZY, 1)];
            ranks.extend([(NATURAL_INSTINCT, 2), (SHIFTING_POWER, power)]);
            let talents = late_feral(&ranks) + restoration;
            let request = beast(b.level, &talents, &[cast(POWER), cast(b.claw)], false, 20);
            let result = fight(&request, &[]);
            let resources = player(&result)["resources"].as_array().unwrap();
            let of = |kind: &str| {
                let found = resources.iter().find(|resource| {
                    resource["id"]["spellId"] == POWER && resource["type"] == kind
                });
                found.map_or((0.0, 0.0), |r| (number(&r["gain"]), number(&r["events"])))
            };
            (of("ResourceTypeEnergy"), of("ResourceTypeMana"))
        };
        let what = format!("L{}", b.level);
        assert_eq!(run(0, "").0 .1, 0.0, "{what}");
        let ((energy, times), (mana, casts)) = run(1, "");
        assert_near(energy / times, 40.0, 1e-6, &what);
        // At 1, 9 and 17 seconds of the 20.
        assert_near(times, 60.0, 1e-6, &what);
        for rank in 1..=3 {
            if b.level < 60 {
                continue;
            }
            let (_, (less, fewer)) = run(1, &format!("-5000{rank}"));
            let share = 1.0 - 0.1 * f64::from(rank);
            assert_near(less / fewer / (mana / casts), share, 1e-6, &what);
        }
    }
}

/// Ferocity also takes 1 to 5 Rage off Primal Bite, and Shredding Attacks 1 to 3 off Lacerate.
#[test]
fn ferocity_and_shredding_attacks_cheapen_the_later_abilities() {
    let paid = |spell: u32, ranks: &[(usize, u32)]| {
        let request = beast(60, &late_feral(ranks), &[cast(spell)], true, 100);
        cost(&fight(&request, &[]), spell)
    };
    for rank in 0..=5 {
        // Primal Bite's own prerequisite, and enough others for its tier.
        let ranks = [
            (0, rank),
            (4, 2),
            (5, 3),
            (LEADER_OF_THE_PACK, 1),
            (REND_AND_TEAR, 5),
            (NATURAL_REACTION, 5),
        ];
        let ranks = [&ranks[..], &[(PRIMAL_BITE, 1)]].concat();
        let less = 20.0 - f64::from(rank);
        assert_near(paid(1_238_070, &ranks), less, 1e-6, "Primal Bite");
    }
    for rank in 0..=3 {
        let ranks = [(6, rank), (LACERATE, 1)];
        let less = 15.0 - f64::from(rank);
        assert_near(paid(1_235_827, &ranks), less, 1e-6, "Lacerate");
    }
}

/// Whole legal builds: at 60 ForeverDB's best cat and bear builds and at 40 the later talents of
/// each, with its rotations (<https://foreverdb.net/sim/druid/feral>).
#[test]
fn whole_feral_builds_run() {
    const POWER: u32 = 1_322_605;
    let ranks = [
        (9493, 22827, 1_328_616, 407_995),
        (9896, 22829, 1_235_827, 1_238_070),
    ];
    let points = |op: &str, points: u32| {
        json!({"cmp": {
            "op": op, "lhs": {"currentComboPoints": {}},
            "rhs": {"const": {"val": points.to_string()}}
        }})
    };
    for (b, (rip, bite, lacerate, primal_bite)) in LATE_BEASTS.iter().zip(ranks) {
        let (cat, bear) = if b.level < 60 {
            let shared = [
                (BLOOD_FRENZY, 1),
                (LEADER_OF_THE_PACK, 1),
                (NATURAL_INSTINCT, 2),
            ];
            let cat = [
                &shared[..],
                &[(PREDATORY_DISCIPLINE, 1), (SHIFTING_POWER, 1)],
            ]
            .concat();
            let bear = [&shared[..], &[(LACERATE, 1), (PRIMAL_BITE, 1)]].concat();
            (late_feral(&cat), late_feral(&bear))
        } else {
            (
                "050022-53200032123012124001-055".to_owned(),
                "050022-50230302123110124011-055".to_owned(),
            )
        };
        let low = json!({"cmp": {
            "op": "OpLt", "lhs": {"currentEnergy": {}}, "rhs": {"const": {"val": "25"}}
        }});
        let both = |a: Value, b: Value| json!({"and": {"vals": [a, b]}});
        let cat_rotation = vec![
            cast_if(POWER, low),
            cast_if(rip, both(bleeding(rip, false), points("OpGe", 4))),
            cast_if(bite, both(bleeding(rip, true), points("OpGe", 5))),
            cast_if(b.rake, both(bleeding(b.rake, false), points("OpLt", 5))),
            cast(b.shred),
        ];
        let bear_rotation = vec![
            cast_if(lacerate, before(20)),
            cast(primal_bite),
            cast(b.swipe),
            cast(b.maul),
        ];
        let cat_spells = vec![POWER, rip, bite, b.rake, b.shred];
        let bear_spells = vec![lacerate, primal_bite, b.swipe, b.maul];
        for (talents, rotation, spells, bear) in [
            (cat, cat_rotation, cat_spells, false),
            (bear, bear_rotation, bear_spells, true),
        ] {
            let mut request = beast(b.level, &talents, &rotation, bear, 50);
            request["fight_length"] = json!(60);
            let result = simulate(request.to_string().as_bytes()).unwrap();
            assert!(result.dps > Some(0.0));
            for spell in spells {
                let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
                let cast = casts.any(|cast| cast.spell_id == spell);
                assert!(cast, "L{} {spell}", b.level);
            }
        }
    }
}

/// The bleeds of a cat below 60, whose rows Blizzard raised with the last ranks'
/// (<https://foreverdb.net/data/simdata.json>). A bleed ignores armor, so two Rips give its flat
/// tick and what a combo point adds, and the attack power left in that must also fit Rake.
#[test]
fn a_cat_below_60_bleeds_for_the_live_rows() {
    // (level, Rip, flat tick, a combo point's share, Rake, tick)
    for (level, claw, rip, flat, per_point, rake, bleed) in [
        (24, 1082, 1079, 4.0, 5.5, 1822, 20.0),
        (30, 3029, 9492, 5.0, 9.0, 1822, 20.0),
        (40, 5201, 9493, 8.0, 10.5, 1823, 26.0),
        (44, 5201, 9752, 10.0, 15.8, 1824, 32.0),
        (52, 9849, 9894, 14.0, 22.5, 1824, 32.0),
    ] {
        let tick = |spell: u32, rotation: &[Value]| {
            let result = fight(&beast(level, "", rotation, false, 100), &[]);
            average(&ticking(&result, spell)["tickRange"])
        };
        let ripped = |points: u32| {
            let ready = json!({"cmp": {
                "op": "OpGe", "lhs": {"currentComboPoints": {}},
                "rhs": {"const": {"val": points.to_string()}}
            }});
            tick(rip, &[cast_if(rip, ready), cast(claw)])
        };
        let (one, three) = (ripped(1), ripped(3));
        let point = (three - one) / 2.0;
        assert_near(one - point, flat, 1e-4, &format!("L{level} Rip"));
        // Rip takes 1.14% of attack power a combo point and Rake 6.5%, as a combat log measured.
        let attack_power = (point - per_point) / 0.0114;
        let raked = tick(rake, &[once(rake)]);
        let what = format!("L{level} Rake");
        assert_near(raked, bleed + 0.065 * attack_power, 1e-4, &what);
    }
}

/// A trainer teaches the first Ferocious Bite at level 24, eight levels before the next.
#[test]
fn a_cat_bites_from_level_24() {
    let bites = |level: u32| {
        let request = beast(level, "", &[cast(1_328_618), cast(1082)], false, 20);
        let result = simulate(request.to_string().as_bytes()).unwrap();
        let mut casts = result.casts.iter();
        casts.any(|cast| cast.spell_id == 1_328_618 && cast.hits > 0)
    };
    assert_eq!([23, 24, 31].map(bites), [false, true, true]);
}

/// The builds of `fixtures/druid_builds.py`, ForeverDB's for each role at 30, 40 and 60.
#[test]
fn foreverdbs_builds_run_at_every_level() {
    for (spec, spells, talents) in [
        (
            "balance",
            [8949, 8950, 9876],
            [
                "5032220114001",
                "5032220115001351",
                "5532220115001351--5253",
            ],
        ),
        (
            "feral-cat",
            [6800, 8992, 9830],
            [
                "-5520000202300101",
                "-5520000202310212501",
                "050022-53200032123012124001-055",
            ],
        ),
        (
            "feral-bear",
            [6809, 8972, 9881],
            [
                "-5520000202300101",
                "-5520000202310212501",
                "050022-50230302123110124011-055",
            ],
        ),
        (
            "restoration",
            [8940, 8941, 9858],
            [
                "5--50530020001",
                "503--505300500311",
                "552022011--0553005103113051",
            ],
        ),
    ] {
        for ((level, spell), talents) in [30, 40, 60].into_iter().zip(spells).zip(talents) {
            let mut request = talented(level, spec, talents, &[cast(spell)], 5);
            request["behind_target"] = json!(spec == "feral-cat");
            let result = simulate(request.to_string().as_bytes());
            let result = result.unwrap_or_else(|error| panic!("{talents}: {}", error.message));
            let mut casts = result.casts.iter();
            let cast = casts.any(|cast| cast.spell_id == spell && cast.casts > 0);
            assert!(cast, "{spec} {level}");
        }
    }
}
