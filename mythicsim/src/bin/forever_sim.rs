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
}

impl From<Error> for Response {
    fn from(error: Error) -> Self {
        Self {
            dps: None,
            error: Some(error),
            casts: Vec::new(),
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

fn simulate(input: &[u8]) -> Result<Response, Error> {
    let request: translate::Request =
        serde_json::from_slice(input).map_err(|error| Error::new("request", error.to_string()))?;
    let explicit_spellbook = request.known_spells.is_some();
    let (request, auto_attack) = request.to_protojson()?;
    let bytes =
        serde_json::to_vec(&request).map_err(|error| Error::new("request", error.to_string()))?;
    let prepared = forever_engine::levelling::prepare_request(
        &bytes,
        "forever-sim",
        auto_attack,
        explicit_spellbook,
    )
    .map_err(|error| match error {
        PrepareError::Refused(refusal) => Error::new(refusal.code, refusal.reason),
        PrepareError::Invalid(message) => Error::new("request", message),
        PrepareError::Fault(message) => Error::new("prepare_fault", message),
    })?;
    match simulate_prepared_gated(&prepared)
        .map_err(|error| Error::new("simulation", error.to_string()))?
    {
        Gated::Simulated(report) => Ok(response(&report.result)),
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
    }
}

fn write_response(response: &Response, outfile: Option<PathBuf>) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(response)?;
    bytes.push(b'\n');
    match outfile {
        Some(path) => std::fs::write(path, bytes),
        None => io::stdout().lock().write_all(&bytes),
    }
}

fn main() -> ExitCode {
    let mut args = Args::default();
    let outcome = args
        .parse(std::env::args_os().skip(1))
        .and_then(|()| {
            args.read_request()
                .map_err(|error| Error::new("input", error.to_string()))
        })
        .and_then(|input| {
            std::panic::catch_unwind(|| simulate(&input))
                .unwrap_or_else(|_| Err(Error::new("simulation", "engine panicked")))
        })
        .unwrap_or_else(Response::from);
    let failed = outcome.error.is_some();
    if let Err(error) = write_response(&outcome, args.outfile) {
        let _ = write_response(
            &Response::from(Error::new("output", error.to_string())),
            None,
        );
        return ExitCode::FAILURE;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
