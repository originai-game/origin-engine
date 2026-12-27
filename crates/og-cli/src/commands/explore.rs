//! `og explore [project] [--seconds S] [--ticks N] [--memory MB] [--jobs N]
//! [--seed S] [--horizon T] [--out DIR] [--web auto|on|off] [--first] [--no-shrink] [--no-check] [--json]`

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExploreReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Time budget in seconds.
    #[serde(default)]
    pub seconds: Option<f64>,
    /// Tick budget.
    #[serde(default)]
    pub ticks: Option<u64>,
    /// Memory budget in megabytes.
    #[serde(default)]
    pub memory: Option<u64>,
    /// Parallel search worker count.
    #[serde(default)]
    pub jobs: Option<u32>,
    /// Random seed.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Search horizon in ticks.
    #[serde(default)]
    pub horizon: Option<u64>,
    /// Output directory (default `<project>/og-out/explore`).
    #[serde(default)]
    pub out: Option<String>,
    /// Web host verification mode: `"auto"`, `"on"`, or `"off"`.
    #[serde(default)]
    pub web: Option<String>,
    /// Stop on the first finding.
    #[serde(default)]
    pub first: bool,
    /// Disable counterexample shrinking.
    #[serde(default)]
    pub no_shrink: bool,
    /// Search without the type check.
    #[serde(default)]
    pub no_check: bool,
}

pub struct ExploreAction;

impl Action for ExploreAction {
    type Req = ExploreReq;
    type Resp = Value;

    const NAME: &'static str = "explore";
    const CLI_PATH: &'static str = "explore";
    const SUMMARY: &'static str = "Search game states for invariant failures and uncovered sites";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: ExploreReq) -> Result<ActionOutput<Value>, OgCliError> {
        let dir = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let p = Project::open(&dir).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        if let Some(n) = project::pin_notice(&p, &package) {
            eprintln!("og explore: {n}");
        }
        let mut events = Vec::new();
        let bundle = crate::run::prepare_with_ctx(&p, &package, !req.no_check, ctx, &mut events)
            .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
        let out = req.out.as_deref().map_or_else(
            || p.root.join("og-out").join("explore"),
            |o| ctx.resolve_caller_path(o),
        );
        let mut cmd = project::bun(&package, "src/node/explore.ts");
        cmd.current_dir(&p.root)
            .arg("--entry")
            .arg(&bundle)
            .arg("--out")
            .arg(&out)
            .arg("--project")
            .arg(if p.manifest { &p.root } else { &p.entry });
        if p.manifest {
            cmd.arg("--root").arg(&p.root);
        }
        if let Some(v) = req.seconds {
            cmd.args(["--seconds", &v.to_string()]);
        }
        if let Some(v) = req.ticks {
            cmd.args(["--ticks", &v.to_string()]);
        }
        if let Some(v) = req.memory {
            cmd.args(["--memory", &v.to_string()]);
        }
        if let Some(v) = req.jobs {
            cmd.args(["--jobs", &v.to_string()]);
        }
        if let Some(v) = req.seed {
            cmd.args(["--seed", &v.to_string()]);
        }
        if let Some(v) = req.horizon {
            cmd.args(["--horizon", &v.to_string()]);
        }
        if let Some(v) = &req.web {
            cmd.args(["--web", v]);
        }
        if req.first {
            cmd.arg("--first");
        }
        if req.no_shrink {
            cmd.arg("--no-shrink");
        }
        if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
            cmd.arg("--json");
        }
        cmd.env("OG_EXPLORE_OG", crate::action::cli::og_executable());
        let mut result = run_bun_action(&mut cmd, ctx, &[])?;
        if !events.is_empty() {
            events.extend(result.events);
            result.events = events;
        }
        Ok(result)
    }
}
