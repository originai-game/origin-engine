//! `og replay record` and `og replay compare`: cross-version deterministic replay.

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayRecordReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Output trace JSON path.
    pub out: String,
    /// Inline command script (`action[:args];...`).
    #[serde(default)]
    pub commands: Option<String>,
    /// Path to a command script file.
    #[serde(default)]
    pub commands_file: Option<String>,
    /// Number of ticks to simulate.
    #[serde(default)]
    pub ticks: Option<u64>,
    /// RNG seed.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Fixed UTC clock timestamp in milliseconds.
    #[serde(default)]
    pub clock: Option<i64>,
    /// Locale tag.
    #[serde(default)]
    pub locale: Option<String>,
    /// Platform fake service script JSON path.
    #[serde(default)]
    pub platform_fake: Option<String>,
    /// Recorded platform journal JSON path.
    #[serde(default)]
    pub platform_journal: Option<String>,
    /// Keyframe snapshot interval in ticks (default 30).
    #[serde(default)]
    pub keyframe_every: Option<u64>,
    /// Recorded uncooked-load journal JSON path.
    #[serde(default)]
    pub loads: Option<String>,
    /// Content base directory for `og.load.data`.
    #[serde(default)]
    pub content: Option<String>,
    /// Skip the project's type check.
    #[serde(default)]
    pub no_check: bool,
}

pub struct ReplayRecordAction;

impl Action for ReplayRecordAction {
    type Req = ReplayRecordReq;
    type Resp = Value;

    const NAME: &'static str = "replay.record";
    const CLI_PATH: &'static str = "replay record";
    const SUMMARY: &'static str = "Record a deterministic replay trace";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ReplayRecordReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        if req.commands.is_none() && req.commands_file.is_none() {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "og replay record needs --commands or --commands-file",
            ));
        }
        let dir = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let p = Project::open(&dir).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        if let Some(n) = project::pin_notice(&p, &package) {
            eprintln!("og replay: {n}");
        }
        let mut quiet_ctx = ctx.clone();
        quiet_ctx.json = false;
        let mut events = Vec::new();
        let bundle =
            crate::run::prepare_with_ctx(&p, &package, !req.no_check, &quiet_ctx, &mut events)
                .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;

        let out = ctx.resolve_caller_path(&req.out);
        let entry = p.entry.strip_prefix(&p.root).unwrap_or(&p.entry);
        let mut cmd = project::bun(&package, "src/node/replay.ts");
        cmd.current_dir(&p.root)
            .arg("--entry")
            .arg(&bundle)
            .arg("--record")
            .arg(&out)
            .arg("--project-entry")
            .arg(entry.to_string_lossy().replace('\\', "/"));
        if p.manifest {
            cmd.arg("--root").arg(&p.root);
        }
        if let Some(v) = &req.commands {
            cmd.args(["--commands", v]);
        }
        if let Some(v) = &req.commands_file {
            let path = ctx.resolve_caller_path(v);
            std::fs::read_to_string(&path).map_err(|e| {
                OgCliError::new("CLI_IO_ERROR", format!("--commands-file {v}: {e}"))
            })?;
            cmd.arg("--commands-file").arg(&path);
        }
        if let Some(v) = req.ticks {
            cmd.args(["--ticks", &v.to_string()]);
        }
        if let Some(v) = req.seed {
            cmd.args(["--seed", &v.to_string()]);
        }
        if let Some(v) = req.clock {
            cmd.args(["--clock", &v.to_string()]);
        }
        if let Some(v) = &req.locale {
            cmd.args(["--locale", v]);
        }
        if let Some(v) = &req.platform_fake {
            cmd.arg("--platform-fake").arg(ctx.resolve_caller_path(v));
        }
        if let Some(v) = &req.platform_journal {
            cmd.arg("--platform-journal")
                .arg(ctx.resolve_caller_path(v));
        }
        if let Some(v) = req.keyframe_every {
            cmd.args(["--keyframe-every", &v.to_string()]);
        }
        if let Some(v) = &req.loads {
            cmd.arg("--loads").arg(ctx.resolve_caller_path(v));
        }
        if let Some(v) = &req.content {
            cmd.arg("--content").arg(ctx.resolve_caller_path(v));
        }
        if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
            cmd.arg("--json");
        }
        run_bun_action(&mut cmd, ctx, &[])
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayCompareReq {
    /// Recorded replay trace JSON path.
    pub trace: String,
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Content base directory for `og.load.data`.
    #[serde(default)]
    pub content: Option<String>,
    /// Skip the project's type check.
    #[serde(default)]
    pub no_check: bool,
}

pub struct ReplayCompareAction;

impl Action for ReplayCompareAction {
    type Req = ReplayCompareReq;
    type Resp = Value;

    const NAME: &'static str = "replay.compare";
    const CLI_PATH: &'static str = "replay compare";
    const SUMMARY: &'static str = "Compare a replay trace against the current engine";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[
        PositionalArg {
            field: "trace",
            required: true,
            variadic: false,
        },
        PositionalArg {
            field: "input",
            required: false,
            variadic: false,
        },
    ];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(1);

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ReplayCompareReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let trace = ctx.resolve_caller_path(&req.trace);
        let dir = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let mut p = Project::open(&dir).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let entry = trace_entry(&trace).map_err(|e| OgCliError::new("CLI_REPLAY_ERROR", e))?;
        p.entry = p.root.join(entry);
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        if let Some(n) = project::pin_notice(&p, &package) {
            eprintln!("og replay: {n}");
        }
        let mut quiet_ctx = ctx.clone();
        quiet_ctx.json = false;
        let mut events = Vec::new();
        let bundle =
            crate::run::prepare_with_ctx(&p, &package, !req.no_check, &quiet_ctx, &mut events)
                .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
        let mut cmd = project::bun(&package, "src/node/replay.ts");
        cmd.current_dir(&p.root)
            .arg("--entry")
            .arg(&bundle)
            .arg("--compare")
            .arg(&trace);
        if p.manifest {
            cmd.arg("--root").arg(&p.root);
        }
        if let Some(v) = &req.content {
            cmd.arg("--content").arg(ctx.resolve_caller_path(v));
        }
        if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
            cmd.arg("--json");
        }
        run_bun_action(&mut cmd, ctx, &[])
    }
}

/// The trace's entry, relative to its project.
fn trace_entry(trace: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(trace).map_err(|e| format!("{}: {e}", trace.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", trace.display()))?;
    if v["kind"] != "og-replay" {
        return Err(format!("{} is not an og replay trace", trace.display()));
    }
    v["project"]["entry"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{} names no project entry", trace.display()))
}
