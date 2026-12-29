//! The step order of a sequence under spell pushback, checked on the real engine for every way up
//! to three events can fall around its casts: hits that push a cast back, and looks of the
//! rotation, which landed swings cause.

use super::{Action, Agent, Fight, PRIORITY_DOT};
use crate::core::time::NS_PER_MILLISECOND;
use serde_json::{json, Value};

/// A level 60 player who runs `steps` once as one `kind` of sequence, with a `change` of target
/// after the first step of a strict one.
fn prepared(
    class: &str,
    spec: &str,
    kind: &str,
    steps: &[u32],
    change: bool,
) -> crate::contracts::prepared_v2::PreparedV2 {
    let mut actions: Vec<Value> = steps
        .iter()
        .map(|id| json!({"castSpell": {"spellId": {"spellId": id}}}))
        .collect();
    if change {
        actions.insert(
            1,
            json!({"changeTarget": {"newTarget": {"type": "Target", "index": 1}}}),
        );
    }
    let mut player = json!({
        "class": class, "race": if class == "ClassDruid" { "RaceNightElf" } else { "RaceTroll" }, "level": 60, "name": "Caster",
        "distanceFromTarget": 20, "equipment": {"items": []},
        "rotation": {"type": "TypeAPL", "priorityList": [{"action": {kind: {"actions": actions}}}]}
    });
    player[spec] = json!({"options": {"classOptions": {}}});
    if class == "ClassRogue" {
        player["race"] = json!("RaceHuman");
        player["distanceFromTarget"] = json!(5);
        player[spec] = json!({"options": {}});
        // Heartseeker, as Garrote needs a dagger.
        let mut items = vec![json!({}); 14];
        items.push(json!({"id": 12783}));
        player["equipment"]["items"] = json!(items);
    }
    let request = json!({
        "raid": {"parties": [{"players": [player]}]},
        "encounter": {"duration": 20, "targets": [{"level": 60}, {"level": 60}]},
        "simOptions": {"iterations": 1, "randomSeed": "1"}
    });
    let bytes = serde_json::to_vec(&request).unwrap();
    crate::levelling::prepare_request(&bytes, "sequence", false, false).unwrap()
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Hit(i64),
    Look(i64),
}
use Event::{Hit, Look};

/// The spells one fight casts, in order, when `events` fall in it.
fn casts<A: Agent>(fight: &mut Fight<A>, events: &[Event]) -> Vec<u32> {
    fight.begin_iteration(0);
    fight.log = Some(Vec::new());
    for &event in events {
        match event {
            Hit(at) => fight.schedule(at, PRIORITY_DOT, Action::Pushback { chance: 10.0 }),
            Look(at) => fight.schedule(at, PRIORITY_DOT, Action::React),
        };
    }
    while fight.step() {}
    let log = fight.log.take().unwrap();
    fight.cleanup();
    log.iter()
        .filter_map(|line| line.split_once("Casting {SpellID: ")?.1.split_once('}'))
        .map(|(id, _)| id.parse().unwrap())
        .collect()
}

/// Every way one or two hits, a hit and a look, three hits, or two hits and a look can fall in the
/// first six seconds. The second of two events falls on a 100 ms grid and a nanosecond around it,
/// which is where a queued spell and the next look sit, and the first on the grid. Of three events
/// the hits fall on a 250 ms grid and the look on a 100 ms one.
fn orders() -> Vec<Vec<Event>> {
    let grid = |step: i64| -> Vec<i64> {
        (1..=6000 / step)
            .map(|at| at * step * NS_PER_MILLISECOND)
            .collect()
    };
    let (fine, coarse) = (grid(100), grid(250));
    let mut all = Vec::new();
    for at in fine.iter().flat_map(|at| [-1, 0, 1, 2].map(|off| at + off)) {
        all.push(vec![Hit(at)]);
        for &hit in &fine {
            all.push(vec![Hit(hit), Hit(at)]);
            all.push(vec![Hit(hit), Look(at)]);
        }
    }
    for (i, &first) in coarse.iter().enumerate() {
        for (j, &second) in coarse.iter().enumerate().skip(i) {
            let third = coarse[j..].iter().map(|&at| Hit(at));
            for event in third.chain(fine.iter().map(|&at| Look(at))) {
                all.push(vec![Hit(first), Hit(second), event]);
            }
        }
    }
    all
}

/// The orders of events after which the casts aren't `steps` in order. A strict sequence starts
/// again when it ends, so only its first round counts.
fn broken<A: Agent>(fight: &mut Fight<A>, kind: &str, steps: &[u32]) -> Vec<String> {
    fight.prepare_run();
    orders()
        .iter()
        .filter_map(|events| {
            let mut cast = casts(fight, events);
            if kind == "strictSequence" {
                cast.truncate(steps.len());
            }
            (cast != steps).then(|| format!("{events:?} cast {cast:?}"))
        })
        .collect()
}

/// Wrath, Moonfire, Starfire, Moonfire, Wrath: two steps can queue behind a pushed cast, with one
/// left to skip.
const DRUID: [u32; 5] = [9912, 9835, 9876, 9835, 9912];
/// Fireball, Scorch, Frostbolt, Scorch, Fireball.
const MAGE: [u32; 5] = [10151, 10207, 10181, 10207, 10151];

fn druid(kind: &str, rule: bool) -> Vec<String> {
    let prepared = prepared(
        "ClassDruid",
        "balanceDruid",
        kind,
        &DRUID,
        kind == "strictSequence",
    );
    let mut fight = crate::classes::druid::agent::DruidAgent::fight(&prepared).unwrap();
    assert!(fight.sequence_steps_count_once_cast);
    fight.sequence_steps_count_once_cast = rule;
    broken(&mut fight, kind, &DRUID)
}

fn mage(kind: &str) -> Vec<String> {
    let prepared = prepared("ClassMage", "mage", kind, &MAGE, kind == "strictSequence");
    let mut fight = crate::classes::mage::agent::MageAgent::fight(&prepared).unwrap();
    broken(&mut fight, kind, &MAGE)
}

fn check(broken: &[String]) {
    assert!(
        broken.is_empty(),
        "{} broken, first: {}",
        broken.len(),
        broken[0]
    );
}

#[test]
fn a_druids_sequence_casts_every_step_in_order() {
    check(&druid("sequence", true));
}

#[test]
fn a_druids_strict_sequence_casts_every_step_in_order() {
    check(&druid("strictSequence", true));
}

#[test]
fn a_mages_sequence_casts_every_step_in_order() {
    check(&mage("sequence"));
}

#[test]
fn a_mages_strict_sequence_casts_every_step_in_order() {
    check(&mage("strictSequence"));
}

/// The Go reference skips and repeats steps, so the check can fail.
#[test]
fn the_reference_loses_steps() {
    assert!(!druid("sequence", false).is_empty());
    assert!(!druid("strictSequence", false).is_empty());
}

/// Vanish needs no global cooldown, so it is cast during Sinister Strike's and counts there.
#[test]
fn a_strict_sequence_counts_a_step_cast_during_the_global_cooldown() {
    // Sinister Strike, Vanish, Garrote.
    const ROGUE: [u32; 3] = [11294, 1856, 11290];
    for change in [true, false] {
        let prepared = prepared("ClassRogue", "rogue", "strictSequence", &ROGUE, change);
        let mut fight = crate::classes::rogue::agent::RogueAgent::fight(&prepared).unwrap();
        fight.prepare_run();
        assert_eq!(
            casts(&mut fight, &[])[..3],
            ROGUE,
            "change of target {change}"
        );
    }
}
