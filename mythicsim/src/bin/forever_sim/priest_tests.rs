//! Every rank of the Shadow Priest talents `forever-sim` accepts through level 60, fought at
//! levels 10 to 60 and held against ForeverDB's per-rank text
//! (<https://foreverdb.net/data/classes.json>, read 1 January 2027).

use super::druid_tests::stats;
use super::warrior_tests::{
    action, assert_near, cast, cast_if, fight, fight_as, number, player, prepare_as, rage,
    swinging,
};
use super::*;
use serde_json::json;

/// Mind Blast rank 3, known at level 22 and the highest a level 26 Priest knows.
const MIND_BLAST: u32 = 8103;
/// Shadow Word: Pain rank 4, known at level 26.
const SWP: u32 = 992;
/// Mind Flay rank 1, the talent spell itself.
const MIND_FLAY: u32 = 15407;
/// Vampiric Embrace, the talent spell itself.
const VAMPIRIC_EMBRACE: u32 = 15286;

fn request(level: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "priest", "spec": "shadow", "level": level, "talents_string": talents,
        "fight_length": 60, "rotation": rotation, "iterations": iterations
    })
}

fn dps(request: &Value) -> f64 {
    simulate(request.to_string().as_bytes())
        .unwrap()
        .dps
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

/// A spell's target that landed ticks, among its tagged actions.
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

/// "Increases your damage with Wands by 13/25%": a `forever-sim` fight has no wand attack,
/// so at every rank the points change no damage (docs/mechanics.md).
#[test]
fn wand_specialization_changes_no_damage() {
    let rotation = [cast(MIND_BLAST), cast(SWP)];
    let untalented = dps(&request(26, "0--", &rotation, 50));
    for rank in 1..=2 {
        assert_eq!(
            dps(&request(26, &format!("0{rank}--"), &rotation, 50)),
            untalented,
            "rank {rank}"
        );
    }
}

/// "Gives you a 20/40/60/80/100% chance to increase your Spirit by 100% for 15 sec after
/// killing a non-trivial target or when an enemy afflicted by your Vampiric Embrace dies":
/// the fight's one target never dies, so at every rank the points change no damage, in a
/// short fight or a long one (docs/mechanics.md).
#[test]
fn spirit_tap_changes_no_damage() {
    let rotation = [cast(MIND_BLAST), cast(SWP)];
    let untalented = dps(&request(26, "--000", &rotation, 50));
    for rank in 1..=5 {
        assert_eq!(
            dps(&request(26, &format!("--00{rank}"), &rotation, 50)),
            untalented,
            "rank {rank}"
        );
    }
    let mut long = request(26, "--005", &rotation, 20);
    long["fight_length"] = json!(600);
    let mut bare = request(26, "--000", &rotation, 20);
    bare["fight_length"] = json!(600);
    assert_eq!(dps(&long), dps(&bare), "long fight");
}

/// "Improves your chance to hit with Shadow spells by 1/2/3/4/5%", read on the prepared
/// player's Shadow bonus hit.
#[test]
fn shadow_focus_adds_shadow_hit_a_rank() {
    for rank in 0..=5 {
        let prepared = prepare_as(
            &request(26, &format!("--{rank}"), &[cast(MIND_BLAST)], 1),
            |_| {},
        );
        assert_eq!(
            prepared.player.pseudo_stats.school_bonus_hit_chance.shadow,
            f64::from(rank),
            "rank {rank}"
        );
    }
}

/// "Reduces the cooldown of your Mind Blast spell by 0.5/1/1.5/2/2.5 sec", read on the
/// prepared Mind Blast's cooldown (8 sec untalented).
#[test]
fn improved_mind_blast_shortens_mind_blasts_cooldown() {
    let cooldown = |rank: u32| {
        let prepared = prepare_as(
            &request(26, &format!("--005{rank}"), &[cast(MIND_BLAST)], 1),
            |_| {},
        );
        let spell = prepared
            .player
            .spells
            .iter()
            .find(|spell| {
                spell
                    .action_id
                    .as_ref()
                    .is_some_and(|id| id.spell_id == MIND_BLAST as i32)
                    && spell.cd.is_some()
            })
            .unwrap();
        spell.cd.as_ref().unwrap().duration_ns
    };
    assert_eq!(cooldown(0), 8_000_000_000, "rank 0");
    for rank in 1..=5 {
        assert_eq!(
            cooldown(rank),
            8_000_000_000 - i64::from(rank) * 500_000_000,
            "rank {rank}"
        );
    }
}

/// "Increases the duration of your Shadow Word: Pain spell by 3/6 sec": one more 3 second
/// tick a rank.
#[test]
fn improved_shadow_word_pain_adds_a_tick_a_rank() {
    let ticks = |rank: u32| {
        let mut request = request(26, &format!("--0050{rank}"), &[once(SWP)], 20);
        request["fight_length"] = json!(30);
        let result = fight(&request, &[]);
        let target = ticking(&result, SWP);
        number(&target["ticks"]) / number(&action(&result, SWP)["casts"])
    };
    let untalented = ticks(0);
    for rank in 1..=2 {
        assert_near(
            ticks(rank) - untalented,
            f64::from(rank),
            0.25,
            "shadow word pain ticks",
        );
    }
}

/// Mind Flay is the talent spell (63 Shadow damage over 3 sec at rank 1): without the point
/// it never casts, with it the channel ticks.
#[test]
fn mind_flay_channels_only_with_the_talent() {
    let without = fight(&request(26, "--00550000", &[cast(MIND_FLAY)], 50), &[]);
    assert_eq!(number(&action(&without, MIND_FLAY)["casts"]), 0.0);
    let with = fight(&request(26, "--00550001", &[cast(MIND_FLAY)], 50), &[]);
    assert!(number(&action(&with, MIND_FLAY)["casts"]) > 0.0);
    assert!(number(&ticking(&with, MIND_FLAY)["ticks"]) > 0.0);
}

/// "Each instance of damage of Mind Flay deals 18/35% more damage than its previous instance
/// of damage", compounding: the mean tick is (1 + (1+r) + (1+r) squared) / 3 of the
/// untalented tick.
#[test]
fn improved_mind_flay_ramps_each_tick() {
    let mean_tick = |rank: u32| {
        let result = fight(
            &request(26, &format!("--00550001{rank}"), &[cast(MIND_FLAY)], 500),
            &[],
        );
        let target = ticking(&result, MIND_FLAY);
        number(&target["tickRange"]["total"]) / number(&target["tickRange"]["count"])
    };
    let untalented = mean_tick(0);
    for (rank, step) in [(1, 0.18), (2, 0.35)] {
        let expected = (1.0 + (1.0 + step) + (1.0 + step) * (1.0 + step)) / 3.0;
        assert_near(
            mean_tick(rank) / untalented,
            expected,
            0.01,
            "mind flay ramp",
        );
    }
}

/// Vampiric Embrace heals the party for a share of Shadow damage dealt: without Shadow
/// Weaving trained it changes no damage, and its own cast lands (docs/mechanics.md).
#[test]
fn vampiric_embrace_changes_no_damage() {
    let rotation = [cast(VAMPIRIC_EMBRACE), cast(MIND_BLAST), cast(SWP)];
    let with = fight(&request(35, "--50552001201", &rotation, 100), &[]);
    assert!(number(&action(&with, VAMPIRIC_EMBRACE)["casts"]) > 0.0);
    let trained = dps(&request(
        35,
        "--50552001201",
        &[cast(MIND_BLAST), cast(SWP)],
        100,
    ));
    let untalented = dps(&request(
        35,
        "--50552001200",
        &[cast(MIND_BLAST), cast(SWP)],
        100,
    ));
    assert_near(trained / untalented, 1.0, 0.002, "vampiric embrace damage");
}

/// With Shadow Weaving trained, a Vampiric Embrace cast adds a stack before any damaging
/// spell lands, so the first Mind Blast after it hits 3% harder. The build trains both
/// talents; only the rotation changes. In a four second fight one Mind Blast lands on
/// each side, before its own hit can stack for a second cast. Whether the game does this
/// is unverified (docs/mechanics.md); the engine's trigger is left as it is.
#[test]
fn vampiric_embrace_adds_a_shadow_weaving_stack() {
    const MIND_BLAST_35: u32 = 8105;
    let top = |rotation: &[Value]| {
        let mut request = request(35, "--505520012013", rotation, 200);
        request["fight_length"] = json!(4);
        let result = fight(&request, &[]);
        number(&action(&result, MIND_BLAST_35)["hitRange"]["max"])
    };
    let opened = top(&[cast(VAMPIRIC_EMBRACE), cast(MIND_BLAST_35)]);
    let plain = top(&[cast(MIND_BLAST_35)]);
    assert_near(opened / plain, 1.03, 0.002, "vampiric embrace stack");
}

/// "Your Shadow damage spells have a 33/67/100% chance to increase the Shadow damage the
/// target takes from you by 3% for 15 sec, stacking up to 5 times": more chance and more
/// stacks raise a long fight's damage rank by rank.
#[test]
fn shadow_weaving_raises_shadow_damage_rank_by_rank() {
    let run = |rank: u32| {
        let mut request = request(
            35,
            &format!("--50552001200{rank}"),
            &[cast(MIND_BLAST), cast(SWP)],
            200,
        );
        request["fight_length"] = json!(120);
        dps(&request)
    };
    let mut last = run(0);
    for rank in 1..=3 {
        let trained = run(rank);
        assert!(trained > last, "rank {rank}: {trained} over {last}");
        last = trained;
    }
    assert!(run(3) > run(0) * 1.02, "rank 3 over rank 0");
}

/// The level 26 build (Wand Specialization 2, Spirit Tap 5, Improved Mind Blast 5,
/// Improved Shadow Word: Pain 2, Mind Flay 1, Improved Mind Flay 2) and the level 35 build
/// (the same, plus Shadow Focus 5, Vampiric Embrace 1 and Shadow Weaving 3) run with no
/// unsupported talent.
#[test]
fn whole_level_26_and_35_builds_run() {
    let level26 = simulate(
        request(
            26,
            "02--005520012",
            &[cast(MIND_BLAST), cast(MIND_FLAY)],
            50,
        )
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    assert!(level26
        .casts
        .iter()
        .any(|cast| cast.spell_id == MIND_FLAY && cast.casts > 0));
    let level35 = simulate(
        request(
            35,
            "02--505520012013",
            &[cast(MIND_BLAST), cast(MIND_FLAY)],
            50,
        )
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    assert!(level35
        .casts
        .iter()
        .any(|cast| cast.spell_id == MIND_FLAY && cast.casts > 0));
}

/// Every Priest talent in `ui/core/talents/trees/priest.json` (all 52) is accepted by
/// `forever-sim` without an `unsupported_talents` refusal.
#[test]
fn all_priest_talents_are_accepted() {
    let trees: Value =
        serde_json::from_str(include_str!("../../../../ui/core/talents/trees/priest.json")).unwrap();
    let mut checked = 0usize;
    for tree in trees.as_array().unwrap() {
        let tree_name = tree["name"].as_str().unwrap();
        for talent in tree["talents"].as_array().unwrap() {
            let name = talent["name"].as_str().unwrap();
            let id = talent["id"].as_u64().unwrap();
            let row = talent["location"]["rowIdx"].as_u64().unwrap();
            let req = json!({
                "class": "priest", "level": 60, "iterations": 1,
                "rotation": [cast(MIND_BLAST)],
                "talents": [{"tree": tree_name, "talent": name, "id": id, "ranks": 1}],
            });
            match simulate(req.to_string().as_bytes()) {
                Ok(_) => {}
                Err(err) => {
                    assert!(row > 0, "tier-1 Priest talent {name} ({id}) failed: {err:?}");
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
    assert_eq!(checked, 52);
}

fn levelling(level: u32, talents: &str, targets: u32, seconds: u32) -> Response {
    let input = json!({
        "class":"priest", "spec":"shadow", "level":level, "talents_string":talents,
        "rotation":"levelling", "fight_length":seconds, "iterations":20, "targets":targets
    });
    simulate(input.to_string().as_bytes()).unwrap_or_else(|err| panic!("{input}: {err:?}"))
}

fn casts_of(result: &Response, id: u32) -> u64 {
    result
        .casts
        .iter()
        .filter(|c| c.spell_id == id)
        .map(|c| c.casts)
        .sum()
}

#[test]
fn levelling_opens_with_blast_and_trains_plague_then_flay() {
    let early = levelling(10, "--1", 1, 2);
    assert_eq!(casts_of(&early, 17), 20);
    assert_eq!(casts_of(&early, 8092), 20);
    assert_eq!(casts_of(&levelling(19, "--0055", 1, 30), 2944), 0);
    for level in 20..=22 {
        let run = levelling(level, "--00550001", 1, 30);
        assert!(casts_of(&run, 2944) > 0);
        assert_eq!(casts_of(&run, MIND_FLAY) > 0, level >= 22);
    }
    assert_eq!(casts_of(&levelling(22, "--0055", 1, 30), MIND_FLAY), 0);
}

#[test]
fn packs_get_pain_only_when_the_extra_targets_can_take_all_ticks() {
    let count = |targets, seconds| casts_of(&levelling(25, "02--005520011", targets, seconds), 970);
    assert_eq!(count(3, 20), count(1, 20));
    assert!(count(3, 40) > count(1, 40));
}

#[test]
fn no_points_keeps_the_original_levelling_refusal() {
    for talents in ["", "--", "000--0"] {
        let input = json!({"class":"priest","spec":"shadow","level":25,
            "rotation":"levelling","talents_string":talents});
        let err = simulate(input.to_string().as_bytes()).err().unwrap();
        assert_eq!(err.code, "rotation");
        assert_eq!(
            err.message,
            "no levelling rotation for priest spec \"shadow\""
        );
    }
}

#[test]
fn inner_fire_uses_the_highest_trained_rank() {
    let armor = |level, book: Value| {
        let req = json!({"class":"priest","spec":"shadow","level":level,"rotation":"levelling",
            "talents_string":"--1","known_spells":book});
        let explicit = !book.is_null();
        let req: translate::Request = serde_json::from_value(req).unwrap();
        let (proto, auto) = req.to_protojson().unwrap();
        forever_engine::levelling::prepare_request(
            &serde_json::to_vec(&proto).unwrap(),
            "forever-sim",
            auto,
            explicit,
        )
        .unwrap()
        .player
        .stats["Armor"]
    };
    for (level, id, amount) in [
        (12, 588, 315),
        (20, 7128, 495),
        (30, 602, 720),
        (40, 1006, 945),
        (50, 10951, 1170),
        (60, 10952, 1395),
    ] {
        let bare = armor(level, json!([8092]));
        assert_eq!(armor(level, json!([])), bare);
        assert_eq!(armor(level, json!([588])), bare + 315.0);
        assert_eq!(armor(level, json!([588, id])), bare + amount as f64);
        assert_eq!(
            armor(level, Value::Null),
            bare + if level == 60 { 1580.0 } else { amount as f64 }
        );
    }
    assert_eq!(armor(11, json!([588])), armor(11, json!([])));
}

fn spell(talents: &str, id: u32) -> forever_engine::contracts::prepared_v2::Spell {
    prepare_as(&request(60, talents, &[cast(id)], 1), |_| {})
        .player
        .spells
        .into_iter()
        .find(|s| {
            s.action_id
                .as_ref()
                .is_some_and(|a| a.spell_id == id as i32 && a.tag == 0)
        })
        .unwrap()
}

fn same_damage(builds: impl IntoIterator<Item = String>) {
    let mut baseline = None;
    for build in builds {
        let damage = dps(&request(60, &build, &[cast(10947), cast(10894)], 50));
        assert!(damage > 0.0);
        assert_eq!(*baseline.get_or_insert(damage), damage, "{build}");
    }
}

#[test]
fn control_and_range_do_not_change_stationary_damage() {
    same_damage((0..=5).map(|r| format!("--0{r}")));
    same_damage((0..=1).map(|r| format!("--505520012010{r}")));
    same_damage((0..=2).map(|r| format!("--00500{r}")));
    for rank in 0..=2 {
        let blast = spell(&format!("--00500{rank}"), 10947);
        assert_near(blast.max_range, 30.0 + 3.0 * rank as f64, 1e-6, "range");
    }
}

#[test]
fn darkness_and_contagion_modify_damage_and_cost() {
    for rank in 0..=5 {
        let blast = spell(&format!("--555522012010000{rank}"), 10947);
        assert_near(
            blast.damage_multiplier,
            1.0 + 0.02 * rank as f64,
            1e-6,
            "Darkness",
        );
    }
    for rank in 0..=2 {
        let plague = spell(&format!("--5055200120100{rank}"), 19280);
        assert_near(
            plague.cost.unwrap().additive_percent_modifier,
            1.0 - 0.25 * rank as f64,
            1e-6,
            "Contagion",
        );
    }
}

fn effect(talents: &str, kind: &str) -> Value {
    let prepared = prepare_as(&request(60, talents, &[cast(10947)], 1), |_| {});
    let effects = serde_json::to_value(prepared.effects).unwrap();
    effects
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == kind)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn shadow_weaving_rolls_the_published_chance() {
    for (rank, chance) in [0.0, 0.33, 0.67, 1.0].into_iter().enumerate() {
        let weaving = effect(&format!("--50552001200{rank}"), "shadow_weaving");
        assert_eq!(number(&weaving["proc_chance"]), chance);
        if rank > 0 {
            assert_eq!(weaving["damage_per_stack"], 0.03);
        }
    }
}

#[test]
fn shadowform_requires_a_point_and_level_42_in_the_preset() {
    let bare = "--5055200120131005";
    let form = "--50552001201310051";
    assert!(effect(bare, "shadowform").is_null());
    let aura = effect(form, "shadowform");
    assert_eq!(aura["damage_percent"], 0.1);
    assert_eq!(aura["cost_percent"], -0.5);
    assert_eq!(aura["crit_multiplier"], 1.0);
    for (level, talented, expected) in [(41, true, 0), (42, false, 0), (42, true, 20)] {
        let result = levelling(level, if talented { form } else { bare }, 1, 30);
        assert_eq!(casts_of(&result, 15473), expected);
    }
}

#[test]
fn embrace_is_for_packs_and_death_is_a_finisher() {
    let build = "--00552001201";
    for (level, targets, expected) in [(26, 2, 0), (27, 1, 0), (27, 3, 20)] {
        assert_eq!(
            casts_of(&levelling(level, build, targets, 30), 15286),
            expected
        );
    }
    let death = |level, seconds, execute: Option<bool>| {
        let mut input = json!({"class":"priest","spec":"shadow","level":level,
            "talents_string":build,"rotation":"levelling","fight_length":seconds,"iterations":20});
        if let Some(enabled) = execute {
            input["execute_phase"] = json!(enabled);
        }
        casts_of(&simulate(input.to_string().as_bytes()).unwrap(), 1309595)
    };
    assert_eq!(death(31, 12, Some(true)), 0);
    assert_eq!(death(32, 4, Some(true)), 0);
    assert_eq!(death(32, 12, None), 0);
    assert_eq!(death(32, 12, Some(false)), 0);
    assert!(death(32, 12, Some(true)) > 0);
}

#[test]
fn embrace_returns_twice_the_party_share_to_the_priest() {
    assert!(effect("--505520012", "vampiric_embrace").is_null());
    let embrace = effect("--50552001201", "vampiric_embrace");
    assert_eq!(embrace["heal_fraction"], 0.20);
}

#[test]
fn inspiration_bids_for_spirit_for_ten_seconds() {
    for rank in 0..=5 {
        let build = format!("--505520012{rank}");
        let prepared = prepare_as(&request(60, &build, &[cast(10947)], 1), |_| {});
        let aura = prepared
            .player
            .auras
            .iter()
            .find(|a| a.label == "Dark Inspiration");
        if rank == 0 {
            assert!(aura.is_none());
        } else {
            let aura = aura.unwrap();
            assert_eq!(aura.duration_ns, 10_000_000_000);
            assert_near(
                aura.exclusive_memberships[0].priority,
                1.0 + 0.03 * rank as f64,
                1e-6,
                "Spirit",
            );
        }
    }
}

#[test]
fn early_demise_adds_crit_only_during_execute() {
    let crit = |rank, execute| {
        let mut input = request(
            60,
            &format!("--50552001201310{rank}"),
            &[once(10947), cast(1309636)],
            2000,
        );
        input["fight_length"] = json!(5);
        let result = super::warrior_tests::fight_as(&input, |p| {
            for threshold in [90, 45, 35, 25, 20] {
                p["encounter"][format!("executeProportion{threshold}")] = json!(execute);
            }
        });
        let death = action(&result, 1309636);
        number(&death["crits"]) / number(&death["casts"])
    };
    let base = crit(0, 0.0);
    for rank in 0..=2 {
        assert_eq!(crit(rank, 0.0), base);
        assert_near(
            crit(rank, 1.0) - base,
            rank as f64 * 0.15,
            0.035,
            "Death crit",
        );
    }
}

#[test]
fn scream_and_martyrdom_change_no_damage() {
    same_damage((0..=2).map(|r| format!("--550000{r}")));
    same_damage((0..=2).map(|r| format!("005000{r}")));
}

#[test]
fn twin_disciplines_only_boosts_instants() {
    for rank in 0..=5 {
        let build = format!("00{rank}");
        let pain = spell(&build, 10894);
        assert_near(
            pain.damage_multiplier_additive,
            1.0 + rank as f64 * 0.01,
            1e-6,
            "Pain",
        );
        assert_eq!(spell(&build, 10947).damage_multiplier_additive, 1.0);
    }
}

#[test]
fn threat_and_pushback_resistance_do_not_change_uninterrupted_damage() {
    same_damage((0..=3).map(|r| format!("005{r}")));
    same_damage((0..=3).map(|r| format!("-{r}")));
    for (rank, resist) in [0.0, 0.23, 0.47, 0.70].into_iter().enumerate() {
        let threat = spell(&format!("005{rank}"), 10947).threat_multiplier;
        assert_near(
            threat / spell("005", 10947).threat_multiplier,
            1.0 - 0.1 * rank as f64,
            1e-6,
            "threat",
        );
        assert_near(
            spell(&format!("-{rank}"), 10947).pushback_resist,
            resist,
            1e-6,
            "pushback",
        );
    }
}

#[test]
fn mental_strength_and_meditation_affect_intellect_and_regeneration() {
    let intellect = |rank| {
        super::druid_tests::stats(&request(60, &format!("00500{rank}"), &[cast(10947)], 1))(
            "Intellect",
        )
    };
    let base = intellect(0);
    for rank in 0..=5 {
        assert_eq!(intellect(rank), (base * (1.0 + 0.02 * rank as f64)).floor());
    }
    for (rank, regen) in [0.0, 0.17, 0.33, 0.50].into_iter().enumerate() {
        let input = request(60, &format!("0053020000{rank}"), &[cast(10947)], 1);
        let player = prepare_as(&input, |_| {}).player;
        assert_near(
            player.pseudo_stats.spirit_regen_rate_casting,
            regen,
            1e-6,
            "regen",
        );
    }
}

#[test]
fn inner_focus_makes_one_spell_free_with_extra_crit() {
    assert!(effect("005302000", "inner_focus").is_null());
    let focus = effect("005302001", "inner_focus");
    assert_eq!(focus["cost_percent"], -100);
    assert_eq!(focus["crit_percent"], 25.0);
}

#[test]
fn improved_shield_increases_only_the_prepull_absorb() {
    let run = |rank| levelling(60, &format!("005302000{rank}"), 1, 15);
    let bare = run(0);
    for (rank, bonus) in [0.0, 0.07, 0.14, 0.20].into_iter().enumerate() {
        let trained = run(rank);
        assert_eq!(trained.dps, bare.dps);
        assert_near(
            trained.hps.unwrap() / bare.hps.unwrap(),
            1.0 + bonus,
            0.001,
            "shield",
        );
    }
}

#[test]
fn inspiration_checks_the_channel_at_the_tick() {
    let flay = 18807;
    for (clipped, seconds) in [(true, 8), (false, 8), (false, 60)] {
        let action = if clipped {
            json!({"action":{"channelSpell":{"spellId":{"spellId":flay},"allowRecast":true,
                "interruptIf":{"cmp":{"op":"OpGe","lhs":{"spellChanneledTicks":{"spellId":{"spellId":flay}}},
                    "rhs":{"const":{"val":"2"}}}}}}})
        } else {
            cast(flay)
        };
        let mut input = request(60, "--5055200125", &[action], 1);
        input["fight_length"] = json!(seconds);
        let result = fight(&input, &[]);
        let target = ticking(&result, flay);
        let ticks = number(&target["ticks"]) + number(&target["critTicks"]);
        let buffs = super::warrior_tests::procs(&result, 1326168, 1.0);
        let casts = number(&super::warrior_tests::action(&result, flay)["casts"]);
        println!("seconds={seconds} clipped={clipped} casts={casts} ticks={ticks} buffs={buffs}");
        if clipped {
            assert_eq!((casts, ticks, buffs), (5.0, 8.0, 0.0));
        } else {
            assert!(casts >= 3.0);
            assert!(ticks >= 6.0);
            assert_eq!(buffs, (ticks / 3.0).floor());
        }
    }
}

fn healer(level: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({"class": "priest", "spec": "discipline", "level": level, "talents_string": talents,
        "fight_length": 60, "rotation": rotation, "iterations": iterations})
}

fn heal_target(result: &Value, spell: u32) -> &Value {
    player(result)["actions"].as_array().unwrap().iter().find(|a| a["id"]["spellId"] == spell)
        .and_then(|a| a["targets"].as_array()).map_or(&Value::Null, |t| t.get(1).unwrap_or(&t[0]))
}

fn mana_cost(result: &Value, spell: u32) -> f64 {
    let (spent, casts) = rage(result, spell);
    -spent / casts
}

/// Power in Light (+2/4/6/8/10% Smite and Penance on Holy Fire or SW:P) and Holy Precision (+6/12/18% Holy hit).
#[test]
fn power_in_light_and_holy_precision_scale_by_rank() {
    let smite = |rank: u32, dot: Option<u32>| {
        let mut rot: Vec<Value> = dot.into_iter().map(once).collect();
        rot.push(cast(10934));
        let mut req = request(60, &format!("{rank}"), &rot, 200);
        req["fight_length"] = json!(10);
        number(&action(&fight(&req, &[]), 10934)["hitRange"]["max"])
    };
    let bare = smite(0, None);
    for rank in 1..=5 {
        assert_near(smite(rank, None), bare, 1e-6, "no dot");
        assert_near(smite(rank, Some(15261)) / bare, 1.0 + 0.02 * rank as f64, 0.002, "HF");
        assert_near(smite(rank, Some(10894)) / bare, 1.0 + 0.02 * rank as f64, 0.002, "SWP");
    }
    let pen = |r: u32| {
        let mut req = request(60, &format!("{r}05305030330001"), &[once(10894), cast(1316995)], 200);
        req["fight_length"] = json!(10);
        let res = fight(&req, &[]);
        let t = ticking(&res, 1316995);
        number(&t["damage"]) / (number(&t["hits"]) + number(&t["crits"]) + number(&t["ticks"]) + number(&t["critTicks"]))
    };
    assert_near(pen(5) / pen(0), 1.10, 0.02, "power in light penance");
    for rank in 0..=3 {
        let build = format!("0050{rank}");
        assert_near(spell(&build, 10934).bonus_hit_percent, 6.0 * rank as f64, 1e-6, "Smite hit");
        assert_near(spell(&build, 10947).bonus_hit_percent, 0.0, 1e-6, "Mind Blast hit");
    }
}

/// Mental Agility (-3/7/10% Smite, Holy Fire, and instant cost) and Improved Mana Burn (no sim effect).
#[test]
fn mental_agility_and_improved_mana_burn() {
    let cost_of = |is_heal: bool, rank: u32, sid: u32| {
        let build = format!("0053020{rank}");
        let req = if is_heal { healer(60, &build, &[cast(sid)], 1) } else { request(60, &build, &[cast(sid)], 1) };
        mana_cost(&fight(&req, &[]), sid)
    };
    for (is_heal, sid, affected) in [
        (false, 10894, true), (false, 15261, true), (false, 10934, true),
        (true, 10901, true), (true, 10929, true), (true, 10917, false),
    ] {
        let base = cost_of(is_heal, 0, sid);
        for (rank, cut) in [(1, 0.03), (2, 0.07), (3, 0.10)] {
            assert_near(cost_of(is_heal, rank, sid) / base, if affected { 1.0 - cut } else { 1.0 }, 0.01, "cost");
        }
    }
    let base = simulate(healer(40, "0053020303000", &[cast(10915)], 20).to_string().as_bytes()).unwrap();
    for rank in 1..=2 {
        let got = simulate(healer(40, &format!("005302030300{rank}"), &[cast(10915)], 20).to_string().as_bytes()).unwrap();
        assert_eq!((got.dps, got.hps), (base.dps, base.hps), "mana burn r{rank}");
    }
}

/// Improved Inner Fire (+15/30/45% Inner Fire armor, lowering DTPS on swinging targets),
/// and explicit level 60 `"armor": "Inner Fire"` matching trained rank 10952 (1395 armor).
#[test]
fn improved_inner_fire_raises_armor_and_lowers_dtps() {
    let bare40 = stats(&healer(40, "005302030300", &[], 1))("Armor");
    let mut prev_dtps = f64::INFINITY;
    for (rank, pct) in [(0, 0.0), (1, 0.15), (2, 0.30), (3, 0.45)] {
        let mut req = swinging(healer(40, &format!("00530203030{rank}"), &[cast(10915)], 50), 200.0, 2);
        req["armor"] = json!("Inner Fire");
        assert_near(stats(&req)("Armor") - bare40, 945.0 * (1.0 + pct), 0.5, "armor");
        let dtps = number(&player(&fight(&req, &[]))["dtps"]["avg"]);
        assert!(dtps < prev_dtps, "dtps r{rank}");
        prev_dtps = dtps;
    }
    let bare60 = stats(&healer(60, "005302030300", &[], 1))("Armor");
    for (rank, pct) in [(0, 0.0), (3, 0.45)] {
        let mut no_book = swinging(healer(60, &format!("00530203030{rank}"), &[cast(10917)], 50), 1000.0, 2);
        no_book["armor"] = json!("Inner Fire");
        let mut with_10952 = no_book.clone();
        with_10952["known_spells"] = json!([10952, 10917]);
        assert_near(stats(&no_book)("Armor") - bare60, 1395.0 * (1.0 + pct), 0.5, "L60 armor");
        assert_eq!(stats(&no_book)("Armor"), stats(&with_10952)("Armor"));
        assert_eq!(simulate(no_book.to_string().as_bytes()).unwrap().dtps, simulate(with_10952.to_string().as_bytes()).unwrap().dtps);
    }
}

/// Improved Power Word: Shield (+7/14/20% absorbs without double-counting) and Soul Warding (-4s CD, -60% cost).
#[test]
fn shield_talents_scale_absorbs_and_party_gating() {
    let pws_run = |rank: u32| {
        let mut req = healer(60, &format!("005302000{rank}"), &[once(10901)], 10);
        req["fight_length"] = json!(10);
        let res = fight(&req, &[]);
        let t = heal_target(&res, 10901);
        (number(&t["shielding"]), number(&t["healing"]), number(&player(&res)["hps"]["avg"]))
    };
    let (s0, h0, hps0) = pws_run(0);
    assert!(s0 > 0.0 && h0 == 0.0);
    assert_near(hps0, s0 / 100.0, 1e-6, "pws hps");
    for (rank, pct) in [(1, 0.07), (2, 0.14), (3, 0.20)] {
        let (s, h, hps) = pws_run(rank);
        assert_eq!(h, 0.0);
        assert_near(s / s0, 1.0 + pct, 1e-6, "pws absorb");
        assert_near(hps, s / 100.0, 1e-6, "pws hps");
    }
    let sw_run = |rank: u32| {
        let mut req = healer(60, &format!("0053050003000{rank}"), &[cast(10901)], 1);
        req["fight_length"] = json!(10);
        let prep = prepare_as(&req, |_| {});
        let pws = prep.player.spells.iter().find(|s| s.action_id.as_ref().is_some_and(|i| i.spell_id == 10901)).unwrap();
        let res = fight(&req, &[]);
        (pws.cd.as_ref().map_or(0, |c| c.duration_ns), mana_cost(&res, 10901), number(&action(&res, 10901)["casts"]))
    };
    let ((cd0, cost0, casts0), (cd1, cost1, casts1)) = (sw_run(0), sw_run(1));
    assert_eq!((cd0, cd1, casts0, casts1), (4_000_000_000, 0, 3.0, 5.0));
    assert_near(cost1 / cost0, 0.40, 0.01, "soul warding -60% cost");
}

/// Penance (trained ranks at 30/40/60 + Twin Disciplines on all 3 bolts) and Power Infusion (+20% DPS & healing).
#[test]
fn penance_and_power_infusion_work_for_dps_and_healer() {
    for (level, expected_id) in [(30, 402174), (40, 1240720), (60, 1316995)] {
        let mut req = healer(level, "005305031300001", &[cast(1316995)], 5);
        req["fight_length"] = json!(10);
        let out = simulate(req.to_string().as_bytes()).unwrap();
        assert!(out.hps.unwrap() > 0.0 && out.casts.iter().any(|c| c.spell_id == expected_id && c.casts == 5));
    }
    let avg_pen = |twin: u32| {
        let mut req = healer(60, &format!("50{twin}305031330001"), &[once(1316995)], 200);
        req["fight_length"] = json!(10);
        let res = fight(&req, &[]); let t = heal_target(&res, 1316995);
        assert_eq!((number(&t["hits"]) + number(&t["crits"]), number(&t["ticks"]) + number(&t["critTicks"])), (200.0, 400.0));
        (number(&t["healing"]) + number(&t["overhealing"])) / 600.0
    };
    assert_near(avg_pen(5) / avg_pen(0), 1.05, 0.015, "penance twin disciplines");
    let smite_max = |pi: u32| {
        let mut req = request(60, &format!("00530503033001153{pi}"), &[cast(10060), cast(10934)], 100);
        req["fight_length"] = json!(10);
        number(&action(&fight(&req, &[]), 10934)["hitRange"]["max"])
    };
    let heal_avg = |pi: u32| {
        let mut req = healer(60, &format!("00530503033001153{pi}"), &[cast(10060), cast(10917)], 100);
        req["fight_length"] = json!(10);
        let res = fight(&req, &[]); let t = heal_target(&res, 10917);
        (number(&t["healing"]) + number(&t["overhealing"])) / (number(&t["hits"]) + number(&t["crits"]))
    };
    assert_near(smite_max(1) / smite_max(0), 1.20, 0.005, "PI +20% Smite");
    assert_near(heal_avg(1) / heal_avg(0), 1.20, 0.02, "PI +20% Flash Heal");
}

/// Renewed Hope (+2..10% crit and -1..5s Weakened Soul) on back-to-back heals.
#[test]
fn renewed_hope_raises_crit_and_cuts_weakened_soul() {
    let run = |rank: u32| {
        let mut req = healer(60, &format!("005305000330010{rank}"), &[cast(10901), cast(2050)], 400);
        req["fight_length"] = json!(25);
        let (crit_pct, cut_ns) = prepare_as(&req, |_| {}).effects.iter().find_map(|e| match e {
            forever_engine::contracts::prepared_v2::Effect::PriestHealTalents { renewed_hope: Some(rh), .. } => Some((rh.crit_percent, rh.cut_ns)),
            _ => None,
        }).unwrap_or((0.0, 0));
        let res = fight(&req, &[]);
        let lh = heal_target(&res, 2050);
        (crit_pct, cut_ns, number(&action(&res, 10901)["casts"]), number(&lh["crits"]) / (number(&lh["hits"]) + number(&lh["crits"])))
    };
    let (cp0, cut0, mut prev_s, c0) = run(0);
    assert_eq!((cp0, cut0), (0.0, 0));
    let mut c5 = 0.0;
    for rank in 1..=5 {
        let (cp, cut, s, c) = run(rank);
        assert_eq!((cp, cut), (2.0 * rank as f64, i64::from(rank) * 1_000_000_000));
        assert!(s > prev_s, "more shields r{rank}");
        prev_s = s;
        c5 = c;
    }
    assert!(c5 > c0 + 0.03, "renewed hope r5 crit {c5} vs r0 {c0}");
}

/// Divine Aegis (5/10/15% of non-periodic crit heals, cap 20 * level, 1:1 on back-to-back casts, never double-counted).
#[test]
fn divine_aegis_shields_every_non_periodic_crit_with_cap_and_no_hot_proc() {
    let run = |rank: u32, spell_id: u32, extra_hp: f64| {
        let mut req = healer(60, &format!("0053050303300111{rank}"), &[cast(spell_id)], 50);
        req["fight_length"] = json!(15);
        let res = fight_as(&req, |proto| {
            let mut stats = [0.0; 14];
            stats[4] = extra_hp;
            stats[13] = 14.0 * 200.0;
            proto["raid"]["parties"][0]["players"][0]["bonusStats"] = json!({"stats": stats});
        });
        let (heal, a) = (heal_target(&res, spell_id), heal_target(&res, 431624));
        (number(&heal["crits"]) + number(&heal["critTicks"]), number(&heal["healing"]) + number(&heal["overhealing"]),
         number(&a["hits"]), number(&a["shielding"]), number(&a["healing"]))
    };
    let (c0, _, h0, s0, _) = run(0, 10917, 0.0);
    assert!(c0 > 100.0 && h0 == 0.0 && s0 == 0.0);
    for (rank, share) in [(1, 0.05), (2, 0.10), (3, 0.15)] {
        let (crits, gross, hits, shield, aegis_heal) = run(rank, 10917, 0.0);
        assert_eq!((hits, aegis_heal), (crits, 0.0));
        assert_near(shield / gross, share, 1e-4, "flash heal aegis share");
        let (pc, pg, ph, ps, _) = run(rank, 1316995, 0.0);
        assert!(pc >= 150.0 && ph == pc);
        assert_near(ps / pg, share, 1e-4, "penance aegis share");
    }
    let ((rc, _, rh, rs, _), (bc, _, bh, bs, _)) = (run(3, 10929, 0.0), run(3, 10917, 25_000.0));
    assert!(rc > 0.0 && rh == 0.0 && rs == 0.0 && bh == bc);
    assert_near(bs / bh, 1200.0, 1e-4, "Divine Aegis 1200 cap at L60");
}

#[test]
fn discipline_level_30_and_40_builds_run() {
    let l30 = simulate(healer(30, "005305031300001", &[cast(3747), cast(402174), cast(2061)], 20).to_string().as_bytes()).unwrap();
    let l40 = simulate(healer(40, "005302031330011531", &[cast(10060), cast(6065), cast(1240720), cast(10915)], 20).to_string().as_bytes()).unwrap();
    assert_eq!((l30.dps, l40.dps), (Some(0.0), Some(0.0)));
    assert!(l30.hps.unwrap() > 0.0 && l40.hps.unwrap() > l30.hps.unwrap());
}

/// Twilight Focus resists pushback on cast-time heals (23/47/70%) when taking enemy swings.
#[test]
fn twilight_focus_resists_pushback_on_heals() {
    let casts = |rank: u32| {
        let req = swinging(healer(60, &format!("-{rank}"), &[cast(10917)], 60), 100.0, 1);
        number(&action(&fight(&req, &[]), 10917)["casts"])
    };
    let mut prev = casts(0);
    for rank in 1..=3 {
        let c = casts(rank);
        assert!(c > prev, "twilight focus heal casts r{rank}: {c} <= {prev}");
        prev = c;
    }
}

/// Improved Renew (+5/10/15% Renew) and Spell Warding (-2/4/6/8/10% all magic damage taken).
#[test]
fn improved_renew_and_spell_warding_scale_by_rank() {
    let renew_tick = |rank: u32| {
        let mut req = healer(60, &format!("-0{rank}"), &[once(10929)], 10);
        req["fight_length"] = json!(20);
        let res = fight(&req, &[]);
        let t = heal_target(&res, 10929);
        number(&t["noncritHealingTicks"]["total"]) / number(&t["noncritHealingTicks"]["count"])
    };
    let r0 = renew_tick(0);
    for rank in 1..=3 {
        assert_near(renew_tick(rank) / r0, 1.0 + 0.05 * rank as f64, 1e-4, "improved renew");
    }
    for rank in 0..=5 {
        let prep = prepare_as(&healer(60, &format!("-320{rank}"), &[cast(10917)], 1), |_| {});
        let taken = &prep.player.pseudo_stats.school_damage_taken_multiplier;
        assert_near(taken.physical, 1.0, 1e-9, "physical unchanged");
        let want = 1.0 - 0.02 * rank as f64;
        for (name, got) in [
            ("holy", taken.holy), ("fire", taken.fire), ("nature", taken.nature),
            ("frost", taken.frost), ("shadow", taken.shadow), ("arcane", taken.arcane),
        ] {
            assert_near(got, want, 1e-6, &format!("spell warding {name} r{rank}"));
        }
    }
}

/// Blessed Recovery heals 8/17/25% of damage taken over 6s on crits or hits >30% max health,
/// keeping its tick timer and carrying over remaining healing even on hits faster than 2s.
#[test]
fn blessed_recovery_heals_on_crits_and_heavy_hits_with_carryover() {
    let run = |rank: u32, swing_dmg: f64, speed: f64, seconds: u32| {
        let mut req = swinging(healer(60, &format!("-320500{rank}"), &[cast(10917)], 30), swing_dmg, 2);
        req["target_swing"]["speed"] = json!(speed);
        req["fight_length"] = json!(seconds);
        let res = fight(&req, &[]);
        let t = heal_target(&res, 27813);
        let heals = number(&t["healing"]) + number(&t["overhealing"]);
        let procs = super::warrior_tests::procs(&res, 27813, 30.0);
        let dtps = number(&player(&res)["dtps"]["avg"]);
        (heals / (30.0 * f64::from(seconds)), procs, dtps)
    };
    let (h0, p0, _) = run(0, 2000.0, 2.0, 20);
    assert_eq!((h0, p0), (0.0, 0.0));
    let (h1, p1, _) = run(1, 2000.0, 2.0, 20);
    let (h2, p2, _) = run(2, 2000.0, 2.0, 20);
    let (h3, p3, _) = run(3, 2000.0, 2.0, 20);
    assert!(p1 >= 250.0 && p2 == p1 && p3 == p1, "heavy hit trigger count: {p1}/{p2}/{p3}");
    assert_near(h2 / h1, 17.0 / 8.0, 0.02, "blessed recovery r2/r1");
    assert_near(h3 / h1, 25.0 / 8.0, 0.02, "blessed recovery r3/r1");
    // Hits faster than the 2s tick must keep ticking and pay out >90% of the 25% pool over 60s.
    let mut prev_hps = 0.0;
    for speed in [2.0, 1.9, 1.5, 1.0] {
        let (hps, _, dtps) = run(3, 2000.0, speed, 60);
        assert!(hps > prev_hps && hps > 0.22 * dtps, "fast hit speed {speed}: hps {hps} vs dtps {dtps}");
        prev_hps = hps;
    }
    let (hs3, ps3, _) = run(3, 100.0, 2.0, 20);
    assert!(hs3 > 0.0 && ps3 > 0.0 && ps3 < p3, "small swing crit triggers: {ps3} vs {p3}");
}

/// Inspiration grants +8/17/25% Armor for 15s on every non-periodic crit heal (1:1 on
/// back-to-back Flash Heal and 3-bolt Penance crits, never on Renew), lowering DTPS.
#[test]
fn inspiration_procs_on_every_non_periodic_crit_heal_and_lowers_dtps() {
    let run = |rank: u32, spell_id: u32| {
        let mut req = swinging(healer(60, &format!("005305031300001-3205000{rank}"), &[cast(spell_id)], 40), 1000.0, 2);
        req["fight_length"] = json!(20);
        let res = fight_as(&req, |proto| {
            let mut stats = [0.0; 14];
            stats[13] = 14.0 * 200.0;
            proto["raid"]["parties"][0]["players"][0]["bonusStats"] = json!({"stats": stats});
        });
        let heal = heal_target(&res, spell_id);
        let crits = number(&heal["crits"]) + number(&heal["critTicks"]);
        let buffs = super::warrior_tests::procs(&res, 14893, 40.0);
        (crits, buffs, number(&player(&res)["dtps"]["avg"]))
    };
    let (c0, b0, mut prev_dtps) = run(0, 10917);
    assert!(c0 > 100.0 && b0 == 0.0);
    for rank in 1..=3 {
        let (crits, buffs, dtps) = run(rank, 10917);
        assert_eq!(buffs, crits, "Flash Heal 1:1 Inspiration r{rank}");
        assert!(dtps < prev_dtps, "Inspiration DTPS r{rank}: {dtps} >= {prev_dtps}");
        prev_dtps = dtps;
        let (pc, pb, _) = run(rank, 1316995);
        assert!(pc >= 120.0 && pb == pc, "Penance 3-bolt 1:1 Inspiration r{rank}");
    }
    let (rc, rb, _) = run(3, 10929);
    assert!(rc > 0.0 && rb == 0.0, "Renew HoT must not proc Inspiration");
}

/// Holy Specialization (+1..5% Holy crit on DPS, heals, and Penance) and Divine Fury (-0.1..0.5s Smite/HF/Heal/GH).
#[test]
fn holy_specialization_and_divine_fury_scale_by_rank() {
    for rank in 0..=5 {
        let dps_b = format!("-00{rank}");
        assert_near(spell(&dps_b, 10934).bonus_crit_percent, rank as f64, 1e-6, "Smite crit");
        assert_near(spell(&dps_b, 10947).bonus_crit_percent, 0.0, 1e-6, "MB crit");
        let hprep = prepare_as(&healer(60, &format!("005305031300001-00{rank}"), &[cast(10917)], 1), |_| {});
        for sid in [10917, 1316995] {
            let s = hprep.player.spells.iter().find(|s| s.action_id.as_ref().is_some_and(|i| i.spell_id == sid)).unwrap();
            assert_near(s.bonus_crit_percent, rank as f64, 1e-6, &format!("heal {sid} crit r{rank}"));
        }
        let df_b = format!("-0050{rank}");
        let df_h = prepare_as(&healer(60, &df_b, &[cast(10965)], 1), |_| {});
        let gh = df_h.player.spells.iter().find(|s| s.action_id.as_ref().is_some_and(|i| i.spell_id == 10965)).unwrap();
        assert_eq!(gh.default_cast.cast_time_ns, 3_000_000_000 - i64::from(rank) * 100_000_000);
        assert_eq!(spell(&df_b, 10934).default_cast.cast_time_ns, 2_500_000_000 - i64::from(rank) * 100_000_000);
    }
}

/// Holy Nova (AoE Holy dmg + zero-threat self heal) and Holy Reach (+10/20% Smite/HF range, unchanged stationary DPS).
#[test]
fn holy_nova_and_holy_reach_work_as_documented() {
    let mut no_nova = request(60, "-005050", &[cast(27801)], 10);
    no_nova["fight_length"] = json!(10);
    assert_eq!(simulate(no_nova.to_string().as_bytes()).unwrap().dps, Some(0.0));
    let mut nova = request(60, "-005051", &[cast(27801)], 10);
    nova["fight_length"] = json!(10);
    let res = fight(&nova, &[]);
    assert!(number(&action(&res, 27801)["damage"]) > 0.0);
    assert_eq!(number(&action(&res, 27801)["threat"]), 0.0);
    assert!(number(&heal_target(&res, 27805)["healing"]) + number(&heal_target(&res, 27805)["overhealing"]) > 0.0);
    // Holy Nova self-heal (27805) scales with Holy Specialization (0..5) and Spiritual Healing (0..3).
    for rank in 0..=5 {
        let p = prepare_as(&healer(60, &format!("-32{rank}501"), &[cast(27801)], 1), |_| {});
        let s = p.player.spells.iter().find(|s| s.action_id.as_ref().is_some_and(|i| i.spell_id == 27805)).unwrap();
        assert_near(s.bonus_crit_percent, rank as f64, 1e-6, &format!("nova heal crit r{rank}"));
    }
    let nova_avg = |rank: u32| {
        let mut req = healer(60, &format!("-320551030100005{rank}"), &[once(27801)], 200);
        req["fight_length"] = json!(10);
        let res = fight(&req, &[]);
        let t = heal_target(&res, 27805);
        (number(&t["healing"]) + number(&t["overhealing"])) / (number(&t["hits"]) + number(&t["crits"]))
    };
    let nh0 = nova_avg(0);
    for (rank, pct) in [(1, 0.03), (2, 0.07), (3, 0.10)] {
        assert_near(nova_avg(rank) / nh0, 1.0 + pct, 0.015, &format!("nova heal SH r{rank}"));
    }
    let base_range = spell("-325050000", 10934).max_range;
    let base_dps = dps(&request(60, "-325050000", &[cast(10934)], 20));
    for rank in 1..=2 {
        let b = format!("-32505000{rank}");
        assert_near(spell(&b, 10934).max_range / base_range, 1.0 + 0.10 * rank as f64, 1e-6, "range");
        assert_eq!(dps(&request(60, &b, &[cast(10934)], 20)), base_dps, "stationary DPS r{rank}");
    }
}

/// Improved Healing (-5/10/15% LH/Heal/GH/Penance/PoM cost) and Searing Light (+2/5% Holy dmg + 5/10% HF tick free Nova).
#[test]
fn improved_healing_and_searing_light_scale_by_rank() {
    let cost_of = |rank: u32, sid: u32| {
        let req = healer(60, &format!("005305031300001-325050000{rank}"), &[cast(sid)], 1);
        mana_cost(&fight(&req, &[]), sid)
    };
    for (sid, affected) in [(10965, true), (1316995, true), (10917, false)] {
        let base = cost_of(0, sid);
        for rank in 1..=3 {
            let want = if affected { 1.0 - 0.05 * rank as f64 } else { 1.0 };
            assert_near(cost_of(rank, sid) / base, want, 0.01, &format!("imp healing {sid} r{rank}"));
        }
    }
    let sl_smite = |rank: u32| {
        let mut req = request(60, &format!("-3250510000{rank}"), &[cast(10934)], 100);
        req["fight_length"] = json!(10);
        number(&action(&fight(&req, &[]), 10934)["hitRange"]["max"])
    };
    let s0 = sl_smite(0);
    for (rank, pct, chance) in [(1, 0.02, 0.05), (2, 0.05, 0.10)] {
        assert_near(sl_smite(rank) / s0, 1.0 + pct, 0.002, "searing light dmg");
        let b = format!("-3250510000{rank}");
        let mut req = request(60, &b, &[cast(15261)], 200);
        req["fight_length"] = json!(60);
        let res = fight(&req, &[]);
        let t = ticking(&res, 15261);
        let ticks = number(&t["ticks"]) + number(&t["critTicks"]);
        let procs = super::warrior_tests::procs(&res, 1284536, 200.0);
        assert_near(procs / ticks, chance, 0.015, &format!("searing light proc rate r{rank}"));
    }
}

/// Holy Binding (50% Flash Heal self-echo with 0 threat), Litany of Light (5/10% base mana on alternating heals),
/// and Spirit of Redemption (no sim effect).
#[test]
fn holy_binding_litany_of_light_and_spirit_of_redemption() {
    let hb = |rank: u32| {
        let mut req = healer(60, &format!("-32505000000{rank}"), &[cast(10917)], 30);
        req["fight_length"] = json!(15);
        let res = fight(&req, &[]);
        let fh = heal_target(&res, 10917);
        let echo = heal_target(&res, 1328570);
        (
            number(&fh["healing"]) + number(&fh["overhealing"]),
            number(&echo["healing"]) + number(&echo["overhealing"]),
            number(&echo["threat"]),
        )
    };
    assert_eq!(hb(0).1, 0.0);
    let (fh1, echo1, threat1) = hb(1);
    assert_eq!(threat1, 0.0, "Holy Binding zero threat");
    assert_near(echo1 / fh1, 0.50, 1e-4, "Holy Binding 50% echo");

    // Litany of Light: alternating Flash Heal (10917) and Lesser Heal (2050) refunds on every cast;
    // repeating Flash Heal refunds only the opening cast.
    let litany_gain = |rank: u32, rot: &[Value]| {
        let mut req = healer(60, &format!("-325050030200{rank}"), rot, 1);
        req["fight_length"] = json!(12);
        rage(&fight(&req, &[]), 1317006)
    };
    let seq = [json!({"action": {"strictSequence": {"actions": [
        {"castSpell": {"spellId": {"spellId": 10917}}},
        {"castSpell": {"spellId": {"spellId": 2050}}}
    ]}}})];
    assert_eq!(litany_gain(0, &seq).0, 0.0);
    let (g1, e1) = litany_gain(1, &seq);
    let (g2, e2) = litany_gain(2, &seq);
    let (rep_g, rep_e) = litany_gain(2, &[cast(10917)]);
    assert!(e1 >= 6.0 && e2 == e1 && rep_e == 1.0 && rep_g > 0.0);
    assert_near(g2 / g1, 2.0, 1e-4, "Litany 10% vs 5%");

    // Spirit of Redemption: player never dies so DPS and HPS are identical at ranks 0 and 1.
    let s0 = simulate(healer(60, "-32505003020000", &[cast(10917)], 20).to_string().as_bytes()).unwrap();
    let s1 = simulate(healer(60, "-32505003020001", &[cast(10917)], 20).to_string().as_bytes()).unwrap();
    assert_eq!((s1.dps, s1.hps), (s0.dps, s0.hps));
}

/// Spiritual Guidance (5..25% Spirit -> Healing Power, 1/3/5/6/8% Spirit -> Spell Damage),
/// Spiritual Healing (+3/7/10% healing including Penance), and Prayer of Mending (5 charges at trained rank).
#[test]
fn spiritual_guidance_spiritual_healing_and_prayer_of_mending() {
    let base_s = stats(&healer(60, "-325050030200000", &[], 1));
    let spirit = base_s("Spirit");
    let base_hp = base_s("HealingPower");
    let base_sp = base_s("SpellDamage");
    for (rank, dmg_pct, heal_pct) in [(1, 0.01, 0.05), (2, 0.03, 0.10), (3, 0.05, 0.15), (4, 0.06, 0.20), (5, 0.08, 0.25)] {
        let s = stats(&healer(60, &format!("-32505003020000{rank}"), &[], 1));
        assert_near(s("HealingPower") - base_hp, (spirit * heal_pct).floor(), 1.5, "SG healing");
        assert_near(s("SpellDamage") - base_sp, (spirit * dmg_pct).floor(), 1.5, "SG damage");
    }
    let avg_heal = |rank: u32, sid: u32| {
        let mut req = healer(60, &format!("005305031300001-325050030200005{rank}"), &[once(sid)], 100);
        req["fight_length"] = json!(10);
        let res = fight(&req, &[]);
        let t = heal_target(&res, sid);
        let n = number(&t["hits"]) + number(&t["crits"]) + number(&t["ticks"]) + number(&t["critTicks"]);
        (number(&t["healing"]) + number(&t["overhealing"])) / n
    };
    for sid in [10917, 1316995] {
        let b = avg_heal(0, sid);
        for (rank, pct) in [(1, 0.03), (2, 0.07), (3, 0.10)] {
            assert_near(avg_heal(rank, sid) / b, 1.0 + pct, 0.015, &format!("SH {sid} r{rank}"));
        }
    }
    for (level, expected_id) in [(40, 401859), (60, 1240827)] {
        let mut req = healer(level, "-03505003030121521", &[cast(1240827)], 20);
        req["fight_length"] = json!(30);
        let out = simulate(req.to_string().as_bytes()).unwrap();
        assert!(out.hps.unwrap() > 0.0 && out.casts.iter().any(|c| c.spell_id == expected_id && c.casts > 0));
    }
}

#[test]
fn holy_level_30_and_40_builds_run() {
    let l30 = simulate(healer(30, "-035051030301", &[once(6076), cast(2061)], 20).to_string().as_bytes()).unwrap();
    let l40 = simulate(healer(40, "-03505003030121521", &[cast(401859), once(6078), cast(9474)], 20).to_string().as_bytes()).unwrap();
    assert_eq!((l30.dps, l40.dps), (Some(0.0), Some(0.0)));
    assert!(l30.hps.unwrap() > 0.0 && l40.hps.unwrap() > l30.hps.unwrap());
}
