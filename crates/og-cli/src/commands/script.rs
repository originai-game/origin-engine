//! `og process script`: the cook's deterministic TS executor, without a world.
use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_cook::cook::generator::{Program, Spec};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessScriptReq {
    /// Path to the deterministic generator `.ts` file.
    pub file: String,
    /// Optional JSON object parameters passed to the generator.
    #[serde(default)]
    pub params: Option<Map<String, Value>>,
    /// Deterministic RNG seed (default 1).
    #[serde(default)]
    pub seed: Option<u32>,
    /// Repeatable captured input bindings (`name=path`).
    #[serde(default)]
    pub input: Vec<String>,
    /// Optional output file path for generated JSON bytes.
    #[serde(default)]
    pub out: Option<String>,
}

pub struct ProcessScriptAction;

impl Action for ProcessScriptAction {
    type Req = ProcessScriptReq;
    type Resp = Value;

    const NAME: &'static str = "process.script";
    const CLI_PATH: &'static str = "process script";
    const SUMMARY: &'static str = "Run a deterministic TypeScript asset generator";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "file",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessScriptReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let root_raw = ctx
            .root
            .clone()
            .unwrap_or_else(|| ctx.caller_cwd.clone());
        let root = root_raw
            .canonicalize()
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", e.to_string()))?;

        let mut inputs = BTreeMap::new();
        for binding in &req.input {
            let (name, path) = binding.split_once('=').ok_or_else(|| {
                OgCliError::new("CLI_INVALID_ARGS", "--input takes name=path")
            })?;
            if name.is_empty() || inputs.insert(name.to_owned(), path.to_owned()).is_some() {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("empty or duplicate input name: {name}"),
                ));
            }
        }

        let relativize = |raw: &str| -> Result<String, OgCliError> {
            let p = Path::new(raw);
            let candidate = if p.is_absolute() {
                p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
            } else {
                let under_root = root.join(p);
                if under_root.exists() {
                    under_root.canonicalize().unwrap_or(under_root)
                } else {
                    let from_caller = ctx.resolve_caller_path(raw);
                    if from_caller.exists() {
                        from_caller.canonicalize().unwrap_or(from_caller)
                    } else {
                        return Ok(raw.to_owned());
                    }
                }
            };
            let rel = candidate.strip_prefix(&root).map_err(|_| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("generator path leaves its input root: {raw}"),
                )
            })?;
            Ok(rel.to_string_lossy().replace('\\', "/"))
        };

        let script = relativize(&req.file)?;
        for path in inputs.values_mut() {
            *path = relativize(path)?;
        }

        let spec = Spec {
            script,
            params: Value::Object(req.params.unwrap_or_default()),
            seed: req.seed.unwrap_or(1),
            inputs,
        };
        let program = Program::prepare(&root, "", &spec)
            .map_err(|e| OgCliError::new("CLI_SCRIPT_ERROR", e))?;
        let data = program
            .run()
            .map_err(|e| OgCliError::new("CLI_SCRIPT_ERROR", e))?;
        let out_display = req.out.as_deref().map(|p| ctx.resolve_caller_path(p));
        if let Some(path) = &out_display {
            let bytes = serde_json::to_vec(&data)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", e.to_string()))?;
            og_cook::cook::cache::atomic_write(Path::new(path), &bytes)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", path.display())))?;
        }
        let payload = serde_json::json!({
            "key": program.key,
            "output": out_display.as_ref().map(|p| p.display().to_string()),
            "data": out_display.is_none().then_some(data),
        });
        let human = payload.to_string();
        Ok(ActionOutput::new(stamp_ok(payload, true)).with_human(human))
    }
}
