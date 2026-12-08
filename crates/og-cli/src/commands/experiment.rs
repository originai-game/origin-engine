//! Headless multi-seed × multi-variant parameter experiment runner (`og experiment`).
//!
//! Prepares/checks the project once, then runs `(variant × seed)` headless instances
//! (`OG_RENDERER=none`) in parallel with ephemeral probe ports, applies variant
//! `table_patch` / `set` overrides via probe, runs the scripted commands, and
//! aggregates deterministic per-variant numeric, boolean, and assertion metrics.

use crate::action::cli::og_executable;
use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::commands::probe::ProbeClient;
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExperimentReq {
    /// Deterministic RNG seeds evaluated for each variant.
    pub seeds: Vec<u64>,
    /// Parameter/table variants to sweep.
    pub variants: Vec<VariantSpec>,
    /// Command-channel script executed after applying variant overrides (e.g. `"0.1:key:Space;2.0:quit"`).
    #[serde(default)]
    pub commands: String,
    /// Optional dotted probe `read` paths (e.g. `["Tally.total"]`) collected after simulation.
    #[serde(default)]
    pub reads: Vec<String>,
    /// Optional fixed-step advance budget after commands (default 60).
    #[serde(default)]
    pub max_ticks: Option<u64>,
    /// Optional early-stop `wait_until` condition (`{ expect: "..." }` or `{ event: "..." }`).
    #[serde(default)]
    pub wait_until: Option<Value>,
    /// Parallel worker limit (defaults to min(available_parallelism, 4)).
    #[serde(default)]
    pub jobs: Option<usize>,
    /// Skip pre-run check+cook step.
    #[serde(default)]
    pub no_check: bool,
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

#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeedRunOutcome {
    pub seed: u64,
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
        "Run deterministic multi-seed × multi-variant headless simulations and aggregate metrics";
    const SCOPE: Scope = Scope::Author;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ExperimentReq,
    ) -> Result<ActionOutput<ExperimentResp>, OgCliError> {
        run_experiment(ctx, req)
    }
}

pub fn run_experiment(
    ctx: &ProjectCtx,
    req: ExperimentReq,
) -> Result<ActionOutput<ExperimentResp>, OgCliError> {
    if req.seeds.is_empty() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "experiment requires at least one seed in `seeds`",
        ));
    }
    if req.variants.is_empty() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "experiment requires at least one variant in `variants`",
        ));
    }
    let root = ctx.require_root()?.to_path_buf();
    let started = Instant::now();

    if !req.no_check {
        let package = crate::project::engine_package(Some(&root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", crate::project::NO_ENGINE))?;
        let project = crate::project::Project::open(&root)
            .map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let report = crate::check::gate(&project, &package, false)
            .map_err(|e| OgCliError::new("CLI_CHECK_ERROR", e))?;
        if !report.ok() {
            return Err(OgCliError::new(
                "CLI_CHECK_FAILED",
                format!(
                    "experiment preflight check failed with {} error(s)",
                    report.diagnostics.len()
                ),
            )
            .with_context(report.json()));
        }
        crate::cook::cook(&root, 0, false).map_err(|e| OgCliError::new("COOK_ERROR", e))?;
    }

    let default_jobs = std::thread::available_parallelism()
        .map(|n| n.get().min(4))
        .unwrap_or(2);
    let total_runs = req.variants.len() * req.seeds.len();
    let jobs = req.jobs.unwrap_or(default_jobs).max(1).min(total_runs);
    let max_ticks = req.max_ticks.unwrap_or(60);

    // Build deterministic task list `(variant_idx, seed_idx, variant, seed)`.
    let mut work: Vec<(usize, usize, VariantSpec, u64)> = Vec::with_capacity(total_runs);
    for (vi, variant) in req.variants.iter().enumerate() {
        for (si, &seed) in req.seeds.iter().enumerate() {
            work.push((vi, si, variant.clone(), seed));
        }
    }
    let queue = Arc::new(Mutex::new(work.into_iter()));
    let results: Arc<Mutex<Vec<(usize, usize, SeedRunOutcome)>>> =
        Arc::new(Mutex::new(Vec::with_capacity(total_runs)));

    let exe = og_executable();
    let commands = req.commands.clone();
    let reads = req.reads.clone();
    let wait_until = req.wait_until.clone();

    std::thread::scope(|scope| {
        for _ in 0..jobs {
            let queue = Arc::clone(&queue);
            let results = Arc::clone(&results);
            let root = root.clone();
            let exe = exe.clone();
            let commands = commands.clone();
            let reads = reads.clone();
            let wait_until = wait_until.clone();
            scope.spawn(move || {
                loop {
                    let next = {
                        let mut guard = queue.lock().unwrap_or_else(|e| e.into_inner());
                        guard.next()
                    };
                    let Some((vi, si, variant, seed)) = next else {
                        break;
                    };
                    let outcome = run_one_seed(
                        &exe,
                        &root,
                        &variant,
                        seed,
                        &commands,
                        &reads,
                        max_ticks,
                        wait_until.as_ref(),
                    );
                    results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((vi, si, outcome));
                }
            });
        }
    });

    let mut raw = results.lock().unwrap_or_else(|e| e.into_inner()).clone();
    raw.sort_by_key(|(vi, si, _)| (*vi, *si));

    let mut summaries = Vec::with_capacity(req.variants.len());
    let mut all_ok = true;
    for (vi, variant) in req.variants.iter().enumerate() {
        let seed_runs: Vec<SeedRunOutcome> = raw
            .iter()
            .filter(|(v, _, _)| *v == vi)
            .map(|(_, _, o)| o.clone())
            .collect();
        let summary = aggregate_variant(&variant.name, seed_runs);
        if summary.failed > 0 {
            all_ok = false;
        }
        summaries.push(summary);
    }

    let resp = ExperimentResp {
        ok: all_ok,
        total_runs,
        jobs,
        elapsed_ms: started.elapsed().as_millis() as u64,
        variants: summaries,
    };
    Ok(ActionOutput::new(resp).with_exit_code(if all_ok { 0 } else { 1 }))
}

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn allocate_ephemeral_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("failed to allocate port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("failed to read port: {e}"))?
        .port();
    Ok(port)
}

#[allow(clippy::too_many_arguments)]
fn run_one_seed(
    exe: &Path,
    root: &Path,
    variant: &VariantSpec,
    seed: u64,
    commands: &str,
    reads: &[String],
    max_ticks: u64,
    wait_until: Option<&Value>,
) -> SeedRunOutcome {
    match run_one_seed_inner(
        exe, root, variant, seed, commands, reads, max_ticks, wait_until,
    ) {
        Ok(outcome) => outcome,
        Err(err) => SeedRunOutcome {
            seed,
            ok: false,
            error: Some(err),
            tick: 0,
            numeric: BTreeMap::new(),
            booleans: BTreeMap::new(),
            violations: 0,
            uncovered: 0,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn run_one_seed_inner(
    exe: &Path,
    root: &Path,
    variant: &VariantSpec,
    seed: u64,
    commands: &str,
    reads: &[String],
    max_ticks: u64,
    wait_until: Option<&Value>,
) -> Result<SeedRunOutcome, String> {
    let port = allocate_ephemeral_port()?;
    let mut cmd = Command::new(exe);
    cmd.arg("run")
        .arg(root)
        .arg("--headless")
        .arg("--no-check")
        .arg("--no-render")
        .arg("--port")
        .arg(port.to_string())
        .arg("--seed")
        .arg(seed.to_string())
        .env("OG_RENDERER", "none")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn headless game: {e}"))?;
    let mut guard = ChildGuard(Some(child));

    let mut client = ProbeClient::new(port, Duration::from_secs(15), Some(root.into()));

    // Wait for probe readiness.
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if client.call("hello", json!({}), None).is_ok() {
            break;
        }
        if let Some(child) = guard.0.as_mut()
            && let Ok(Some(exit)) = child.try_wait()
        {
            let mut err_buf = String::new();
            if let Some(mut se) = child.stderr.take() {
                use std::io::Read;
                let _ = se.read_to_string(&mut err_buf);
            }
            return Err(format!(
                "headless game exited early ({exit}) on port {port} for seed {seed}: {}",
                err_buf.trim()
            ));
        }
        if Instant::now() >= deadline {
            return Err(format!("timed out waiting for probe on port {port}"));
        }
        std::thread::sleep(Duration::from_millis(40));
    }

    // Pause before applying overrides so variant patches take effect deterministically before ticking.
    let _ = client.call("pause", json!({}), None);

    for tp in &variant.table_patches {
        client.call(
            "table_patch",
            json!({
                "table": tp.table,
                "row": tp.row,
                "values": tp.values,
            }),
            None,
        )?;
    }
    for s in &variant.sets {
        client.call("set", json!({ "target": s.target, "value": s.value }), None)?;
    }

    if !commands.trim().is_empty() {
        client.call("commands", json!({ "script": commands }), None)?;
    }
    if let Some(condition) = wait_until {
        let cap = u32::try_from(max_ticks).unwrap_or(u32::MAX).max(1);
        let _ = client.call(
            "wait_until",
            json!({ "condition": condition, "maxTicks": cap }),
            None,
        )?;
    } else if max_ticks > 0 {
        let _ = client.call("advance", json!({ "steps": max_ticks }), None);
    }

    let state = client.call("state", json!({}), None)?;
    let mut read_values = Vec::with_capacity(reads.len());
    for target in reads {
        if let Ok(val) = client.call("get", json!({ "target": target }), None) {
            // `probe.get` returns `{ ok: true, value: <v> }` (or `{ ok: false, reason }`).
            // Unwrap the envelope so metrics record under `<target>` rather than `<target>.value` / `<target>.ok`.
            if let Some(ok) = val.get("ok").and_then(Value::as_bool) {
                if ok && let Some(inner) = val.get("value") {
                    read_values.push((target.as_str(), inner.clone()));
                }
            } else {
                read_values.push((target.as_str(), val));
            }
        }
    }
    let assertions = client
        .call("assertions", json!({}), None)
        .unwrap_or(Value::Null);
    let _ = client.call("commands", json!({ "script": "0:quit" }), None);
    client.close();

    // Give child a brief chance to exit cleanly before ChildGuard drops and kills it.
    if let Some(child) = guard.0.as_mut() {
        let stop_by = Instant::now() + Duration::from_millis(500);
        while Instant::now() < stop_by {
            if matches!(child.try_wait(), Ok(Some(_))) {
                guard.0 = None;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    let tick = state.get("tick").and_then(Value::as_u64).unwrap_or(0);
    let mut numeric = BTreeMap::new();
    let mut booleans = BTreeMap::new();
    flatten_metrics("", &state, &mut numeric, &mut booleans);
    for (path, val) in read_values {
        flatten_metrics(path, &val, &mut numeric, &mut booleans);
    }

    let violations = assertions
        .get("violations")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let uncovered = assertions
        .get("uncovered")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    Ok(SeedRunOutcome {
        seed,
        ok: true,
        error: None,
        tick,
        numeric,
        booleans,
        violations,
        uncovered,
    })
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
    let mut bool_buckets: BTreeMap<String, Vec<bool>> = BTreeMap::new();
    let mut violations = 0u64;
    let mut uncovered = 0u64;

    for run in &seeds {
        if !run.ok {
            continue;
        }
        violations += run.violations;
        uncovered += run.uncovered;
        for (k, &v) in &run.numeric {
            num_buckets.entry(k.clone()).or_default().push(v);
        }
        for (k, &b) in &run.booleans {
            bool_buckets.entry(k.clone()).or_default().push(b);
        }
    }

    let numeric = num_buckets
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
        .collect();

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
        runs,
        succeeded,
        failed,
        numeric,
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
