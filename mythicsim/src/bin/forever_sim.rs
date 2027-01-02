#[path = "forever_sim/sheet.rs"]
mod sheet;
#[path = "forever_sim/talents.rs"]
mod talents;
#[path = "forever_sim/translate.rs"]
mod translate;

use forever_engine::{simulate_prepared_gated, Gated, PrepareError};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Serialize)]
struct Error {
    code: String,
    message: String,
}

impl Error {
    fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        match error {
            PrepareError::Refused(refusal) => Self::new(refusal.code, refusal.reason),
            PrepareError::Invalid(message) => Self::new("request", message),
            PrepareError::Fault(message) => Self::new("prepare_fault", message),
        }
    }
}

#[derive(Debug, Default, PartialEq, Serialize)]
struct Cast {
    spell_id: u32,
    casts: u64,
    hits: u64,
    crits: u64,
    misses: u64,
}

#[derive(Serialize)]
struct Response {
    dps: Option<f64>,
    error: Option<Error>,
    casts: Vec<Cast>,
    /// Healing a second, for a player that heals.
    #[serde(skip_serializing_if = "Option::is_none")]
    hps: Option<f64>,
    /// Threat and damage taken a second, for a request that sets up its targets.
    #[serde(skip_serializing_if = "Option::is_none")]
    tps: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dtps: Option<f64>,
}

impl From<Error> for Response {
    fn from(error: Error) -> Self {
        Self {
            dps: None,
            error: Some(error),
            casts: Vec::new(),
            hps: None,
            tps: None,
            dtps: None,
        }
    }
}

#[derive(Default)]
struct Args {
    request: Option<PathBuf>,
    outfile: Option<PathBuf>,
}

impl Args {
    fn parse(&mut self, args: impl IntoIterator<Item = std::ffi::OsString>) -> Result<(), Error> {
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let field = match flag.to_str() {
                Some("--request") => &mut self.request,
                Some("--outfile") => &mut self.outfile,
                _ => return Err(Error::new("arguments", format!("unknown flag {flag:?}"))),
            };
            if field.is_some() {
                return Err(Error::new("arguments", format!("duplicate flag {flag:?}")));
            }
            let path = args
                .next()
                .filter(|path| !path.to_string_lossy().starts_with("--"))
                .ok_or_else(|| Error::new("arguments", format!("{flag:?} requires a path")))?;
            *field = Some(path.into());
        }
        Ok(())
    }

    fn read_request(&self) -> io::Result<Vec<u8>> {
        match self.request.as_deref() {
            Some(path) if path.as_os_str() != "-" => std::fs::read(path),
            _ => {
                let mut bytes = Vec::new();
                io::stdin().lock().read_to_end(&mut bytes)?;
                Ok(bytes)
            }
        }
    }
}

fn prepare(
    request: &translate::Request,
) -> Result<forever_engine::contracts::prepared_v2::PreparedV2, Error> {
    let explicit_spellbook = request.known_spells.is_some();
    let sheet = request.character_sheet.as_ref();
    let (mut proto, auto_attack) = request.to_protojson()?;
    if let Some(sheet) = sheet {
        sheet::wear(&mut proto, sheet, request.gear.as_deref())?;
    }
    request.check_imbue_weapons(&proto)?;
    let bytes =
        serde_json::to_vec(&proto).map_err(|error| Error::new("request", error.to_string()))?;
    let mut prepared = forever_engine::levelling::prepare_with_sheet(
        &bytes,
        "forever-sim",
        auto_attack,
        explicit_spellbook,
        sheet.is_some(),
        request.armor.is_some(),
    )?;
    if request.target_freezable {
        forever_engine::levelling::enable_freezable_target(&mut prepared);
    }
    Ok(prepared)
}

fn simulate(input: &[u8]) -> Result<Response, Error> {
    let request = translate::Request::from_json(input)
        .map_err(|error| Error::new("request", error.to_string()))?;
    let describes_targets = request.describes_targets();
    let prepared = prepare(&request)?;
    match simulate_prepared_gated(&prepared)
        .map_err(|error| Error::new("simulation", error.to_string()))?
    {
        Gated::Simulated(report) => {
            let mut output = response(&report.result);
            if describes_targets {
                let player = &report.result["raidMetrics"]["parties"][0]["players"][0];
                output.tps = Some(player["threat"]["avg"].as_f64().unwrap_or(0.0));
                output.dtps = Some(player["dtps"]["avg"].as_f64().unwrap_or(0.0));
            }
            Ok(output)
        }
        Gated::Refused(refusals) => {
            let code = refusals
                .first()
                .map_or("unsupported", |refusal| refusal.code);
            let message = refusals
                .iter()
                .map(|refusal| refusal.reason.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            Err(Error::new(code, message))
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SheetResponse {
    character_sheet: Option<Value>,
    unknown_items: Vec<i64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unknown_modifiers: Vec<Value>,
    error: Option<Error>,
}

fn sheet_response(input: &[u8]) -> Result<SheetResponse, Error> {
    let (request, unknown_modifiers) = sheet::translate(input)?;
    let (character_sheet, unknown_items) = sheet::build(request)?;
    Ok(SheetResponse {
        character_sheet: Some(character_sheet),
        unknown_items,
        unknown_modifiers,
        error: None,
    })
}

fn response(result: &Value) -> Response {
    let mut casts = BTreeMap::new();
    if let Some(actions) = result
        .pointer("/raidMetrics/parties/0/players/0/actions")
        .and_then(Value::as_array)
    {
        for action in actions {
            let mut entry = Cast {
                spell_id: action["id"]["spellId"].as_u64().unwrap_or(0) as u32,
                ..Default::default()
            };
            if let Some(targets) = action["targets"].as_array() {
                for target in targets {
                    entry.casts += target["casts"].as_u64().unwrap_or(0);
                    entry.hits += target["hits"].as_u64().unwrap_or(0);
                    entry.crits += target["crits"].as_u64().unwrap_or(0);
                    entry.misses += target["misses"].as_u64().unwrap_or(0);
                }
            }
            if entry.casts != 0 {
                // Proto action IDs without a spell (e.g. auto-attacks) use 0.
                let total = casts.entry(entry.spell_id).or_insert_with(|| Cast {
                    spell_id: entry.spell_id,
                    ..Default::default()
                });
                total.casts += entry.casts;
                total.hits += entry.hits;
                total.crits += entry.crits;
                total.misses += entry.misses;
            }
        }
    }
    Response {
        dps: Some(result["raidMetrics"]["dps"]["avg"].as_f64().unwrap_or(0.0)),
        error: None,
        casts: casts.into_values().collect(),
        hps: result["raidMetrics"]["hps"]["avg"]
            .as_f64()
            .filter(|hps| *hps > 0.0),
        tps: None,
        dtps: None,
    }
}

fn write_response(response: &impl Serialize, outfile: Option<PathBuf>) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(response)?;
    bytes.push(b'\n');
    match outfile {
        Some(path) => std::fs::write(path, bytes),
        None => io::stdout().lock().write_all(&bytes),
    }
}

fn run<T: Serialize>(
    args: &mut Args,
    flags: impl Iterator<Item = std::ffi::OsString>,
    handle: fn(&[u8]) -> Result<T, Error>,
    failure: fn(Error) -> T,
    failed: fn(&T) -> bool,
) -> ExitCode {
    let outcome = args
        .parse(flags)
        .and_then(|()| {
            args.read_request()
                .map_err(|error| Error::new("input", error.to_string()))
        })
        .and_then(|input| {
            std::panic::catch_unwind(|| handle(&input))
                .unwrap_or_else(|_| Err(Error::new("simulation", "engine panicked")))
        })
        .unwrap_or_else(failure);
    let failed = failed(&outcome);
    if let Err(error) = write_response(&outcome, args.outfile.take()) {
        let _ = write_response(&failure(Error::new("output", error.to_string())), None);
        return ExitCode::FAILURE;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let mut args = Args::default();
    let mut flags = std::env::args_os().skip(1).peekable();
    if flags.next_if(|flag| flag == "sheet").is_some() {
        run(
            &mut args,
            flags,
            sheet_response,
            |error| SheetResponse {
                character_sheet: None,
                unknown_items: Vec::new(),
                unknown_modifiers: Vec::new(),
                error: Some(error),
            },
            |response| response.error.is_some(),
        )
    } else {
        run(&mut args, flags, simulate, Response::from, |response| {
            response.error.is_some()
        })
    }
}

#[cfg(test)]
#[path = "forever_sim/warrior_tests.rs"]
mod warrior_tests;

#[cfg(test)]
#[path = "forever_sim/class_option_tests.rs"]
mod class_option_tests;
#[cfg(test)]
#[path = "forever_sim/druid_tests.rs"]
mod druid_tests;
#[cfg(test)]
#[path = "forever_sim/hunter_tests.rs"]
mod hunter_tests;
#[cfg(test)]
#[path = "forever_sim/levelling_rotation_tests.rs"]
mod levelling_rotation_tests;
#[cfg(test)]
#[path = "forever_sim/mage_tests.rs"]
mod mage_tests;
#[cfg(test)]
#[path = "forever_sim/paladin_tests.rs"]
mod paladin_tests;
#[cfg(test)]
#[path = "forever_sim/priest_tests.rs"]
mod priest_tests;
#[cfg(test)]
#[path = "forever_sim/rogue_tests.rs"]
mod rogue_tests;
#[cfg(test)]
#[path = "forever_sim/shaman_tests.rs"]
mod shaman_tests;
#[cfg(test)]
#[path = "forever_sim/warlock_tests.rs"]
mod warlock_tests;

#[cfg(test)]
mod tests {
    use super::*;

    use forever_engine::contracts::prepared_v2::MajorCooldown;
    use serde_json::json;

    /// 3/3 Precision covers the 4% base miss at the player's level and the 6% at 2 above, so
    /// only the 1% floor is left.
    #[test]
    fn capped_spell_hit_still_misses_one_percent_against_levelling_targets() {
        for level in [12, 20, 40, 60] {
            for gap in [0, 2] {
                let request = json!({
                    "class": "mage", "level": level, "target_level": level + gap,
                    "talents": [{"tree": "Frost", "talent": "Precision", "id": 105778, "ranks": 3}],
                    "rotation": [{"action": {"castSpell": {"spellId": {"spellId": 205}}}}],
                    "iterations": 5000, "fight_length": 4
                });
                let result = simulate(request.to_string().as_bytes()).unwrap();
                let frostbolt = result.casts.iter().find(|c| c.spell_id == 205).unwrap();
                let rate = frostbolt.misses as f64 / frostbolt.casts as f64;
                assert!(
                    (0.005..0.015).contains(&rate),
                    "L{level} +{gap}: {} of {}",
                    frostbolt.misses,
                    frostbolt.casts
                );
            }
        }
    }

    #[test]
    fn aggregates_casts_in_spell_order_without_counting_passive_actions() {
        let output = response(&json!({
            "raidMetrics": {"dps": {"avg": 12.5}, "parties": [{"players": [{"actions": [
                {"id": {"spellId": 7322}, "targets": [{"casts": 2, "hits": 1}, {"crits": 1}]},
                {"id": {"otherId": "OtherActionAttack"}, "targets": [{"casts": 3, "misses": 1}]},
                {"id": {"spellId": 7322, "tag": 1}, "targets": [{"casts": 1, "misses": 1}]},
                {"id": {"spellId": 7268}, "targets": [{"hits": 4}]}
            ]}]}]}
        }));
        assert_eq!(
            serde_json::to_value(output).unwrap(),
            json!({"dps": 12.5, "error": null, "casts": [
                {"spell_id": 0, "casts": 3, "hits": 0, "crits": 0, "misses": 1},
                {"spell_id": 7322, "casts": 3, "hits": 1, "crits": 1, "misses": 1}
            ]})
        );
    }

    #[test]
    fn normalizes_errors_and_zero_dps() {
        let error = simulate(br#"{"class":"mage","level":9}"#).err().unwrap();
        assert_eq!(
            serde_json::to_value(Response::from(error)).unwrap(),
            json!({"dps": null, "error": {"code": "level", "message": "level must be 10..=60"}, "casts": []})
        );
        assert_eq!(
            serde_json::to_value(response(&json!({"raidMetrics": {"dps": {}}}))).unwrap(),
            json!({"dps": 0.0, "error": null, "casts": []})
        );
    }

    /// Runs the CLI request with a priest's Power Infusion at the first free GCD after 1 second.
    /// The request format has no raid buffs, and preparing a levelling character marks the
    /// priest's spell unlearned, so the probe adds the buff to the request and its cast to the
    /// prepared character.
    fn simulate_with_power_infusion(request: &Value) -> Response {
        let request: translate::Request = serde_json::from_value(request.clone()).unwrap();
        let (mut request, auto_attack) = request.to_protojson().unwrap();
        request["raid"]["parties"][0]["players"][0]["buffs"] = json!({"powerInfusions": 1});
        let bytes = serde_json::to_vec(&request).unwrap();
        let mut prepared =
            forever_engine::levelling::prepare_request(&bytes, "forever-sim", auto_attack, false)
                .unwrap();
        let spell = prepared
            .player
            .spells
            .iter_mut()
            .find(|spell| {
                spell
                    .action_id
                    .as_ref()
                    .is_some_and(|id| id.spell_id == 10060)
            })
            .unwrap();
        spell.flags.retain(|flag| flag != "SpellFlagUnlearned");
        prepared.player.major_cooldowns.push(MajorCooldown {
            action_id: spell.action_id.clone().unwrap(),
            priority: 0,
            kind: vec!["dps".into()],
            timings_ns: vec![1_000_000_000],
            spell: None,
        });
        let Gated::Simulated(report) = simulate_prepared_gated(&prepared).unwrap() else {
            panic!("the probe was refused");
        };
        response(&report.result)
    }

    /// CCP-1458: the fork's Corruption kept its old snapshot on a recast and restarted its tick
    /// timer, so a rotation refreshing it for Power Infusion's 20% cast six times in 8 seconds
    /// and never ticked. Two ticks of the fork's 14.3 land by 8 seconds, at 17.16 under the buff.
    #[test]
    fn corruption_refreshed_for_power_infusion_still_ticks() {
        let request = json!({
            "class": "warlock", "level": 14, "talents_string": "005", "seed": 42,
            "iterations": 1, "fight_length": 8,
            "rotation": [
                {"action": {"autocastOtherCooldowns": {}}},
                {"action": {
                    "condition": {"cmp": {
                        "op": "OpGt",
                        "lhs": {"dotPercentIncrease": {"spellId": {"spellId": 6222}}},
                        "rhs": {"const": {"val": "0.15"}}
                    }},
                    "castSpell": {"spellId": {"spellId": 6222}}
                }}
            ]
        });
        let plain = simulate(request.to_string().as_bytes()).unwrap();
        let infused = simulate_with_power_infusion(&request);
        for (result, tick) in [(plain, 14.3), (infused, 17.16)] {
            let corruption = result.casts.iter().find(|c| c.spell_id == 6222).unwrap();
            let damage = result.dps.unwrap() * 8.0;
            println!("{damage:.3} damage by 8s in {} casts", corruption.casts);
            assert!((damage - 2.0 * tick).abs() < 0.01, "{damage} damage");
            assert!(corruption.casts <= 2, "{} casts", corruption.casts);
        }
    }

    /// A Warrior request, with a one-hand weapon and shield at 60, casting `spells` in order.
    fn warrior(level: u32, spells: &[u32], extra: Value) -> Value {
        let mut request = json!({
            "class": "warrior", "spec": "protection", "level": level,
            "iterations": 200, "fight_length": 60,
            "rotation": spells.iter().map(|id| {
                json!({"action": {"castSpell": {"spellId": {"spellId": id}}}})
            }).collect::<Vec<_>>()
        });
        if level == 60 {
            request["gear"] = json!([18832, 17106]);
        }
        for (field, value) in extra.as_object().unwrap() {
            request[field] = value.clone();
        }
        request
    }

    fn run(request: &Value) -> Response {
        simulate(request.to_string().as_bytes()).unwrap()
    }

    fn casts(response: &Response, spell: u32) -> u64 {
        response
            .casts
            .iter()
            .filter(|cast| cast.spell_id == spell)
            .map(|cast| cast.casts)
            .sum()
    }

    /// Revenge (6572 at 20, 11601 at 60) answers a block, dodge or parry, so it needs the swing.
    #[test]
    fn a_swinging_target_deals_damage_and_opens_revenge() {
        for (level, revenge, low, high) in [(20, 6572, 20, 30), (60, 11601, 300, 400)] {
            let swing = |min: u32, max: u32| json!({"target_swing": {"min_damage": min, "max_damage": max, "speed": 2.0}});
            let still = run(&warrior(level, &[71, revenge], json!({"targets": 1})));
            let hit = run(&warrior(level, &[71, revenge], swing(low, high)));
            let harder = run(&warrior(level, &[71, revenge], swing(low * 2, high * 2)));
            assert_eq!(still.dtps, Some(0.0), "L{level}");
            assert_eq!(casts(&still, revenge), 0, "L{level}");
            assert!(casts(&hit, revenge) > 0, "L{level}");
            assert!(hit.dtps > Some(0.0), "L{level}");
            assert!(harder.dtps > hit.dtps, "L{level}");
        }
    }

    #[test]
    fn a_swing_is_translated_to_the_engines_minimum_and_spread() {
        let request: translate::Request = serde_json::from_value(json!({
            "class": "warrior", "level": 20, "targets": 2,
            "target_swing": {"min_damage": 20, "max_damage": 30, "speed": 1.5}
        }))
        .unwrap();
        let (data, _) = request.to_protojson().unwrap();
        let targets = data["encounter"]["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 2);
        for target in targets {
            assert_eq!(target["minBaseDamage"], 20.0);
            assert_eq!(target["damageSpread"], 0.5);
            assert_eq!(target["swingSpeed"], 1.5);
            assert_eq!(target["tankIndex"], 0);
        }
        assert_eq!(
            data["raid"]["tanks"],
            json!([{"type": "Player", "index": 0}])
        );
    }

    #[test]
    fn defensive_stance_makes_more_threat_than_battle_stance() {
        for level in [20, 60] {
            let threat = |stance| run(&warrior(level, &[stance], json!({"targets": 1}))).tps;
            assert!(threat(71) > threat(2457), "L{level}");
        }
    }

    /// `forever-sim` still refuses the talent, so the probe adds it to the translated request.
    /// The engine names the cast by its strike, 12723.
    #[test]
    fn sweeping_strikes_needs_the_second_target() {
        let layout = forever_engine::levelling::talent_layout("ClassWarrior").unwrap();
        let arms: String = layout[0]
            .iter()
            .map(|slot| {
                if slot.name == "Sweeping Strikes" {
                    '1'
                } else {
                    '0'
                }
            })
            .collect();
        assert!(arms.contains('1'));
        let sweeping = |targets: u32, talents: &str| {
            let request = warrior(60, &[2457, 12723], json!({"targets": targets}));
            let request: translate::Request = serde_json::from_value(request).unwrap();
            let (mut request, auto_attack) = request.to_protojson().unwrap();
            request["raid"]["parties"][0]["players"][0]["talentsString"] = json!(talents);
            let bytes = serde_json::to_vec(&request).unwrap();
            let prepared = forever_engine::levelling::prepare_request(
                &bytes,
                "forever-sim",
                auto_attack,
                false,
            )
            .unwrap();
            let Gated::Simulated(report) = simulate_prepared_gated(&prepared).unwrap() else {
                panic!("the probe was refused");
            };
            response(&report.result)
        };
        let dps = |targets| (sweeping(targets, "").dps, sweeping(targets, &arms).dps);
        let (one, two) = (dps(1), dps(2));
        println!("without and with the talent: one target {one:?}, two targets {two:?}");
        assert!(casts(&sweeping(2, &arms), 12723) > 0);
        assert_eq!(one.0, one.1);
        assert!(two.1 > two.0);
    }

    #[test]
    fn refuses_impossible_targets_by_name() {
        let swing = |min: f64, max: f64, speed: f64| json!({"target_swing": {"min_damage": min, "max_damage": max, "speed": speed}});
        for (extra, code, reason) in [
            (json!({"targets": 0}), "targets", "targets must be 1..=5"),
            (json!({"targets": 6}), "targets", "targets must be 1..=5"),
            (json!({"targets": -1}), "request", "invalid value"),
            (swing(0.0, 5.0, 2.0), "target_swing", "min_damage"),
            (swing(-1.0, 5.0, 2.0), "target_swing", "min_damage"),
            (swing(9.0, 5.0, 2.0), "target_swing", "max_damage"),
            (swing(1.0, 5.0, 0.0), "target_swing", "speed"),
            (swing(1.0, 5.0, -2.0), "target_swing", "speed"),
            (swing(1.0, 5.0, 61.0), "target_swing", "speed"),
            (
                json!({"target_swing": {"min_damage": 1, "max_damage": 5}}),
                "request",
                "missing field `speed`",
            ),
            (
                json!({"target_swing": {"min_damage": 1, "max_damage": 5, "speed": 2, "miss": 1}}),
                "request",
                "unknown field `miss`",
            ),
        ] {
            let error = simulate(warrior(20, &[], extra.clone()).to_string().as_bytes())
                .err()
                .unwrap();
            assert_eq!(error.code, code, "{extra}");
            assert!(error.message.contains(reason), "{extra}: {}", error.message);
        }
    }

    #[test]
    fn a_request_that_does_not_describe_its_targets_reads_as_before() {
        let output = serde_json::to_value(run(&warrior(20, &[], json!({})))).unwrap();
        let fields: Vec<_> = output.as_object().unwrap().keys().collect();
        assert_eq!(fields, ["casts", "dps", "error"]);
    }
}
