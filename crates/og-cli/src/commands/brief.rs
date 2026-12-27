//! Requests for asset generators, using the knowledge package's one brief
//! implementation. This command never generates or installs an asset.

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BriefReq {
    /// What to draw: `scene` (the place a scene plays in, to design first: what is asked for, then what such a picture holds with the entries of `og api show` that draw each), `uiScreen` (a whole screen, to design first), `uiPart` and `uiState` (its pieces), `sprite`, `prop`, `character`, `icon`, `logo`, `keyArt`, `texture`, `effect` (one beat of a visual effect, over a picture of the game given as --reference: key art, a render or a screenshot: one image each for its gathering, the instant it strikes, its burst and what it leaves, which `og preview vfx --keys` then sets over the effect), `effectPart` (one flame, puff, slash or crack to build it from, grey on black: read it with `channel: "red"` in file.effect's `main` and colour it with `ramp`) or another art kind (a wrong one lists them all); or `audio`, or `materials`.
    pub target: String,
    /// Subject description (or material library `.ts` path for `"materials"`).
    #[serde(default)]
    pub subject: Option<String>,
    /// Reference image paths for art briefs.
    #[serde(default)]
    pub reference: Vec<String>,
    /// Physical scale in metres for art briefs.
    #[serde(default)]
    pub metres: Option<f64>,
    /// Aspect ratio (`W:H`) for art briefs.
    #[serde(default)]
    pub aspect: Option<String>,
    /// Size of a `uiPart` or `uiState` (`WxH`) in the pixels of a pixel-art look.
    #[serde(default)]
    pub pixels: Option<String>,
    /// Audio role for `"audio"` briefs.
    #[serde(default)]
    pub role: Option<String>,
    /// Premise line for `"audio"` briefs.
    #[serde(default)]
    pub premise: Option<String>,
    /// Look preset slug (e.g. `"pixel"`, `"anime"`) instead of a project look.
    #[serde(default)]
    pub look: Option<String>,
    /// Variant of the `--look` preset.
    #[serde(default)]
    pub variant: Option<String>,
    /// Mood override (`--look` or `"audio"` brief).
    #[serde(default)]
    pub mood: Option<String>,
}

pub struct BriefAction;

impl Action for BriefAction {
    type Req = BriefReq;
    type Resp = Value;

    const NAME: &'static str = "brief";
    const CLI_PATH: &'static str = "brief";
    const SUMMARY: &'static str = "Prompt for drawing a thing before building it: a scene and what draws each thing in it, a screen, each beat of an effect, a character, a texture; or a sound";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[
        PositionalArg {
            field: "target",
            required: true,
            variadic: false,
        },
        PositionalArg {
            field: "subject",
            required: false,
            variadic: false,
        },
    ];

    fn run(&self, ctx: &ProjectCtx, req: BriefReq) -> Result<ActionOutput<Value>, OgCliError> {
        let kind = req.target.as_str();
        let audio = kind == "audio";
        let materials = kind == "materials";
        if !audio && req.subject.is_none() {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("og brief {kind} requires a subject"),
            ));
        }
        if (req.role.is_some() || req.premise.is_some()) && !audio {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("--role/--premise are only valid for `og brief audio`, not `{kind}`"),
            ));
        }
        if audio
            && (!req.reference.is_empty()
                || req.metres.is_some()
                || req.aspect.is_some()
                || req.pixels.is_some()
                || req.look.is_some()
                || req.variant.is_some())
        {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--reference/--metres/--aspect/--pixels/--look/--variant are not options for `og brief audio`",
            ));
        }
        if materials
            && (!req.reference.is_empty()
                || req.metres.is_some()
                || req.aspect.is_some()
                || req.pixels.is_some()
                || req.role.is_some()
                || req.premise.is_some()
                || req.look.is_some()
                || req.variant.is_some()
                || req.mood.is_some())
        {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "extra options are not valid for `og brief materials`",
            ));
        }

        let project_root = ctx.root.as_deref().unwrap_or(ctx.caller_cwd.as_path());
        if materials {
            let subj = req.subject.as_deref().expect("checked above");
            let candidate = project_root.join(subj);
            let library = if candidate.exists() {
                candidate
            } else {
                ctx.resolve_caller_path(subj)
            };
            let (data, human) = super::materials::brief_data(&library.to_string_lossy())
                .map_err(|e| OgCliError::new("CLI_BRIEF_ERROR", e))?;
            return Ok(ActionOutput::new(data).with_human(human));
        }

        let engine = crate::project::engine_package(Some(project_root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", crate::project::NO_ENGINE))?;
        let script = [
            "knowledge/scripts/brief.ts",
            "../knowledge/scripts/brief.ts",
        ]
        .into_iter()
        .find(|script| engine.join(script).is_file())
        .ok_or_else(|| {
            OgCliError::new(
                "CLI_NO_ENGINE",
                "engine package has no knowledge/scripts/brief.ts",
            )
        })?;

        let mut cmd = crate::project::bun(&engine, script);
        cmd.current_dir(project_root);
        cmd.arg(kind);
        if let Some(subj) = &req.subject {
            cmd.arg(subj);
        }
        if let Some(look) = &req.look {
            cmd.args(["--look", look]);
        } else {
            cmd.arg("--project").arg(project_root);
            if let Ok(p) = crate::project::Project::open(project_root) {
                // The brief reads the look as cooked: a project not cooked yet,
                // or edited since, has it prepared here.
                og_cook::cook::prepare_look(&p.root)
                    .map_err(|e| OgCliError::new("CLI_COOK_ERROR", e.to_string()))?;
                crate::project::attach_preloaded(&mut cmd, &p);
            }
        }
        if let Some(v) = &req.variant {
            cmd.args(["--variant", v]);
        }
        if let Some(m) = &req.mood {
            cmd.args(["--mood", m]);
        }
        for reference in &req.reference {
            cmd.arg("--reference")
                .arg(ctx.resolve_caller_path(reference));
        }
        if let Some(m) = req.metres {
            cmd.args(["--metres", &m.to_string()]);
        }
        if let Some(a) = &req.aspect {
            cmd.args(["--aspect", a]);
        }
        if let Some(p) = &req.pixels {
            cmd.args(["--pixels", p]);
        }
        if let Some(r) = &req.role {
            cmd.args(["--role", r]);
        }
        if let Some(p) = &req.premise {
            cmd.args(["--premise", p]);
        }
        if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
            cmd.arg("--json");
        }
        run_bun_action(&mut cmd, ctx, &[])
    }
}
