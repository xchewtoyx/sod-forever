//! Warlock Affliction, Destruction and Demonology at levelling levels and
//! at 60, with modelled ranks held against ForeverDB's per-rank text
//! (<https://foreverdb.net/data/classes.json>, read 30 December 2026).

use super::druid_tests::{once, stats};
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, landed, number, player, prepare_as, procs,
    swinging, taken,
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
const DEMO_SAMPLES: u32 = 300;

fn demonology(level: u32, index: usize, rank: u32, rotation: &[Value], seconds: u32) -> Value {
    let mut ranks = [b'0'; 11];
    if index >= 4 {
        ranks[2] = b'5';
    }
    if index >= 8 {
        ranks[3] = b'5';
    }
    ranks[index] = b'0' + rank as u8;
    json!({
        "class": "warlock", "level": level, "rotation": rotation, "fight_length": seconds,
        "talents_string": format!("-{}", std::str::from_utf8(&ranks).unwrap()),
        "iterations": DEMO_SAMPLES, "seed": 42 + rank * DEMO_SAMPLES
    })
}

fn demon<'a>(result: &'a Value, name: &str) -> &'a Value {
    player(result)["pets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|pet| pet["name"] == name)
        .unwrap_or(&Value::Null)
}

fn demon_action<'a>(result: &'a Value, name: &str, spell: Option<u32>) -> &'a Value {
    demon(result, name)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| match spell {
            Some(id) => action["id"]["spellId"] == id,
            None => action["id"]["otherId"] == "OtherActionAttack",
        })
        .map(|action| &action["targets"][0])
        .unwrap()
}

fn damage_per_land(action: &Value) -> f64 {
    number(&action["damage"]) / landed(action)
}

#[test]
fn demon_damage_talents_scale_their_own_attacks_only() {
    for (index, max, step, name, spell, other, other_spell) in [
        (1, 3, 0.10, "Imp", Some(11763), "Succubus", Some(11780)),
        (3, 5, 0.02, "Succubus", Some(11780), "None", None),
        (8, 3, 0.10, "Succubus", Some(11780), "Imp", Some(11763)),
    ] {
        let run = |rank, summon| {
            let mut r = demonology(60, index, rank, &[once(11661)], 60);
            if summon != "None" {
                r["summon"] = json!(summon);
            }
            fight(&r, &[])
        };
        let base = run(0, name);
        let control = run(0, other);
        let own = damage_per_land(action(&control, 11661));
        let pet = damage_per_land(demon_action(&base, name, spell));
        let melee = (name == "Succubus").then(|| damage_per_land(demon_action(&base, name, None)));
        for rank in 0..=max {
            let got = run(rank, name);
            let absent = run(rank, other);
            let expected = 1.0 + step * f64::from(rank);
            let what = format!("{name} index {index} rank {rank}");
            assert_near(
                damage_per_land(demon_action(&got, name, spell)) / pet,
                expected,
                0.012,
                &what,
            );
            if let Some(melee) = melee {
                let mult = if index == 3 { expected } else { 1.0 };
                assert_near(
                    damage_per_land(demon_action(&got, name, None)) / melee,
                    mult,
                    0.018,
                    &what,
                );
            }
            assert_near(
                damage_per_land(action(&absent, 11661)) / own,
                1.0,
                0.04,
                &what,
            );
            if other_spell.is_some() {
                let damage = |result| damage_per_land(demon_action(result, other, other_spell));
                assert_near(damage(&absent) / damage(&control), 1.0, 0.012, &what);
            }
        }
    }
}

#[test]
fn demonic_aegis_only_strengthens_demon_armor() {
    let run = |rank, armor| {
        let mut r = swinging(demonology(60, 4, rank, &[once(11661)], 30), 200.0, 2);
        if armor {
            r["armor"] = json!("Demon Armor");
        }
        let sheet = stats(&r);
        let result = fight(&r, &[]);
        (
            sheet("Armor"),
            sheet("ShadowResistance"),
            damage_per_land(taken(&result)),
        )
    };
    let (bare, resist, bare_swing) = run(0, false);
    let (armored, armored_resist, _) = run(0, true);
    assert!(armored > bare && armored_resist > resist && bare_swing > 0.0);
    for rank in 0..=2 {
        let (armor, shadow_res, swing) = run(rank, true);
        let mult = 1.0 + 0.15 * f64::from(rank);
        assert_near((armor - bare) / (armored - bare), mult, 1e-6, "armor");
        assert_near(
            (shadow_res - resist) / (armored_resist - resist),
            mult,
            1e-6,
            "shadow resist",
        );
        let expected = (bare + 5500.0) / (armor + 5500.0);
        assert_near(swing / bare_swing, expected, 0.012, "damage taken");
        let (off, off_res, off_swing) = run(rank, false);
        assert_eq!((off, off_res), (bare, resist));
        assert_near(off_swing / bare_swing, 1.0, 0.012, "without Demon Armor");
    }
}

#[test]
fn fel_vitality_and_demonic_embrace_reach_the_fight_stats() {
    for level in [40, 60] {
        let run = |index, rank, imp| {
            let mut r = demonology(level, index, rank, &[], 1);
            if imp {
                r["summon"] = json!("Imp");
            }
            prepare_as(&r, |_| {})
        };
        for imp in [false, true] {
            let base = run(6, 0, imp);
            let mana = base.player.stats["Mana"];
            assert!(mana > 0.0);
            for rank in 0..=3 {
                let got = run(6, rank, imp);
                let mult = 1.0 + 0.05 * f64::from(rank);
                assert_near(got.player.stats["Mana"] / mana, mult, 1e-6, "warlock mana");
                assert_eq!(got.pets.len(), usize::from(imp));
                if imp {
                    for stat in ["Health", "Mana"] {
                        let base_stat = base.pets[0].stats[stat];
                        assert!(base_stat > 0.0, "{stat}");
                        assert_near(got.pets[0].stats[stat] / base_stat, mult, 1e-6, stat);
                    }
                }
            }
            let base = run(2, 0, imp);
            let (stamina, health) = (base.player.stats["Stamina"], base.player.stats["Health"]);
            for rank in 0..=5 {
                let got = run(2, rank, imp);
                let gain = (stamina * (1.0 + 0.03 * f64::from(rank))).floor() - stamina;
                assert_near(got.player.stats["Stamina"] - stamina, gain, 1e-6, "stamina");
                assert_near(
                    got.player.stats["Health"] - health,
                    gain * 15.0,
                    1e-6,
                    "health",
                );
            }
        }
    }
}

#[test]
fn demonic_energies_shares_life_tap_mana_with_the_imp_only() {
    const TAP: u32 = 11689;
    let run = |rank, imp| {
        let rot = [
            cast_if(TAP, below(json!({"currentManaPercent": {}}), "20%")),
            cast(11661),
        ];
        let mut r = demonology(60, 7, rank, &rot, 600);
        r["iterations"] = json!(12);
        r["seed"] = json!(42 + rank * 12);
        if imp {
            r["summon"] = json!("Imp");
        }
        let res = fight(&r, &[]);
        let (mana, taps) = resource_gain(&res, TAP, "ResourceTypeMana");
        assert!(mana > 0.0 && taps > 0.0);
        let share = demon(&res, "Imp")["resources"]
            .as_array()
            .and_then(|resources| {
                resources
                    .iter()
                    .find(|r| r["id"]["spellId"] == TAP && r["type"] == "ResourceTypeMana")
            })
            .map_or(0.0, |r| number(&r["gain"]) / mana);
        (mana / taps, share)
    };
    let (tap, _) = run(0, false);
    for rank in 0..=2 {
        let (with, share) = run(rank, true);
        assert_near(share, f64::from(rank) * 0.5, 1e-6, "Life Tap share");
        assert_near(with, tap, 1e-6, "owner's Life Tap with Imp");
        let (without, share) = run(rank, false);
        assert_eq!(share, 0.0);
        assert_near(without, tap, 1e-6, "owner's Life Tap without Imp");
    }
}

#[test]
fn demonic_sacrifice_needs_a_sacrificed_imp_for_its_shadow_bonus() {
    for (summon, sacrifice) in [(None, false), (Some("Imp"), false), (Some("Imp"), true)] {
        let run = |rank| {
            let mut r = demonology(60, 9, rank, &[cast(11661)], 30);
            if let Some(summon) = summon {
                r["summon"] = json!(summon);
            }
            r["sacrifice_summon"] = json!(sacrifice);
            let result = fight(&r, &[]);
            let imp_cast = demon(&result, "Imp")["actions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|action| {
                    action["id"]["spellId"] == 11763 && number(&action["targets"][0]["casts"]) > 0.0
                });
            assert_eq!(imp_cast, summon.is_some() && !sacrifice);
            damage_per_land(action(&result, 11661))
        };
        let base = run(0);
        assert_near(
            run(1) / base,
            if sacrifice { 1.15 } else { 1.0 },
            0.02,
            "Shadow Bolt",
        );
    }
}

#[test]
fn early_demonology_build_runs_at_40_and_60() {
    for (level, bolt) in [(40, 7641), (60, 11661)] {
        let mut r = demonology(level, 9, 1, &[cast(bolt)], 30);
        r["talents_string"] = json!("-23552222312");
        r["summon"] = json!("Imp");
        r["armor"] = json!("Demon Armor");
        assert!(simulate(r.to_string().as_bytes()).unwrap().dps.unwrap() > 0.0);
    }
}

fn late_demonology(index: usize, rank: u32, summon: Option<&str>, spells: &[Value]) -> Value {
    let mut ranks = *b"0355223201200000000";
    if index == 18 {
        ranks[15] = b'1';
        ranks[17] = b'5';
    }
    ranks[index] = b'0' + rank as u8;
    json!({
        "class": "warlock", "level": 60, "rotation": spells, "fight_length": 30,
        "talents_string": format!("-{}", std::str::from_utf8(&ranks).unwrap()),
        "summon": summon, "iterations": DEMO_SAMPLES, "seed": 42 + rank * DEMO_SAMPLES
    })
}

#[test]
fn decimation_reduces_soul_fire_cooldown_without_a_demon() {
    for (rank, cooldown, damage, cast_time) in [
        (0, 1.0, 0.0, 0.0),
        (1, 0.55, 0.03, -0.20),
        (2, 0.10, 0.06, -0.40),
    ] {
        let r = late_demonology(11, rank, None, &[cast(17924)]);
        let prepared = prepare_as(&r, |_| {});
        let spell = prepared
            .player
            .spells
            .iter()
            .find(|s| s.action_id.as_ref().is_some_and(|id| id.spell_id == 17924))
            .unwrap();
        assert_near(spell.cd_multiplier, cooldown, 1e-9, "Soul Fire cooldown");
        let execute = prepared.effects.iter().find_map(|effect| match effect {
            Effect::Decimation {
                execute_phase,
                damage_done_flat,
                cast_time_percent,
                ..
            } => Some((*execute_phase, *damage_done_flat, *cast_time_percent)),
            _ => None,
        });
        assert_eq!(execute, (rank > 0).then_some((35, damage, cast_time)));
    }
}

#[test]
fn demonic_brand_cuts_searing_pain_threat_and_gives_the_demon_charges() {
    for (summon, spell, school, brand_threat) in
        [("Imp", 1293698, 4, 1.0), ("Succubus", 1293697, 32, 3.0)]
    {
        for (rank, threat, charges) in [(0, 1.0, 0), (1, 0.83, 2), (2, 0.67, 4), (3, 0.50, 6)] {
            let request = |demon| late_demonology(13, rank, demon, &[once(17923)]);
            let prepared = prepare_as(&request(Some(summon)), |_| {});
            let brand = prepared.effects.iter().find_map(|effect| match effect {
                Effect::DemonicBrand {
                    charges,
                    brand_spell,
                    min_damage,
                    max_damage,
                    ..
                } => Some((*charges, brand_spell.unwrap(), *min_damage, *max_damage)),
                _ => None,
            });
            if let Some((stacks, position, min, max)) = brand {
                assert!(rank > 0);
                assert_eq!((stacks, min, max), (charges, 65.0, 68.0));
                let hit = &prepared.pets[0].spells[position];
                assert_eq!(hit.action_id.as_ref().unwrap().spell_id, spell as i32);
                assert_eq!(hit.school, school);
                assert_eq!(hit.threat_multiplier, brand_threat);
                let result = fight(&request(Some(summon)), &[]);
                assert!(number(&demon_action(&result, summon, Some(spell))["damage"]) > 0.0);
            } else {
                assert_eq!(rank, 0);
            }
            let bare = fight(&request(None), &[]);
            assert!(player(&bare)["pets"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|pet| number(&pet["dps"]["avg"]) == 0.0));
            assert_near(
                threat_ratio(&bare, 17923),
                2.0 * threat,
                1e-9,
                "Searing Pain threat",
            );
        }
    }
}

#[test]
fn demonic_knowledge_adds_level_scaled_spell_damage_only_with_a_demon() {
    for summon in [None, Some("Succubus")] {
        let prepare = |rank| prepare_as(&late_demonology(16, rank, summon, &[cast(11661)]), |_| {});
        let base = prepare(0);
        for (rank, fraction) in [(0, 0.0), (1, 0.33), (2, 0.67), (3, 1.0)] {
            let got = prepare(rank);
            let bonus = if summon.is_some() {
                fraction * 60.0
            } else {
                0.0
            };
            assert_near(
                got.player.stats["SpellDamage"] - base.player.stats["SpellDamage"],
                bonus,
                1e-9,
                "warlock spell damage",
            );
            if let Some(pet) = got.pets.first() {
                assert_near(
                    pet.stats["SpellDamage"] - base.pets[0].stats["SpellDamage"],
                    1.10 * bonus,
                    1e-9,
                    "demon spell damage including inheritance",
                );
            }
        }
    }
}

#[test]
fn soul_link_modifies_damage_dealt_and_taken_only_with_a_demon() {
    for summon in [None, Some("Succubus")] {
        let run = |rank| {
            fight(
                &swinging(late_demonology(15, rank, summon, &[cast(11661)]), 100.0, 2),
                &[],
            )
        };
        let base = run(0);
        for rank in 0..=1 {
            let got = run(rank);
            let (dealt, received) = if rank == 1 && summon.is_some() {
                (1.03, 0.70)
            } else {
                (1.0, 1.0)
            };
            assert_near(
                damage_per_land(action(&got, 11661)) / damage_per_land(action(&base, 11661)),
                dealt,
                0.01,
                "warlock damage",
            );
            assert_near(
                damage_per_land(taken(&got)) / damage_per_land(taken(&base)),
                received,
                0.01,
                "damage taken",
            );
            if summon.is_some() {
                let pet_multiplier = |rank| {
                    prepare_as(&late_demonology(15, rank, summon, &[cast(11661)]), |_| {}).pets[0]
                        .pseudo_stats
                        .damage_dealt_multiplier
                };
                assert_near(
                    pet_multiplier(rank) / pet_multiplier(0),
                    dealt,
                    1e-9,
                    "demon damage",
                );
            }
        }
    }
}

#[test]
fn master_demonologist_uses_the_active_demons_schools_at_every_rank() {
    for demon in [
        None,
        Some("Imp"),
        Some("Voidwalker"),
        Some("Succubus"),
        Some("Felhunter"),
    ] {
        for rank in 0..=5 {
            let r = late_demonology(17, rank, demon, &[once(11661)]);
            let prepared = prepare_as(&r, |_| {});
            let amount = 0.02 * f64::from(rank);
            for pseudo in std::iter::once(&prepared.player.pseudo_stats)
                .chain(prepared.pets.iter().map(|pet| &pet.pseudo_stats))
            {
                let dealt = &pseudo.school_damage_dealt_multiplier;
                let taken = &pseudo.school_damage_taken_multiplier;
                assert_near(
                    dealt.fire,
                    1.0 + if demon == Some("Imp") { amount } else { 0.0 },
                    1e-9,
                    "Fire dealt",
                );
                assert_near(
                    dealt.shadow,
                    1.0 + if demon == Some("Succubus") {
                        amount
                    } else {
                        0.0
                    },
                    1e-9,
                    "Shadow dealt",
                );
                assert_near(
                    taken.physical,
                    1.0 - if demon == Some("Voidwalker") {
                        amount
                    } else {
                        0.0
                    },
                    1e-9,
                    "Physical taken",
                );
                for magic in [
                    taken.arcane,
                    taken.fire,
                    taken.frost,
                    taken.holy,
                    taken.nature,
                    taken.shadow,
                ] {
                    assert_near(
                        magic,
                        1.0 - if demon == Some("Felhunter") {
                            amount
                        } else {
                            0.0
                        },
                        1e-9,
                        "Magic taken",
                    );
                }
            }
        }
    }
}

#[test]
fn demonic_pact_preserves_sacrifice_only_beside_a_different_demon() {
    for (summon, bonus) in [(None, 1.0), (Some("Imp"), 1.0), (Some("Succubus"), 1.15)] {
        let run = |rank| {
            let mut r = late_demonology(18, rank, summon, &[cast(11661)]);
            r["pact_sacrifice"] = json!("Imp");
            let got = fight(&r, &[]);
            damage_per_land(action(&got, 11661))
        };
        let base = run(0);
        for rank in 0..=1 {
            assert_near(
                run(rank) / base,
                if rank == 0 { 1.0 } else { bonus },
                0.01,
                "Pact",
            );
        }
    }
}

#[test]
fn late_demonology_build_runs_at_40_and_60() {
    for (level, bolt, build) in [
        (40, 7641, "-0355233201000301201"),
        (60, 11661, "-0355223201221331351"),
    ] {
        let r = json!({
            "class": "warlock", "level": level, "talents_string": build,
            "summon": "Succubus", "pact_sacrifice": "Imp", "rotation": [cast(bolt)],
            "fight_length": 30, "iterations": 20, "seed": 42
        });
        assert!(simulate(r.to_string().as_bytes()).unwrap().dps > Some(0.0));
    }
}

#[test]
fn accepts_later_ranks_that_wait_on_summoning_and_felhunter_spells() {
    for (index, max, demon) in [(12, 1, "Imp"), (14, 3, "Felhunter")] {
        for summon in [None, Some(demon)] {
            let run = |rank| {
                let mut r = late_demonology(index, rank, summon, &[cast(11661)]);
                r["seed"] = json!(42);
                r["iterations"] = json!(10);
                serde_json::to_value(simulate(r.to_string().as_bytes()).unwrap()).unwrap()
            };
            let baseline = run(0);
            for rank in 1..=max {
                assert_eq!(run(rank), baseline, "{demon} {index}/{rank}");
            }
        }
    }
}

#[test]
fn accepts_every_rank_that_waits_on_a_missing_demon_mechanic() {
    for (index, max, summon) in [(0, 2, "Imp"), (5, 3, "Voidwalker"), (10, 2, "Imp")] {
        for rank in 0..=max {
            let mut r = demonology(60, index, rank, &[once(11661)], 3);
            r["summon"] = json!(summon);
            r["iterations"] = json!(1);
            r["seed"] = json!(42 + rank);
            assert!(
                simulate(r.to_string().as_bytes()).is_ok(),
                "{index} rank {rank}"
            );
        }
    }
}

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

/// Legal Affliction builds covering tiers 1 to 7 run at level 40 and 60.
#[test]
fn affliction_all_seven_tiers_run() {
    for (c, build) in LATE.iter().zip(["05500020135001351", "25522323135211351"]) {
        let rot = [
            cast(AMPLIFY_CURSE),
            cast_if(c.agony, dot_down(c.agony)),
            cast_if(c.corr, dot_down(c.corr)),
            cast_if(c.siphon, dot_down(c.siphon)),
            cast(WRACK),
            cast(c.bolt),
        ];
        let run = |t: &str| lreq(c.level, t, &rot, 60, 20).to_string();
        assert!(simulate(run(build).as_bytes()).unwrap().dps > Some(0.0));
    }
}

#[test]
fn unsupported_talents_are_still_refused_by_name() {
    for (talents, name) in [
        ("1", "Power in Light"),
        ("01", "Wand Specialization"),
        ("001", "Twin Disciplines"),
    ] {
        let r = json!({"class": "priest", "level": 40, "talents_string": talents});
        let err = simulate(r.to_string().as_bytes()).err().unwrap();
        assert_eq!(err.code, "unsupported_talents");
        assert_eq!(err.message, format!("unsupported talents: {name}"));
    }
}

struct Late {
    level: u32,
    corr: u32,
    agony: u32,
    drain: u32,
    siphon: u32,
    tap: u32,
    bolt: u32,
    imm: u32,
    lash: u32,
    wrack_base: f64,
}

const LATE: [Late; 2] = [
    Late {
        level: 40,
        corr: 7648,
        agony: 11711,
        drain: 7651,
        siphon: 18879,
        tap: 11687,
        bolt: 7641,
        imm: 11665,
        lash: 7816,
        wrack_base: 25.0,
    },
    Late {
        level: 60,
        corr: 11672,
        agony: 11713,
        drain: 11700,
        siphon: 18881,
        tap: 11689,
        bolt: 11661,
        imm: 11668,
        lash: 11780,
        wrack_base: 60.0,
    },
];

const SHADOW_TRANCE: u32 = 17941;
const WRACK: u32 = 1316697;
const T4: &str = "2502200310";
const T5: &str = "2552200310000";

fn lreq(level: u32, talents: &str, rot: &[Value], secs: u32, n: u32) -> Value {
    json!({"class": "warlock", "level": level, "talents_string": talents,
        "rotation": rot, "iterations": n, "fight_length": secs})
}

fn dot_short(s: u32) -> Value {
    below(
        json!({"dotRemainingTime": {"spellId": {"spellId": s}}}),
        "7s",
    )
}

fn action_tag(res: &Value, spell: u32, tag: i64) -> &Value {
    player(res)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"]["spellId"] == spell && a["id"]["tag"].as_i64().unwrap_or(0) == tag)
        .map_or(&Value::Null, |a| &a["targets"][0])
}

fn all_ticks(a: &Value) -> f64 {
    number(&a["ticks"]) + number(&a["critTicks"])
}

fn dot_landed(a: &Value) -> f64 {
    number(&a["casts"]) - number(&a["misses"])
}

fn avg_range(a: &Value, key: &str) -> f64 {
    number(&a[key]["total"]) / number(&a[key]["count"])
}

/// "Increases the range of your Destruction spells by 10/20%."
#[test]
fn destructive_reach_extends_cast_range_at_each_rank() {
    for c in &CASES {
        let rot = [cast(c.bolt)];
        let spell = |p: &forever_engine::contracts::prepared_v2::PreparedV2| {
            p.player
                .spells
                .iter()
                .find_map(|s| {
                    (s.action_id.as_ref()?.spell_id == c.bolt as i32).then_some(s.max_range)
                })
                .unwrap()
        };
        let range = spell(&prepare_as(&req(c, "--0", &rot, 10, 1), |_| {}));
        assert!(range > 0.0);
        for rank in 0..=2 {
            let r = req(c, &format!("--{rank}"), &rot, 10, 1);
            let label = format!("L{} r{rank}", c.level);
            assert_near(
                spell(&prepare_as(&r, |_| {})),
                range * (1.0 + 0.1 * f64::from(rank)),
                1e-9,
                &label,
            );
            for (step, multiple) in [1.0, 1.05, 1.15, 1.25].into_iter().enumerate() {
                let res = fight_as(&r, |proto| {
                    proto["raid"]["parties"][0]["players"][0]["distanceFromTarget"] =
                        json!(range * multiple);
                });
                assert_eq!(
                    number(&action(&res, c.bolt)["casts"]) > 0.0,
                    step <= rank as usize,
                    "{label} at {multiple} times base range"
                );
            }
        }
    }
}

/// A Shadow Bolt crit grants 4/8/12/16/20% more of the caster's Shadow damage for 12 seconds.
#[test]
fn improved_shadow_bolt_boosts_shadow_damage_after_a_crit() {
    const FOLLOWUP: u32 = 686;
    const ITERATIONS: u32 = 300;
    for c in &CASES {
        let run = |rank: u32, crit: bool| {
            let rot = [
                once(c.bolt),
                cast_if(FOLLOWUP, below(json!({"currentTime": {}}), "4s")),
            ];
            let r = req(c, &format!("--0{rank}"), &rot, 7, ITERATIONS);
            let mut p = prepare_as(&r, |_| {});
            let first = p
                .player
                .spells
                .iter_mut()
                .find(|s| {
                    s.action_id
                        .as_ref()
                        .is_some_and(|id| id.spell_id == c.bolt as i32)
                })
                .unwrap();
            first.bonus_crit_percent = if crit { 200.0 } else { -200.0 };
            first.bonus_hit_percent = 200.0;
            p.player.attack_table.spell_miss_floor = 0.0;
            let debuff = p
                .target
                .auras
                .iter()
                .find(|a| a.action_id.as_ref().is_some_and(|id| id.spell_id == 17794));
            assert_eq!(
                debuff.map(|a| a.duration_ns),
                (rank > 0).then_some(12_000_000_000)
            );
            let Gated::Simulated(report) = simulate_prepared_gated(&p).unwrap() else {
                panic!("L{} r{rank} refused", c.level);
            };
            let initial = action(&report.result, c.bolt);
            assert_eq!(
                number(&initial["crits"]),
                if crit { f64::from(ITERATIONS) } else { 0.0 }
            );
            let a = action(&report.result, FOLLOWUP);
            assert_eq!(number(&a["casts"]), f64::from(ITERATIONS));
            number(&a["damage"])
        };
        let base = run(0, true);
        for rank in 0..=5 {
            assert_near(
                run(rank, true) / base,
                1.0 + 0.04 * f64::from(rank),
                1e-6,
                &format!("L{} r{rank}", c.level),
            );
        }
        assert_near(run(5, false) / run(0, false), 1.0, 1e-6, "without a crit");
    }
}

/// Bane cuts 0.1 seconds per rank from Shadow Bolt, Immolate and Incinerate, and 0.4 from Soul Fire.
#[test]
fn bane_shortens_casts_at_each_rank() {
    for c in &CASES {
        let times = |rank: u32| {
            let r = req(c, &format!("--00{rank}"), &[cast(c.bolt)], 15, 1);
            let prepared = prepare_as(&r, |proto| {
                // Check Incinerate's cast time even below the level where it can be bought.
                proto["raid"]["parties"][0]["players"][0]["talentsString"] =
                    json!(format!("--00{rank}0000000001001"));
            });
            let cast_time = |name| {
                prepared
                    .player
                    .spells
                    .iter()
                    .find(|s| s.class_spell.as_deref() == Some(name))
                    .unwrap()
                    .default_cast
                    .cast_time_ns
            };
            let mut times = vec![
                cast_time("shadow_bolt"),
                cast_time("immolate"),
                cast_time("incinerate"),
            ];
            if c.level == 60 {
                times.push(cast_time("soul_fire"));
            }
            times
        };
        let base = times(0);
        for rank in 0..=5 {
            for (index, (got, plain)) in times(rank).into_iter().zip(&base).enumerate() {
                let step = if index == 3 { 400_000_000 } else { 100_000_000 };
                assert_eq!(
                    got,
                    plain - step * i64::from(rank),
                    "L{} r{rank} spell {index}",
                    c.level
                );
            }
        }
    }
}

/// "Reduces all damage taken by 2/4/6/8/10%."
#[test]
fn molten_skin_reduces_damage_from_a_swinging_target() {
    for c in &CASES {
        let run = |rank| {
            let r = req(c, &format!("--005{rank}"), &[cast(c.bolt)], 20, 100);
            let res = fight(&swinging(r, 100.0, 1), &[]);
            number(&taken(&res)["damage"])
        };
        let base = run(0);
        assert!(base > 0.0);
        for rank in 0..=5 {
            assert_near(
                run(rank) / base,
                1.0 - 0.02 * f64::from(rank),
                1e-6,
                &format!("L{} r{rank}", c.level),
            );
        }
    }
}

/// "Reduces the Mana cost of your Destruction spells by 3/6/10%."
#[test]
fn cataclysm_saves_mana_and_raises_damage_when_mana_limited() {
    for c in &CASES {
        let mut previous = 0.0;
        let mut base = 0.0;
        let mut base_damage = 0.0;
        for (rank, cost) in [1.0, 0.97, 0.94, 0.90].into_iter().enumerate() {
            let r = req(c, &format!("--0050{rank}"), &[cast(c.bolt)], 600, 200);
            let res = fight(&r, &[]);
            let (gain, events) = resource_gain(&res, c.bolt, "ResourceTypeMana");
            assert!(gain < 0.0 && events > 0.0);
            let per_cast = -gain / events;
            if rank == 0 {
                base = per_cast;
            }
            let label = format!("L{} r{rank}", c.level);
            assert_near(per_cast / base, cost, 1e-6, &label);
            let damage = number(&action(&res, c.bolt)["damage"]);
            if rank == 0 {
                base_damage = damage;
            }
            assert!(damage >= previous, "{label}: {damage} < {previous}");
            previous = damage;
        }
        assert!(previous > base_damage && base_damage > 0.0, "L{}", c.level);
    }
}

/// Aftermath raises only Immolate's initial damage by 10/20/30/40/50%. Daze is missing.
#[test]
fn aftermath_raises_immolate_impact_but_not_ticks() {
    for c in &CASES {
        let run = |rank| {
            let res = fight(
                &req(c, &format!("--00500{rank}"), &[once(c.imm)], 20, 300),
                &[],
            );
            (
                avg_range(action(&res, c.imm), "hitRange"),
                avg_range(action_tag(&res, c.imm, 1), "tickRange"),
            )
        };
        let (hit, tick) = run(0);
        for rank in 0..=5 {
            let (impact, periodic) = run(rank);
            let label = format!("L{} r{rank}", c.level);
            assert_near(impact / hit, 1.0 + 0.10 * f64::from(rank), 1e-6, &label);
            assert_near(periodic / tick, 1.0, 1e-6, &label);
        }
    }
}

/// Ruin increases the Destruction crit damage bonus by 20/40/60/80/100%, not the whole hit.
#[test]
fn ruin_scales_destruction_crit_bonus() {
    for c in &CASES {
        for rank in 0..=5 {
            let r = req(c, &format!("--055000{rank}"), &[cast(c.bolt)], 30, 1000);
            let res = fight(&r, &[]);
            let bolt = action(&res, c.bolt);
            let ratio = number(&bolt["critRange"]["max"]) / number(&bolt["hitRange"]["max"]);
            assert_near(
                ratio,
                1.5 + 0.10 * f64::from(rank),
                0.01,
                &format!("L{} r{rank}", c.level),
            );
        }
    }
}

/// The talent grants the instant Shadowburn spell; training raises its damage, not its talent rank.
#[test]
fn shadowburn_unlocks_an_instant_shadow_hit() {
    for (level, spell) in [(20, 17877), (36, 18868), (60, 18871)] {
        for rank in 0..=1 {
            let r = lreq(level, &format!("--0550000{rank}"), &[once(spell)], 5, 300);
            let p = prepare_as(&r, |_| {});
            let registered = p.player.spells.iter().find(|s| {
                s.action_id
                    .as_ref()
                    .is_some_and(|id| id.spell_id == spell as i32)
            });
            assert_eq!(
                registered.map(|s| (s.school, s.default_cast.cast_time_ns)),
                (rank > 0).then_some((32, 0)),
                "L{level} r{rank}"
            );
            let res = fight(&r, &[]);
            let a = action(&res, spell);
            assert_eq!(
                number(&a["casts"]),
                f64::from(rank) * 300.0,
                "L{level} r{rank}"
            );
            assert_eq!(number(&a["damage"]) > 0.0, rank > 0, "L{level} r{rank}");
            if level == 20 && rank > 0 {
                let avg = avg_range(a, "hitRange");
                assert!(
                    (62.0..=70.0).contains(&avg),
                    "rank 1 Shadowburn hit for {avg}"
                );
            }
        }
    }
}

#[test]
fn destruction_first_three_tiers_run_at_36_and_60() {
    for (c, shadowburn) in CASES.iter().zip([18868, 18871]) {
        let rot = [
            once(shadowburn),
            cast_if(c.imm, dot_down(c.imm)),
            cast(c.bolt),
        ];
        let build = if c.level == 60 {
            "--25553551"
        } else {
            "--25513551"
        };
        let res = simulate(req(c, build, &rot, 30, 20).to_string().as_bytes()).unwrap();
        assert!(res.dps > Some(0.0));
        assert!(res
            .casts
            .iter()
            .any(|cast| cast.spell_id == shadowburn && cast.casts > 0));
    }
}

const CONFLAGRATE: u32 = 18932;
const INCINERATE: u32 = 1293813;
const HAVOC: u32 = 1225228;
const SEARING_PAIN: u32 = 17923;
const SHADOWBURN: u32 = 18871;
const SAMPLES: u32 = 2_000;

fn late_destruction(talents: &str, rot: &[Value], secs: u32, sample: usize) -> Value {
    let mut r = req(&CASES[1], talents, rot, secs, SAMPLES);
    r["seed"] = json!(42 + sample as u32 * SAMPLES);
    r
}

#[test]
fn agonizing_flames_raises_destruction_damage_and_searing_pain_crit() {
    let imm = CASES[1].imm;
    let run = |rank| {
        let r = late_destruction(
            &format!("--055500510{rank}"),
            &[once(imm), cast(SEARING_PAIN)],
            18,
            rank,
        );
        let res = fight(&r, &[]);
        let pain = action(&res, SEARING_PAIN);
        (
            avg_range(pain, "hitRange"),
            avg_range(action(&res, imm), "hitRange"),
            avg_range(action_tag(&res, imm, 1), "tickRange"),
            number(&pain["crits"]) / landed(pain),
        )
    };
    let (pain, impact, tick, crit) = run(0);
    for (rank, bonus) in [0.0, 0.03, 0.07, 0.10].into_iter().enumerate() {
        let (p, i, t, c) = run(rank);
        let label = format!("r{rank}");
        assert_near(p / pain, 1.0 + bonus, 0.005, &label);
        assert_near(i / impact, 1.0 + bonus, 0.005, &label);
        assert_near(t / tick, 1.0 + bonus, 1e-6, &label);
        assert_near(c - crit, bonus, 0.01, &label);
    }
}

#[test]
fn conflagrate_requires_and_consumes_immolate() {
    const LOW_CONFLAGRATE: u32 = 1293817;
    const LOW_IMMOLATE: u32 = 1094;
    for (rank, ignite) in [(0, true), (1, false), (1, true)] {
        let mut rot = vec![cast(LOW_CONFLAGRATE)];
        if ignite {
            rot.push(once(LOW_IMMOLATE));
        }
        let mut r = lreq(25, &format!("--0550050000{rank}"), &rot, 18, SAMPLES);
        r["seed"] = json!(42 + rank * SAMPLES);
        let res = fight(&r, &[]);
        let a = action(&res, LOW_CONFLAGRATE);
        assert_eq!(number(&a["damage"]) > 0.0, rank == 1 && ignite);
        if rank == 1 && ignite {
            assert!((84.0..=106.0).contains(&avg_range(a, "hitRange")));
        }
        if ignite {
            let ticks = all_ticks(action_tag(&res, LOW_IMMOLATE, 1));
            assert_eq!(ticks > 0.0, rank == 0);
        }
    }
}

#[test]
fn fire_and_brimstone_raises_conflagrate_crit_at_each_rank() {
    let imm = CASES[1].imm;
    let rate = |rank| {
        let r = late_destruction(
            &format!("--0550055100100{rank}"),
            &[once(imm), cast(CONFLAGRATE)],
            8,
            rank,
        );
        let res = fight(&r, &[]);
        let a = action(&res, CONFLAGRATE);
        number(&a["crits"]) / landed(a)
    };
    let plain = rate(0);
    for (rank, bonus) in [0.0, 0.08, 0.17, 0.25].into_iter().enumerate() {
        assert_near(rate(rank) - plain, bonus, 0.025, &format!("r{rank}"));
    }
}

#[test]
fn shadow_and_flame_boosts_the_other_school_and_can_spare_immolate() {
    let c = &CASES[1];
    for (trigger, follow, buff) in [
        (CONFLAGRATE, c.bolt, 1293816),
        (SHADOWBURN, SEARING_PAIN, 426311),
    ] {
        let run = |rank| {
            let mut rot = vec![once(c.imm)];
            rot.push(cast_if(trigger, below(json!({"currentTime": {}}), "3s")));
            rot.push(cast_if(follow, below(json!({"currentTime": {}}), "5s")));
            let r = late_destruction(&format!("--05500551031000{rank}"), &rot, 19, rank);
            let mut p = prepare_as(&r, |_| {});
            p.player.attack_table.spell_miss_floor = 0.0;
            for spell in &mut p.player.spells {
                spell.bonus_hit_percent = 200.0;
                spell.bonus_crit_percent = -200.0;
            }
            assert_eq!(
                p.player.auras.iter().find_map(|a| {
                    (a.action_id.as_ref()?.spell_id == buff).then_some(a.duration_ns)
                }),
                (rank > 0).then_some(20_000_000_000)
            );
            let Gated::Simulated(report) = simulate_prepared_gated(&p).unwrap() else {
                panic!("trigger {trigger}, rank {rank} refused");
            };
            let res = &report.result;
            assert_eq!(landed(action(res, trigger)), f64::from(SAMPLES));
            (
                avg_range(action(res, follow), "hitRange"),
                all_ticks(action_tag(res, c.imm, 1)) / (5.0 * f64::from(SAMPLES)),
            )
        };
        let (base, _) = run(0);
        for rank in 0..=5 {
            let (hit, kept) = run(rank);
            let label = format!("trigger {trigger}, r{rank}");
            assert_near(hit / base, 1.0 + 0.04 * rank as f64, 0.006, &label);
            let expected = if trigger == CONFLAGRATE {
                0.2 * rank as f64
            } else {
                1.0
            };
            let tolerance = if expected == 0.0 || expected == 1.0 {
                1e-6
            } else {
                0.04
            };
            assert_near(kept, expected, tolerance, &label);
        }
    }
}

#[test]
fn bane_of_havoc_copies_only_other_targets_damage() {
    const RAIN_OF_FIRE: u32 = 11678;
    const RAIN_TICK: u32 = 1282385;
    let havoc_down = json!({"not": {"val": {"auraIsActive": {
        "auraId": {"spellId": HAVOC}, "sourceUnit": {"type": "CurrentTarget"}
    }}}});
    for rank in 0..=1 {
        let mut r = late_destruction(
            &format!("--055005510000{rank}"),
            &[cast_if(HAVOC, havoc_down.clone()), once(RAIN_OF_FIRE)],
            10,
            rank,
        );
        r["targets"] = json!(2);
        let res = fight(&r, &[]);
        let rain = player(&res)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"]["spellId"] == RAIN_TICK)
            .unwrap();
        let other = number(&rain["targets"][1]["damage"]);
        assert!(other > 0.0);
        assert_near(
            number(&action_tag(&res, HAVOC, 1)["damage"]) / other,
            0.15 * rank as f64,
            1e-6,
            &format!("r{rank}"),
        );
    }
}

#[test]
fn incinerate_needs_its_point_and_hits_immolated_targets_harder() {
    let imm = CASES[1].imm;
    let run = |rank, ignite| {
        let mut rot = vec![cast(INCINERATE)];
        if ignite {
            rot.insert(0, once(imm));
        }
        let r = late_destruction(&format!("--055005510310131{rank}"), &rot, 8, rank);
        fight(&r, &[])
    };
    assert_eq!(number(&action(&run(0, true), INCINERATE)["casts"]), 0.0);
    let plain = run(1, false);
    let boosted = run(1, true);
    let hit = |r| avg_range(action(r, INCINERATE), "hitRange");
    // Immolate can miss, so allow for the small share of unboosted hits.
    assert_near(hit(&boosted) / hit(&plain), 1.25, 0.015, "Incinerate");
}

#[test]
fn intensity_and_pyroclasm_are_accepted_without_the_missing_mechanics() {
    const RAIN_TICK: u32 = 1282385;
    const SOUL_FIRE: u32 = 17924;
    let rot = [once(11678), cast(SOUL_FIRE)];
    let run = |intensity, pyroclasm| {
        let r = late_destruction(&format!("--05500551{intensity}00{pyroclasm}"), &rot, 15, 0);
        let res = fight(&swinging(r, 100.0, 1), &[]);
        let swings = taken(&res);
        assert!(number(&swings["damage"]) > 0.0);
        assert!(number(&action(&res, RAIN_TICK)["damage"]) > 0.0);
        assert!(number(&action(&res, SOUL_FIRE)["damage"]) > 0.0);
        (
            number(&swings["damage"]),
            number(&player(&res)["dps"]["avg"]),
        )
    };
    let plain = run(0, 0);
    for intensity in 0..=3 {
        assert_eq!(run(intensity, 0), plain);
    }
    for pyroclasm in 0..=2 {
        assert_eq!(run(3, pyroclasm), plain);
    }
}

#[test]
fn destruction_late_tiers_run_at_40_and_60() {
    for (level, build, imm, conflagrate, incinerate) in [
        (40, "--0550055103101311", 11665, 17962, 412758),
        (60, "05--2551355133121351", 11668, CONFLAGRATE, INCINERATE),
    ] {
        let rot = [once(imm), cast(conflagrate), cast(incinerate)];
        let r = lreq(level, build, &rot, 15, 40);
        let res = simulate(r.to_string().as_bytes()).unwrap();
        assert!(res.dps > Some(0.0));
        for spell in [imm, conflagrate, incinerate] {
            assert!(res.casts.iter().any(|c| c.spell_id == spell && c.casts > 0));
        }
    }
}

/// "Increases the critical effect chance of your Shadow spells by 1/2/3/4/5%."
#[test]
fn malevolence_raises_shadow_crit_chance_only() {
    for c in &LATE {
        let rate = |t: &str, spell: u32, dot: bool| {
            let rot = [if dot {
                cast_if(spell, dot_down(spell))
            } else {
                cast(spell)
            }];
            let res = fight(&lreq(c.level, t, &rot, 30, 1500), &[]);
            let a = action(&res, spell);
            if dot {
                number(&a["critTicks"]) / all_ticks(a)
            } else {
                number(&a["crits"]) / landed(a)
            }
        };
        let b0 = format!("{T4}0");
        let base = (
            rate(&b0, c.bolt, false),
            rate(&b0, c.corr, true),
            rate(&b0, c.imm, false),
        );
        for rank in 0..=5 {
            let (t, step, w) = (
                format!("{T4}{rank}"),
                0.01 * f64::from(rank),
                format!("L{} r{rank}", c.level),
            );
            assert_near(rate(&t, c.bolt, false) - base.0, step, 0.008, &w);
            assert_near(rate(&t, c.corr, true) - base.1, step, 0.008, &w);
            assert_near(rate(&t, c.imm, false) - base.2, 0.0, 0.008, &w);
        }
        let lash = |rank: u32| {
            let mut r = lreq(c.level, &format!("{T4}{rank}"), &[], 60, 1500);
            r["summon"] = json!("Succubus");
            let res = fight(&r, &[]);
            let a = player(&res)["pets"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|p| p["actions"].as_array().into_iter().flatten())
                .find(|a| a["id"]["spellId"] == c.lash)
                .map(|a| &a["targets"][0])
                .unwrap();
            number(&a["crits"]) / landed(a)
        };
        let w = format!("L{} Lash", c.level);
        assert_near(lash(5) - lash(0), 0.05, 0.012, &w);
    }
}

/// "Gives your Corruption, Drain Soul, Drain Life, and Wrack spells a 2/4% chance to cause you to
/// enter a Shadow Trance after damaging the opponent. The Shadow Trance reduces the casting time
/// of your next Shadow Bolt spell by 100%."
#[test]
fn nightfall_procs_shadow_trance_and_makes_shadow_bolt_instant() {
    let trance = json!({"auraIsActive": {"auraId": {"spellId": SHADOW_TRANCE}}});
    for c in &LATE {
        let build = |r: u32| format!("2552200{}105{r}11041", 2 - r);
        for (spell, is_dot) in [(c.corr, true), (c.drain, false), (WRACK, false)] {
            let fill = if is_dot {
                cast_if(spell, dot_down(spell))
            } else {
                cast(spell)
            };
            let rot = [cast_if(c.bolt, trance.clone()), fill];
            for rank in 0..=2 {
                let res = fight(&lreq(c.level, &build(rank), &rot, 30, 1500), &[]);
                let ticks = all_ticks(action(&res, spell));
                let trances = procs(&res, SHADOW_TRANCE, 1500.0);
                let bolt = action(&res, c.bolt);
                let w = format!("L{} {spell} r{rank}", c.level);
                assert!(ticks > 0.0, "{w}");
                if rank == 0 {
                    assert_eq!((trances, number(&bolt["casts"])), (0.0, 0.0), "{w}");
                } else {
                    assert_near(trances / ticks, 0.02 * f64::from(rank), 0.008, &w);
                    let casts = number(&bolt["casts"]);
                    assert!(casts > 0.0, "{w}");
                    // Instant Shadow Bolt spends only the 1.5s GCD (1500 ms), not its 3s cast.
                    assert_near(number(&bolt["castTimeMs"]) / casts, 1500.0, 1e-6, &w);
                }
            }
        }
        for spell in [c.agony, c.siphon] {
            let rot = [cast_if(spell, dot_down(spell))];
            let res = fight(&lreq(c.level, &build(2), &rot, 30, 300), &[]);
            assert!(all_ticks(action(&res, spell)) > 0.0);
            assert_eq!(procs(&res, SHADOW_TRANCE, 300.0), 0.0);
        }
    }
}

/// Curse of Exhaustion (30% slow) requires Amplify Curse and waits on missing mechanics (spell
/// 18223 and target movement, docs/mechanics.md).
#[test]
fn curse_of_exhaustion_waits_on_missing_mechanics() {
    let bad = json!({"class": "warlock", "level": 40, "talents_string": "2512200300001"});
    let err = simulate(bad.to_string().as_bytes()).err().unwrap();
    assert_eq!(err.code, "talents");
    assert!(err.message.contains("Amplify Curse at rank 1"));
    for c in &LATE {
        let rot = [once(c.corr), cast(c.bolt)];
        let run = |r: u32| {
            let t = format!("{T4}00{r}");
            fight(&lreq(c.level, &t, &rot, 20, 50), &[])["raidMetrics"].to_string()
        };
        assert_eq!(run(1), run(0), "L{}", c.level);
    }
}

/// "Transfers 11 health from the target to the caster every 3 sec. Lasts 30 sec." Trainer ranks
/// scale to 19 at level 38, 29 at 48 and 41 at 58.
#[test]
fn siphon_life_grants_healing_shadow_dot_by_level() {
    let rows = [
        (30, 18265, 1106, 11.0),
        (40, 18879, 7641, 19.0),
        (60, 18881, 11661, 41.0),
    ];
    for (lv, s, bolt, base) in rows {
        let off = fight(&lreq(lv, T5, &[once(s), cast(bolt)], 35, 50), &[]);
        assert_eq!(number(&action(&off, s)["casts"]), 0.0, "L{lv}");
        let req = swinging(lreq(lv, &format!("{T5}1"), &[once(s)], 35, 400), 150.0, 2);
        let res = fight(&req, &[]);
        let (a, w) = (action(&res, s), format!("L{lv}"));
        assert_near(all_ticks(a) / dot_landed(a), 10.0, 1e-6, &w);
        assert_near(avg_tick(&res, s), base, 1e-6, &w);
        assert!(number(&a["critTicks"]) > 0.0, "{w}");
        let (hp, _) = resource_gain(&res, s, "ResourceTypeHealth");
        assert_near(hp, number(&a["damage"]), 1e-3, &w);
    }
}

/// "Increases the damage done or health drained by your Drain Life, Drain Soul, and Wrack spells
/// by 4/8/12% per each of your Corruption, Siphon Life, and Bane of Agony effects active on the
/// target, up to a maximum increase of 12/24/36%."
#[test]
fn soul_siphon_scales_drain_life_and_wrack_for_zero_to_three_effects() {
    for c in &LATE {
        let build = |r: u32| format!("2552200{}105011{}31", 3 - r, r);
        let rot_for = |ch: u32, dots: &[u32]| {
            let mut rot: Vec<Value> = dots.iter().map(|&d| cast_if(d, dot_short(d))).collect();
            let longs: Vec<Value> = dots
                .iter()
                .map(|&d| json!({"not": {"val": dot_short(d)}}))
                .collect();
            let ch_act = if dots.is_empty() {
                cast(ch)
            } else {
                cast_if(ch, json!({"and": {"vals": longs}}))
            };
            rot.push(ch_act);
            rot
        };
        let sets: [&[u32]; 4] = [
            &[],
            &[c.corr],
            &[c.corr, c.agony],
            &[c.corr, c.agony, c.siphon],
        ];
        for (ch, check_hp) in [(c.drain, true), (WRACK, false)] {
            let run = |rank: u32, dots: &[u32]| {
                let r = lreq(c.level, &build(rank), &rot_for(ch, dots), 60, 200);
                let res = fight(&if check_hp { swinging(r, 200.0, 2) } else { r }, &[]);
                let (hp, n) = resource_gain(&res, ch, "ResourceTypeHealth");
                (avg_tick(&res, ch), if n > 0.0 { hp / n } else { 0.0 })
            };
            let (b_dmg, b_hp) = run(0, &[]);
            for rank in 0..=3 {
                for (n, dots) in sets.iter().enumerate() {
                    let want = 1.0 + 0.04 * f64::from(rank) * n as f64;
                    let w = format!("L{} {ch} r{rank} n{n}", c.level);
                    let (dmg, hp) = run(rank, dots);
                    assert_near(dmg / b_dmg, want, 1e-6, &w);
                    if check_hp {
                        assert_near(hp / b_hp, want, 0.015, &w);
                    }
                }
            }
            let w = format!("L{} {ch} Imm", c.level);
            assert_near(run(3, &[c.imm]).0 / b_dmg, 1.0, 1e-6, &w);
        }
    }
}

/// "Increases the damage dealt or life drained by your Shadow spells by 2/4/6/8/10%."
#[test]
fn shadow_mastery_raises_shadow_damage_and_life_drained_only() {
    let low_mana = below(json!({"currentManaPercent": {}}), "95%");
    for c in &LATE {
        let run = |rank: u32, rot: &[Value], swing: bool| {
            let r = lreq(c.level, &format!("255220031050010{rank}"), rot, 35, 300);
            fight(&if swing { swinging(r, 200.0, 2) } else { r }, &[])
        };
        let tap_rot = [cast_if(c.tap, low_mana.clone()), cast(c.bolt)];
        let measure = |rank: u32| {
            let bolt = avg_range(
                action(&run(rank, &[cast(c.bolt)], false), c.bolt),
                "hitRange",
            );
            let corr = avg_tick(&run(rank, &[once(c.corr)], false), c.corr);
            let siph_r = run(rank, &[once(c.siphon)], true);
            let siph = avg_tick(&siph_r, c.siphon);
            let (s_hp, _) = resource_gain(&siph_r, c.siphon, "ResourceTypeHealth");
            assert_near(
                s_hp,
                number(&action(&siph_r, c.siphon)["damage"]),
                1e-3,
                "SL",
            );
            let dr_r = run(rank, &[cast(c.drain)], true);
            let (dhp, dn) = resource_gain(&dr_r, c.drain, "ResourceTypeHealth");
            let imm_r = run(rank, &[once(c.imm)], false);
            let imm_h = avg_range(action(&imm_r, c.imm), "hitRange");
            let imm_t = avg_range(action_tag(&imm_r, c.imm, 1), "tickRange");
            let (tm, tn) = resource_gain(&run(rank, &tap_rot, false), c.tap, "ResourceTypeMana");
            [
                bolt,
                corr,
                siph,
                avg_tick(&dr_r, c.drain),
                dhp / dn,
                imm_h,
                imm_t,
                tm / tn,
            ]
        };
        let base = measure(0);
        for rank in 0..=5 {
            let (want, w) = (
                1.0 + 0.02 * f64::from(rank),
                format!("L{} r{rank}", c.level),
            );
            let got = measure(rank);
            for (i, (exp, tol)) in [
                (want, 0.008),
                (want, 1e-6),
                (want, 1e-6),
                (want, 1e-6),
                (want, 0.015),
                (1.0, 0.008),
                (1.0, 1e-6),
                (1.0, 1e-6),
            ]
            .into_iter()
            .enumerate()
            {
                assert_near(got[i] / base[i], exp, tol, &format!("{w} #{i}"));
            }
        }
    }
}

/// "Tears the target apart from within for 6 sec, inflicting 60 Shadow damage every 1 sec. While
/// channeling, your Siphon Life, Corruption, and Bane of Agony effects on the target deal their
/// periodic damage 100% faster. (Numbers at level 60; they grow with your level.)"
#[test]
fn wrack_channels_shadow_damage_and_doubles_each_named_dot_rate() {
    let bad = json!({"class": "warlock", "level": 60, "talents_string": "25522003105210351"});
    let err = simulate(bad.to_string().as_bytes()).err().unwrap();
    assert_eq!(err.code, "talents");
    assert!(err.message.contains("Wrack requires Siphon Life at rank 1"));
    let base = "2552200311521100";
    let dot_up = |s: u32| json!({"dotIsActive": {"spellId": {"spellId": s}}});
    for c in &LATE {
        let off = fight(
            &lreq(c.level, &format!("{base}0"), &[cast(WRACK)], 10, 50),
            &[],
        );
        assert_eq!(number(&action(&off, WRACK)["casts"]), 0.0, "L{}", c.level);
        let t = format!("{base}1");
        let solo = fight(&lreq(c.level, &t, &[once(WRACK)], 10, 200), &[]);
        let (w, lv) = (action(&solo, WRACK), format!("L{}", c.level));
        assert_near(all_ticks(w) / dot_landed(w), 6.0, 1e-6, &lv);
        assert_near(avg_tick(&solo, WRACK), c.wrack_base, 1e-6, &lv);
        for (dot, plain, fixed) in [
            (c.siphon, 10.0, true),
            (c.corr, 6.0, true),
            (c.agony, 12.0, false),
        ] {
            let alone = fight(&lreq(c.level, &t, &[once(dot)], 35, 200), &[]);
            let rot = [once(dot), cast_if(WRACK, dot_up(dot))];
            let fast = fight(&lreq(c.level, &t, &rot, 35, 200), &[]);
            let (a0, a1, lbl) = (
                action(&alone, dot),
                action(&fast, dot),
                format!("{lv} {dot}"),
            );
            assert_near(all_ticks(a0) / dot_landed(a0), plain, 1e-6, &lbl);
            let got = all_ticks(a1) / dot_landed(a1);
            assert!(got > plain * 1.5 && got <= plain * 2.0, "{lbl}: {got}");
            if fixed {
                assert_near(
                    avg_tick(&fast, dot) / avg_tick(&alone, dot),
                    1.0,
                    1e-6,
                    &lbl,
                );
            }
        }
        let rot = [once(c.imm), cast_if(WRACK, dot_up(c.imm))];
        let imm = fight(&lreq(c.level, &t, &rot, 25, 200), &[]);
        let ticks = all_ticks(action_tag(&imm, c.imm, 1)) / landed(action(&imm, c.imm));
        assert_near(ticks, 5.0, 1e-6, &format!("{lv} Imm"));
    }
}
