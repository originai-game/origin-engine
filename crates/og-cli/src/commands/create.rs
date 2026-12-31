//! Scaffold with the creator shipped beside the engine in a distribution
//! (or packages/create beside packages/engine in a source checkout).

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateReq {
    /// Optional target directory for the new project.
    #[serde(default)]
    pub dir: Option<String>,
    /// Display name of the project.
    #[serde(default)]
    pub name: Option<String>,
    /// Slug identifier of the project.
    #[serde(default)]
    pub id: Option<String>,
    /// One-line game premise (genre, mood, setting).
    #[serde(default)]
    pub premise: Option<String>,
    /// World form: `"2d"`, `"2.5d"`, or `"3d"`.
    #[serde(default)]
    pub form: Option<String>,
    /// Genre choice.
    #[serde(default)]
    pub genre: Option<String>,
    /// Camera view choice.
    #[serde(default)]
    pub view: Option<String>,
    /// Visual look slug (or `"none"`).
    #[serde(default)]
    pub look: Option<String>,
    /// Look variant name.
    #[serde(default)]
    pub variant: Option<String>,
    /// Target platform choice.
    #[serde(default)]
    pub platform: Option<String>,
    /// Input method choice.
    #[serde(default)]
    pub input: Option<String>,
    /// Player count / mode choice.
    #[serde(default)]
    pub players: Option<String>,
    /// Comma-separated language tags (e.g. `"en,zh"`).
    #[serde(default)]
    pub lang: Option<String>,
    /// Music style choice.
    #[serde(default)]
    pub music: Option<String>,
    /// Optional engine version pin override.
    #[serde(default)]
    pub engine: Option<String>,
    /// Overwrite skeleton files in a nonempty directory.
    #[serde(default)]
    pub force: bool,
    /// Accept inferred choices without prompting.
    #[serde(default)]
    pub no_prompt: bool,
}

pub struct CreateAction;

impl Action for CreateAction {
    type Req = CreateReq;
    type Resp = Value;

    const NAME: &'static str = "create";
    const CLI_PATH: &'static str = "create";
    const SUMMARY: &'static str = "Create a project that opens in an empty world, with no interface (og brief uiScreen starts the HUD and the menus)";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "dir",
        required: false,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: CreateReq) -> Result<ActionOutput<Value>, OgCliError> {
        let engine = project::engine_package(None)
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        let script = engine.join("../create/bin/create.ts");
        if !script.is_file() {
            return Err(OgCliError::new(
                "CLI_NO_CREATOR",
                format!(
                    "no creator at {}; reinstall the engine distribution",
                    script.display()
                ),
            ));
        }
        let mut cmd = project::bun(&engine, "../create/bin/create.ts");
        cmd.current_dir(&ctx.caller_cwd);
        if let Some(dir) = &req.dir {
            cmd.arg(ctx.resolve_caller_path(dir));
        }
        for (flag, val) in [
            ("--name", &req.name),
            ("--id", &req.id),
            ("--premise", &req.premise),
            ("--form", &req.form),
            ("--genre", &req.genre),
            ("--view", &req.view),
            ("--look", &req.look),
            ("--variant", &req.variant),
            ("--platform", &req.platform),
            ("--input", &req.input),
            ("--players", &req.players),
            ("--lang", &req.lang),
            ("--music", &req.music),
            ("--engine", &req.engine),
        ] {
            if let Some(v) = val {
                cmd.args([flag, v]);
            }
        }
        if req.force {
            cmd.arg("--force");
        }
        if req.no_prompt || !ctx.stream_to_stdout {
            cmd.arg("--no-prompt");
        }
        if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
            cmd.arg("--json");
        }
        run_bun_action(&mut cmd, ctx, &[])
    }
}
