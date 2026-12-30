//! Unified CLI dispatcher for all typed [`Action`]s.
//!
//! - Zero `std::env::set_current_dir` (ever!).
//! - Zero `dup2` / process-wide FD redirection.
//! - Every command runs through its typed [`Action`] with `--input`, `--fields`,
//!   `--dry-run`, `--json`, and schema-driven help generation.

use crate::action::registry;
use crate::action::{
    ErasedAction, FieldMask, ProjectCtx, Scope, is_pure_bool_schema, resolve_schema_ref,
    schema_has_type,
};
use crate::output_error::OgCliError;
use serde_json::{Map, Value, json};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

/// Primary CLI entrypoint invoked by `main()`.
pub fn main_dispatch(args: &[&str]) -> ExitCode {
    if matches!(args, ["--version"] | ["-V"] | ["version"]) {
        let version = crate::project::own_version();
        println!("og {version} (origin-engine {version})");
        return ExitCode::SUCCESS;
    }
    if let Some(at) = args.iter().position(|a| matches!(*a, "--help" | "-h")) {
        if let Some(help) = render_help(&args[..at]) {
            print!("{help}");
            return ExitCode::SUCCESS;
        }
        eprintln!("og: unknown command; use og --help");
        return ExitCode::from(2);
    }
    if args.is_empty() || args == ["help"] {
        print!("{}", render_help(&[]).expect("root help"));
        return if args.is_empty() {
            ExitCode::from(2)
        } else {
            ExitCode::SUCCESS
        };
    }
    if args.first() == Some(&"mcp") {
        let rest: Vec<&str> = args[1..]
            .iter()
            .copied()
            .filter(|a| *a != "--json")
            .collect();
        return crate::commands::mcp::run(&rest);
    }

    let Some((action, matched)) = registry::match_cli_path(args) else {
        // A group of commands named alone (`og api`): what is in it.
        if let Some(help) = render_help(args) {
            eprint!("{help}");
            return ExitCode::from(2);
        }
        eprintln!("og: unknown command `{}`; use og --help", args.join(" "));
        return ExitCode::from(2);
    };
    dispatch_typed_cli(action, &args[matched..])
}

/// Locate the `og` executable for spawning child `og run` processes (`cost`, `bake probes`, `explore`, `game`).
pub fn og_executable() -> PathBuf {
    if let Some(bin) = std::env::var_os("OG_BIN")
        && !bin.is_empty()
    {
        return PathBuf::from(bin);
    }
    if let Ok(exe) = std::env::current_exe() {
        let is_test_harness = exe
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            == Some("deps");
        if !is_test_harness {
            return exe;
        }
        if let Some(target_dir) = exe.parent().and_then(|p| p.parent()) {
            let name = if cfg!(windows) { "og.exe" } else { "og" };
            let candidate = target_dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
        return exe;
    }
    PathBuf::from("og")
}

// ── Typed Action CLI Parsing & Execution ─────────────────────────────────────

/// Prints a command's output. A reader that has gone (`| head`) wants no more
/// of it, which is no failure of the command.
fn say(text: &str) {
    let _ = io::stdout().write_all(text.as_bytes());
}

fn dispatch_typed_cli(action: &'static dyn ErasedAction, rest: &[&str]) -> ExitCode {
    let json_flag = rest.contains(&"--json");
    let parsed = parse_typed_cli_args(action, rest);
    let (mut ctx, raw) = match parsed {
        Ok(pair) => pair,
        Err(err) => return emit_typed_error(action.cli_path(), json_flag, err),
    };
    ctx.stream_to_stdout = true;
    if ctx.json && ctx.fields.is_none() {
        ctx.event_sink = Some(Arc::new(|ev: &Value| {
            let mut out = io::stdout();
            let _ = writeln!(out, "{ev}");
            let _ = out.flush();
        }));
    }
    match action.run_json(&ctx, raw) {
        Ok(out) => {
            if ctx.json {
                for ev in &out.events {
                    say(&format!("{ev}\n"));
                }
                if !out.terminal_emitted {
                    say(&format!("{}\n", out.data));
                }
            } else if let Some(human) = out.human {
                say(&human);
                if !human.ends_with('\n') && !human.is_empty() {
                    say("\n");
                }
            } else {
                let text = serde_json::to_string_pretty(&out.data)
                    .unwrap_or_else(|_| out.data.to_string());
                say(&format!("{text}\n"));
            }
            ExitCode::from(out.exit_code)
        }
        Err(err) => emit_typed_error(action.cli_path(), ctx.json, err),
    }
}

/// A request refused as it was given exits 2 (arguments the command does not
/// take, a material library or asset path the material tools refuse); one
/// that ran and failed exits 1.
fn emit_typed_error(cli_path: &str, json_mode: bool, err: OgCliError) -> ExitCode {
    let refused = matches!(
        err.code.as_str(),
        "CLI_INVALID_ARGS" | "CLI_MATERIALS_ERROR"
    );
    let code = if refused { 2 } else { 1 };
    if json_mode {
        println!("{}", json!({ "ok": false, "error": err.to_value() }));
    } else {
        eprintln!("og {cli_path}: {}", err.message);
    }
    ExitCode::from(code)
}

fn parse_typed_cli_args(
    action: &'static dyn ErasedAction,
    rest: &[&str],
) -> Result<(ProjectCtx, Value), OgCliError> {
    let schema = action.input_schema();
    let props = crate::action::schema_properties(&schema);
    let caller_cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    let mut project: Option<PathBuf> = None;
    let mut json_mode = false;
    let mut dry_run = false;
    let mut fields: Option<FieldMask> = None;
    let mut input_arg: Option<String> = None;
    let mut map = Map::new();
    let mut positionals: Vec<String> = Vec::new();

    let mut i = 0;
    while i < rest.len() {
        let tok = rest[i];
        if tok == "--" {
            if action.accepts_passthrough() {
                let tail: Vec<Value> = rest[i + 1..]
                    .iter()
                    .map(|s| Value::String((*s).to_owned()))
                    .collect();
                let key = resolve_schema_key(props, "passthrough")
                    .unwrap_or_else(|| "passthrough".to_owned());
                map.insert(key, Value::Array(tail));
            } else {
                positionals.extend(rest[i + 1..].iter().map(|s| (*s).to_owned()));
            }
            break;
        }
        match tok {
            "--json" => json_mode = true,
            "--dry-run" => {
                dry_run = true;
                if let Some(key) = resolve_schema_key(props, "dry-run") {
                    map.insert(key, Value::Bool(true));
                }
            }
            "--project" if resolve_schema_key(props, "project").is_none() => {
                let val = rest.get(i + 1).ok_or_else(|| {
                    OgCliError::new("CLI_INVALID_ARGS", "--project requires a directory")
                })?;
                project = Some(PathBuf::from(val));
                i += 1;
            }
            "--fields" => {
                let val = rest.get(i + 1).ok_or_else(|| {
                    OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "--fields requires a comma-separated list",
                    )
                })?;
                fields = Some(
                    FieldMask::parse(val).map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e))?,
                );
                i += 1;
            }
            "--input" if resolve_schema_key(props, "input").is_none() => {
                let val = rest.get(i + 1).ok_or_else(|| {
                    OgCliError::new("CLI_INVALID_ARGS", "--input requires JSON, @file, or -")
                })?;
                input_arg = Some((*val).to_owned());
                i += 1;
            }
            "-o" if resolve_schema_key(props, "out").is_some() => {
                let val = rest
                    .get(i + 1)
                    .ok_or_else(|| OgCliError::new("CLI_INVALID_ARGS", "-o requires a value"))?;
                let key = resolve_schema_key(props, "out").unwrap();
                map.insert(key, Value::String((*val).to_owned()));
                i += 1;
            }
            flag if flag.starts_with("--") => {
                let raw_name = &flag[2..];
                let (name_part, inline_val) = match raw_name.split_once('=') {
                    Some((k, v)) => (k, Some(v)),
                    None => (raw_name, None),
                };
                if let Some(negated) = name_part.strip_prefix("no-")
                    && resolve_schema_key(props, name_part).is_none()
                    && let Some(key) = resolve_schema_key(props, negated)
                    && is_pure_bool_schema(&schema, &props[&key])
                {
                    map.insert(key, Value::Bool(false));
                    i += 1;
                    continue;
                }
                let Some(key) = resolve_schema_key(props, name_part) else {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        format!("unknown option --{name_part}"),
                    ));
                };
                let prop = &props[&key];
                if is_pure_bool_schema(&schema, prop) {
                    let b = match inline_val {
                        None => true,
                        Some("true" | "1") => true,
                        Some("false" | "0") => false,
                        Some(other) => {
                            return Err(OgCliError::new(
                                "CLI_INVALID_ARGS",
                                format!("--{name_part} expects true or false, got `{other}`"),
                            ));
                        }
                    };
                    map.insert(key, Value::Bool(b));
                } else if is_bool_or_string_prop(&schema, prop) {
                    let val = match inline_val {
                        Some("true") => Value::Bool(true),
                        Some("false") => Value::Bool(false),
                        Some(v) => Value::String(v.to_owned()),
                        None => match rest.get(i + 1) {
                            Some(next) if !next.starts_with('-') => {
                                i += 1;
                                Value::String((*next).to_owned())
                            }
                            _ => Value::Bool(true),
                        },
                    };
                    map.insert(key, val);
                } else {
                    let val_str = match inline_val {
                        Some(v) => v,
                        None => {
                            let next = rest.get(i + 1).ok_or_else(|| {
                                OgCliError::new(
                                    "CLI_INVALID_ARGS",
                                    format!("--{name_part} requires a value"),
                                )
                            })?;
                            i += 1;
                            next
                        }
                    };
                    if schema_has_type(&schema, prop, "array") {
                        let item_schema = array_items_schema(&schema, prop);
                        // The flag repeats, one item each; a JSON array gives them all at once
                        // (`--ops '[{...},{...}]'`), unless the items are arrays themselves.
                        let whole = val_str
                            .starts_with('[')
                            .then(|| serde_json::from_str::<Vec<Value>>(val_str).ok())
                            .flatten()
                            .filter(|_| {
                                item_schema.is_none_or(|i| !schema_has_type(&schema, i, "array"))
                            });
                        let items = match (whole, item_schema) {
                            (Some(items), _) => items,
                            (None, Some(item)) => {
                                vec![coerce_schema_value(&schema, name_part, val_str, item)?]
                            }
                            (None, None) => vec![Value::String(val_str.to_owned())],
                        };
                        match map.get_mut(&key) {
                            Some(Value::Array(arr)) => arr.extend(items),
                            _ => {
                                map.insert(key, Value::Array(items));
                            }
                        }
                    } else {
                        let coerced = coerce_schema_value(&schema, name_part, val_str, prop)?;
                        map.insert(key, coerced);
                    }
                }
            }
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("unknown option `{other}`"),
                ));
            }
            pos => positionals.push(pos.to_owned()),
        }
        i += 1;
    }

    let mut base_obj = if let Some(src) = input_arg {
        let val = load_input_json(&caller_cwd, &src)?;
        val.as_object()
            .cloned()
            .ok_or_else(|| OgCliError::new("CLI_INVALID_ARGS", "--input must be a JSON object"))?
    } else {
        Map::new()
    };

    // Map positionals onto declared positional fields.
    let pos_specs = action.positionals();
    let mut p_idx = 0usize;
    for spec in pos_specs {
        let key = resolve_schema_key(props, spec.field).unwrap_or_else(|| spec.field.to_string());
        if spec.variadic {
            if p_idx < positionals.len() {
                let items: Vec<Value> = positionals[p_idx..]
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect();
                p_idx = positionals.len();
                map.insert(key, Value::Array(items));
            }
        } else if p_idx < positionals.len() {
            let val_str = &positionals[p_idx];
            p_idx += 1;
            let coerced = if let Some(prop) = props.get(&key) {
                coerce_schema_value(&schema, spec.field, val_str, prop)?
            } else {
                Value::String(val_str.clone())
            };
            map.insert(key, coerced);
        }
    }
    if p_idx < positionals.len() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!("unexpected argument `{}`", positionals[p_idx]),
        ));
    }

    for (k, v) in map {
        base_obj.insert(k, v);
    }
    for spec in action.positionals().iter().filter(|spec| spec.required) {
        let key = resolve_schema_key(props, spec.field).unwrap_or_else(|| spec.field.to_string());
        if !base_obj.contains_key(&key) {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("needs <{}>. {}", spec.field, described(&props[&key])),
            ));
        }
    }

    let ctx = ProjectCtx::from_env(project.as_deref(), dry_run, fields, json_mode)?;
    Ok((ctx, Value::Object(base_obj)))
}

/// What a field of a request's schema says of itself.
fn described(prop: &Value) -> &str {
    prop.get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn load_input_json(caller_cwd: &Path, spec: &str) -> Result<Value, OgCliError> {
    let text = if spec == "-" {
        let mut s = String::new();
        io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", e.to_string()))?;
        s
    } else if let Some(file) = spec.strip_prefix('@') {
        let path = if Path::new(file).is_absolute() {
            PathBuf::from(file)
        } else {
            caller_cwd.join(file)
        };
        std::fs::read_to_string(&path)
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{file}: {e}")))?
    } else {
        let trimmed = spec.trim();
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            trimmed.to_owned()
        } else {
            let path = if Path::new(spec).is_absolute() {
                PathBuf::from(spec)
            } else {
                caller_cwd.join(spec)
            };
            if path.is_file() {
                std::fs::read_to_string(&path)
                    .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{spec}: {e}")))?
            } else {
                spec.to_owned()
            }
        }
    };
    serde_json::from_str(&text)
        .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", format!("invalid --input JSON: {e}")))
}

fn resolve_schema_key(props: &Map<String, Value>, cli_name: &str) -> Option<String> {
    if props.contains_key(cli_name) {
        return Some(cli_name.to_owned());
    }
    let snake = cli_name.replace('-', "_");
    if props.contains_key(&snake) {
        return Some(snake);
    }
    let camel = kebab_to_camel(cli_name);
    if props.contains_key(&camel) {
        return Some(camel);
    }
    None
}

fn kebab_to_camel(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut upper = false;
    for ch in s.chars() {
        if ch == '-' || ch == '_' {
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_bool_or_string_prop(root: &Value, prop: &Value) -> bool {
    schema_has_type(root, prop, "boolean") && schema_has_type(root, prop, "string")
}

fn array_items_schema<'a>(root: &'a Value, prop: &'a Value) -> Option<&'a Value> {
    let prop = resolve_schema_ref(root, prop);
    if let Some(items) = prop.get("items") {
        return Some(items);
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(branches) = prop.get(key).and_then(Value::as_array) {
            for branch in branches {
                if let Some(items) = array_items_schema(root, branch) {
                    return Some(items);
                }
            }
        }
    }
    None
}

fn coerce_schema_value(
    root: &Value,
    name: &str,
    raw: &str,
    prop: &Value,
) -> Result<Value, OgCliError> {
    let resolved = resolve_schema_ref(root, prop);
    if schema_has_type(root, resolved, "integer") && !schema_has_type(root, resolved, "string") {
        raw.parse::<i64>().map(Value::from).map_err(|_| {
            OgCliError::new("CLI_INVALID_ARGS", format!("--{name} requires an integer"))
        })
    } else if schema_has_type(root, resolved, "number")
        && !schema_has_type(root, resolved, "string")
    {
        raw.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .ok_or_else(|| {
                OgCliError::new("CLI_INVALID_ARGS", format!("--{name} requires a number"))
            })
    } else if is_pure_bool_schema(root, resolved) {
        match raw {
            "true" | "1" => Ok(Value::Bool(true)),
            "false" | "0" => Ok(Value::Bool(false)),
            _ => Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("--{name} requires true or false"),
            )),
        }
    } else if (schema_has_type(root, resolved, "object")
        && !schema_has_type(root, resolved, "string"))
        || (resolved.get("type").is_none()
            && resolved.get("anyOf").is_none()
            && resolved.get("oneOf").is_none()
            && resolved.get("enum").is_none()
            && (raw.starts_with('{') || raw.starts_with('[')))
    {
        serde_json::from_str(raw)
            .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", format!("--{name} must be JSON: {e}")))
    } else {
        Ok(Value::String(raw.to_owned()))
    }
}

// ── Generated Help Output ────────────────────────────────────────────────────

pub fn render_help(prefix: &[&str]) -> Option<String> {
    let matches = registry::children_of(prefix);
    if matches.is_empty() {
        return None;
    }
    let mut out = String::new();
    if prefix.is_empty() {
        out.push_str("Origin Engine CLI (`og`) — typed actions, Code Mode, and 5-tool MCP.\n\n");
        out.push_str("Global flags: --project <dir>, --json, --fields <a,b.c>, --input <json|@file|->, --dry-run, --help\n\n");
        out.push_str("Commands:\n");
        for action in &matches {
            if action.scope() == Scope::Author {
                out.push_str(&format!(
                    "  og {:<24} {}\n",
                    action.cli_path(),
                    action.summary()
                ));
            }
        }
        out.push_str("\nOptional standalone tools (check PATH with `og doctor`):\n");
        for &(name, role) in crate::doctor::OFFLINE_ART {
            out.push_str(&format!("  {name} --help      {role}\n"));
        }
        out.push_str(crate::doctor::INSTALL_ART);
        out.push('\n');
        out.push_str("\nRun `og <command> --help` or `og schema [op]` for JSON Schema details.\n");
        return Some(out);
    }
    for action in &matches {
        out.push_str(&format!("og {}", action.cli_path()));
        for pos in action.positionals() {
            let suffix = match (pos.required, pos.variadic) {
                (true, true) => "...",
                (false, true) => "...?",
                (true, false) => "",
                (false, false) => "?",
            };
            out.push_str(&format!(" <{}{}>", pos.field, suffix));
        }
        out.push_str(&format!("\n  {}\n", action.summary()));
        let schema = action.input_schema();
        if let Some(props) = schema.get("properties").and_then(Value::as_object) {
            for pos in action.positionals() {
                if let Some(desc) = props.get(pos.field).map(described)
                    && !desc.is_empty()
                {
                    let name = format!("<{}>", pos.field);
                    out.push_str(&format!("    {name:<22} {desc}\n"));
                }
            }
            let mut keys: Vec<&String> = props.keys().collect();
            keys.sort();
            for key in keys {
                if action.positionals().iter().any(|p| p.field == key) {
                    continue;
                }
                let cli_flag = crate::action::prop_to_kebab(key);
                let desc = described(&props[key]);
                if desc.is_empty() {
                    out.push_str(&format!("    --{cli_flag}\n"));
                } else {
                    out.push_str(&format!("    --{cli_flag:<20} {desc}\n"));
                }
            }
        }
    }
    Some(out)
}
