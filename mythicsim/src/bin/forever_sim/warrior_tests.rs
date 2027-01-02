//! Every rank of the Warrior talents `forever-sim` accepts, fought at a levelling level and at 60
//! and held against ForeverDB's per-rank text (<https://foreverdb.net/data/classes.json>, read
//! 28 December 2026). Each build is a legal one, so a test moves one talent and keeps the rest.

use super::*;
use serde_json::json;

/// A level, a two-hander for it with its average damage, and the ranks known there.
struct Case {
    level: u32,
    weapon: u32,
    average: f64,
    health: f64,
    heroic_strike: u32,
    rend: u32,
    overpower: u32,
    charge: (u32, f64),
}

const CASES: [Case; 2] = [
    Case {
        level: 31,
        weapon: 6975,
        average: 128.0,
        health: 1026.0,
        heroic_strike: 1608,
        rend: 6548,
        overpower: 7887,
        charge: (6178, 12.0),
    },
    Case {
        level: 60,
        weapon: 17076,
        average: 258.0,
        health: 3299.0,
        heroic_strike: 11567,
        rend: 11574,
        overpower: 11585,
        charge: (11578, 15.0),
    },
];

const BATTLE: u32 = 2457;
const BERSERKER: u32 = 2458;

pub(super) fn cast(spell: u32) -> Value {
    json!({"action": {"castSpell": {"spellId": {"spellId": spell}}}})
}

pub(super) fn cast_if(spell: u32, condition: Value) -> Value {
    let mut entry = cast(spell);
    entry["action"]["condition"] = condition;
    entry
}

fn request(case: &Case, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "warrior", "level": case.level, "gear": [case.weapon], "fight_length": 60,
        "talents_string": talents, "rotation": rotation, "iterations": iterations
    })
}

/// The engine's own result for a request `forever-sim` accepts, which names what it leaves out:
/// rage, tick sizes and the target's swings. `prepull` is what a request has no field for.
pub(super) fn fight(request: &Value, prepull: &[Value]) -> Value {
    fight_as(request, |proto| {
        if !prepull.is_empty() {
            proto["raid"]["parties"][0]["players"][0]["rotation"]["prepullActions"] =
                json!(prepull);
        }
    })
}

/// The same, with the engine's request changed first where a request has no field.
pub(super) fn prepare_as(
    request: &Value,
    change: impl Fn(&mut Value),
) -> forever_engine::contracts::prepared_v2::PreparedV2 {
    let request: translate::Request = serde_json::from_value(request.clone()).unwrap();
    let (explicit, armor) = (request.known_spells.is_some(), request.armor.is_some());
    let (mut request, auto_attack) = request
        .to_protojson()
        .unwrap_or_else(|error| panic!("{}", error.message));
    change(&mut request);
    let bytes = serde_json::to_vec(&request).unwrap();
    forever_engine::levelling::prepare_with_sheet(&bytes, "forever-sim", auto_attack, explicit, false, armor).unwrap()
}

pub(super) fn fight_as(request: &Value, change: impl Fn(&mut Value)) -> Value {
    let prepared = prepare_as(request, change);
    match simulate_prepared_gated(&prepared).unwrap() {
        Gated::Simulated(report) => report.result,
        Gated::Refused(refusals) => panic!("{refusals:?}"),
    }
}

pub(super) fn player(result: &Value) -> &Value {
    &result["raidMetrics"]["parties"][0]["players"][0]
}

/// What a spell did to the first target.
pub(super) fn action(result: &Value, spell: u32) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["id"]["spellId"] == spell)
        .map_or(&Value::Null, |action| &action["targets"][0])
}

/// Rage (or health) a spell gave or took over all fights, and how many times.
pub(super) fn rage(result: &Value, spell: u32) -> (f64, f64) {
    player(result)["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["id"]["spellId"] == spell)
        .map_or((0.0, 0.0), |resource| {
            (number(&resource["gain"]), number(&resource["events"]))
        })
}

pub(super) fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

pub(super) fn assert_near(actual: f64, expected: f64, within: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual}, expected {expected}"
    );
}

/// "Reduces the cost of your Heroic Strike ability by 1/2/3 Rage", from 15.
#[test]
fn improved_heroic_strike_costs_less_rage() {
    for case in &CASES {
        for (rank, cost) in [15.0, 14.0, 13.0, 12.0].into_iter().enumerate() {
            let rotation = [cast(BATTLE), cast(case.heroic_strike)];
            let result = fight(&request(case, &rank.to_string(), &rotation, 100), &[]);
            let (spent, casts) = rage(&result, case.heroic_strike);
            assert!(casts > 0.0);
            assert_near(
                -spent / casts,
                cost,
                1e-9,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases your Parry chance by 1/2/3/4/5%", so the target's swing is parried that much more.
#[test]
fn deflection_parries_more_of_the_targets_swings() {
    for case in &CASES {
        let parried = |rank: usize| {
            let mut request = request(case, &format!("0{rank}"), &[cast(BATTLE)], 1000);
            request["target_swing"] = json!({"min_damage": 10, "max_damage": 20, "speed": 1});
            let result = fight(&request, &[]);
            let swings = taken(&result);
            100.0 * number(&swings["parries"]) / number(&swings["casts"])
        };
        let untalented = parried(0);
        for rank in 1..=5 {
            // 60,000 swings a rank: half a percent is over three standard errors of the difference.
            assert_near(
                parried(rank) - untalented,
                rank as f64,
                0.5,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases the Bleed damage done by your Rend ability by 12/23/35%".
#[test]
fn improved_rend_makes_each_tick_larger() {
    for case in &CASES {
        let not_bleeding = json!({"not": {"val": {"dotIsActive": {
            "spellId": {"spellId": case.rend}
        }}}});
        let tick = |rank: usize| {
            let rotation = [cast(BATTLE), cast_if(case.rend, not_bleeding.clone())];
            let result = fight(&request(case, &format!("00{rank}"), &rotation, 100), &[]);
            let rend = action(&result, case.rend);
            assert!(number(&rend["casts"]) > 0.0 && number(&rend["ticks"]) > 0.0);
            // No attack power moves in this fight, so every tick that does not crit is alike.
            assert_eq!(rend["tickRange"]["min"], rend["tickRange"]["max"]);
            number(&rend["tickRange"]["min"])
        };
        let untalented = tick(0);
        for (rank, more) in [1.0, 1.12, 1.23, 1.35].into_iter().enumerate() {
            assert_near(
                tick(rank) / untalented,
                more,
                1e-9,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases the Rage generated by your Charge ability by 3/6". The engine casts Charge only
/// before the pull, which a `forever-sim` request can not ask for, so the test adds it.
#[test]
fn improved_charge_gives_more_rage_before_the_pull() {
    let at = |seconds: &str, mut entry: Value| {
        entry["doAtValue"] = json!({"const": {"val": seconds}});
        entry
    };
    for case in &CASES {
        let (charge, base) = case.charge;
        let prepull = [
            at(
                "-6s",
                json!({"action": {"move": {"rangeFromTarget": {"const": {"val": "25"}}}}}),
            ),
            at("-3s", cast(BATTLE)),
            at("-1s", cast(charge)),
        ];
        for (rank, more) in [0.0, 3.0, 6.0].into_iter().enumerate() {
            let result = fight(
                &request(case, &format!("050{rank}"), &[cast(BATTLE)], 10),
                &prepull,
            );
            assert_eq!(
                rage(&result, charge),
                (10.0 * (base + more), 10.0),
                "L{} rank {rank}",
                case.level
            );
        }
    }
}

/// "Tactical Mastery lets you retain up to an additional 5/10/15 Rage when you change stances",
/// over the 10 the trained Tactical Mastery (1310185) keeps.
#[test]
fn improved_tactical_mastery_keeps_more_rage_through_a_stance_change() {
    for case in &CASES {
        for (rank, kept) in [10.0, 15.0, 20.0, 25.0].into_iter().enumerate() {
            // A minute and a half without a spender fills the bar, so the change starts from 100.
            let late = json!({"cmp": {
                "op": "OpGt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "90s"}}
            }});
            let mut request = request(
                case,
                &format!("0500{rank}"),
                &[cast_if(BERSERKER, late)],
                20,
            );
            request["fight_length"] = json!(100);
            let result = fight(&request, &[]);
            assert_eq!(
                rage(&result, BERSERKER),
                (-20.0 * (100.0 - kept), 20.0),
                "L{} rank {rank}",
                case.level
            );
        }
    }
}

/// "Increases the critical strike chance of your Overpower ability by 25/50%".
#[test]
fn improved_overpower_crits_more_often() {
    for case in &CASES {
        let crit = |rank: usize| {
            let rotation = [cast(BATTLE), cast(case.overpower)];
            let result = fight(
                &request(case, &format!("05000{rank}"), &rotation, 4000),
                &[],
            );
            let overpower = action(&result, case.overpower);
            let landed = number(&overpower["crits"]) + number(&overpower["hits"]);
            assert!(landed > 2000.0, "{landed}");
            100.0 * number(&overpower["crits"]) / landed
        };
        let untalented = crit(0);
        for (rank, more) in [(1, 25.0), (2, 50.0)] {
            // Over 2,000 landed a rank: four points is over three standard errors.
            assert_near(
                crit(rank) - untalented,
                more,
                4.0,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Generates 1 Rage every 3 sec while in combat". Out of combat there is no fight to simulate.
#[test]
fn anger_management_gives_one_rage_every_three_seconds() {
    for case in &CASES {
        for (rank, total) in [(0, (0.0, 0.0)), (1, (200.0, 200.0))] {
            // Ten fights of 60 seconds.
            let talents = format!("050230{rank}");
            let result = fight(&request(case, &talents, &[cast(BATTLE)], 10), &[]);
            assert_eq!(rage(&result, 12296), total, "L{} rank {rank}", case.level);
        }
    }
}

/// "Your critical strikes cause your opponent to Bleed, dealing 20/40/60% of your melee weapon's
/// average damage over 12 sec", in four ticks.
#[test]
fn deep_wounds_bleeds_for_a_share_of_the_weapon() {
    const BLEED: u32 = 412609;
    for case in &CASES {
        for (rank, share) in [0.0, 0.2, 0.4, 0.6].into_iter().enumerate() {
            let talents = format!("0532000{rank}");
            let result = fight(&request(case, &talents, &[cast(BATTLE)], 200), &[]);
            let bleed = action(&result, BLEED);
            if rank == 0 {
                assert!(number(&bleed["casts"]) == 0.0);
                continue;
            }
            // The smallest tick is a lone crit's; one that lands on a running bleed adds to it.
            assert_near(
                number(&bleed["tickRange"]["min"]),
                share * case.average / 4.0,
                1e-9,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// All eight talents at full rank, 22 points, are a legal build from level 31.
#[test]
fn accepts_the_early_arms_talents() {
    for case in &CASES {
        let rotation = [
            cast(BATTLE),
            cast(case.overpower),
            cast(case.rend),
            cast(case.heroic_strike),
        ];
        let input = request(case, "35323213", &rotation, 20).to_string();
        let result = simulate(input.as_bytes()).unwrap();
        for spell in [case.overpower, case.rend, case.heroic_strike] {
            assert!(result
                .casts
                .iter()
                .any(|cast| cast.spell_id == spell && cast.casts > 0));
        }
    }
}

/// A pair of Main Gauches (1.6 speed), a plain dagger both levels can wield, for many swings in
/// each hand.
const DAGGERS: [u32; 2] = [2526, 2526];
const HOWL: u32 = 12323;

pub(super) fn swinging(mut request: Value, damage: f64, speed: u32) -> Value {
    request["target_swing"] =
        json!({"min_damage": damage, "max_damage": damage + 1.0, "speed": speed});
    request
}

/// The player's own swings with one hand, 1 for the main hand and 2 for the off hand.
pub(super) fn swings(result: &Value, hand: u32) -> &Value {
    player(result)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| {
            action["id"]["otherId"] == "OtherActionAttack" && action["id"]["tag"] == hand
        })
        .map(|action| &action["targets"][0])
        .unwrap()
}

/// How the target's swings at the player went.
pub(super) fn taken(result: &Value) -> &Value {
    result["encounterMetrics"]["targets"][0]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|action| action["targets"].as_array().unwrap())
        .find(|target| target["casts"].is_number())
        .unwrap()
}

/// How often one of the player's auras went up, over all fights.
pub(super) fn procs(result: &Value, aura: u32, fights: f64) -> f64 {
    player(result)["auras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|metrics| metrics["id"]["spellId"] == aura)
        .map_or(0.0, |metrics| {
            (number(&metrics["procsAvg"]) * fights).round()
        })
}

pub(super) fn landed(target: &Value) -> f64 {
    ["hits", "crits", "glances", "blocks"]
        .iter()
        .map(|outcome| number(&target[outcome]))
        .sum()
}

/// A warrior has Battle Shout only when the party supplies it, or when the rotation casts it and
/// pays 10 Rage, at the rank the character knows. The party's improved shout (three pieces of
/// Battlegear of Wrath) adds 30 attack power to that rank. A `forever-sim` request has no party,
/// so the test adds it (CCP-1557).
#[test]
fn battle_shout_is_only_there_when_asked_for_or_cast() {
    const EXTERNAL: i64 = -1;
    let books = [(&CASES[0], None, 6192), (&CASES[1], None, 11551)];
    let low_rank = (&CASES[1], Some([BATTLE, 11550]), 11550);
    for (case, book, shout) in books.into_iter().chain([low_rank]) {
        let run = |rotation: &[Value], party: Option<&str>| {
            let mut request = request(case, "", rotation, 100);
            if let Some(book) = book {
                request["known_spells"] = json!(book);
            }
            fight_as(&request, |proto| {
                if let Some(party) = party {
                    proto["raid"]["parties"][0]["buffs"] = json!({"battleShout": party});
                }
            })
        };
        let uptime = |result: &Value, tag: i64| {
            let auras = player(result)["auras"].as_array().unwrap();
            let shouts = [6192, 11549, 11550, 11551, 25289];
            auras
                .iter()
                .filter(|aura| shouts.iter().any(|shout| aura["id"]["spellId"] == *shout))
                .filter(|aura| aura["id"]["tag"].as_i64().unwrap_or(0) == tag)
                .map(|aura| number(&aura["uptimeSecondsAvg"]))
                .sum::<f64>()
        };
        let dps = |result: &Value| number(&player(result)["dps"]["avg"]);

        let none = run(&[cast(BATTLE)], None);
        assert_eq!((uptime(&none, 0), uptime(&none, EXTERNAL)), (0.0, 0.0));

        let own = run(&[cast(BATTLE), cast(shout)], None);
        assert!(uptime(&own, 0) > 50.0 && uptime(&own, EXTERNAL) == 0.0);
        assert!(procs(&own, shout, 100.0) == 100.0, "rank {shout}");
        assert_eq!(rage(&own, shout), (-1000.0, 100.0));
        assert!(dps(&own) > dps(&none));

        let plain = run(&[cast(BATTLE)], Some("TristateEffectRegular"));
        assert_near(uptime(&plain, EXTERNAL), 60.0, 1e-6, "the party's shout");
        let improved = run(&[cast(BATTLE)], Some("TristateEffectImproved"));
        assert!(dps(&improved) > dps(&plain) && dps(&plain) > dps(&none));
        for party in [&plain, &improved] {
            let auras = player(party)["auras"].as_array().unwrap();
            let external = |aura: &&Value| aura["id"]["tag"] == EXTERNAL;
            let up = |aura: &&Value| number(&aura["uptimeSecondsAvg"]) > 0.0;
            let ids: Vec<_> = auras.iter().filter(external).filter(up).collect();
            assert_eq!(ids.len(), 1);
            assert_eq!(ids[0]["id"]["spellId"], shout, "the party's rank");
        }
    }
}

/// "Reduces the Rage cost of your Shouts and Howls by 5/10/15/20/25%", from 10 for both. The
/// larger area is not in the engine: every shout already reaches every target. Demoralizing Shout
/// stands for the shouts.
#[test]
fn booming_voice_cuts_the_cost_of_shouts_and_howls() {
    for (case, shout) in CASES.iter().zip([6190, 11556]) {
        for (rank, cost) in [10.0, 9.5, 9.0, 8.5, 8.0, 7.5].into_iter().enumerate() {
            for spell in [shout, HOWL] {
                let talents = format!("-{rank}55001");
                let result = fight(
                    &request(case, &talents, &[cast(BATTLE), cast(spell)], 100),
                    &[],
                );
                let (spent, casts) = rage(&result, spell);
                assert!(casts > 0.0);
                assert_near(
                    -spent / casts,
                    cost,
                    1e-9,
                    &format!("L{} {spell} rank {rank}", case.level),
                );
            }
        }
    }
}

/// "Improves your chance to get a critical strike with melee attacks by 1/2/3/4/5%".
#[test]
fn cruelty_crits_more_often() {
    for case in &CASES {
        let crit = |rank: usize| {
            let mut request = request(case, &format!("-0{rank}"), &[cast(BATTLE)], 1000);
            request["gear"] = json!(DAGGERS);
            let result = fight(&request, &[]);
            let (main, off) = (swings(&result, 1), swings(&result, 2));
            100.0 * (number(&main["crits"]) + number(&off["crits"]))
                / (number(&main["casts"]) + number(&off["casts"]))
        };
        let untalented = crit(0);
        for rank in 1..=5 {
            // 70,000 swings a rank: half a percent is over three standard errors.
            assert_near(
                crit(rank) - untalented,
                rank as f64,
                0.5,
                &format!("L{} rank {rank}", case.level),
            );
        }
    }
}

/// "Increases the time before your Rage begins to decay after leaving combat by 2/4/6/8/10 sec".
/// A request is one fight that starts at no Rage and ends with the fight, so nothing decays and
/// no rank may change it. The gap is a chain of pulls, which the engine has no way to run.
#[test]
fn lingering_rage_changes_nothing_inside_one_fight() {
    for case in &CASES {
        let rotation = [cast(BATTLE), cast(case.heroic_strike)];
        let run = |rank: usize| fight(&request(case, &format!("-05{rank}"), &rotation, 100), &[]);
        let untalented = run(0);
        for rank in 1..=5 {
            assert_eq!(run(rank), untalented, "L{} rank {rank}", case.level);
        }
    }
}

/// "Gives you a 12/24/36/48/60% chance to generate 1 additional Rage when you deal melee damage
/// with a weapon": swings, and Heroic Strike in place of one.
#[test]
fn unbridled_wrath_gives_a_rage_for_a_share_of_the_hits() {
    for case in &CASES {
        for (rank, chance) in [0.0, 12.0, 24.0, 36.0, 48.0, 60.0].into_iter().enumerate() {
            let what = format!("L{} rank {rank}", case.level);
            let rotation = [cast(BATTLE), cast(case.heroic_strike)];
            let mut request = request(case, &format!("-050{rank}"), &rotation, 1500);
            let result = fight(&request, &[]);
            let strikes = landed(action(&result, case.heroic_strike));
            let hits = strikes + landed(swings(&result, 1));
            assert!(strikes > 0.25 * hits, "{strikes} of {hits}");
            let (gain, procs) = rage(&result, 12964);
            assert_eq!(gain, procs);
            // 20,000 hits a rank: 1.2 percent is over three standard errors.
            assert_near(100.0 * procs / hits, chance, 1.2, &what);

            // Both hands of a pair. A light hit that is blocked can deal no damage, which gives
            // nothing, so the hits it is a share of lie between the unblocked and all of them.
            request["gear"] = json!(DAGGERS);
            request["rotation"] = json!([cast(BATTLE)]);
            let result = fight(&request, &[]);
            let hands = [swings(&result, 1), swings(&result, 2)];
            let hits: f64 = hands.iter().map(|hand| landed(hand)).sum();
            let blocks: f64 = hands.iter().map(|hand| number(&hand["blocks"])).sum();
            let (_, procs) = rage(&result, 12964);
            assert!(100.0 * procs / hits <= chance + 1.0, "{what}");
            assert!(100.0 * procs / (hits - blocks) >= chance - 1.0, "{what}");
        }
    }
}

/// "Increases your chance to hit with off-hand attacks by 4/7/10%", and only with those.
#[test]
fn furious_precision_misses_less_with_the_off_hand() {
    for case in &CASES {
        let missed = |rank: usize| {
            let mut request = request(case, &format!("-0550{rank}"), &[cast(BATTLE)], 1000);
            request["gear"] = json!(DAGGERS);
            let result = fight(&request, &[]);
            [1, 2].map(|hand| {
                let swings = swings(&result, hand);
                100.0 * number(&swings["misses"]) / number(&swings["casts"])
            })
        };
        let [main, off] = missed(0);
        for (rank, more) in [(1, 4.0), (2, 7.0), (3, 10.0)] {
            // 35,000 swings a hand and rank: one percent is three standard errors.
            let [with_main, with_off] = missed(rank);
            let what = format!("L{} rank {rank}", case.level);
            assert_near(off - with_off, more, 1.0, &what);
            assert_near(main - with_main, 0.0, 1.0, &what);
        }
    }
}

/// "Causes all enemies within 10 yds to be Dazed": 10 Rage and a global cooldown, landing on
/// every target. The daze slows movement only, and nothing in the engine reads it.
#[test]
fn piercing_howl_lands_on_every_target_for_its_rage() {
    for case in &CASES {
        for rank in [0, 1] {
            let rotation = [cast(BATTLE), cast(HOWL)];
            let mut request = request(case, &format!("-05500{rank}"), &rotation, 100);
            request["targets"] = json!(3);
            let result = fight(&request, &[]);
            let (spent, casts) = rage(&result, HOWL);
            assert_eq!(casts > 0.0, rank == 1, "L{} rank {rank}", case.level);
            assert_eq!(spent, -10.0 * casts);
            if rank == 1 {
                let howl = player(&result)["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|action| action["id"]["spellId"] == HOWL)
                    .unwrap();
                for target in 0..3 {
                    let target = &howl["targets"][target];
                    assert_eq!(number(&target["hits"]), casts);
                    assert_eq!(number(&target["damage"]), 0.0);
                }
            }
        }
    }
    // Extra talent points reach the talent before the level the spell is listed at.
    let early = json!({
        "class": "warrior", "level": 15, "talent_head_start": 5, "talents_string": "-550001",
        "rotation": [cast(BATTLE), cast(HOWL)], "iterations": 20
    });
    assert!(rage(&fight(&early, &[]), HOWL).1 > 0.0);
}

/// "Regenerates 1/2/3% of your total Health over 6 sec after being the victim of a critical
/// strike or suffering more than 20% of your maximum Health from a single attack".
#[test]
fn blood_craze_heals_after_a_crit_or_a_heavy_hit() {
    const HEAL: u32 = 16488;
    const FIGHTS: u32 = 400;
    for case in &CASES {
        // Swings ten seconds apart, so each heal ends before the next can start.
        let run = |rank: usize, damage: f64| {
            let talents = format!("-055000{rank}");
            let request = request(case, &talents, &[cast(BATTLE)], FIGHTS);
            fight(&swinging(request, damage, 10), &[])
        };
        // The heal is what states the health: it is the same share of it at every rank.
        let tick = |result: &Value| {
            let heal = player(result)["resources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|resource| resource["id"]["spellId"] == HEAL)
                .unwrap();
            number(&heal["gain"]) / number(&heal["events"])
        };
        let health = case.health;
        assert_eq!(procs(&run(0, health), HEAL, FIGHTS.into()), 0.0);
        for (rank, share) in [(1, 0.01), (2, 0.02), (3, 0.03)] {
            let what = format!("L{} rank {rank}", case.level);
            for (part, heavy) in [(0.05, false), (0.5, true)] {
                let result = run(rank, part * health);
                let swing = taken(&result);
                let (hits, crits) = (number(&swing["hits"]), number(&swing["crits"]));
                assert!(hits > 500.0 && crits > 20.0, "{hits} {crits}");
                // Three ticks, two seconds apart.
                assert_near(tick(&result), share * health / 3.0, 1e-6, &what);
                let expected = if heavy { hits + crits } else { crits };
                assert_near(procs(&result, HEAL, FIGHTS.into()), expected, 2.0, &what);
            }
        }
    }
}

/// "Gives you a 30% chance to deal 2/4/6/8/10% increased Physical damage after being the victim
/// of any damaging attack, and a 100% chance to deal 5/10/15/20/25% increased Physical damage
/// after being the victim of a Critical Strike. Lasts 12 sec."
#[test]
fn enrage_raises_damage_after_a_hit_and_more_after_a_crit() {
    const BUFF: u32 = 12880;
    const FIGHTS: u32 = 200;
    for case in &CASES {
        let not_bleeding = json!({"not": {"val": {"dotIsActive": {
            "spellId": {"spellId": case.rend}
        }}}});
        let run = |rank: usize, iterations: u32, seed: u32, length: u32, speed: u32| {
            let rotation = [cast(BATTLE), cast_if(case.rend, not_bleeding.clone())];
            let mut request = request(case, &format!("-0550000{rank}"), &rotation, iterations);
            request["seed"] = json!(seed);
            request["fight_length"] = json!(length);
            fight(&swinging(request, 10.0, speed), &[])
        };
        // Rend's ticks differ only by the damage done modifier, so the sizes seen over many
        // single fights are the untouched tick and one for each strength of Enrage.
        let ticks = |rank: usize| {
            let mut sizes: Vec<f64> = (1..=60)
                .flat_map(|seed| {
                    let result = fight_ticks(&run(rank, 1, seed, 60, 8), case.rend);
                    result.into_iter().flatten()
                })
                .collect();
            sizes.sort_by(f64::total_cmp);
            sizes.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            sizes
        };
        let untalented = ticks(0);
        assert_eq!(untalented.len(), 1);
        for rank in 1..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let sizes = ticks(rank);
            assert_eq!(sizes.len(), 3, "{what}: {sizes:?}");
            let bonus = [0.0, 0.02 * rank as f64, 0.05 * rank as f64];
            for (size, bonus) in sizes.iter().zip(bonus) {
                assert_near(size / untalented[0], 1.0 + bonus, 1e-9, &what);
            }
            // Swings 20 seconds apart, so each Enrage ends before the next can start, and in
            // fights long enough that few are cut short by the end.
            let result = run(rank, FIGHTS, 1, 600, 20);
            let swing = taken(&result);
            let (hits, crits) = (number(&swing["hits"]), number(&swing["crits"]));
            let after_hits = procs(&result, BUFF, FIGHTS.into()) - crits;
            assert!(hits > 4000.0 && crits > 200.0, "{hits} {crits}");
            // Three percent is over four standard errors of 4,000 hits.
            assert_near(100.0 * after_hits / hits, 30.0, 3.0, &what);
            let up = player(&result)["auras"]
                .as_array()
                .unwrap()
                .iter()
                .find(|metrics| metrics["id"]["spellId"] == BUFF)
                .unwrap();
            assert_near(
                number(&up["uptimeSecondsAvg"]) / number(&up["procsAvg"]),
                12.0,
                0.3,
                &what,
            );
        }
    }
}

/// The smallest and largest tick of a bleed that did not crit, if it ticked.
fn fight_ticks(result: &Value, bleed: u32) -> [Option<f64>; 2] {
    let range = &action(result, bleed)["tickRange"];
    ["min", "max"].map(|end| range[end].as_f64())
}

/// These talents and the early Arms ones make legal builds at level 31 and 60. Protection's
/// talents, which this list does not check yet, are still refused by name.
#[test]
fn accepts_the_early_fury_talents() {
    for (case, talents) in CASES.iter().zip(["35-55000103", "05323213-55553135"]) {
        let rotation = [
            cast(BATTLE),
            cast(case.overpower),
            cast(case.rend),
            cast(HOWL),
            cast(case.heroic_strike),
        ];
        let input = swinging(request(case, talents, &rotation, 20), 10.0, 2).to_string();
        let result = simulate(input.as_bytes()).unwrap();
        for spell in [case.overpower, case.rend, HOWL, case.heroic_strike] {
            assert!(result
                .casts
                .iter()
                .any(|cast| cast.spell_id == spell && cast.casts > 0));
        }
    }
}

/// A level the late Arms talents can be taken at, with the rank of each ability known there.
/// The numbers are what Overpower and Mortal Strike add to the weapon.
struct Late {
    level: i64,
    overpower: (u32, f64),
    mortal_strike: (u32, f64),
    rend: u32,
    slam: u32,
    hamstring: u32,
}

const LATE: [Late; 2] = [
    Late {
        level: 40,
        overpower: (7887, 15.0),
        mortal_strike: (12294, 85.0),
        rend: 11572,
        slam: 8820,
        hamstring: 7372,
    },
    Late {
        level: 60,
        overpower: (11585, 35.0),
        mortal_strike: (21553, 160.0),
        rend: 11574,
        slam: 11605,
        hamstring: 7373,
    },
];

const SPEARING_STRIKE: u32 = 1310222;
const SWEEPING_STRIKES: u32 = 12723;
/// Plain weapons, by the top end less the bottom end of their damage.
const AXE: (u32, f64) = (1640, 139.0 - 92.0);
const POLEARM: (u32, f64) = (1522, 95.0 - 63.0);
const MACE: (u32, f64) = (1523, 107.0 - 71.0);
const STAFF: (u32, f64) = (866, 90.0 - 60.0);
const SWORD: (u32, f64) = (1625, 109.0 - 72.0);

fn late(level: i64, weapon: u32, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    json!({
        "class": "warrior", "level": level, "gear": [weapon], "fight_length": 60,
        "talents_string": talents, "rotation": rotation, "iterations": iterations
    })
}

fn rend_when_down(rend: u32) -> Value {
    let bleeding = json!({"dotIsActive": {"spellId": {"spellId": rend}}});
    cast_if(rend, json!({"not": {"val": bleeding}}))
}

/// The smallest and largest hit that was not a crit.
fn hits(target: &Value) -> (f64, f64) {
    let range = &target["hitRange"];
    (number(&range["min"]), number(&range["max"]))
}

fn spread(target: &Value) -> f64 {
    let (min, max) = hits(target);
    max - min
}

/// "Generates 15 Rage and deals 75% weapon damage. Deals an additional 75% weapon damage against
/// Giants, Dragonkin", and needs Battle Stance. Mounted targets and absorbs have no input at all.
#[test]
fn spearing_strike_hits_for_its_share_and_gives_rage() {
    for case in &LATE {
        let run = |talents: &str, stance: u32, creature: Option<&str>| {
            let rotation = [cast(stance), cast(SPEARING_STRIKE), cast(case.overpower.0)];
            let request = late(case.level, AXE.0, talents, &rotation, 2000);
            fight_as(&request, |proto| {
                if let Some(creature) = creature {
                    proto["encounter"]["targets"][0]["mobType"] = json!(creature);
                }
            })
        };
        let casts = |result: &Value| number(&action(result, SPEARING_STRIKE)["casts"]);
        assert_eq!(casts(&run("053202030", BATTLE, None)), 0.0);
        assert_eq!(casts(&run("053202031", BERSERKER, None)), 0.0);
        for (creature, share) in [
            (None, 0.75),
            (Some("MobTypeGiant"), 1.5),
            (Some("MobTypeDragonkin"), 1.5),
        ] {
            let what = format!("L{} {creature:?}", case.level);
            let result = run("053202031", BATTLE, creature);
            let (gained, events) = rage(&result, SPEARING_STRIKE);
            assert_eq!((gained, events), (15.0 * casts(&result), casts(&result)));
            // Overpower is the whole weapon and its own number, after the same armor.
            let overpower = action(&result, case.overpower.0);
            let armor = spread(overpower) / AXE.1;
            let weapon = hits(overpower).1 - case.overpower.1 * armor;
            let strike = action(&result, SPEARING_STRIKE);
            assert_near(spread(strike) / spread(overpower), share, 0.01, &what);
            assert_near(hits(strike).1 / weapon, share, 0.01, &what);
        }
    }
}

/// "Increases the damage you deal with two-handed melee weapons by 2/4/6%."
#[test]
fn two_handed_weapon_specialization_raises_two_handed_damage_only() {
    for case in &LATE {
        for (weapon, bonus) in [(AXE.0, 0.02), (DAGGERS[0], 0.0)] {
            let run = |rank: usize| {
                let rotation = [cast(BATTLE), cast(case.overpower.0)];
                let talents = format!("053202030{rank}");
                fight(&late(case.level, weapon, &talents, &rotation, 200), &[])
            };
            let untalented = run(0);
            for rank in 0..=3 {
                let what = format!("L{} {weapon} rank {rank}", case.level);
                let result = run(rank);
                for (hit, base) in [
                    (swings(&result, 1), swings(&untalented, 1)),
                    (
                        action(&result, case.overpower.0),
                        action(&untalented, case.overpower.0),
                    ),
                ] {
                    let expected = 1.0 + bonus * rank as f64;
                    assert_near(hits(hit).1 / hits(base).1, expected, 1e-9, &what);
                }
            }
        }
    }
}

/// "Increases the critical strike damage bonus of your abilities by 10/20%", from a bonus of 100%.
#[test]
fn impale_raises_the_crit_bonus_of_abilities_only() {
    for case in &LATE {
        let run = |rank: usize| {
            let rotation = [cast(BATTLE), cast(case.overpower.0)];
            let talents = format!("0532020300{rank}");
            fight(&late(case.level, AXE.0, &talents, &rotation, 1000), &[])
        };
        let largest = |target: &Value| number(&target["critRange"]["max"]);
        let untalented = run(0);
        let base = action(&untalented, case.overpower.0);
        assert_near(largest(base) / hits(base).1, 2.0, 0.01, "rank 0");
        for (rank, bonus) in [(0, 2.0), (1, 2.1), (2, 2.2)] {
            let what = format!("L{} rank {rank}", case.level);
            let result = run(rank);
            let crit = largest(action(&result, case.overpower.0));
            assert_near(crit / largest(base), bonus / 2.0, 1e-9, &what);
            let swing = largest(swings(&result, 1));
            assert_near(swing / largest(swings(&untalented, 1)), 1.0, 1e-9, &what);
        }
    }
}

/// "Grants your Main Hand melee attacks against enemies afflicted by your Rend a 10/20% chance to
/// allow an activation of Overpower."
#[test]
fn bloodthrill_opens_overpower_on_a_bleeding_target() {
    const WINDOW: u32 = 1282733;
    const FIGHTS: u32 = 2000;
    for case in &LATE {
        let rend = rend_when_down(case.rend);
        let run = |rank: usize, rotation: &[Value]| {
            let talents = format!("35323203000{rank}");
            let request = late(case.level, AXE.0, &talents, rotation, FIGHTS);
            fight(&request, &[])
        };
        let windows = |result: &Value| procs(result, WINDOW, FIGHTS.into());
        let bleeding = [cast(BATTLE), rend.clone()];
        let plain = [cast(BATTLE)];
        // A dodge opens the same window, so rank 0 is what the talent adds to.
        let dodges = windows(&run(0, &bleeding));
        assert_eq!(windows(&run(2, &plain)), windows(&run(0, &plain)));
        let overpowers = |rank: usize| {
            let rotation = [cast(BATTLE), rend.clone(), cast(case.overpower.0)];
            number(&action(&run(rank, &rotation), case.overpower.0)["casts"])
        };
        let mut before = overpowers(0);
        for (rank, chance) in [(1, 10.0), (2, 20.0)] {
            let result = run(rank, &bleeding);
            let up = &result["encounterMetrics"]["targets"][0]["auras"]
                .as_array()
                .unwrap()
                .iter()
                .find(|aura| aura["id"]["spellId"] == case.rend)
                .unwrap()["uptimeSecondsAvg"];
            let against_rend = landed(swings(&result, 1)) * number(up) / 60.0;
            assert!(against_rend > 25_000.0);
            // One percent is over four standard errors of 25,000 swings.
            assert_near(
                100.0 * (windows(&result) - dodges) / against_rend,
                chance,
                1.0,
                &format!("L{} rank {rank}", case.level),
            );
            let casts = overpowers(rank);
            assert!(casts > 1.2 * before, "{casts} {before}");
            before = casts;
        }
    }
}

/// "Your next 5 melee attacks strike an additional nearby opponent."
#[test]
fn sweeping_strikes_copies_five_attacks_onto_a_second_target() {
    for case in &LATE {
        let run = |rank: usize, targets: u32, seed: u32| {
            let rotation = [cast(BATTLE), cast(SWEEPING_STRIKES)];
            let talents = format!("353232030000{rank}");
            let mut request = late(case.level, DAGGERS[0], &talents, &rotation, 1);
            request["targets"] = json!(targets);
            request["seed"] = json!(seed);
            // Long enough for one use and all five attacks, too short for a second.
            request["fight_length"] = json!(30);
            let result = fight(&request, &[]);
            let copies: f64 = player(&result)["actions"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|action| action["id"]["spellId"] == SWEEPING_STRIKES)
                .flat_map(|action| &action["targets"].as_array().unwrap()[1..])
                .map(landed)
                .sum();
            (rage(&result, SWEEPING_STRIKES), copies)
        };
        let mut most: f64 = 0.0;
        for seed in 1..=20 {
            assert_eq!(run(0, 2, seed), ((0.0, 0.0), 0.0));
            assert_eq!(run(1, 1, seed), ((-30.0, 1.0), 0.0));
            let (cost, copies) = run(1, 2, seed);
            assert_eq!(cost, (-30.0, 1.0));
            // Misses and dodges can leave a charge unspent when the buff runs out.
            assert!((1.0..=5.0).contains(&copies), "{copies}");
            most = most.max(copies);
        }
        assert_eq!(most, 5.0);
    }
}

/// "Axe/Polearm: Increases your critical strike chance by 1% [a rank]. Mace/Staff: Your attacks
/// ignore 3% of your target's armor. Sword: Your successful melee attacks have a 1% chance to
/// trigger an extra attack on the target."
#[test]
fn weaponmaster_follows_the_weapon() {
    const EXTRA: u32 = 1290261;
    for case in &LATE {
        let run = |weapon: u32, rank: usize| {
            let talents = format!("3532320300000{rank}");
            fight(
                &late(case.level, weapon, &talents, &[cast(BATTLE)], 800),
                &[],
            )
        };
        for (weapon, crit, ignored, extra) in [
            (AXE, 1.0, 0.0, 0.0),
            (POLEARM, 1.0, 0.0, 0.0),
            (MACE, 0.0, 0.03, 0.0),
            (STAFF, 0.0, 0.03, 0.0),
            (SWORD, 0.0, 0.0, 1.0),
            ((DAGGERS[0], 0.0), 0.0, 0.0, 0.0),
        ] {
            let untalented = run(weapon.0, 0);
            let base = swings(&untalented, 1);
            let chance = |swing: &Value| 100.0 * number(&swing["crits"]) / number(&swing["casts"]);
            for rank in 1..=5 {
                let what = format!("L{} {} rank {rank}", case.level, weapon.0);
                let points = rank as f64;
                let result = run(weapon.0, rank);
                let swing = swings(&result, 1);
                assert_near(chance(swing) - chance(base), crit * points, 0.5, &what);
                // Armor lets 1 / (1 + armor / constant) of a hit through.
                let through = spread(base) / weapon.1;
                let expected = if ignored > 0.0 {
                    1.0 / (through + (1.0 - through) * (1.0 - ignored * points))
                } else {
                    1.0
                };
                assert_near(hits(swing).1 / hits(base).1, expected, 1e-3, &what);
                let extras = player(&result)["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|action| action["id"]["tag"] == EXTRA)
                    .map_or(0.0, |action| number(&action["targets"][0]["casts"]));
                assert_near(100.0 * extras / landed(swing), extra * points, 0.6, &what);
            }
        }
    }
}

/// "Reduces the cooldown of your Slam ability by 2.5/5 sec, the cast time and global cooldown by
/// 0.25/0.5 sec, and Slam no longer interrupts or delays your melee swing", from 15 and 1.5.
#[test]
fn improved_slam_is_faster_and_leaves_the_swing_alone() {
    const FIGHTS: u32 = 100;
    for case in &LATE {
        // The staff swings every 2.4 seconds, so five swings later a swing falls due on the very
        // instant a one second Slam ends. That Slam must still land.
        for weapon in [AXE.0, STAFF.0] {
            let run = |rank: usize, rotation: &[Value]| {
                let talents = format!("35323203000005{rank}");
                let mut request = late(case.level, weapon, &talents, rotation, FIGHTS);
                request["fight_length"] = json!(600);
                fight(&request, &[])
            };
            let autos = |result: &Value| number(&swings(result, 1)["casts"]);
            let undisturbed = autos(&run(0, &[cast(BATTLE)]));
            for (rank, seconds, cooldown) in [(0, 1.5, 15.0), (1, 1.25, 12.5), (2, 1.0, 10.0)] {
                let what = format!("L{} {weapon} rank {rank}", case.level);
                let result = run(rank, &[cast(BATTLE), cast(case.slam)]);
                let slam = action(&result, case.slam);
                let casts = number(&slam["casts"]);
                // The longer of the cast and the global cooldown, with room for a last cast the
                // end of the fight cuts off.
                let busy = number(&slam["castTimeMs"]) / casts / 1000.0;
                assert_near(busy, seconds, 0.03, &what);
                // The cooldown starts as the cast ends, and rage is short only at the start.
                let expected = 600.0 / (cooldown + seconds);
                assert_near(casts / f64::from(FIGHTS), expected, 1.5, &what);
                if rank == 0 {
                    assert!(autos(&result) < 0.95 * undisturbed, "{what}");
                } else {
                    assert_eq!(autos(&result), undisturbed, "{what}");
                }
            }
        }
    }
}

/// "Gives your Hamstring ability a 5/10/15% chance to immobilize the target for 5 sec." Nothing
/// in a request makes a held target take more or less damage, so the talent moves no number.
#[test]
fn improved_hamstring_holds_the_target_and_adds_no_damage() {
    const ROOT: u32 = 23694;
    const FIGHTS: u32 = 1000;
    for case in &LATE {
        let run = |rank: usize| {
            let rotation = [cast(BATTLE), cast(case.hamstring)];
            let talents = format!("353232030000050{rank}");
            fight(&late(case.level, AXE.0, &talents, &rotation, FIGHTS), &[])
        };
        let damage = |result: &Value| number(&result["raidMetrics"]["dps"]["avg"]);
        let first = damage(&run(1));
        for rank in 0..=3 {
            let what = format!("L{} rank {rank}", case.level);
            let result = run(rank);
            let root = result["encounterMetrics"]["targets"][0]["auras"]
                .as_array()
                .unwrap()
                .iter()
                .find(|aura| aura["id"]["spellId"] == ROOT)
                .cloned()
                .unwrap_or_default();
            let landed = landed(action(&result, case.hamstring));
            assert!(landed > 20_000.0);
            let held = number(&root["procsAvg"]) * f64::from(FIGHTS);
            assert_near(100.0 * held / landed, 5.0 * rank as f64, 1.0, &what);
            if rank == 0 {
                // Its rolls move every later one, so the same fights differ by chance.
                assert_near(damage(&result) / first, 1.0, 0.01, &what);
            } else {
                assert_eq!(damage(&result), first, "{what}");
            }
        }
    }
}

/// "150% weapon damage plus 85", 110, 135 or 160 by rank. The percent raises the added number too,
/// as the client's row does (docs/mechanics.md).
#[test]
fn mortal_strike_hits_for_half_again_the_weapon() {
    for (level, (spell, added), overpower) in [
        (LATE[0].level, LATE[0].mortal_strike, LATE[0].overpower),
        (48, (21551, 110.0), (11584, 25.0)),
        (54, (21552, 135.0), (11584, 25.0)),
        (LATE[1].level, LATE[1].mortal_strike, LATE[1].overpower),
    ] {
        let run = |rank: usize| {
            let rotation = [cast(BATTLE), cast(overpower.0), cast(spell)];
            let talents = format!("3532320310001520{rank}");
            fight(&late(level, AXE.0, &talents, &rotation, 2000), &[])
        };
        assert!(action(&run(0), spell).is_null());
        let result = run(1);
        let strike = action(&result, spell);
        let casts = number(&strike["casts"]);
        assert_eq!(rage(&result, spell), (-30.0 * casts, casts));
        let base = action(&result, overpower.0);
        let armor = spread(base) / AXE.1;
        let weapon = hits(base).1 - overpower.1 * armor;
        let what = format!("L{level}");
        assert_near(spread(strike) / spread(base), 1.5, 0.02, &what);
        let expected = 1.5 * (weapon + added * armor);
        assert_near(hits(strike).1 / expected, 1.0, 0.01, &what);
    }
}

/// Arms builds that end at Mortal Strike, as `forever-sim` runs them.
#[test]
fn accepts_arms_builds_down_to_mortal_strike() {
    for (case, talents) in LATE
        .iter()
        .zip(["35323213132011001", "35323213132215221-55"])
    {
        let rotation = [
            cast(BATTLE),
            rend_when_down(case.rend),
            cast(SWEEPING_STRIKES),
            cast(case.overpower.0),
            cast(case.mortal_strike.0),
            cast(SPEARING_STRIKE),
        ];
        let mut input = late(case.level, AXE.0, talents, &rotation, 20);
        input["targets"] = json!(2);
        let result = simulate(input.to_string().as_bytes()).unwrap();
        for entry in &rotation[1..] {
            let spell = &entry["action"]["castSpell"]["spellId"]["spellId"];
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(casts.any(|cast| cast.spell_id == *spell), "{spell}");
        }
    }
}

/// Extra talent points reach a talent up to five levels before the level its spell is listed at.
#[test]
fn a_talents_own_spell_casts_as_soon_as_it_is_bought() {
    let (first, top) = (LATE[0].mortal_strike.0, LATE[1].mortal_strike.0);
    for (level, talents, named, spell) in [
        (20, "053202031", SPEARING_STRIKE, SPEARING_STRIKE),
        (25, "3532320200001", SWEEPING_STRIKES, SWEEPING_STRIKES),
        (35, "35323213132011001", first, first),
        (35, "35323213132011001", top, first),
        (
            35,
            "-555500005002102001",
            BLOODTHIRST[0].1,
            BLOODTHIRST[0].1,
        ),
        (
            35,
            "-555500005002102001",
            BLOODTHIRST[3].1,
            BLOODTHIRST[0].1,
        ),
        (25, "--05053012130000100", CONCUSSION_BLOW, CONCUSSION_BLOW),
        (35, SLAMMER, SHIELD_SLAM[0].1, SHIELD_SLAM[0].1),
        (35, SLAMMER, SHIELD_SLAM[3].1, SHIELD_SLAM[0].1),
    ] {
        let mut request = late(level, AXE.0, talents, &[cast(BATTLE), cast(named)], 20);
        if talents.starts_with("--") {
            request["gear"] = json!(SHIELD);
        }
        request["talent_head_start"] = json!(5);
        request["targets"] = json!(2);
        assert!(rage(&fight(&request, &[]), spell).1 > 0.0, "{named}");
    }
}

const BLOODRAGE: u32 = 2687;
const BERSERKER_RAGE: u32 = 18499;
const DEATH_WISH: u32 = 12328;
const RECKLESS_SWINGS: u32 = 1329555;

/// A fight with a weapon in each hand.
fn paired(case: &Case, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    let mut request = request(case, talents, rotation, iterations);
    request["gear"] = json!(DAGGERS);
    request
}

/// How long one of the player's auras stayed up each time.
fn lasted(result: &Value, aura: u32) -> f64 {
    let auras = player(result)["auras"].as_array().unwrap();
    let aura = auras
        .iter()
        .find(|metrics| metrics["id"]["spellId"] == aura);
    let aura = aura.unwrap();
    number(&aura["uptimeSecondsAvg"]) / number(&aura["procsAvg"])
}

/// "Increases the damage done by your off-hand weapon by 5/10/15/20/25% and the Rage generated by
/// your off-hand attacks by 10/20/30/40/50%", and the main hand's by nothing.
#[test]
fn dual_wield_specialization_raises_off_hand_damage_and_rage() {
    for case in &CASES {
        let run = |rank: usize| {
            let request = paired(case, &format!("-55500000{rank}"), &[cast(BATTLE)], 100);
            let result = fight(&request, &[]);
            let gain = |hand: u32| {
                let resources = player(&result)["resources"].as_array().unwrap();
                let hand = resources.iter().find(|resource| {
                    resource["id"]["otherId"] == "OtherActionAttack"
                        && resource["id"]["tag"] == hand
                });
                number(&hand.unwrap()["gain"])
            };
            [1, 2].map(|hand| (hits(swings(&result, hand)).1, gain(hand)))
        };
        let untalented = run(0);
        for rank in 0..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let more = [(0.0, 0.0), (0.05 * rank as f64, 0.1 * rank as f64)];
            for ((hand, base), (damage, rage)) in run(rank).iter().zip(untalented).zip(more) {
                assert_near(hand.0 / base.0, 1.0 + damage, 1e-9, &what);
                assert_near(hand.1 / base.1, 1.0 + rage, 1e-9, &what);
            }
        }
    }
}

/// "Your next 4 melee attacks generate 5 additional Rage. Lasts 8 sec."
#[test]
fn reckless_swings_gives_rage_for_four_attacks_or_eight_seconds() {
    for case in &CASES {
        let run = |rank: usize, gear: &[u32]| {
            let rotation = [cast(BATTLE), cast(RECKLESS_SWINGS)];
            let mut request = request(case, &format!("-555000000{rank}"), &rotation, 20);
            request["gear"] = json!(gear);
            request["fight_length"] = json!(600);
            fight(&request, &[])
        };
        assert_eq!(rage(&run(0, &DAGGERS), RECKLESS_SWINGS), (0.0, 0.0));
        // Two quick weapons use up the four attacks, and one slow weapon runs out of time.
        for (gear, slow) in [(&DAGGERS[..], false), (&[case.weapon][..], true)] {
            let what = format!("L{} {gear:?}", case.level);
            let result = run(1, gear);
            let (gain, attacks) = rage(&result, RECKLESS_SWINGS);
            assert_eq!(gain, 5.0 * attacks);
            let attacks = attacks / procs(&result, RECKLESS_SWINGS, 20.0);
            let up = lasted(&result, RECKLESS_SWINGS);
            if slow {
                assert!(attacks > 1.0 && attacks < 3.0, "{what}: {attacks}");
                assert_near(up, 8.0, 0.1, &what);
            } else {
                assert_near(attacks, 4.0, 0.1, &what);
                assert!(up < 6.0, "{what}: {up}");
            }
        }
    }
}

/// "Reduces the Rage cost of your Execute ability by 3/5", from 15. A landed Execute also spends
/// the rest of the Rage, so the cost is read from fights whose every Execute missed or was
/// avoided. The whole fight is the execute phase here, more than a `forever-sim` request asks for,
/// so the test sets it.
#[test]
fn improved_execute_costs_less_rage() {
    for (case, execute) in CASES.iter().zip([5308, 20662]) {
        for (rank, cost) in [15.0, 12.0, 10.0].into_iter().enumerate() {
            let what = format!("L{} rank {rank}", case.level);
            let rotation = [cast(BERSERKER), cast(execute)];
            let mut request = paired(case, &format!("-5550000000{rank}"), &rotation, 1);
            request["fight_length"] = json!(8);
            let mut avoided = 0;
            for seed in 1..=100 {
                request["seed"] = json!(seed);
                let result = fight_as(&request, |proto| {
                    proto["encounter"]["executeProportion90"] = json!(1);
                    proto["encounter"]["executeProportion20"] = json!(1);
                });
                let (spent, casts) = rage(&result, execute);
                if casts > 0.0 && landed(action(&result, execute)) == 0.0 {
                    assert_near(-spent / casts, cost, 1e-9, &what);
                    avoided += 1;
                }
            }
            assert!(avoided > 0, "{what}");
        }
    }
}

/// A request that asks for an execute phase gets it in the last fifth of the fight: Execute is
/// cast there and nowhere else, at every rank of Improved Execute.
#[test]
fn execute_is_cast_in_the_execute_phase_a_request_asks_for() {
    for (case, execute) in CASES.iter().zip([5308, 20662]) {
        let casts = |talents: &str, asks: Option<bool>, after: u32| {
            let late = json!({"cmp": {
                "op": "OpGe", "lhs": {"currentTime": {}},
                "rhs": {"const": {"val": format!("{after}s")}}
            }});
            let early = json!({"not": {"val": late.clone()}});
            let count = |when: Value| {
                let rotation = [cast(BERSERKER), cast_if(execute, when)];
                let mut request = paired(case, talents, &rotation, 100);
                if let Some(asks) = asks {
                    request["execute_phase"] = json!(asks);
                }
                number(&action(&fight(&request, &[]), execute)["casts"])
            };
            (count(early), count(late))
        };
        for rank in 0..=2 {
            let talents = format!("-5550000000{rank}");
            // The engine's target is at no health in the instant the fight ends, asked for or not.
            assert_eq!(casts(&talents, None, 60).0, 0.0);
            assert_eq!(casts(&talents, Some(false), 60).0, 0.0);
            // The request fights for 60 seconds, so the last fifth starts at 48.
            let (early, late) = casts(&talents, Some(true), 48);
            assert!(
                early == 0.0 && late >= 100.0,
                "L{} {early} {late}",
                case.level
            );
        }
    }
}

/// "Your Berserker Rage ability will instantly generate 5/10 Rage". The chance to remove movement
/// impairing effects has nothing to remove: no target in the engine slows the player.
#[test]
fn improved_berserker_rage_gives_rage() {
    for case in &CASES {
        for (rank, gain) in [0.0, 5.0, 10.0].into_iter().enumerate() {
            let rotation = [
                cast(BERSERKER),
                cast(BERSERKER_RAGE),
                cast(case.heroic_strike),
            ];
            let request = request(case, &format!("-55550000000{rank}"), &rotation, 100);
            let result = fight(&request, &[]);
            let casts = procs(&result, BERSERKER_RAGE, 100.0);
            assert!(casts >= 200.0, "{casts}");
            let what = format!("L{} rank {rank}", case.level);
            assert_near(rage(&result, BERSERKER_RAGE).0 / casts, gain, 1e-9, &what);
        }
    }
}

/// "Increases your Physical damage done by 20%" and "all damage you take by 5%. Lasts 30 sec", for
/// 10 Rage. Nothing in the engine causes fear, so the immunity to it is not tested.
#[test]
fn death_wish_raises_damage_done_and_taken() {
    for case in &CASES {
        let run = |rank: usize| {
            let rotation = [cast(BATTLE), cast(DEATH_WISH)];
            let request = paired(case, &format!("-555500000000{rank}"), &rotation, 200);
            fight(&swinging(request, 100.0, 2), &[])
        };
        let (untalented, result) = (run(0), run(1));
        assert_eq!(rage(&untalented, DEATH_WISH), (0.0, 0.0));
        assert_eq!(rage(&result, DEATH_WISH), (-2000.0, 200.0));
        let what = format!("L{}", case.level);
        assert_near(lasted(&result, DEATH_WISH), 30.0, 1e-6, &what);
        // It is up for half of the fight, so the largest hit has it and the smallest does not.
        for (target, base, more) in [
            (swings(&result, 1), swings(&untalented, 1), 1.2),
            (swings(&result, 2), swings(&untalented, 2), 1.2),
            (taken(&result), taken(&untalented), 1.05),
        ] {
            assert_near(hits(target).0 / hits(base).0, 1.0, 0.01, &what);
            assert_near(hits(target).1 / hits(base).1, more, 0.01, &what);
        }
    }
}

/// "Your Enrage, Berserker Rage, Bloodrage, Death Wish, Reckless Swings, and Bloodthirst abilities
/// cause your next 3 melee attacks to restore 0.5/1.0% of your maximum Health". The healing is
/// missing from the engine, not absent from the game: its data has neither the buff nor how long it
/// lasts (docs/mechanics.md). This only shows that the talent disturbs nothing else.
#[test]
fn gore_drinker_is_accepted_without_its_healing() {
    for case in &CASES {
        let run = |rank: usize| {
            let rotation = [cast(BERSERKER), cast(BLOODRAGE), cast(BERSERKER_RAGE)];
            let request = request(case, &format!("-5552003000000{rank}"), &rotation, 100);
            fight(&swinging(request, 10.0, 2), &[])
        };
        let untalented = run(0);
        for rank in 1..=2 {
            assert_eq!(run(rank), untalented, "L{} rank {rank}", case.level);
        }
    }
}

/// "Reduces the cooldown of your Intercept ability by 5/10 sec", from 30. The rotation walks out
/// of melee range after each Intercept so that the next one has a distance to cross.
#[test]
fn improved_intercept_comes_back_sooner() {
    let walk = json!({"action": {"move": {"rangeFromTarget": {"const": {"val": "15"}}}}});
    for (case, intercept) in CASES.iter().zip([20252, 20617]) {
        for (rank, cooldown) in [30.0, 25.0, 20.0].into_iter().enumerate() {
            let talents = format!("-55550000000000{rank}");
            let rotation = [
                cast(BERSERKER),
                cast(BLOODRAGE),
                cast(intercept),
                walk.clone(),
            ];
            let mut request = request(case, &talents, &rotation, 10);
            request["fight_length"] = json!(600);
            let (_, casts) = rage(&fight(&request, &[]), intercept);
            let what = format!("L{} rank {rank}", case.level);
            assert_near(casts / 10.0, 600.0 / cooldown, 1e-9, &what);
        }
    }
}

/// Fury builds that end at Death Wish, as `forever-sim` runs them.
#[test]
fn accepts_fury_builds_down_to_death_wish() {
    for (level, talents) in [(30, "-5555000000001"), (60, "35223-550530305122122")] {
        let mut rotation = vec![cast(BERSERKER), cast(DEATH_WISH), cast(BERSERKER_RAGE)];
        if level == 60 {
            rotation.push(cast(RECKLESS_SWINGS));
        }
        let mut input = late(level, DAGGERS[0], talents, &rotation, 20);
        input["gear"] = json!(DAGGERS);
        let result = simulate(input.to_string().as_bytes()).unwrap();
        for entry in &rotation {
            let spell = &entry["action"]["castSpell"]["spellId"]["spellId"];
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(casts.any(|cast| cast.spell_id == *spell), "{spell}");
        }
    }
}

/// A Cleave that lands on two targets counts as two attacks, but the last charge pays only once.
#[test]
fn reckless_swings_never_pays_for_a_fifth_attack() {
    for (case, cleave) in CASES.iter().zip([845, 20569]) {
        let rotation = [cast(BATTLE), cast(RECKLESS_SWINGS), cast(cleave)];
        let mut request = request(case, "-5550000001", &rotation, 1);
        request["targets"] = json!(2);
        request["fight_length"] = json!(12);
        let paid = (1..=200).map(|seed| {
            request["seed"] = json!(seed);
            rage(
                &fight(&swinging(request.clone(), 100.0, 2), &[]),
                RECKLESS_SWINGS,
            )
            .1
        });
        assert_eq!(paid.fold(0.0, f64::max), 4.0, "L{}", case.level);
    }
}

/// Each rank of Bloodthirst: the level it is trained at, its spell and its flat damage.
const BLOODTHIRST: [(i64, u32, f64); 4] = [
    (40, 23881, 30.0),
    (48, 23892, 37.0),
    (54, 23893, 43.0),
    (60, 23894, 48.0),
];

/// Whirlwind's main hand strike, which is the one a rotation can name.
fn whirlwind() -> Value {
    let mut entry = cast(1680);
    entry["action"]["castSpell"]["spellId"]["tag"] = json!(1);
    entry
}

/// Naming 1680 without a tag, in a rotation, in a condition or through `known_spells` alone, is the
/// same request as naming the main hand strike.
#[test]
fn whirlwind_is_cast_when_it_is_named_without_a_tag() {
    let ready = |id: Value| cast_if(1680, json!({"spellIsReady": {"spellId": id}}));
    for level in [40, 60] {
        let run = |talents: &str, rotation: Option<&[Value]>| {
            let mut request = late(level, DAGGERS[0], talents, rotation.unwrap_or(&[]), 20);
            request["known_spells"] = json!([BERSERKER, 1680]);
            if rotation.is_none() {
                request.as_object_mut().unwrap().remove("rotation");
            }
            fight(&request, &[])
        };
        let tagged = run("", Some(&[cast(BERSERKER), whirlwind()]));
        assert!(rage(&tagged, 1680).1 > 0.0, "L{level}");
        for rotation in [
            None,
            Some([cast(BERSERKER), cast(1680)]),
            Some([cast(BERSERKER), ready(json!({"spellId": 1680}))]),
            Some([cast(BERSERKER), ready(json!({"spellId": 1680, "tag": 0}))]),
            Some([
                cast(BERSERKER),
                ready(json!({"spell_id": "1680", "tag": null})),
            ]),
        ] {
            let named = run("", rotation.as_ref().map(|rotation| &rotation[..]));
            assert!(player(&named) == player(&tagged), "L{level} {rotation:?}");
        }
        let improved = run("-5555000050000002", None);
        let plain = run("-5555000050000000", None);
        assert!(rage(&improved, 1680).1 > rage(&plain, 1680).1, "L{level}");
    }
}

/// At 60 with a spellbook, a rotation that names a rank the character has not learned casts the rank
/// it has. The last two cases name the known rank from a lower one.
#[test]
fn level_60_casts_the_known_rank_whichever_rank_is_named() {
    let bloodthirst = "-555500005002102001";
    for (known, named, talents) in [
        (11566, 11567, ""),
        (11584, 11585, ""),
        (BLOODTHIRST[2].1, BLOODTHIRST[3].1, bloodthirst),
        (11567, 11566, ""),
        (11585, 11584, ""),
    ] {
        let run = |spell: u32| {
            let mut request = late(60, DAGGERS[0], talents, &[cast(BATTLE), cast(spell)], 20);
            request["known_spells"] = json!([BATTLE, known]);
            fight(&request, &[])
        };
        let right = run(known);
        assert!(rage(&right, known).1 > 0.0, "{known}");
        assert!(player(&run(named)) == player(&right), "{named} for {known}");
    }
}

/// A named rank that the character knows and the engine can cast stays as named, even with a higher
/// one in the spellbook: the engine has no castable Flame Shock 29228.
#[test]
fn level_60_keeps_a_named_rank_that_is_known() {
    let request = json!({
        "class": "shaman", "level": 60, "fight_length": 60, "iterations": 20,
        "known_spells": [10448, 29228], "rotation": [cast(10448)]
    });
    assert!(rage(&fight(&request, &[]), 10448).1 > 0.0);
}

/// Sunder Armor's debuff has the known rank's ID, so a check of its stacks follows the cast to that
/// rank. An ID counts however it is written.
#[test]
fn level_60_checks_the_aura_that_the_known_rank_puts_up() {
    let run = |sunder: Value, known: u32| {
        let stacks = json!({"auraNumStacks": {
            "sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": 11597}
        }});
        let few = json!({"cmp": {"op": "OpLt", "lhs": stacks, "rhs": {"const": {"val": "5"}}}});
        let sunders = json!({"action": {"castSpell": {"spellId": sunder}, "condition": few}});
        let mut request = late(60, DAGGERS[0], "", &[cast(BATTLE), sunders], 20);
        request["known_spells"] = json!([BATTLE, known]);
        rage(&fight(&request, &[]), known).1
    };
    let top = run(json!({"spellId": 11597}), 11597);
    assert!(top > 0.0);
    for named in [json!({"spellId": 11597}), json!({"spell_id": "11597"})] {
        assert_near(run(named, 11596) / top, 1.0, 0.1, "casts of the known rank");
    }
}

/// Sunder Armor's debuff has the known rank's ID and Thunder Clap's keeps the top rank's, and either
/// way naming any rank in the cast and the check gives the fight that naming the top rank does.
#[test]
fn level_60_sees_its_own_debuff_whichever_rank_is_named() {
    let few = |aura: u32| {
        let stacks = json!({"auraNumStacks": {
            "sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": aura}
        }});
        json!({"cmp": {"op": "OpLt", "lhs": stacks, "rhs": {"const": {"val": "5"}}}})
    };
    let down = |aura: u32| {
        json!({"not": {"val": {"auraIsActive": {
            "sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": aura}
        }}}})
    };
    let run = |known: u32, named: u32, check: Value| {
        let spell =
            json!({"action": {"castSpell": {"spellId": {"spellId": named}}, "condition": check}});
        let mut request = late(60, DAGGERS[0], "", &[cast(BATTLE), spell], 20);
        request["known_spells"] = json!([BATTLE, known]);
        fight(&request, &[])
    };
    for (top, known, lower) in [(11597, 11596, 8380), (11581, 11580, 8205)] {
        let check = |aura: u32| if top == 11597 { few(aura) } else { down(aura) };
        let right = run(known, top, check(top));
        assert!(rage(&right, known).1 > 0.0, "{known}");
        for named in [known, lower] {
            assert!(
                player(&run(known, named, check(named))) == player(&right),
                "{named}"
            );
        }
        // Without the check the spell is cast far more often, which is what the fault did.
        let always = json!({"const": {"val": "true"}});
        assert!(rage(&run(known, known, always), known).1 > 1.2 * rage(&right, known).1);
    }
}

/// Each rank a level 60 Warrior knows takes off its own client row's armor (aura 22 of the spell in
/// `data/spells.jsonl`, five stacks), so rank 4 does less damage than rank 5.
#[test]
fn level_60_sunders_the_armor_of_the_known_rank() {
    let mut dps = Vec::new();
    for (sunder, armor) in [
        (7386, 90.0),
        (7405, 180.0),
        (8380, 270.0),
        (11596, 360.0),
        (11597, 450.0),
    ] {
        let mut request = late(60, DAGGERS[0], "", &[cast(BATTLE), cast(sunder)], 200);
        request["known_spells"] = json!([BATTLE, sunder]);
        dps.push(number(&player(&fight(&request, &[]))["dps"]["avg"]));

        let request: translate::Request = serde_json::from_value(request).unwrap();
        let (request, auto) = request.to_protojson().unwrap();
        let bytes = serde_json::to_vec(&request).unwrap();
        let prepared =
            forever_engine::levelling::prepare_request(&bytes, "test", auto, false).unwrap();
        let prepared = serde_json::to_value(prepared).unwrap();
        let effects = prepared["effects"].as_array().unwrap().iter();
        let stacks = effects
            .filter_map(|effect| effect["armor_by_stacks"].as_array())
            .find(|stacks| !stacks.is_empty())
            .unwrap();
        assert_eq!(stacks.len(), 6);
        for (count, left) in stacks.iter().enumerate() {
            let taken = number(&stacks[0]) - number(left);
            assert_near(
                taken,
                armor * count as f64,
                1e-9,
                &format!("{sunder} {count}"),
            );
        }
    }
    assert!(dps.windows(2).all(|ranks| ranks[0] < ranks[1]), "{dps:?}");
}

/// Holy Shock's heal follows the rank of its damage, the only one a spellbook lists.
#[test]
fn level_60_heals_with_the_known_rank_of_holy_shock() {
    let text = include_str!("../../../fixtures/healers/holy-paladin.request.json");
    let mut request: Value = serde_json::from_str(text).unwrap();
    let mut prepared = |heal: u32| {
        let player = &mut request["raid"]["parties"][0]["players"][0];
        player["knownSpells"] = json!([20929]);
        player["rotation"]["prepullActions"] = json!([]);
        player["rotation"]["priorityList"] = json!([cast(heal)]);
        let bytes = serde_json::to_vec(&request).unwrap();
        let result = forever_engine::levelling::prepare_request(&bytes, "test", false, true);
        serde_json::to_value(result.unwrap()).unwrap()["player"]["rotation"].clone()
    };
    assert!(prepared(25913).to_string().contains("25913"));
    assert_eq!(prepared(25903), prepared(25913));
}

/// What Whirlwind's strike with one hand did to each target.
fn whirled(result: &Value, hand: u32) -> &Vec<Value> {
    let actions = player(result)["actions"].as_array().unwrap();
    let strike = actions
        .iter()
        .find(|action| action["id"]["spellId"] == 1680 && action["id"]["tag"] == hand);
    strike.unwrap()["targets"].as_array().unwrap()
}

/// "Reduces the cooldown of your Whirlwind ability by 1/2 sec", from 10, "and increases the damage
/// it deals to the closest enemy by 15/30%". The closest enemy is the first target.
#[test]
fn improved_whirlwind_comes_back_sooner_and_hits_the_closest_harder() {
    for level in [40, 60] {
        let run = |rank: usize, targets: u32| {
            let rotation = [cast(BERSERKER), whirlwind()];
            let talents = format!("-555500005000000{rank}");
            let mut request = late(level, DAGGERS[0], &talents, &rotation, 100);
            request["gear"] = json!(DAGGERS);
            request["fight_length"] = json!(600);
            request["targets"] = json!(targets);
            fight(&swinging(request, 100.0, 2), &[])
        };
        let untalented = run(0, 2);
        for (rank, (cooldown, more)) in [(10.0, 1.0), (9.0, 1.15), (8.0, 1.3)]
            .into_iter()
            .enumerate()
        {
            let what = format!("L{level} rank {rank}");
            let (one, two) = (run(rank, 1), run(rank, 2));
            for result in [&one, &two] {
                assert_near(rage(result, 1680).1 / 100.0, 600.0 / cooldown, 1.0, &what);
            }
            for hand in [1, 2] {
                let base = hits(&whirled(&untalented, hand)[1]).1;
                assert_near(hits(&whirled(&one, hand)[0]).1 / base, more, 0.005, &what);
                assert_near(hits(&whirled(&two, hand)[0]).1 / base, more, 0.005, &what);
                assert_near(hits(&whirled(&two, hand)[1]).1 / base, 1.0, 0.005, &what);
            }
        }
    }
}

/// "Increases your attack speed by 10/20/30% for your next 3 swings after dealing a melee critical
/// strike". A swing is quicker when any of the three before it was a crit, so the share of crits
/// gives the average time between swings.
#[test]
fn flurry_quickens_the_three_swings_after_a_crit() {
    for level in [40, 60] {
        for (rank, faster) in [0.0, 0.1, 0.2, 0.3].into_iter().enumerate() {
            let talents = format!("-5555000050000000{rank}");
            let mut request = late(level, AXE.0, &talents, &[cast(BATTLE)], 200);
            request["fight_length"] = json!(600);
            let result = fight(&request, &[]);
            let swings = swings(&result, 1);
            let casts = number(&swings["casts"]);
            let quick = 1.0 - (1.0 - number(&swings["crits"]) / casts).powi(3);
            let expected = 3.7 * (1.0 - quick + quick / (1.0 + faster));
            // Each fight starts with a swing and ends, on average, halfway to the next one.
            let between = 600.0 / (casts / 200.0 - 0.5);
            assert_near(
                between / expected,
                1.0,
                0.003,
                &format!("L{level} rank {rank}"),
            );
        }
    }
}

/// "Damage equal to 45% of your Attack Power plus 30", 37, 43 or 48 by rank, for 30 Rage every
/// 6 sec. The attack power is read from the swings, on a target without armor. The movement speed
/// it gives is not in the engine (docs/mechanics.md).
#[test]
fn bloodthirst_hits_for_a_share_of_attack_power() {
    for (level, spell, added) in BLOODTHIRST {
        let run = |rank: usize| {
            let rotation = [cast(BATTLE), cast(spell)];
            let talents = format!("-55550000500210200{rank}");
            let request = late(level, AXE.0, &talents, &rotation, 1000);
            fight_as(&swinging(request, 100.0, 2), |proto| {
                proto["encounter"]["targets"][0]["stats"][30] = json!(0);
            })
        };
        assert!(action(&run(0), spell).is_null());
        let result = run(1);
        let casts = rage(&result, spell);
        assert_eq!(casts.0, -30.0 * casts.1);
        // The axe does up to 139, and 14 attack power add 1 damage a second to its 3.7 seconds.
        let power = (hits(swings(&result, 1)).1 - 139.0) * 14.0 / 3.7;
        let expected = 0.45 * power + added;
        assert_near(
            hits(action(&result, spell)).1,
            expected,
            0.5,
            &format!("L{level}"),
        );
    }
}

/// Fury builds that end at Bloodthirst, as `forever-sim` runs them.
#[test]
fn accepts_fury_builds_down_to_bloodthirst() {
    for (level, talents, bloodthirst) in [
        (40, "-555500005000100131", BLOODTHIRST[0].1),
        (60, "35223-555500005110102231", BLOODTHIRST[3].1),
    ] {
        let rotation = [
            cast(BERSERKER),
            cast(DEATH_WISH),
            whirlwind(),
            cast(bloodthirst),
        ];
        for targets in [1, 2] {
            let mut input = late(level, DAGGERS[0], talents, &rotation, 20);
            input["gear"] = json!(DAGGERS);
            input["targets"] = json!(targets);
            let result = simulate(input.to_string().as_bytes()).unwrap();
            for entry in &rotation {
                let spell = &entry["action"]["castSpell"]["spellId"]["spellId"];
                let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
                assert!(casts.any(|cast| cast.spell_id == *spell), "{spell}");
            }
        }
    }
}

/// A Main Gauche and Metal Buckler, a shield with armor and block value alone, at both levels.
const SHIELD: [u32; 2] = [DAGGERS[0], 2443];
const DEFENSIVE: u32 = 71;
/// Revenge and Thunder Clap as each of `CASES` knows them.
const TANK: [(u32, u32); 2] = [(6574, 8204), (11601, 11581)];

fn shielded(case: &Case, talents: &str, rotation: &[Value], iterations: u32) -> Value {
    let mut request = request(case, talents, rotation, iterations);
    request["gear"] = json!(SHIELD);
    request
}

/// A shielded fight against a target that swings `every` seconds for next to nothing.
fn tanked(
    case: &Case,
    talents: &str,
    rotation: &[Value],
    every: f64,
    iterations: u32,
    gear: &[u32],
) -> Value {
    let mut request = swinging(shielded(case, talents, rotation, iterations), 10.0, 1);
    request["target_swing"]["speed"] = json!(every);
    request["gear"] = json!(gear);
    fight(&request, &[])
}

/// "Increases all the Rage generated by your Bloodrage ability by 25/50%", from 10 at once and 10
/// over 10 seconds.
#[test]
fn improved_bloodrage_gives_more_rage() {
    for case in &CASES {
        for (rank, expected) in [20.0, 25.0, 30.0].into_iter().enumerate() {
            let rotation = [cast(DEFENSIVE), cast(BLOODRAGE)];
            let mut request = shielded(case, &format!("--{rank}"), &rotation, 10);
            // Long enough for one Bloodrage and not a second.
            request["fight_length"] = json!(30);
            let (gained, events) = rage(&fight(&request, &[]), BLOODRAGE);
            let what = format!("L{} rank {rank}", case.level);
            assert_eq!(events, 110.0, "{what}");
            assert_near(gained / 10.0, expected, 1e-6, &what);
        }
    }
}

/// "Increases your chance to Block attacks with your shield by 1/2/3/4/5% and grants you a
/// 20/40/60/80/100% chance to generate 5 Rage when you Block."
#[test]
fn shield_specialization_blocks_more_and_gives_rage() {
    const RAGE: u32 = 1310318;
    for case in &CASES {
        let run = |rank: usize, gear: &[u32]| {
            tanked(
                case,
                &format!("--0{rank}"),
                &[cast(DEFENSIVE)],
                0.5,
                1000,
                gear,
            )
        };
        let share = |result: &Value| {
            let swing = taken(result);
            100.0 * number(&swing["blocks"]) / number(&swing["casts"])
        };
        let untalented = run(0, &SHIELD);
        assert_eq!(rage(&untalented, RAGE), (0.0, 0.0));
        for rank in 1..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let result = run(rank, &SHIELD);
            // 120,000 swings a rank: a third of a percent is over three standard errors.
            let more = share(&result) - share(&untalented);
            assert_near(more, rank as f64, 0.35, &what);
            let (gained, events) = rage(&result, RAGE);
            assert_eq!(gained, 5.0 * events, "{what}");
            let chance = events / number(&taken(&result)["blocks"]);
            assert_near(chance, 0.2 * rank as f64, 0.02, &what);
        }
        assert_eq!(rage(&run(5, &[case.weapon]), RAGE), (0.0, 0.0));
    }
}

/// "Reduces the duration of Stun and Fear effects inflicted on you by 5/10/15%". No target stuns or
/// fears the player, so no rank may change a fight.
#[test]
fn iron_will_changes_nothing_without_a_stun_or_fear() {
    for (case, (revenge, _)) in CASES.iter().zip(TANK) {
        let rotation = [cast(DEFENSIVE), cast(revenge)];
        let run = |rank: usize| tanked(case, &format!("--00{rank}"), &rotation, 2.0, 100, &SHIELD);
        let untalented = run(0);
        for rank in 1..=3 {
            assert_eq!(run(rank), untalented, "L{} rank {rank}", case.level);
        }
    }
}

/// "Increases your Defense Skill by 4/8/12/16/20", and a point is 0.04% on each of the target's
/// misses and the player's dodges, parries and blocks.
#[test]
fn anticipation_avoids_and_blocks_more() {
    for case in &CASES {
        let avoided = |rank: usize| {
            let talents = format!("--050{rank}");
            let result = tanked(case, &talents, &[cast(DEFENSIVE)], 0.1, 1000, &SHIELD);
            let swing = taken(&result);
            let of = |outcome: &str| 100.0 * number(&swing[outcome]) / number(&swing["casts"]);
            ["misses", "dodges", "parries", "blocks"].map(of)
        };
        let untalented = avoided(0);
        for rank in 1..=5 {
            let what = format!("L{} rank {rank}", case.level);
            let mut all = 0.0;
            // 600,000 swings a rank: these are over two and three standard errors.
            for (talented, base) in avoided(rank).iter().zip(untalented) {
                assert_near(talented - base, 0.16 * rank as f64, 0.1, &what);
                all += talented - base;
            }
            assert_near(all, 0.64 * rank as f64, 0.25, &what);
        }
    }
}

/// "Increases damage dealt by your Revenge ability by 20/40/60%".
#[test]
fn improved_revenge_hits_harder() {
    for (case, (revenge, _)) in CASES.iter().zip(TANK) {
        let run = |rank: usize| {
            let rotation = [cast(DEFENSIVE), cast(revenge)];
            let request = shielded(case, &format!("--0500{rank}"), &rotation, 100);
            // From behind, so the target blocks none of it.
            let result = fight_as(&swinging(request, 10.0, 1), |proto| {
                proto["raid"]["parties"][0]["players"][0]["inFrontOfTarget"] = json!(false);
            });
            let hit = action(&result, revenge);
            assert!(landed(hit) > 100.0);
            (landed(hit), number(&hit["damage"]))
        };
        let untalented = run(0);
        for (rank, more) in [1.0, 1.2, 1.4, 1.6].into_iter().enumerate() {
            let what = format!("L{} rank {rank}", case.level);
            let result = run(rank);
            assert_eq!(result.0, untalented.0, "{what}");
            assert_near(result.1 / untalented.1, more, 1e-9, &what);
        }
    }
}

/// "Reduces the Rage cost of your Thunder Clap ability by 2/4/6", from 20.
#[test]
fn improved_thunder_clap_costs_less_rage() {
    for (case, (_, clap)) in CASES.iter().zip(TANK) {
        for (rank, cost) in [20.0, 18.0, 16.0, 14.0].into_iter().enumerate() {
            let rotation = [cast(BATTLE), cast(clap)];
            let request = shielded(case, &format!("--05000{rank}"), &rotation, 100);
            let (spent, casts) = rage(&fight(&request, &[]), clap);
            assert!(casts > 0.0);
            let what = format!("L{} rank {rank}", case.level);
            assert_near(-spent / casts, cost, 1e-9, &what);
        }
    }
}

/// "Temporarily grants you 30% of your maximum health for 20 sec. After the effect expires, the
/// health is lost."
#[test]
fn last_stand_lends_health_for_twenty_seconds() {
    const LAST_STAND: u32 = 12975;
    // What each level has with the two items on, and so what 30% is taken of.
    for (case, health) in CASES.iter().zip([801.0, 3059.0]) {
        let rotation = [cast(DEFENSIVE), cast(LAST_STAND)];
        let result = tanked(case, "--0505001", &rotation, 2.0, 10, &SHIELD);
        let (lent, times) = rage(&result, LAST_STAND);
        assert_near(lent / times, 0.3 * health, 1e-9, "Last Stand");
        assert_near(lasted(&result, LAST_STAND), 20.0, 1e-9, "Last Stand");
    }
}

/// "Grants you a 50/100% chance to generate 5 Rage when you Dodge or Parry while a shield is
/// equipped."
#[test]
fn master_of_defense_gives_rage_on_a_dodge_or_parry_with_a_shield() {
    const RAGE: u32 = 23602;
    for case in &CASES {
        for (rank, chance) in [0.0, 0.5, 1.0].into_iter().enumerate() {
            let what = format!("L{} rank {rank}", case.level);
            let run = |gear: &[u32]| {
                let talents = format!("--0505000{rank}");
                tanked(case, &talents, &[cast(DEFENSIVE)], 0.5, 400, gear)
            };
            let result = run(&SHIELD);
            let swing = taken(&result);
            let avoided = number(&swing["dodges"]) + number(&swing["parries"]);
            assert!(avoided > 2000.0, "{avoided}");
            let (gained, events) = rage(&result, RAGE);
            assert_eq!(gained, 5.0 * events, "{what}");
            assert_near(events / avoided, chance, 0.03, &what);
            assert_eq!(rage(&run(&[case.weapon]), RAGE), (0.0, 0.0), "{what}");
        }
    }
}

/// "Reduces the cooldown of your Disarm ability by 7/13/20 secs", from 60. Disarm itself takes no
/// weapon from the target, so more of them leave the damage it deals alone.
#[test]
fn improved_disarm_comes_back_sooner() {
    const DISARM: u32 = 676;
    for case in &CASES {
        for (rank, cooldown) in [60.0, 53.0, 47.0, 40.0].into_iter().enumerate() {
            let talents = format!("--05050000{rank}");
            let rotation = [cast(DEFENSIVE), cast(DISARM)];
            let mut request = shielded(case, &talents, &rotation, 10);
            request["fight_length"] = json!(600);
            let (_, casts) = rage(&fight(&request, &[]), DISARM);
            let what = format!("L{} rank {rank}", case.level);
            assert_eq!(casts / 10.0, f64::ceil(600.0 / cooldown), "{what}");
        }
    }
}

/// "Increases all threat generated in Defensive stance by an additional 7/13/20% while a shield is
/// equipped", over the stance's own 80%.
#[test]
fn defiance_makes_more_threat_in_defensive_stance_with_a_shield() {
    for case in &CASES {
        let threat = |rank: usize, stance: u32, gear: &[u32]| {
            let mut request = shielded(case, &format!("--050500000{rank}"), &[cast(stance)], 20);
            request["gear"] = json!(gear);
            let swing = fight(&request, &[]);
            let swing = swings(&swing, 1);
            number(&swing["threat"]) / number(&swing["damage"])
        };
        for (rank, more) in [1.0, 1.07, 1.13, 1.2].into_iter().enumerate() {
            let what = format!("L{} rank {rank}", case.level);
            assert_near(threat(rank, DEFENSIVE, &SHIELD), 1.8 * more, 1e-9, &what);
            assert_near(threat(rank, DEFENSIVE, &[case.weapon]), 1.8, 1e-9, &what);
            assert_near(threat(rank, BATTLE, &SHIELD), 0.8, 1e-9, &what);
        }
    }
}

/// Builds of the first three Protection tiers, as `forever-sim` runs them.
#[test]
fn accepts_the_early_protection_talents() {
    let builds = ["--2505301203", "05323213--2535331233"];
    for ((case, (revenge, clap)), talents) in CASES.iter().zip(TANK).zip(builds) {
        let rotation = [DEFENSIVE, BLOODRAGE, 12975, revenge, 676, clap].map(cast);
        let input = swinging(shielded(case, talents, &rotation, 20), 100.0, 2).to_string();
        let result = simulate(input.as_bytes()).unwrap();
        for entry in &rotation {
            let spell = &entry["action"]["castSpell"]["spellId"]["spellId"];
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(casts.any(|cast| cast.spell_id == *spell), "{spell}");
        }
    }
}

/// A Protection build that ends at Shield Slam with the fewest points.
const SLAMMER: &str = "--250533121330001101";
const CONCUSSION_BLOW: u32 = 12809;
/// Each rank of Shield Slam: the level it is trained at, its spell, the damage ForeverDB states,
/// the threat over it (docs/mechanics.md), and what Strength adds to a shield's block value there.
type ShieldSlamRank = (i64, u32, (f64, f64), f64, f64);
const SHIELD_SLAM: [ShieldSlamRank; 4] = [
    (40, 23922, (421.0, 439.0), 178.0, 2.0),
    (48, 23923, (494.0, 516.0), 203.0, 3.0),
    (54, 23924, (567.0, 593.0), 229.0, 4.0),
    (60, 23925, (640.0, 670.0), 255.0, 5.0),
];

/// A shielded fight in one stance at any level, with the target swinging for next to nothing.
fn guarded(level: i64, talents: &str, stance: u32, spells: &[u32], iterations: u32) -> Value {
    let rotation: Vec<Value> = [&[stance], spells].concat().into_iter().map(cast).collect();
    let mut request = late(level, SHIELD[0], talents, &rotation, iterations);
    request["gear"] = json!(SHIELD);
    swinging(request, 10.0, 2)
}

/// What each cast of a spell took in Rage.
fn cost(request: &Value, spell: u32) -> f64 {
    let (spent, casts) = rage(&fight(request, &[]), spell);
    assert!(casts > 0.0, "{spell} was never cast");
    -spent / casts
}

/// "Reduces the Rage cost of your Sunder Armor ability by 1/2/3", from 15.
#[test]
fn improved_sunder_armor_costs_less_rage() {
    for (level, sunder) in [(40, 8380), (60, 11597)] {
        for (rank, rage) in [15.0, 14.0, 13.0, 12.0].into_iter().enumerate() {
            let talents = format!("--0505300200{rank}");
            let request = guarded(level, &talents, DEFENSIVE, &[sunder], 20);
            assert_near(
                cost(&request, sunder),
                rage,
                1e-9,
                &format!("L{level} rank {rank}"),
            );
        }
    }
}

/// "Your Charge ability is now usable while in Defensive Stance." Charge only works before the
/// pull, which a `forever-sim` request can not ask for, so the test adds it, from 25 yards away.
#[test]
fn vanguard_charges_in_defensive_stance() {
    let at = |seconds: &str, mut entry: Value| {
        entry["doAtValue"] = json!({"const": {"val": seconds}});
        entry
    };
    for case in &CASES {
        let (charge, gained) = case.charge;
        for (rank, stance, times) in [
            (0, DEFENSIVE, 0.0),
            (1, DEFENSIVE, 10.0),
            (0, BATTLE, 10.0),
            (1, BERSERKER, 0.0),
        ] {
            let away = json!({"action": {"move": {"rangeFromTarget": {"const": {"val": "25"}}}}});
            let prepull = [
                at("-6s", away),
                at("-3s", cast(stance)),
                at("-1s", cast(charge)),
            ];
            let talents = format!("--05053002000{rank}");
            let result = fight(&shielded(case, &talents, &[cast(stance)], 10), &prepull);
            assert_eq!(
                rage(&result, charge),
                (times * gained, times),
                "L{} rank {rank} in {stance}",
                case.level
            );
        }
    }
}

/// "Gives your Shield Bash ability a 50/100% chance to Silence the target for 3 sec." The target
/// casts nothing for a silence to stop, so every rank leaves the fight as it was
/// (docs/mechanics.md).
#[test]
fn improved_shield_bash_changes_nothing_without_a_caster() {
    for (level, bash) in [(40, 1671), (60, 1672)] {
        let run = |rank: usize| {
            let talents = format!("--050530020000{rank}");
            fight(&guarded(level, &talents, DEFENSIVE, &[bash], 2000), &[])
        };
        let untalented = run(0);
        assert!(landed(action(&untalented, bash)) > 5000.0);
        for rank in 1..=2 {
            let result = run(rank);
            for what in ["actions", "dps", "threat", "dtps", "resources"] {
                let (with, without) = (&player(&result)[what], &player(&untalented)[what]);
                assert_eq!(with, without, "L{level} rank {rank} {what}");
            }
        }
    }
}

/// "Reduces the cooldown of your Shield Wall ability by 5.5/11 min", from 15. The longest fight is
/// 10 minutes, in which that is one, two and three uses of 12 seconds at 60% less damage.
#[test]
fn improved_shield_wall_comes_back_sooner() {
    const SHIELD_WALL: u32 = 871;
    for level in [40, 60] {
        let run = |rank: usize, spells: &[u32]| {
            let talents = format!("--0505301213000{rank}");
            let mut request = guarded(level, &talents, DEFENSIVE, spells, 200);
            request["fight_length"] = json!(600);
            request["target_swing"] = json!({"min_damage": 500, "max_damage": 501, "speed": 1});
            fight(&request, &[])
        };
        let hurt = |result: &Value| number(&player(result)["dtps"]["avg"]);
        let open = hurt(&run(0, &[]));
        for (rank, uses) in [1.0, 2.0, 3.0].into_iter().enumerate() {
            let what = format!("L{level} rank {rank}");
            let result = run(rank, &[SHIELD_WALL]);
            assert_eq!(procs(&result, SHIELD_WALL, 200.0), 200.0 * uses, "{what}");
            let saved = 0.6 * 12.0 * uses / 600.0;
            assert_near(1.0 - hurt(&result) / open, saved, 0.003, &what);
        }
    }
}

/// "Stuns the target for 5 sec", for 10 Rage every 45 sec. A stunned target swings on here, and the
/// blow does no damage (docs/mechanics.md).
#[test]
fn concussion_blow_lands_for_its_rage() {
    for level in [40, 60] {
        let run = |rank: usize| {
            let talents = format!("--05053012130000{rank}");
            fight(
                &guarded(level, &talents, DEFENSIVE, &[CONCUSSION_BLOW], 100),
                &[],
            )
        };
        assert!(action(&run(0), CONCUSSION_BLOW).is_null());
        let result = run(1);
        let blow = action(&result, CONCUSSION_BLOW);
        assert_eq!(number(&blow["casts"]), 200.0);
        assert!(number(&blow["hits"]) > 150.0);
        assert_eq!(number(&blow["damage"]), 0.0);
        assert_eq!(rage(&result, CONCUSSION_BLOW), (-2000.0, 200.0));
    }
}

/// "Reduces the Rage cost of your offensive abilities by 1/2/3", and of a block or a howl by
/// nothing. Costs are the client's, at level 60.
#[test]
fn focused_rage_cuts_the_cost_of_offensive_abilities_only() {
    for (stance, spell, base, offensive) in [
        (DEFENSIVE, 11601, 5.0, true),
        (DEFENSIVE, 11597, 15.0, true),
        (DEFENSIVE, 11581, 20.0, true),
        (DEFENSIVE, 1672, 10.0, true),
        (DEFENSIVE, 676, 20.0, true),
        (DEFENSIVE, CONCUSSION_BLOW, 10.0, true),
        (DEFENSIVE, 11567, 15.0, true),
        (DEFENSIVE, 20569, 20.0, true),
        (DEFENSIVE, 11574, 10.0, true),
        (BATTLE, 7373, 10.0, true),
        (BATTLE, 11605, 15.0, true),
        (DEFENSIVE, 2565, 10.0, false),
        (BATTLE, HOWL, 10.0, false),
    ] {
        for rank in 0..=3 {
            let talents = format!("-055001-050530121300001{rank}");
            let request = guarded(60, &talents, stance, &[spell], 20);
            let less = if offensive { f64::from(rank) } else { 0.0 };
            assert_near(
                cost(&request, spell),
                base - less,
                1e-9,
                &format!("{spell} rank {rank}"),
            );
        }
    }
}

/// "Increases all Physical damage you deal by 2/4/6/8/10% while a shield is equipped."
#[test]
fn bastion_raises_physical_damage_with_a_shield() {
    for (level, clap) in [(40, 8205), (60, 11581)] {
        let run = |rank: usize, gear: &[u32]| {
            let talents = format!("--2505331213000000{rank}");
            let mut request = guarded(level, &talents, DEFENSIVE, &[clap], 500);
            request["gear"] = json!(gear);
            let result = fight(&request, &[]);
            (hits(swings(&result, 1)).1, hits(action(&result, clap)).1)
        };
        for gear in [&SHIELD[..], &[AXE.0][..]] {
            let base = run(0, gear);
            for rank in 1..=5 {
                let what = format!("L{level} rank {rank} with {gear:?}");
                let more = if gear.len() > 1 {
                    0.02 * rank as f64
                } else {
                    0.0
                };
                let raised = run(rank, gear);
                assert_near(raised.0 / base.0, 1.0 + more, 0.005, &what);
                assert_near(raised.1 / base.1, 1.0 + more, 0.005, &what);
            }
        }
    }
}

/// "Slam the target with your shield, causing 421 to 439 damage", 494 to 516, 567 to 593 or 640 to
/// 670 by rank, "increased by your Block Value", for 20 Rage every 6 sec. The logs behind
/// docs/mechanics.md show twice the block value, so that is what it adds.
#[test]
fn shield_slam_hits_for_its_damage_and_the_block_value() {
    for (level, spell, (least, most), threat, strength) in SHIELD_SLAM {
        let run = |talents: &str, shield: u32| {
            let mut request = guarded(level, talents, DEFENSIVE, &[spell], 2000);
            request["gear"] = json!([SHIELD[0], shield]);
            fight_as(&request, |proto| {
                proto["encounter"]["targets"][0]["stats"][30] = json!(0);
            })
        };
        let what = format!("L{level}");
        assert!(action(&run(&SLAMMER[..SLAMMER.len() - 1], SHIELD[1]), spell).is_null());
        // A Metal Buckler and an Ornate Buckler, which block 14 and 23.
        for (shield, blocks) in [(SHIELD[1], 14.0), (2444, 23.0)] {
            let result = run(SLAMMER, shield);
            let slam = action(&result, spell);
            // Defensive Stance takes 10% off the damage and adds 80% to the threat, and Defiance
            // adds 20% to that.
            let added = 2.0 * (blocks + strength);
            assert_near(hits(slam).0, 0.9 * (least + added), 0.05, &what);
            assert_near(hits(slam).1, 0.9 * (most + added), 0.05, &what);
            let all = number(&slam["threat"]);
            let landed = landed(slam) + number(&slam["blockedCrits"]);
            let expected = 1.8 * 1.2 * (number(&slam["damage"]) + threat * landed);
            assert_near(all / expected, 1.0, 1e-6, &what);
            // One rank of Focused Rage is in the build.
            let (spent, casts) = rage(&result, spell);
            assert_eq!(-spent / casts, 19.0, "{what}");
        }
    }
}

/// Protection builds that end at Shield Slam, as `forever-sim` runs them.
#[test]
fn accepts_protection_builds_down_to_shield_slam() {
    for (level, talents, revenge, sunder, slam) in [
        (40, SLAMMER, 7379, 8380, SHIELD_SLAM[0].1),
        (60, "3--253533123330101351", 11601, 11597, SHIELD_SLAM[3].1),
    ] {
        let spells = [871, CONCUSSION_BLOW, slam, revenge, sunder];
        let result = guarded(level, talents, DEFENSIVE, &spells, 20).to_string();
        let result = simulate(result.as_bytes()).unwrap();
        for spell in spells {
            let mut casts = result.casts.iter().filter(|cast| cast.casts > 0);
            assert!(casts.any(|cast| cast.spell_id == spell), "{spell}");
        }
    }
}

/// Four legal builds which between them hold every rank of all 53 Warrior talents.
#[test]
fn accepts_every_warrior_talent() {
    let builds = [
        "35323213132215231",
        "-555531355122102231",
        "-355531355122122231",
        "--253533123331221351",
    ];
    let mut highest = [[0; 18]; 3];
    for build in builds {
        for (tree, digits) in build.split('-').enumerate() {
            for (talent, digit) in digits.chars().enumerate() {
                let rank = digit.to_digit(10).unwrap();
                highest[tree][talent] = rank.max(highest[tree][talent]);
            }
        }
        let request = guarded(60, build, BATTLE, &[], 1).to_string();
        assert!(simulate(request.as_bytes()).is_ok(), "{build}");
    }
    let talents = highest.map(|tree| tree.iter().filter(|rank| **rank > 0).count());
    assert_eq!(talents, [17, 18, 18]);
    // ForeverDB's trees hold 42, 53 and 48 ranks.
    assert_eq!(highest.map(|tree| tree.iter().sum::<u32>()), [42, 53, 48]);

    // A talent of another class, and one of no class.
    for (id, name) in [(105778, "Precision"), (1, "Not a talent")] {
        let mut request = guarded(60, "", BATTLE, &[], 1);
        request.as_object_mut().unwrap().remove("talents_string");
        request["talents"] = json!([{"tree": "Arms", "talent": name, "id": id, "ranks": 1}]);
        let error = simulate(request.to_string().as_bytes()).err().unwrap();
        assert_eq!(error.code, "talents", "{}", error.message);
    }
}
