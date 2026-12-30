//! Warlock Affliction builds (tiers 1 to 3) at a levelling level and at 60, with every rank
//! `forever-sim` accepts held against ForeverDB's per-rank text
//! (<https://foreverdb.net/data/classes.json>, read 30 December 2026).

use super::druid_tests::{once, stats};
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, landed, number, player, prepare_as, procs, swinging,
    taken,
};
use super::*;
use forever_engine::contracts::prepared_v2::Effect;
use serde_json::json;

struct Case {
    level: u32,
    corr: u32,
    agony: u32,
    drain: u32,
    tap: u32,
    bolt: u32,
    imm: u32,
}

const CASES: [Case; 2] = [
    Case {
        level: 36,
        corr: 7648,
        agony: 6217,
        drain: 709,
        tap: 11687,
        bolt: 7641,
        imm: 2941,
    },
    Case {
        level: 60,
        corr: 11672,
        agony: 11713,
        drain: 11700,
        tap: 11689,
        bolt: 11661,
        imm: 11668,
    },
];

const AMPLIFY_CURSE: u32 = 18288;
const BANE_OF_DOOM: u32 = 603;

fn req(c: &Case, talents: &str, rot: &[Value], secs: u32, n: u32) -> Value {
    json!({
        "class": "warlock", "level": c.level, "talents_string": talents,
        "rotation": rot, "iterations": n, "fight_length": secs
    })
}

fn dot_down(spell: u32) -> Value {
    json!({"not": {"val": {"dotIsActive": {"spellId": {"spellId": spell}}}}})
}

fn below(lhs: Value, val: &str) -> Value {
    json!({"cmp": {"op": "OpLt", "lhs": lhs, "rhs": {"const": {"val": val}}}})
}

fn avg_tick(res: &Value, spell: u32) -> f64 {
    let r = &action(res, spell)["tickRange"];
    number(&r["total"]) / number(&r["count"])
}

fn tick_once(c: &Case, t: &str, spell: u32) -> f64 {
    avg_tick(&fight(&req(c, t, &[once(spell)], 30, 300), &[]), spell)
}

fn threat_ratio(res: &Value, spell: u32) -> f64 {
    let a = action(res, spell);
    number(&a["threat"]) / number(&a["damage"])
}

fn resource_gain(res: &Value, spell: u32, kind: &str) -> (f64, f64) {
    player(res)["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"]["spellId"] == spell && r["type"] == kind)
        .map_or((0.0, 0.0), |r| (number(&r["gain"]), number(&r["events"])))
}

/// "Increases the amount of Mana awarded by your Life Tap spell by 10/20%."
#[test]
fn improved_life_tap_raises_mana_per_cast_and_long_fight_dps() {
    let low_mana = below(json!({"currentManaPercent": {}}), "20%");
    let low_hp = below(json!({"currentHealthPercent": {}}), "60%");
    for c in &CASES {
        let (mut prev_dps, mut prev_mana) = (0.0, 0.0);
        // Below 60 a solo Warlock pays Life Tap from health, so Drain Life tops health up.
        let mut rot = vec![cast_if(c.tap, low_mana.clone())];
        if c.level < 60 {
            rot.push(cast_if(c.drain, low_hp.clone()));
        }
        rot.push(cast(c.bolt));
        for rank in 0..=2 {
            let r = req(c, &rank.to_string(), &rot, 600, 100);
            let base = prepare_as(&r, |_| {})
                .effects
                .into_iter()
                .find_map(|e| match e {
                    Effect::LifeTap { base_amount, .. } => Some(base_amount),
                    _ => None,
                })
                .unwrap();
            let res = fight(&r, &[]);
            let (mana, taps) = resource_gain(&res, c.tap, "ResourceTypeMana");
            assert!(taps > 0.0, "L{} r{rank} never tapped", c.level);
            let per_tap = mana / taps;
            let want = (base + stats(&r)("Spirit")) * (1.0 + 0.1 * f64::from(rank));
            let what = format!("L{} r{rank}", c.level);
            assert_near(per_tap, want, 1e-6, &what);
            assert!(per_tap > prev_mana, "{what}: {per_tap} <= {prev_mana}");
            prev_mana = per_tap;
            let dps = number(&player(&res)["dps"]["avg"]);
            assert!(dps > prev_dps, "{what}: {dps} <= {prev_dps}");
            prev_dps = dps;
        }
    }
}

/// "Improves your chance to hit by 1/2/3/4/5% and reduces all threat you generate by
/// 4/8/12/16/20%." Against a +2 target (6% miss, 1% floor), each rank cuts misses by 1 pp.
#[test]
fn suppression_raises_spell_hit_and_cuts_threat() {
    for c in &CASES {
        let mut prev_dps = 0.0;
        for rank in 0..=5 {
            let t = format!("0{rank}");
            let mut r = req(c, &t, &[cast(c.bolt)], 30, 1500);
            r["target_level"] = json!(c.level + 2);
            let what = format!("L{} r{rank}", c.level);
            assert_near(stats(&r)("SpellHitPercent"), f64::from(rank), 1e-6, &what);
            let res = fight(&r, &[]);
            let bolt = action(&res, c.bolt);
            let misses = number(&bolt["misses"]) / (landed(bolt) + number(&bolt["misses"]));
            assert_near(misses, 0.06 - 0.01 * f64::from(rank), 0.008, &what);
            let threat = 1.0 - 0.04 * f64::from(rank);
            assert_near(threat_ratio(&res, c.bolt), threat, 1e-6, &what);
            let dps = number(&player(&res)["dps"]["avg"]);
            assert!(dps > prev_dps, "{what}: {dps} <= {prev_dps}");
            prev_dps = dps;
            let fire = fight(&req(c, &t, &[once(c.imm)], 20, 200), &[]);
            assert_near(threat_ratio(&fire, c.imm), threat, 1e-6, &what);
        }
    }
}

/// "Reduces the casting time of your Corruption spell by 0.4/0.8/1.2/1.6/2 sec and increases the
/// damage it deals by 2/4/6/8/10%."
#[test]
fn improved_corruption_cuts_cast_time_and_raises_damage() {
    for c in &CASES {
        let (base_c, base_a) = (tick_once(c, "000", c.corr), tick_once(c, "000", c.agony));
        for rank in 0..=5 {
            let t = format!("00{rank}");
            let r = req(c, &t, &[once(c.corr)], 30, 300);
            let spell = prepare_as(&r, |_| {})
                .player
                .spells
                .into_iter()
                .find(|s| {
                    s.action_id
                        .as_ref()
                        .is_some_and(|id| id.spell_id == c.corr as i32)
                })
                .unwrap();
            let what = format!("L{} r{rank}", c.level);
            let want_ns = 2_000_000_000 - 400_000_000 * i64::from(rank);
            assert_eq!(spell.default_cast.cast_time_ns, want_ns, "{what}");
            let corr = avg_tick(&fight(&r, &[]), c.corr);
            assert_near(corr / base_c, 1.0 + 0.02 * f64::from(rank), 1e-6, &what);
            assert_near(tick_once(c, &t, c.agony) / base_a, 1.0, 1e-6, &what);
        }
    }
}

/// "Increases Health drained, damage done, or Mana drained by your Drain Life, Drain Soul, and
/// Drain Mana spells by 7/13/20%."
#[test]
fn improved_drains_raises_drain_life_damage_and_healing() {
    for c in &CASES {
        let drain = |t: &str| {
            let r = swinging(req(c, t, &[cast(c.drain)], 20, 300), 200.0, 2);
            let res = fight(&r, &[]);
            let (hp, n) = resource_gain(&res, c.drain, "ResourceTypeHealth");
            (avg_tick(&res, c.drain), hp / n)
        };
        let ((b_dmg, b_hp), b_corr) = (drain("050000"), tick_once(c, "050000", c.corr));
        assert!(b_dmg > 0.0 && b_hp > 0.0);
        for (rank, mult) in [(0, 1.0), (1, 1.07), (2, 1.13), (3, 1.20)] {
            let t = format!("05000{rank}");
            let what = format!("L{} r{rank}", c.level);
            let (dmg, hp) = drain(&t);
            assert_near(dmg / b_dmg, mult, 1e-6, &what);
            assert_near(hp / b_hp, mult, 0.01, &what);
            assert_near(tick_once(c, &t, c.corr) / b_corr, 1.0, 1e-6, &what);
        }
    }
}

/// "Increases the damage done by your Bane of Agony by 5/10%."
#[test]
fn improved_bane_of_agony_raises_agony_damage_alone() {
    for c in &CASES {
        let (b_a, b_c) = (
            tick_once(c, "0550000", c.agony),
            tick_once(c, "0550000", c.corr),
        );
        for (rank, mult) in [(0, 1.0), (1, 1.05), (2, 1.10)] {
            let t = format!("055000{rank}");
            let what = format!("L{} r{rank}", c.level);
            assert_near(tick_once(c, &t, c.agony) / b_a, mult, 1e-6, &what);
            assert_near(tick_once(c, &t, c.corr) / b_c, 1.0, 1e-6, &what);
        }
    }
}

/// "Increases the effect of your next Curse of Weakness or Bane of Agony by 50%, or your next
/// Curse of Exhaustion by 20%. Lasts 30 sec."
#[test]
fn amplify_curse_boosts_only_the_next_bane_of_agony() {
    for c in &CASES {
        let run = |rank: u32, rot: &[Value], secs: u32| {
            let r = req(c, &format!("05500000{rank}"), rot, secs, 300);
            (prepare_as(&r, |_| {}), fight(&r, &[]))
        };
        let one = [cast(AMPLIFY_CURSE), once(c.agony)];
        let ((p0, res0), (p1, res1)) = (run(0, &one, 30), run(1, &one, 30));
        assert!(p0.player.auras.iter().all(|a| a.label != "Amplify Curse"));
        let aura = p1.player.auras.iter().find(|a| a.label == "Amplify Curse");
        assert_eq!(aura.unwrap().duration_ns, 30_000_000_000);
        assert_eq!(procs(&res0, AMPLIFY_CURSE, 300.0), 0.0);
        assert_eq!(procs(&res1, AMPLIFY_CURSE, 300.0), 300.0);
        let what = format!("L{}", c.level);
        let boost = avg_tick(&res1, c.agony) / avg_tick(&res0, c.agony);
        assert_near(boost, 1.5, 1e-6, &what);

        // Two Agonies in 49 seconds: Amplify Curse has a 3-minute cooldown so only the first is
        // amplified (max tick 1.5x, min tick 1.0x, mean 1.25x).
        let two = [cast(AMPLIFY_CURSE), cast_if(c.agony, dot_down(c.agony))];
        let ((_, two0), (_, two1)) = (run(0, &two, 49), run(1, &two, 49));
        let (r0, r1) = (
            &action(&two0, c.agony)["tickRange"],
            &action(&two1, c.agony)["tickRange"],
        );
        assert_near(number(&r1["min"]) / number(&r0["min"]), 1.0, 1e-6, &what);
        assert_near(number(&r1["max"]) / number(&r0["max"]), 1.5, 1e-6, &what);
        let mean = avg_tick(&two1, c.agony) / avg_tick(&two0, c.agony);
        assert_near(mean, 1.25, 0.01, &what);
    }
}

/// "Increases the critical strike damage bonus of your Corruption, Bane of Agony, Bane of Doom,
/// Drain Soul, Drain Life, Siphon Life, and Wrack spells by 33/67/100%."
#[test]
fn pandemic_raises_periodic_shadow_crit_bonus_only() {
    for c in &CASES {
        let mut spells = vec![c.corr, c.agony, c.drain];
        if c.level == 60 {
            spells.push(BANE_OF_DOOM);
        }
        for (rank, pct) in [(0, 0.0), (1, 0.33), (2, 0.67), (3, 1.0)] {
            let t = format!("055000000{rank}");
            let want = 1.0 + 0.5 * (1.0 + pct);
            for &spell in &spells {
                let secs = if spell == BANE_OF_DOOM { 65 } else { 30 };
                let rot = if spell == c.drain {
                    vec![cast(spell)]
                } else {
                    vec![cast_if(spell, dot_down(spell))]
                };
                let res = fight(&req(c, &t, &rot, secs, 800), &[]);
                let dot = action(&res, spell);
                let ratio = number(&dot["critTickRange"]["max"]) / number(&dot["tickRange"]["max"]);
                assert_near(ratio, want, 1e-5, &format!("L{} {spell} r{rank}", c.level));
            }
            let bolt = fight(&req(c, &t, &[cast(c.bolt)], 20, 800), &[]);
            let hit = action(&bolt, c.bolt);
            let ratio = number(&hit["critRange"]["max"]) / number(&hit["hitRange"]["max"]);
            assert_near(ratio, 1.5, 0.01, &format!("L{} SB r{rank}", c.level));
        }
    }
}

/// Grim Reach (range), Soul Harvest (Drain Soul on kill) and Fel Concentration (channel pushback)
/// all wait on missing mechanics (docs/mechanics.md).
#[test]
fn grim_reach_soul_harvest_and_fel_concentration_wait_on_missing_mechanics() {
    for c in &CASES {
        let run = |t: &str| {
            let rot = [once(c.corr), once(c.agony), cast(c.drain)];
            let res = fight(&swinging(req(c, t, &rot, 20, 50), 100.0, 1), &[]);
            assert!(number(&taken(&res)["damage"]) > 0.0);
            let d = action(&res, c.drain);
            assert!(number(&d["casts"]) > 0.0);
            (
                number(&d["casts"]),
                number(&d["castTimeMs"]),
                res["raidMetrics"].to_string(),
            )
        };
        let plain = run("0550000000");
        let builds = [
            "0551000000",
            "0552000000",
            "0550100000",
            "0550200000",
            "0550000100",
            "0550000200",
            "0550000300",
        ];
        for t in builds {
            assert_eq!(run(t), plain, "L{} {t}", c.level);
        }
    }
}

/// A legal build covering all ten Affliction tier 1 to 3 talents runs at a levelling level and at
/// 60, while tier 4 talents from the next slice are still refused by name.
#[test]
fn affliction_tiers_one_to_three_run_and_refuse_tier_four() {
    for (c, build) in CASES.iter().zip(["2552132313", "2552232313"]) {
        let rot = [
            cast(AMPLIFY_CURSE),
            cast_if(c.agony, dot_down(c.agony)),
            cast_if(c.corr, dot_down(c.corr)),
            cast(c.drain),
        ];
        let run = |t: &str| req(c, t, &rot, 60, 20).to_string();
        assert!(simulate(run(build).as_bytes()).unwrap().dps > Some(0.0));
        for (next, name) in [
            ("05500020121", "Malevolence"),
            ("055000201201", "Nightfall"),
        ] {
            let err = simulate(run(next).as_bytes()).err().unwrap();
            assert_eq!(err.code, "unsupported_talents");
            assert_eq!(err.message, format!("unsupported talents: {name}"));
        }
    }
}
