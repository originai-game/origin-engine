//! One fixed-step host per seed. Compare only successful branches from the
//! same seed and policy; the first variant supplies the control.
use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::Instant;

mod gameplay;
mod influence;

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TablePatchSpec {
    pub table: String,
    pub row: String,
    pub values: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetOverrideSpec {
    pub target: String,
    pub value: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VariantSpec {
    pub name: String,
    #[serde(default)]
    pub table_patches: Vec<TablePatchSpec>,
    #[serde(default)]
    pub sets: Vec<SetOverrideSpec>,
    /// Replace the shared post-anchor script (empty to ablate it).
    pub commands: Option<String>,
    /// Override one policy key decision at this branch-relative tick.
    pub decision: Option<KeyStep>,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyStep {
    pub tick: u32,
    pub key: String,
    pub down: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoreEntry {
    pub value: Value,
    pub revision: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Feedback {
    /// Hold key while the numeric fact (facts.*) or instrumented probe path is below this threshold.
    pub target: String,
    pub below: f64,
    pub key: String,
    pub every_ticks: Option<std::num::NonZeroU32>,
    #[serde(default)]
    pub delay_ticks: u32,
    /// Chance of dropping a sample, paired by seed and tick (0..1).
    #[serde(default)]
    pub miss_rate: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub name: String,
    /// Privileged controller parameters set at the anchor, e.g. car.Pilot.cruise.
    /// Instrumented policies are compared separately from input-only policies.
    #[serde(default)]
    pub instrument: Vec<SetOverrideSpec>,
    /// Recorded key transitions, relative to the anchor.
    #[serde(default)]
    pub inputs: Vec<KeyStep>,
    pub feedback: Option<Feedback>,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum Anchor {
    Tick {
        tick: u32,
    },
    Event {
        event: String,
        occurrence: Option<std::num::NonZeroU32>,
        limit: u32,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExperimentReq {
    /// Deterministic RNG seeds evaluated for each variant.
    pub seeds: Vec<u32>,
    /// First variant is the paired control for each policy.
    pub variants: Vec<VariantSpec>,
    #[serde(default)]
    pub prefix: String,
    pub anchor: Option<Anchor>,
    #[serde(default)]
    pub policies: Vec<Policy>,
    /// Measure reachability, stalls and recovery until the goal or maxTicks.
    /// Unlike waitUntil, a goal missed within the budget is a measured outcome.
    pub gameplay: Option<gameplay::Gameplay>,
    /// Capture gameplay landmarks in a separate hardware replay checked against every simulation tick.
    #[serde(default)]
    pub visual: bool,
    /// Request specific branch-relative hardware replay frames instead of automatic landmarks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_ticks: Option<Vec<u32>>,
    /// Hardware replay [width, height] in pixels, default [960, 540]. Use the same viewport for every candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_size: Option<[u32; 2]>,
    /// Initial in-memory platform store, including revisions. Supply {} to collect a new store.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<BTreeMap<String, StoreEntry>>,
    /// Record step changes in these numeric facts.* or probe paths with the step's events.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<Vec<String>>,
    /// Include static source dependencies, numeric edit sites and comparison boundaries in the report.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub influence: bool,
    /// Read the unmodified numeric tuning fields at the anchor, before applying any branch changes.
    #[serde(default)]
    pub tuning: Vec<TuningField>,
    /// Command-channel script executed after applying variant overrides (e.g. `"key_down:Space;wait:2;quit"`).
    #[serde(default)]
    pub commands: String,
    /// Optional dotted probe `read` paths (e.g. `["Tally.total"]`) collected after simulation.
    #[serde(default)]
    pub reads: Vec<String>,
    /// Fixed steps after the anchor (default 60, at most PLAYTEST_MAX_TICKS).
    #[serde(default)]
    pub max_ticks: Option<u32>,
    /// Optional early-stop `wait_until` condition (`{ expect: "..." }` or `{ event: "..." }`).
    #[serde(default)]
    pub wait_until: Option<Value>,
    /// Parallel worker limit (defaults to min(available_parallelism, 4)).
    #[serde(default)]
    pub jobs: Option<usize>,
    /// Skip pre-run type check.
    #[serde(default)]
    pub no_check: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TuningField {
    pub table: String,
    pub row: String,
    pub field: String,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NumericStats {
    pub min: f64,
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
    pub mean: f64,
    pub n: usize,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BoolStats {
    pub rate: f64,
    pub true_count: usize,
    pub n: usize,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssertionAggregate {
    pub violations: u64,
    pub uncovered: u64,
    pub runs: usize,
}

#[derive(Clone, Debug, Default, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeedRunOutcome {
    pub seed: u64,
    pub status: String,
    pub evidence: Value,
    pub delta: BTreeMap<String, f64>,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub tick: u64,
    pub numeric: BTreeMap<String, f64>,
    pub booleans: BTreeMap<String, bool>,
    pub violations: u64,
    pub uncovered: u64,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VariantSummary {
    pub name: String,
    pub policy: String,
    pub paired: usize,
    pub deltas: BTreeMap<String, NumericStats>,
    pub runs: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub numeric: BTreeMap<String, NumericStats>,
    pub booleans: BTreeMap<String, BoolStats>,
    pub assertions: AssertionAggregate,
    pub seeds: Vec<SeedRunOutcome>,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentResp {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub influence: Option<Vec<influence::Node>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gameplay: Option<Value>,
    pub evidence: Value,
    pub plan: ExperimentReq,
    pub total_runs: usize,
    pub jobs: usize,
    pub elapsed_ms: u64,
    pub variants: Vec<VariantSummary>,
}

pub struct ExperimentAction;

impl Action for ExperimentAction {
    type Req = ExperimentReq;
    type Resp = ExperimentResp;

    const NAME: &'static str = "experiment";
    const CLI_PATH: &'static str = "experiment";
    const SUMMARY: &'static str =
        "Compare seeded variants and policies; gameplay measures goals, stalls, risk and recovery";
    const SCOPE: Scope = Scope::Author;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ExperimentReq,
    ) -> Result<ActionOutput<ExperimentResp>, OgCliError> {
        run_experiment(ctx, req)
    }
}

fn run_experiment(
    ctx: &ProjectCtx,
    mut req: ExperimentReq,
) -> Result<ActionOutput<ExperimentResp>, OgCliError> {
    let started = Instant::now();
    if req.visual && req.capture_ticks.is_none() && req.gameplay.is_none() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "visual requires gameplay",
        ));
    }
    if req.gameplay.is_some() && req.wait_until.is_some() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "choose gameplay.goal or waitUntil, not both",
        ));
    }
    if req.policies.is_empty() {
        req.policies.push(Policy {
            name: "fixed".into(),
            ..Default::default()
        });
    }
    let distinct = |names: Vec<&str>| {
        names.iter().all(|n| !n.trim().is_empty())
            && names
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == names.len()
    };
    if req.seeds.is_empty()
        || req.variants.is_empty()
        || req
            .seeds
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != req.seeds.len()
        || !distinct(req.variants.iter().map(|v| v.name.as_str()).collect())
        || !distinct(req.policies.iter().map(|p| p.name.as_str()).collect())
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "provide distinct seeds and unique nonempty variant and policy names",
        ));
    }
    if req
        .policies
        .iter()
        .filter_map(|p| p.feedback.as_ref())
        .any(|f| !(0.0..=1.0).contains(&f.miss_rate))
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "missRate must be in 0..1",
        ));
    }
    let prefix_ticks = match &req.anchor {
        Some(Anchor::Tick { tick }) => *tick,
        Some(Anchor::Event { limit, .. }) => *limit,
        None => 0,
    };
    let cap = og_api::consts::PLAYTEST_MAX_TICKS;
    let limit = req.max_ticks.unwrap_or(60);
    if let Some([w, h]) = req.capture_size {
        // The replay child returns base64 RGBA PNGs over one 64 MiB pipe.
        let count = req.capture_ticks.as_ref().map_or(4, Vec::len) as u64;
        if !(1..=8192).contains(&w)
            || !(1..=8192).contains(&h)
            || u64::from(w) * u64::from(h) * count > 11_000_000
        {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "captureSize requires sides in 1..8192 and at most 11 million pixels across the replay; request fewer captureTicks",
            ));
        }
    }
    if let Some(ticks) = &req.capture_ticks
        && (ticks.is_empty()
            || ticks.len() > 16
            || ticks.iter().any(|&t| t > limit)
            || ticks
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != ticks.len())
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "captureTicks requires 1..16 distinct ticks in 0..=maxTicks",
        ));
    }
    if let Some(paths) = &req.track
        && (paths.len() > 32
            || paths.iter().any(|p| p.len() > 256)
            || !distinct(paths.iter().map(String::as_str).collect()))
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "track accepts up to 32 distinct nonempty paths of at most 256 bytes",
        ));
    }
    if let Some(store) = &req.store
        && (store.len() > 1024
            || serde_json::to_vec(store).unwrap().len() > 16 << 20
            || store.keys().any(|key| {
                !(1..=64).contains(&key.len())
                    || !key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            }))
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "store accepts up to 1024 platform keys (1..64 letters, digits, '.', '_' or '-') and 16 MiB of JSON",
        ));
    }
    if req
        .variants
        .iter()
        .filter_map(|v| v.decision.as_ref())
        .any(|d| d.tick >= limit || d.key.trim().is_empty() || d.key.len() > 128)
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "decision requires a nonempty key of at most 128 bytes and a tick before maxTicks",
        ));
    }
    for script in [&req.prefix, &req.commands]
        .into_iter()
        .chain(req.variants.iter().filter_map(|v| v.commands.as_ref()))
    {
        if script.len() > 256 << 10 {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "command script exceeds 256 KiB",
            ));
        }
        let steps = og_probe::command::parse(script)
            .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e.to_string()))?;
        if steps.len() > 8192 || steps.iter().any(|s| s.at > f64::from(cap) * 2.0) {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "command schedule exceeds 8192 steps or the experiment time budget",
            ));
        }
    }
    if prefix_ticks > cap || req.max_ticks.is_some_and(|ticks| ticks > cap) {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!("anchor and branch budgets may each be at most {cap} ticks"),
        ));
    }
    let p = project::Project::open(ctx.require_root()?)
        .map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
    let package = project::engine_package(Some(&p.root))
        .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
    // `experiment --json` is a single report, not `run`'s NDJSON stream.
    let quiet = ProjectCtx {
        stream_to_stdout: false,
        ..ctx.clone()
    };
    let mut events = Vec::new();
    let bundle = crate::run::prepare_with_ctx(&p, &package, !req.no_check, &quiet, &mut events)
        .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e).with_context(json!(events)))?;
    let available = std::thread::available_parallelism().map_or(2, usize::from);
    let jobs = req
        .jobs
        .unwrap_or(4)
        .clamp(1, req.seeds.len().min(available));
    let width = req.variants.len() * req.policies.len();
    let mut columns = vec![Vec::new(); width];
    // Source analysis belongs to the report, not the per-seed worker protocol.
    let influence = std::mem::take(&mut req.influence);
    let plan = serde_json::to_vec(&req).unwrap();
    req.influence = influence;
    let run = |seed: u32| -> Result<Vec<Value>, String> {
        let mut child = project::bun(&package, "src/node/experiment.ts")
            .current_dir(&p.root)
            .arg(&bundle)
            .arg(seed.to_string())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let sent = std::io::Write::write_all(&mut child.stdin.take().unwrap(), &plan);
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned());
        }
        sent.map_err(|e| e.to_string())?;
        let rows: Vec<Value> = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        if rows.len() != width
            || rows.iter().any(|r| {
                r["status"].as_str().is_none()
                    || (r["status"] == "complete"
                        && (!r["violations"].is_u64()
                            || !r["uncovered"].is_u64()
                            || (req.store.is_some() && !r["store"].is_object())
                            || (req.track.is_some() && !r["changes"].is_array())
                            || ((req.visual || req.capture_ticks.is_some())
                                && !r["frames"].is_array())
                            || !r["metrics"].is_object()))
            })
        {
            return Err("incomplete experiment worker output".into());
        }
        Ok(rows)
    };
    for batch in req.seeds.chunks(jobs) {
        std::thread::scope(|s| {
            let workers: Vec<_> = batch
                .iter()
                .map(|&seed| (seed, s.spawn(move || run(seed))))
                .collect();
            for (seed, worker) in workers {
                let rows = worker
                    .join()
                    .unwrap()
                    .unwrap_or_else(|e| vec![json!({"status":"invalid","error":e}); width]);
                for (column, mut row) in columns.iter_mut().zip(rows) {
                    let mut result = SeedRunOutcome {
                        seed: seed.into(),
                        status: row["status"].as_str().unwrap().into(),
                        tick: row["tick"].as_u64().unwrap_or_default(),
                        error: row["error"].as_str().map(str::to_owned),
                        ..Default::default()
                    };
                    result.ok = result.status == "complete";
                    if result.ok {
                        flatten_metrics(
                            "",
                            &row["metrics"].take(),
                            &mut result.numeric,
                            &mut result.booleans,
                        );
                        result.violations = row["violations"].as_u64().unwrap();
                        result.uncovered = row["uncovered"].as_u64().unwrap();
                    }
                    result.evidence = row;
                    column.push(result);
                }
            }
        });
    }
    let mut variants = Vec::new();
    let mut iter = columns.into_iter();
    for policy in &req.policies {
        let control = iter.next().unwrap();
        let first = variants.len();
        for variant in &req.variants[1..] {
            let mut runs = iter.next().unwrap();
            let mut paired = 0;
            for (a, b) in control.iter().zip(&mut runs) {
                if a.ok && b.ok {
                    paired += 1;
                    for (key, value) in &b.numeric {
                        if let Some(base) = a.numeric.get(key) {
                            b.delta.insert(key.clone(), value - base);
                        }
                    }
                    for (key, value) in &b.booleans {
                        if let Some(base) = a.booleans.get(key) {
                            b.delta
                                .insert(key.clone(), f64::from(*value) - f64::from(*base));
                        }
                    }
                }
            }
            let mut summary = aggregate_variant(&variant.name, runs);
            summary.policy.clone_from(&policy.name);
            summary.paired = paired;
            variants.push(summary);
        }
        let mut base = aggregate_variant(&req.variants[0].name, control);
        base.policy.clone_from(&policy.name);
        variants.insert(first, base);
    }
    let ok = variants.iter().all(|v| v.failed == 0);
    let coverage = if ok {
        "complete"
    } else if variants.iter().any(|v| v.succeeded > 0) {
        "partial"
    } else {
        "error"
    };
    Ok(ActionOutput::new(ExperimentResp {
        ok,
        influence: req.influence.then(|| influence::index(&p.root)),
        gameplay: req
            .gameplay
            .as_ref()
            .map(|_| gameplay::report(&req, &variants)),
        evidence: super::evidence::receipt(
            "simulation",
            "experiment.variants",
            &req,
            &variants,
            coverage,
        ),
        total_runs: width * req.seeds.len(),
        jobs,
        elapsed_ms: started.elapsed().as_millis() as u64,
        variants,
        plan: req,
    })
    .with_exit_code(if ok { 0 } else { 1 }))
}

fn flatten_metrics(
    prefix: &str,
    val: &Value,
    numeric: &mut BTreeMap<String, f64>,
    booleans: &mut BTreeMap<String, bool>,
) {
    match val {
        Value::Number(n) => {
            if let Some(f) = n.as_f64()
                && f.is_finite()
                && !prefix.is_empty()
            {
                numeric.insert(prefix.to_owned(), f);
            }
        }
        Value::Bool(b) => {
            if !prefix.is_empty() {
                booleans.insert(prefix.to_owned(), *b);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_metrics(&next, v, numeric, booleans);
            }
        }
        _ => {}
    }
}

fn aggregate_variant(name: &str, seeds: Vec<SeedRunOutcome>) -> VariantSummary {
    let runs = seeds.len();
    let succeeded = seeds.iter().filter(|s| s.ok).count();
    let failed = runs - succeeded;

    let mut num_buckets: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut deltas: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut bool_buckets: BTreeMap<String, Vec<bool>> = BTreeMap::new();
    let mut violations = 0u64;
    let mut uncovered = 0u64;

    for run in &seeds {
        if !run.ok {
            continue;
        }
        violations += run.violations;
        uncovered += run.uncovered;
        for (k, &v) in &run.delta {
            deltas.entry(k.clone()).or_default().push(v);
        }
        for (k, &v) in &run.numeric {
            num_buckets.entry(k.clone()).or_default().push(v);
        }
        for (k, &b) in &run.booleans {
            bool_buckets.entry(k.clone()).or_default().push(b);
        }
    }

    let stats = |buckets: BTreeMap<String, Vec<f64>>| {
        buckets
            .into_iter()
            .map(|(k, mut vals)| {
                vals.sort_by(|a, b| a.total_cmp(b));
                let n = vals.len();
                let min = vals[0];
                let max = vals[n - 1];
                let mean = vals.iter().sum::<f64>() / (n as f64);
                let p50 = percentile(&vals, 0.50);
                let p95 = percentile(&vals, 0.95);
                (
                    k,
                    NumericStats {
                        min,
                        p50,
                        p95,
                        max,
                        mean,
                        n,
                    },
                )
            })
            .collect()
    };

    let booleans = bool_buckets
        .into_iter()
        .map(|(k, vals)| {
            let n = vals.len();
            let true_count = vals.into_iter().filter(|&b| b).count();
            let rate = true_count as f64 / (n as f64);
            (
                k,
                BoolStats {
                    rate,
                    true_count,
                    n,
                },
            )
        })
        .collect();

    VariantSummary {
        name: name.to_owned(),
        policy: String::new(),
        paired: 0,
        deltas: stats(deltas),
        runs,
        succeeded,
        failed,
        numeric: stats(num_buckets),
        booleans,
        assertions: AssertionAggregate {
            violations,
            uncovered,
            runs: succeeded,
        },
        seeds,
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_variant_computes_deterministic_quantiles_and_rates() {
        let mk = |seed: u64, score: f64, won: bool, violations: u64| SeedRunOutcome {
            seed,
            ok: true,
            error: None,
            tick: 60,
            numeric: BTreeMap::from([("score".into(), score)]),
            booleans: BTreeMap::from([("won".into(), won)]),
            violations,
            uncovered: 0,
            ..Default::default()
        };
        let summary = aggregate_variant(
            "buffed",
            vec![
                mk(1, 10.0, false, 0),
                mk(2, 20.0, true, 1),
                mk(3, 30.0, true, 0),
            ],
        );
        assert_eq!(summary.runs, 3);
        assert_eq!(summary.succeeded, 3);
        assert_eq!(summary.numeric["score"].min, 10.0);
        assert_eq!(summary.numeric["score"].p50, 20.0);
        assert_eq!(summary.numeric["score"].max, 30.0);
        assert_eq!(summary.numeric["score"].mean, 20.0);
        assert_eq!(summary.booleans["won"].true_count, 2);
        assert_eq!(summary.assertions.violations, 1);
    }
}
