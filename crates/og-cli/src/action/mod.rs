//! Typed Action kernel: single source of truth for CLI, MCP, `og schema`,
//! Code Mode SDK `.d.ts` generation, and `packages/launcher/project-inputs.json`.
//!
//! No action ever mutates process-wide CWD (`set_current_dir`) or hijacks
//! process stdout/stderr FDs (`dup2`). Every action receives an explicit
//! [`ProjectCtx`] and returns structured [`ActionOutput`].

pub mod apply;
pub mod cli;
pub mod dispatch;
pub mod fields;
pub mod registry;
pub mod schema;

pub use fields::FieldMask;

use crate::output_error::OgCliError;
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Visibility/lifecycle classification of an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Author,
    Server,
    EngineRepo,
}

/// Execution context passed explicitly to every action (thread-safe, no global CWD).
#[derive(Clone, Debug)]
pub struct ProjectCtx {
    /// Resolved project root containing `og-project.json`, when applicable.
    pub root: Option<PathBuf>,
    /// Caller working directory for resolving external caller-supplied paths.
    pub caller_cwd: PathBuf,
    /// Dry-run preflight flag: validate and return plan without mutating disk.
    pub dry_run: bool,
    /// Optional JSON field projection applied to the action response.
    pub fields: Option<FieldMask>,
    /// Machine-readable JSON output requested.
    pub json: bool,
}

impl ProjectCtx {
    pub fn from_env(
        project: Option<&Path>,
        dry_run: bool,
        fields: Option<FieldMask>,
        json: bool,
    ) -> Result<Self, OgCliError> {
        let caller_cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let root = resolve_project_root(&caller_cwd, project)?;
        Ok(Self {
            root,
            caller_cwd,
            dry_run,
            fields,
            json,
        })
    }

    /// Returns the explicit project root or fails cleanly if no `og-project.json` exists.
    pub fn require_root(&self) -> Result<&Path, OgCliError> {
        self.root.as_deref().ok_or_else(|| {
            OgCliError::new(
                "CLI_NO_PROJECT",
                format!(
                    "{}: no og-project.json found; pass --project <dir> or run inside a project",
                    self.caller_cwd.display()
                ),
            )
        })
    }

    /// Resolves a caller-supplied path relative to `caller_cwd`.
    pub fn resolve_caller_path(&self, raw: &str) -> PathBuf {
        let p = Path::new(raw);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.caller_cwd.join(p)
        }
    }
}

/// Resolves the project root containing `og-project.json`.
/// When `project` is explicitly given, absence of `og-project.json` is an error.
pub fn resolve_project_root(
    caller_cwd: &Path,
    project: Option<&Path>,
) -> Result<Option<PathBuf>, OgCliError> {
    let start = match project {
        Some(p) if p.is_absolute() => p.to_path_buf(),
        Some(p) => caller_cwd.join(p),
        None => caller_cwd.to_path_buf(),
    };
    let found = start
        .ancestors()
        .find(|p| p.join("og-project.json").is_file())
        .map(Path::to_path_buf);
    if project.is_some() && found.is_none() {
        return Err(OgCliError::new(
            "CLI_NO_PROJECT",
            format!("{}: no og-project.json", start.display()),
        ));
    }
    Ok(found)
}

/// Structured output returned by every typed action.
#[derive(Clone, Debug)]
pub struct ActionOutput<T> {
    pub data: T,
    /// Explicit PNG/image outputs produced by this action (for MCP multimodal inlining).
    pub images: Vec<PathBuf>,
    /// Optional structured warnings.
    pub warnings: Vec<Value>,
    /// Optional pre-terminal NDJSON progress events (e.g. `check` before `build`).
    pub events: Vec<Value>,
    /// Optional raw stdout text to emit in human (non-`--json`) CLI mode.
    pub human: Option<String>,
    /// Exit code override (defaults to 0 on Ok).
    pub exit_code: u8,
}

impl<T> ActionOutput<T> {
    pub fn new(data: T) -> Self {
        Self {
            data,
            images: Vec::new(),
            warnings: Vec::new(),
            events: Vec::new(),
            human: None,
            exit_code: 0,
        }
    }

    pub fn with_images(mut self, paths: impl IntoIterator<Item = PathBuf>) -> Self {
        for p in paths {
            if !self.images.contains(&p) {
                self.images.push(p);
            }
        }
        self
    }

    pub fn with_events(mut self, events: Vec<Value>) -> Self {
        self.events = events;
        self
    }

    pub fn with_human(mut self, text: impl Into<String>) -> Self {
        self.human = Some(text.into());
        self
    }

    pub fn with_exit_code(mut self, code: u8) -> Self {
        self.exit_code = code;
        self
    }
}

/// Positional argument mapping from CLI tokens to fields in `Req`.
#[derive(Clone, Copy, Debug)]
pub struct PositionalArg {
    pub field: &'static str,
    pub required: bool,
    pub variadic: bool,
}

/// Strongly typed Origin Engine action.
pub trait Action: Sync {
    type Req: DeserializeOwned + JsonSchema;
    type Resp: Serialize + JsonSchema;

    /// Canonical dot-separated action name (e.g. `"inspect.project"`, `"apply"`).
    const NAME: &'static str;
    /// Space-separated CLI path (e.g. `"inspect project"`, `"apply"`).
    const CLI_PATH: &'static str;
    /// One-sentence summary.
    const SUMMARY: &'static str;
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[];
    /// Whether this command blocks indefinitely (e.g. `dev`, `serve`, `ui`, `mcp`).
    const BLOCKING: bool = false;
    /// Optional launcher `project-inputs.json` positional index for project directory input.
    const LAUNCHER_INPUT_INDEX: Option<usize> = None;

    fn run(&self, ctx: &ProjectCtx, req: Self::Req)
    -> Result<ActionOutput<Self::Resp>, OgCliError>;
}

/// Type-erased metadata + dynamic JSON dispatch for any registered [`Action`].
pub trait ErasedAction: Sync {
    fn name(&self) -> &'static str;
    fn cli_path(&self) -> &'static str;
    fn summary(&self) -> &'static str;
    fn scope(&self) -> Scope;
    fn positionals(&self) -> &'static [PositionalArg];
    fn blocking(&self) -> bool;
    fn launcher_input_index(&self) -> Option<usize>;
    fn input_schema(&self) -> Value;
    fn output_schema(&self) -> Value;
    fn run_json(&self, ctx: &ProjectCtx, raw: Value) -> Result<ActionOutput<Value>, OgCliError>;
}

pub struct TypedAction<A: Action>(pub A);

impl<A: Action> ErasedAction for TypedAction<A> {
    fn name(&self) -> &'static str {
        A::NAME
    }
    fn cli_path(&self) -> &'static str {
        A::CLI_PATH
    }
    fn summary(&self) -> &'static str {
        A::SUMMARY
    }
    fn scope(&self) -> Scope {
        A::SCOPE
    }
    fn positionals(&self) -> &'static [PositionalArg] {
        A::POSITIONALS
    }
    fn blocking(&self) -> bool {
        A::BLOCKING
    }
    fn launcher_input_index(&self) -> Option<usize> {
        A::LAUNCHER_INPUT_INDEX
    }
    fn input_schema(&self) -> Value {
        InputSchema::<A::Req>::new()
            .map(|s| s.document().clone())
            .unwrap_or_else(|_| serde_json::json!({ "type": "object" }))
    }
    fn output_schema(&self) -> Value {
        InputSchema::<A::Resp>::new()
            .map(|s| s.document().clone())
            .unwrap_or_else(|_| serde_json::json!({ "type": "object" }))
    }
    fn run_json(&self, ctx: &ProjectCtx, raw: Value) -> Result<ActionOutput<Value>, OgCliError> {
        let schema =
            InputSchema::<A::Req>::new().map_err(|e| OgCliError::new("CLI_SCHEMA_ERROR", e))?;
        let req: A::Req = schema
            .decode(raw)
            .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e.to_string()))?;
        let out = self.0.run(ctx, req)?;
        let mut data = serde_json::to_value(&out.data)
            .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
        if let Some(mask) = &ctx.fields {
            data = mask.apply(data);
        }
        Ok(ActionOutput {
            data,
            images: out.images,
            warnings: out.warnings,
            events: out.events,
            human: out.human,
            exit_code: out.exit_code,
        })
    }
}

/// Extract the top-level boolean flag names from a JSON Schema object.
pub fn schema_boolean_flags(schema: &Value) -> Vec<String> {
    let mut flags = Vec::new();
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        for (name, prop) in props {
            if prop.get("type").and_then(Value::as_str) == Some("boolean") {
                flags.push(name.replace('_', "-"));
            }
        }
    }
    flags
}

/// Extract schema property map (camelCase / snake_case keys) from a JSON Schema.
pub fn schema_properties(schema: &Value) -> &Map<String, Value> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
    schema
        .get("properties")
        .and_then(Value::as_object)
        .unwrap_or(&EMPTY)
}
