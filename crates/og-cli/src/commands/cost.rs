//! `og cost [project] --off "<og run options>" [--on "<og run options>"]
//! [--runs N] [--ticks A..B] [--json] [-- <og run options for both>]`: what
//! a feature costs the real frame, measured as the difference of the GPU
//! frame's span (the trace's `gpu frame N`: its first timestamp to its
//! last) with it and without it. A pass's own timestamps cannot say it:
//! passes the GPU runs at once share their time, and on Metal a pass is in
//! flight long before it runs (frame/timing.rs in og-render).
//!
//! It runs the project `N` times a side (at least 4, default 4) with
//! `og run --trace`, the sides alternating in pairs, on then off, then off
//! then on, so a machine growing busier or cooler moves both alike. The
//! options a side adds turn the feature on or off (a `--setup` action or
//! `--commands` the game answers); the options after `--` go to every
//! run (`--size`, `--commands` that hold the camera, `--no-check`). Each
//! run is read over the frames the GPU began between the starts of ticks
//! `A` and `B` (default: from tick 60 to the run's end): its median frame
//! span. Each side reports the median of its runs' medians, their range,
//! the frames read and the machine's load average (1 minute) as each run
//! began; the cost is the on side's median less the off side's, with the
//! range the runs allow. A run without GPU timestamps has no frame span:
//! the command says so and stops.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: og cost [project] --off \"<og run options>\" [--on \"<og run options>\"] [--runs N] [--ticks A..B] [--json] [-- <og run options for both>]";

/// Runs a side takes at the least.
const MIN_RUNS: usize = 4;
/// The first tick read without `--ticks`: the first second's loads and
/// compiles are not the frame.
const FIRST_TICK: u64 = 60;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CostReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// `og run` options turning the feature off (required).
    #[serde(default)]
    pub off: Option<String>,
    /// `og run` options turning the feature on.
    #[serde(default)]
    pub on: Option<String>,
    /// Runs per side (at least 4, default 4).
    #[serde(default)]
    pub runs: Option<usize>,
    /// Tick interval `A..B` to read GPU frame spans over.
    #[serde(default)]
    pub ticks: Option<String>,
    /// Common `og run` options passed after `--` to every run.
    #[serde(default)]
    pub passthrough: Vec<String>,
}

pub struct CostAction;

impl Action for CostAction {
    type Req = CostReq;
    type Resp = Value;

    const NAME: &'static str = "cost";
    const CLI_PATH: &'static str = "cost";
    const SUMMARY: &'static str = "Measure the frame cost of an authored feature";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const ACCEPTS_PASSTHROUGH: bool = true;
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: CostReq) -> Result<ActionOutput<Value>, OgCliError> {
        let off_raw = req.off.as_deref().ok_or_else(|| {
            OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("--off is required: what turns the feature off. {USAGE}"),
            )
        })?;
        let runs_count = req.runs.unwrap_or(MIN_RUNS);
        if runs_count < MIN_RUNS {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!(
                    "--runs {runs_count}: at least {MIN_RUNS} a side, or one busy run moves the median"
                ),
            ));
        }
        let ticks = match req.ticks.as_deref() {
            None => None,
            Some(v) => {
                let (s, e) = v.split_once("..").ok_or_else(|| {
                    OgCliError::new("CLI_INVALID_ARGS", format!("--ticks {v}: A..B. {USAGE}"))
                })?;
                let parse_u64 = |t: &str| {
                    t.parse::<u64>().map_err(|_| {
                        OgCliError::new("CLI_INVALID_ARGS", format!("--ticks {v}: A..B"))
                    })
                };
                let (s, e) = (parse_u64(s)?, parse_u64(e)?);
                if s >= e {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        format!("--ticks {v}: A before B"),
                    ));
                }
                Some((s, e))
            }
        };
        let project = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx
                .root
                .clone()
                .unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let a = Args {
            project,
            on: req.on.as_deref().map(words).unwrap_or_default(),
            off: words(off_raw),
            common: req.passthrough,
            runs: runs_count,
            ticks,
            caller_cwd: ctx.caller_cwd.clone(),
        };
        let dir = std::env::temp_dir().join(format!("og-cost-{}", std::process::id()));
        std::fs::create_dir_all(&dir)
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", dir.display())))?;
        let mut runs = Vec::new();
        let mut seen = [0usize; 2];
        for on in order(a.runs) {
            let k = seen[usize::from(on)];
            seen[usize::from(on)] += 1;
            if !ctx.json && ctx.stream_to_stdout {
                eprintln!("og cost: {} run {} of {}", side(on), k + 1, a.runs);
            }
            let r = one_run(&a, on, k, &dir)
                .map_err(|e| OgCliError::new("CLI_COMMAND_FAILED", e))?;
            runs.push(r);
        }
        let rep = report(&runs, a.ticks);
        let human = text(&rep);
        Ok(ActionOutput::new(stamp_ok(rep, true)).with_human(human))
    }
}

struct Args {
    project: PathBuf,
    on: Vec<String>,
    off: Vec<String>,
    common: Vec<String>,
    runs: usize,
    ticks: Option<(u64, u64)>,
    caller_cwd: PathBuf,
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

/// One run's frames: each GPU frame's span (ms) begun between the starts
/// of ticks `from` and `to` (`to`: `None` for the run's end).
fn frame_spans(doc: &Value, from: u64, to: Option<u64>) -> Vec<f64> {
    let none = Vec::new();
    let events = doc["traceEvents"].as_array().unwrap_or(&none);
    let tick_ts = |t: u64| {
        events
            .iter()
            .find(|e| e["cat"] == "tick" && e["args"]["tick"].as_u64() == Some(t))
            .and_then(|e| e["ts"].as_i64())
    };
    let Some(start) = tick_ts(from) else {
        return Vec::new();
    };
    let end = match to {
        Some(t) => match tick_ts(t) {
            Some(e) => e,
            None => return Vec::new(),
        },
        None => i64::MAX,
    };
    events
        .iter()
        .filter(|e| {
            e["ph"] == "X"
                && e["cat"] == "gpu"
                && e["name"]
                    .as_str()
                    .is_some_and(|n| n.starts_with("gpu frame "))
        })
        .filter_map(|e| Some((e["ts"].as_i64()?, e["dur"].as_i64()?)))
        .filter(|&(ts, _)| start <= ts && ts < end)
        .map(|(_, dur)| dur as f64 / 1000.0)
        .collect()
}

fn median(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// The 1-minute load average, where the system reports one.
fn load() -> Option<f64> {
    #[cfg(unix)]
    {
        let mut l = [0f64; 3];
        // SAFETY: getloadavg writes at most the 3 doubles it is given.
        let n = unsafe { libc::getloadavg(l.as_mut_ptr(), 3) };
        (n >= 1).then_some(l[0])
    }
    #[cfg(not(unix))]
    None
}

struct Run {
    on: bool,
    median: f64,
    frames: usize,
    load: Option<f64>,
}

fn one_run(a: &Args, on: bool, k: usize, dir: &Path) -> Result<Run, String> {
    let trace: PathBuf = dir.join(format!("{}-{k}.json", if on { "on" } else { "off" }));
    let load = load();
    let exe = crate::action::cli::og_executable();
    let status = std::process::Command::new(exe)
        .current_dir(&a.caller_cwd)
        .arg("run")
        .arg(&a.project)
        .args(["--headless", "--trace"])
        .arg(&trace)
        .args(&a.common)
        .args(if on { &a.on } else { &a.off })
        .stdout(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("og cost: og run: {e}"))?;
    if !status.success() {
        return Err(format!(
            "og cost: the {} run {k} failed ({status})",
            side(on)
        ));
    }
    let text = std::fs::read(&trace).map_err(|e| format!("{}: {e}", trace.display()))?;
    let doc: Value =
        serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", trace.display()))?;
    let (from, to) = match a.ticks {
        Some((s, e)) => (s, Some(e)),
        None => (FIRST_TICK, None),
    };
    let spans = frame_spans(&doc, from, to);
    if spans.is_empty() {
        return Err(format!(
            "og cost: the {} run {k} has no GPU frame between its ticks {from} and {}: no GPU timestamps on this device (RenderCapabilities.gpuTimestamps), or the run ended first ({})",
            side(on),
            to.map_or("its end".into(), |t| t.to_string()),
            trace.display()
        ));
    }
    Ok(Run {
        on,
        median: median(&spans),
        frames: spans.len(),
        load,
    })
}

fn side(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The order of the runs: on/off pairs, every other one turned round.
fn order(runs: usize) -> Vec<bool> {
    (0..runs)
        .flat_map(|k| {
            if k % 2 == 0 {
                [true, false]
            } else {
                [false, true]
            }
        })
        .collect()
}


fn report(runs: &[Run], ticks: Option<(u64, u64)>) -> Value {
    let of = |on: bool| {
        let rs: Vec<&Run> = runs.iter().filter(|r| r.on == on).collect();
        let medians: Vec<f64> = rs.iter().map(|r| r.median).collect();
        let loads: Vec<f64> = rs.iter().filter_map(|r| r.load).collect();
        json!({
            "median": median(&medians),
            "min": medians.iter().copied().fold(f64::INFINITY, f64::min),
            "max": medians.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            "runs": rs.iter().map(|r| json!({ "median": r.median, "frames": r.frames, "load": r.load })).collect::<Vec<_>>(),
            "load": if loads.is_empty() { Value::Null } else {
                json!({ "min": loads.iter().copied().fold(f64::INFINITY, f64::min), "max": loads.iter().copied().fold(f64::NEG_INFINITY, f64::max) })
            },
        })
    };
    let (on, off) = (of(true), of(false));
    let f = |v: &Value, k: &str| v[k].as_f64().unwrap_or(f64::NAN);
    json!({
        "ticks": ticks.map(|(a, b)| json!([a, b])),
        "on": on,
        "off": off,
        "cost": {
            "median": f(&on, "median") - f(&off, "median"),
            "min": f(&on, "min") - f(&off, "max"),
            "max": f(&on, "max") - f(&off, "min"),
        },
    })
}

fn text(r: &Value) -> String {
    let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let line = |name: &str, s: &Value| {
        let load = match &s["load"] {
            Value::Null => "load unknown".to_string(),
            l => format!("load {:.1} to {:.1}", f(&l["min"]), f(&l["max"])),
        };
        let frames: Vec<String> = s["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| format!("{:.2} ({})", f(&r["median"]), r["frames"]))
            .collect();
        format!(
            "  {name:<4} median {:.2} ms, runs {:.2} to {:.2}, {load}; per run, ms (frames): {}\n",
            f(&s["median"]),
            f(&s["min"]),
            f(&s["max"]),
            frames.join(", ")
        )
    };
    let ticks = match &r["ticks"] {
        Value::Array(t) => format!("ticks {}..{}", t[0], t[1]),
        _ => format!("from tick {FIRST_TICK}"),
    };
    let c = &r["cost"];
    format!(
        "og cost: GPU frame span, median per run, {ticks}\n{}{}  cost  {:+.2} ms (on less off), the runs allow {:+.2} to {:+.2}\n",
        line("on", &r["on"]),
        line("off", &r["off"]),
        f(&c["median"]),
        f(&c["min"]),
        f(&c["max"]),
    )
}
