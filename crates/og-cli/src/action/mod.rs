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
pub mod import_asset;
pub mod registry;
pub mod schema;
pub mod subprocess;

pub use fields::FieldMask;

use crate::output_error::OgCliError;
use og_core::reflect::source::{
    InputSchema,
    schemars::{self, JsonSchema},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Optional-value CLI flag that accepts either a bare flag (`true`) or an
/// explicit string path (e.g. `og cook --report [path]`).
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum BoolOrString {
    Bool(bool),
    Path(String),
}

/// Visibility/lifecycle classification of an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Author,
    Server,
    EngineRepo,
}

/// Live NDJSON event sink callback (CLI `--json` without `--fields`).
pub type EventSink = Arc<dyn Fn(&Value) + Send + Sync>;

/// Execution context passed explicitly to every action (thread-safe, no global CWD).
#[derive(Clone)]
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
    /// Optional filesystem confinement root (set by MCP/Code Mode).
    pub confine_root: Option<PathBuf>,
    /// True when executing directly from CLI and streaming output to stdout/stderr.
    pub stream_to_stdout: bool,
    /// Optional live NDJSON event sink (CLI `--json` without `--fields`).
    pub event_sink: Option<EventSink>,
}

impl fmt::Debug for ProjectCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProjectCtx")
            .field("root", &self.root)
            .field("caller_cwd", &self.caller_cwd)
            .field("dry_run", &self.dry_run)
            .field("fields", &self.fields)
            .field("json", &self.json)
            .field("confine_root", &self.confine_root)
            .field("stream_to_stdout", &self.stream_to_stdout)
            .field("has_event_sink", &self.event_sink.is_some())
            .finish()
    }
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
            confine_root: None,
            stream_to_stdout: false,
            event_sink: None,
        })
    }

    /// Emit a pre-terminal NDJSON event: streams live when CLI `--json` has an
    /// active `event_sink`, otherwise buffers into `buffer` for `ActionOutput.events`.
    pub fn emit_event(&self, event: &Value, buffer: &mut Vec<Value>) {
        if self.stream_to_stdout
            && self.json
            && self.fields.is_none()
            && let Some(sink) = &self.event_sink
        {
            sink(event);
        } else {
            buffer.push(event.clone());
        }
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
    /// True when the terminal JSON line was already streamed live to stdout.
    pub terminal_emitted: bool,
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
            terminal_emitted: false,
            exit_code: 0,
        }
    }

    pub fn with_terminal_emitted(mut self, emitted: bool) -> Self {
        self.terminal_emitted = emitted;
        self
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
    /// Whether `-- <args...>` after the separator populates a `passthrough` string array.
    const ACCEPTS_PASSTHROUGH: bool = false;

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
    fn accepts_passthrough(&self) -> bool;
    fn input_schema(&self) -> Value;
    fn output_schema(&self) -> Value;
    fn run_json(&self, ctx: &ProjectCtx, raw: Value) -> Result<ActionOutput<Value>, OgCliError>;
}

pub struct TypedAction<A: Action> {
    action: A,
    req_schema: OnceLock<Result<InputSchema<A::Req>, String>>,
    resp_schema: OnceLock<Value>,
}

impl<A: Action> TypedAction<A> {
    pub const fn new(action: A) -> Self {
        Self {
            action,
            req_schema: OnceLock::new(),
            resp_schema: OnceLock::new(),
        }
    }

    fn req_schema(&self) -> Result<&InputSchema<A::Req>, &str> {
        self.req_schema
            .get_or_init(InputSchema::<A::Req>::new)
            .as_ref()
            .map_err(String::as_str)
    }
}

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
    fn accepts_passthrough(&self) -> bool {
        A::ACCEPTS_PASSTHROUGH
    }
    fn input_schema(&self) -> Value {
        self.req_schema()
            .map(|s| s.document().clone())
            .unwrap_or_else(|_| serde_json::json!({ "type": "object" }))
    }
    fn output_schema(&self) -> Value {
        self.resp_schema
            .get_or_init(|| {
                InputSchema::<A::Resp>::new()
                    .map(|s| s.document().clone())
                    .unwrap_or_else(|_| serde_json::json!({ "type": "object" }))
            })
            .clone()
    }
    fn run_json(&self, ctx: &ProjectCtx, raw: Value) -> Result<ActionOutput<Value>, OgCliError> {
        let schema = self
            .req_schema()
            .map_err(|e| OgCliError::new("CLI_SCHEMA_ERROR", e))?;
        let req: A::Req = schema
            .decode(raw)
            .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e.to_string()))?;
        let out = self.action.run(ctx, req)?;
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
            terminal_emitted: out.terminal_emitted,
            exit_code: out.exit_code,
        })
    }
}

/// Convert a camelCase or snake_case schema property name to CLI kebab-case.
pub fn prop_to_kebab(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (idx, ch) in name.chars().enumerate() {
        if ch == '_' {
            out.push('-');
        } else if ch.is_ascii_uppercase() {
            if idx > 0 {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn resolve_schema_ref<'a>(root: &'a Value, prop: &'a Value) -> &'a Value {
    let mut cur = prop;
    for _ in 0..8 {
        if let Some(reference) = cur.get("$ref").and_then(Value::as_str)
            && let Some(pointer) = reference.strip_prefix('#')
            && let Some(target) = root.pointer(pointer)
        {
            cur = target;
            continue;
        }
        break;
    }
    cur
}

pub(crate) fn schema_has_type(root: &Value, prop: &Value, expected: &str) -> bool {
    let prop = resolve_schema_ref(root, prop);
    match prop.get("type") {
        Some(Value::String(t)) if t == expected => return true,
        Some(Value::Array(arr)) if arr.iter().any(|v| v.as_str() == Some(expected)) => return true,
        _ => {}
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(branches) = prop.get(key).and_then(Value::as_array)
            && branches
                .iter()
                .any(|branch| schema_has_type(root, branch, expected))
        {
            return true;
        }
    }
    false
}

/// True when a property accepts only booleans (or nullable booleans), not unions
/// like `BoolOrString`.
pub(crate) fn is_pure_bool_schema(root: &Value, prop: &Value) -> bool {
    schema_has_type(root, prop, "boolean")
        && !schema_has_type(root, prop, "string")
        && !schema_has_type(root, prop, "integer")
        && !schema_has_type(root, prop, "number")
        && !schema_has_type(root, prop, "array")
        && !schema_has_type(root, prop, "object")
}

/// Extract the top-level pure boolean flag names (in CLI kebab-case) from a JSON Schema.
pub fn schema_boolean_flags(schema: &Value) -> Vec<String> {
    let mut flags = Vec::new();
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        for (name, prop) in props {
            if is_pure_bool_schema(schema, prop) {
                flags.push(prop_to_kebab(name));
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
