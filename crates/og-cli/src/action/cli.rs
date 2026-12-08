//! Unified CLI dispatcher and thread-safe subprocess runner for legacy leaf commands.
//!
//! - Zero `std::env::set_current_dir` (ever!).
//! - Zero `dup2` / process-wide FD redirection.
//! - Native [`Action`]s run 100% in-process with `--input`, `--fields`, `--dry-run`, `--json`.
//! - Legacy commands run with explicit child `.current_dir(...)` and pure-Rust piped
//!   JSON stream decoding so concurrent MCP / Code Mode calls never collide.

use crate::action::registry::{self, LegacySpec, OptionKind, RegisteredAction};
use crate::action::{ActionOutput, ErasedAction, FieldMask, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use serde_json::{Map, Value, json};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const INNER_ARG: &str = "__og_inner";
const CONFINED_ENV: &str = "OG_CONFINED_ROOT";

/// Primary CLI entrypoint invoked by `main()`.
pub fn main_dispatch(args: &[&str]) -> ExitCode {
    if args.first() == Some(&INNER_ARG) {
        return dispatch_inner(&args[1..]);
    }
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
        eprintln!("og: unknown command `{}`; use og --help", args.join(" "));
        return ExitCode::from(2);
    };
    let rest = &args[matched..];

    match action {
        RegisteredAction::Typed(typed) => dispatch_typed_cli(typed, rest),
        RegisteredAction::Legacy(spec) => dispatch_legacy_cli(spec, rest),
    }
}

/// Fast-path inside an isolated child spawned by [`invoke_legacy`].
fn dispatch_inner(args: &[&str]) -> ExitCode {
    let Some((RegisteredAction::Legacy(spec), matched)) = registry::match_cli_path(args) else {
        eprintln!("og: internal dispatch unknown command `{}`", args.join(" "));
        return ExitCode::from(2);
    };
    let rest = &args[matched..];
    if let Some(confined) = std::env::var_os(CONFINED_ENV) {
        let root = PathBuf::from(confined);
        crate::commands::model::source::with_confined_root(&root, || (spec.execute)(rest))
    } else {
        (spec.execute)(rest)
    }
}

/// Locate the `og` executable for spawning isolated legacy subcommands.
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

fn dispatch_typed_cli(action: &'static dyn ErasedAction, rest: &[&str]) -> ExitCode {
    let json_flag = rest.contains(&"--json");
    let parsed = parse_typed_cli_args(action, rest);
    let (ctx, raw) = match parsed {
        Ok(pair) => pair,
        Err(err) => return emit_typed_error(action.cli_path(), json_flag, err),
    };
    match action.run_json(&ctx, raw) {
        Ok(out) => {
            if ctx.json {
                for ev in &out.events {
                    println!("{ev}");
                }
                println!("{}", out.data);
            } else if let Some(human) = out.human {
                if human.ends_with('\n') || human.is_empty() {
                    print!("{human}");
                } else {
                    println!("{human}");
                }
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out.data)
                        .unwrap_or_else(|_| out.data.to_string())
                );
            }
            ExitCode::from(out.exit_code)
        }
        Err(err) => emit_typed_error(action.cli_path(), ctx.json, err),
    }
}

fn emit_typed_error(cli_path: &str, json_mode: bool, err: OgCliError) -> ExitCode {
    let code = if err.code == "CLI_INVALID_ARGS" { 2 } else { 1 };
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
            positionals.extend(rest[i + 1..].iter().map(|s| (*s).to_owned()));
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
            "--project" => {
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
            "--input" => {
                let val = rest.get(i + 1).ok_or_else(|| {
                    OgCliError::new("CLI_INVALID_ARGS", "--input requires JSON, @file, or -")
                })?;
                input_arg = Some((*val).to_owned());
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
                    && is_bool_prop(&props[&key])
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
                if is_bool_prop(prop) {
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
                    let coerced = coerce_schema_value(name_part, val_str, prop)?;
                    if is_array_prop(prop) {
                        match map.get_mut(&key) {
                            Some(Value::Array(arr)) => arr.push(coerced),
                            _ => {
                                map.insert(key, Value::Array(vec![coerced]));
                            }
                        }
                    } else {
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
                coerce_schema_value(spec.field, val_str, prop)?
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

    let ctx = ProjectCtx::from_env(project.as_deref(), dry_run, fields, json_mode)?;
    Ok((ctx, Value::Object(base_obj)))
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

fn schema_type_is(prop: &Value, expected: &str) -> bool {
    match prop.get("type") {
        Some(Value::String(t)) => t == expected,
        Some(Value::Array(arr)) => arr.iter().any(|v| v.as_str() == Some(expected)),
        _ => false,
    }
}

fn is_bool_prop(prop: &Value) -> bool {
    schema_type_is(prop, "boolean")
}

fn is_array_prop(prop: &Value) -> bool {
    schema_type_is(prop, "array")
}

fn coerce_schema_value(name: &str, raw: &str, prop: &Value) -> Result<Value, OgCliError> {
    if schema_type_is(prop, "integer") {
        raw.parse::<i64>().map(Value::from).map_err(|_| {
            OgCliError::new("CLI_INVALID_ARGS", format!("--{name} requires an integer"))
        })
    } else if schema_type_is(prop, "number") {
        raw.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .ok_or_else(|| {
                OgCliError::new("CLI_INVALID_ARGS", format!("--{name} requires a number"))
            })
    } else if schema_type_is(prop, "boolean") {
        match raw {
            "true" | "1" => Ok(Value::Bool(true)),
            "false" | "0" => Ok(Value::Bool(false)),
            _ => Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("--{name} requires true or false"),
            )),
        }
    } else if schema_type_is(prop, "object")
        || (prop.get("type").is_none() && (raw.starts_with('{') || raw.starts_with('[')))
    {
        serde_json::from_str(raw)
            .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", format!("--{name} must be JSON: {e}")))
    } else {
        Ok(Value::String(raw.to_owned()))
    }
}

// ── Legacy Command CLI Parsing & Isolated Execution ──────────────────────────

fn dispatch_legacy_cli(spec: &'static LegacySpec, rest: &[&str]) -> ExitCode {
    let json_flag = rest.contains(&"--json");
    let parsed = parse_legacy_cli_args(spec, rest);
    let (ctx, values, passthrough) = match parsed {
        Ok(v) => v,
        Err(err) => return emit_typed_error(spec.cli_path, json_flag, err),
    };
    match invoke_legacy_with_passthrough(
        spec,
        &ctx,
        Value::Object(values),
        &passthrough,
        true,
        None,
    ) {
        Ok(out) => {
            if ctx.json || ctx.fields.is_some() {
                for ev in &out.events {
                    println!("{ev}");
                }
                if let Some(human) = out.human {
                    // Already streamed terminal or non-empty final value printed cleanly.
                    if !human.is_empty() {
                        println!("{human}");
                    }
                } else {
                    println!("{}", out.data);
                }
            }
            ExitCode::from(out.exit_code)
        }
        Err(err) => emit_typed_error(spec.cli_path, ctx.json, err),
    }
}

type ParsedLegacyArgs = (ProjectCtx, Map<String, Value>, Vec<String>);

fn parse_legacy_cli_args(
    spec: &'static LegacySpec,
    rest: &[&str],
) -> Result<ParsedLegacyArgs, OgCliError> {
    let caller_cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut project: Option<PathBuf> = None;
    let mut json_mode = false;
    let mut fields: Option<FieldMask> = None;
    let mut input_arg: Option<String> = None;
    let mut values = Map::new();
    let mut positionals: Vec<String> = Vec::new();
    let mut passthrough: Vec<String> = Vec::new();

    let mut i = 0;
    while i < rest.len() {
        let tok = rest[i];
        if tok == "--" {
            if spec.cli_path == "cost" {
                passthrough.extend(rest[i + 1..].iter().map(|s| (*s).to_owned()));
            } else {
                positionals.extend(rest[i + 1..].iter().map(|s| (*s).to_owned()));
            }
            break;
        }
        if tok == "--json" {
            json_mode = true;
            i += 1;
            continue;
        }
        if tok == "--fields" {
            let val = rest.get(i + 1).ok_or_else(|| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--fields requires a comma-separated list",
                )
            })?;
            fields =
                Some(FieldMask::parse(val).map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e))?);
            i += 2;
            continue;
        }
        if tok == "--input" && !spec.options.iter().any(|o| o.name == "input") {
            let val = rest.get(i + 1).ok_or_else(|| {
                OgCliError::new("CLI_INVALID_ARGS", "--input requires JSON, @file, or -")
            })?;
            input_arg = Some((*val).to_owned());
            i += 2;
            continue;
        }
        if tok == "--project" && spec.cli_path != "bake textures" {
            let val = rest.get(i + 1).ok_or_else(|| {
                OgCliError::new("CLI_INVALID_ARGS", "--project requires a directory")
            })?;
            project = Some(PathBuf::from(val));
            i += 2;
            continue;
        }
        if let Some(raw_opt) = tok.strip_prefix("--") {
            let (name, inline) = match raw_opt.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (raw_opt, None),
            };
            let Some(opt) = spec.options.iter().find(|o| o.name == name) else {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("unknown option --{name}"),
                ));
            };
            let key = opt.name.replace('-', "_");
            match opt.kind {
                OptionKind::Flag => {
                    values.insert(key, Value::Bool(true));
                }
                OptionKind::OptionalString => {
                    if let Some(v) = inline {
                        values.insert(key, Value::String(v.to_owned()));
                    } else if let Some(next) = rest.get(i + 1)
                        && !next.starts_with('-')
                    {
                        values.insert(key, Value::String((*next).to_owned()));
                        i += 1;
                    } else {
                        values.insert(key, Value::Bool(true));
                    }
                }
                kind => {
                    let val_str = match inline {
                        Some(v) => v,
                        None => {
                            let next = rest.get(i + 1).ok_or_else(|| {
                                OgCliError::new(
                                    "CLI_INVALID_ARGS",
                                    format!("--{name} requires a value"),
                                )
                            })?;
                            i += 1;
                            next
                        }
                    };
                    let val = parse_option_value(name, val_str, kind)?;
                    if opt.repeated {
                        match values.get_mut(&key) {
                            Some(Value::Array(arr)) => arr.push(val),
                            _ => {
                                values.insert(key, Value::Array(vec![val]));
                            }
                        }
                    } else {
                        values.insert(key, val);
                    }
                }
            }
            i += 1;
            continue;
        }
        if tok.starts_with('-') && tok.len() > 1 {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!("unknown option `{tok}`"),
            ));
        }
        positionals.push(tok.to_owned());
        i += 1;
    }

    let mut merged = if let Some(src) = input_arg {
        let val = load_input_json(&caller_cwd, &src)?;
        val.as_object()
            .cloned()
            .ok_or_else(|| OgCliError::new("CLI_INVALID_ARGS", "--input must be a JSON object"))?
    } else {
        Map::new()
    };
    if project.is_none()
        && spec.cli_path != "bake textures"
        && let Some(p) = merged
            .remove("project")
            .and_then(|v| v.as_str().map(PathBuf::from))
    {
        project = Some(p);
    }

    let mut p_idx = 0usize;
    for pos in spec.positionals {
        if pos.variadic {
            if p_idx < positionals.len() {
                let items: Vec<Value> = positionals[p_idx..]
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect();
                p_idx = positionals.len();
                values.insert(pos.field.into(), Value::Array(items));
            }
        } else if p_idx < positionals.len() {
            values.insert(pos.field.into(), Value::String(positionals[p_idx].clone()));
            p_idx += 1;
        }
    }
    if p_idx < positionals.len() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!("unexpected argument `{}`", positionals[p_idx]),
        ));
    }
    for (k, v) in values {
        merged.insert(k, v);
    }
    let ctx = ProjectCtx::from_env(project.as_deref(), false, fields, json_mode)?;
    Ok((ctx, merged, passthrough))
}

fn parse_option_value(name: &str, raw: &str, kind: OptionKind) -> Result<Value, OgCliError> {
    match kind {
        OptionKind::Flag => Ok(Value::Bool(true)),
        OptionKind::String | OptionKind::OptionalString => Ok(Value::String(raw.to_owned())),
        OptionKind::Integer => raw.parse::<i64>().map(Value::from).map_err(|_| {
            OgCliError::new("CLI_INVALID_ARGS", format!("--{name} requires an integer"))
        }),
        OptionKind::Number => raw
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .ok_or_else(|| {
                OgCliError::new("CLI_INVALID_ARGS", format!("--{name} requires a number"))
            }),
        OptionKind::Json => serde_json::from_str(raw).map_err(|e| {
            OgCliError::new("CLI_INVALID_ARGS", format!("--{name} must be JSON: {e}"))
        }),
        OptionKind::Enum(choices) => {
            if choices.contains(&raw) {
                Ok(Value::String(raw.to_owned()))
            } else {
                Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("--{name} must be one of {}, got `{raw}`", choices.join("|")),
                ))
            }
        }
    }
}

/// Thread-safe, zero-`dup2`, zero-`set_current_dir` invocation of any legacy command.
/// Used by CLI `--json`/`--fields`, MCP (`search`/`verify`/`inspect`), and Code Mode (`og.*`).
pub fn invoke_legacy(
    spec: &'static LegacySpec,
    ctx: &ProjectCtx,
    args_json: Value,
    stream_to_stdout: bool,
    confine_root: Option<&Path>,
) -> Result<ActionOutput<Value>, OgCliError> {
    invoke_legacy_with_passthrough(spec, ctx, args_json, &[], stream_to_stdout, confine_root)
}

fn invoke_legacy_with_passthrough(
    spec: &'static LegacySpec,
    ctx: &ProjectCtx,
    args_json: Value,
    passthrough: &[String],
    stream_to_stdout: bool,
    confine_root: Option<&Path>,
) -> Result<ActionOutput<Value>, OgCliError> {
    let mut values = match args_json {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "command arguments must be a JSON object",
            ));
        }
    };
    // Normalize camelCase keys (from MCP/Code Mode) to snake_case expected by LegacySpec.
    normalize_legacy_keys(spec, &mut values);
    if spec.cli_path != "bake textures" {
        values.remove("project");
    }
    resolve_caller_paths(spec, &mut values, &ctx.caller_cwd);

    let want_json = ctx.json || !stream_to_stdout || ctx.fields.is_some();
    let forwarded = build_legacy_argv(
        spec,
        &values,
        want_json && spec.scope != Scope::EngineRepo,
        passthrough,
    )?;

    let child_dir = if spec.scope == Scope::Author
        && spec.cli_path != "create"
        && spec.cli_path != "mcp"
        && let Some(root) = ctx.root.as_deref()
    {
        root.to_path_buf()
    } else {
        ctx.caller_cwd.clone()
    };

    // Fast path for plain human CLI commands (no JSON capture/masking, no MCP confinement).
    if !want_json && stream_to_stdout && confine_root.is_none() {
        let code = if child_dir == ctx.caller_cwd {
            let refs: Vec<&str> = forwarded.iter().map(String::as_str).collect();
            (spec.execute)(&refs)
        } else {
            let mut argv: Vec<String> = vec![INNER_ARG.to_owned()];
            argv.extend(spec.cli_path.split_whitespace().map(str::to_owned));
            argv.extend(forwarded);
            let status = Command::new(og_executable())
                .current_dir(&child_dir)
                .args(&argv)
                .status()
                .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
            ExitCode::from(status.code().unwrap_or(1) as u8)
        };
        let exit = exit_code_u8(code);
        return Ok(ActionOutput::new(json!({ "ok": exit == 0 })).with_exit_code(exit));
    }

    // Isolated subprocess execution with piped stdout/stderr and pure-Rust streaming JSON decode.
    let mut argv: Vec<String> = vec![INNER_ARG.to_owned()];
    argv.extend(spec.cli_path.split_whitespace().map(str::to_owned));
    argv.extend(forwarded);

    let mut cmd = Command::new(og_executable());
    cmd.current_dir(&child_dir)
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(root) = confine_root {
        cmd.env(CONFINED_ENV, root);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let live_out = stream_to_stdout && ctx.fields.is_none();
    let (decoded, err_text, status) = std::thread::scope(|scope| {
        let out_h = scope.spawn(move || read_json_stream(stdout, live_out));
        let err_h = scope.spawn(move || read_stderr_stream(stderr, stream_to_stdout));
        let status = child.wait();
        (out_h.join(), err_h.join(), status)
    });

    let status = status.map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
    let exit_u8 = status.code().unwrap_or(1) as u8;
    let (mut events, extra_diag, last_sent) = decoded
        .map_err(|_| OgCliError::new("CLI_TRANSPORT_ERROR", "stdout reader panicked"))?
        .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e))?;
    let mut stderr_text = err_h_unwrap(err_text)?;
    if !extra_diag.is_empty() {
        if stream_to_stdout {
            let _ = io::stderr().write_all(extra_diag.as_bytes());
        } else {
            stderr_text.push_str(&extra_diag);
        }
    }

    let mut terminal = events.pop().unwrap_or_else(|| json!({}));
    let original_sent = last_sent.then(|| terminal.clone());
    let reported = terminal.get("ok").is_some_and(Value::is_boolean);
    if !terminal.is_object() {
        terminal = match terminal {
            Value::Array(items) => json!({ "items": items }),
            other => json!({ "value": other }),
        };
    }
    terminal["ok"] = json!(exit_u8 == 0);
    if exit_u8 != 0
        && !reported
        && terminal.get("error").is_none()
        && !stderr_text.trim().is_empty()
    {
        terminal["error"] = OgCliError::from_stderr(&stderr_text).to_value();
    } else if exit_u8 != 0
        && let Some(Value::String(msg)) = terminal.get("error").cloned()
    {
        terminal["error"] = OgCliError::new("CLI_COMMAND_FAILED", msg).to_value();
    }

    // Collect explicit image paths validated beneath BOTH project root AND caller_cwd.
    let mut base_dirs = Vec::new();
    if let Some(root) = ctx.root.as_ref() {
        base_dirs.push(root.clone());
    }
    if !base_dirs.contains(&ctx.caller_cwd) {
        base_dirs.push(ctx.caller_cwd.clone());
    }
    let images = registry::extract_image_paths(&terminal, spec.image_pointers, &base_dirs);

    if let Some(mask) = &ctx.fields {
        terminal = mask.apply(terminal);
    }

    let already_emitted = original_sent.as_ref() == Some(&terminal) && live_out;
    let mut out = ActionOutput::new(terminal)
        .with_events(if live_out { Vec::new() } else { events })
        .with_images(images)
        .with_exit_code(exit_u8);
    if already_emitted {
        out.human = Some(String::new());
    }
    Ok(out)
}

fn err_h_unwrap(res: std::thread::Result<Result<String, String>>) -> Result<String, OgCliError> {
    res.map_err(|_| OgCliError::new("CLI_TRANSPORT_ERROR", "stderr reader panicked"))?
        .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e))
}

fn exit_code_u8(code: ExitCode) -> u8 {
    if code == ExitCode::SUCCESS { 0 } else { 1 }
}

fn read_json_stream(
    mut reader: impl Read,
    live: bool,
) -> Result<(Vec<Value>, String, bool), String> {
    let mut pending = Vec::new();
    let mut buf = [0u8; 8192];
    let mut values: Vec<Value> = Vec::new();
    let mut pending_last: Option<(Value, bool)> = None;
    let mut diag = String::new();

    let flush_pending =
        |pending_last: &mut Option<(Value, bool)>, values: &mut Vec<Value>| -> Result<(), String> {
            if let Some((prev, sent)) = pending_last.take() {
                if live && !sent {
                    let mut stdout = io::stdout();
                    writeln!(stdout, "{prev}").map_err(|e| e.to_string())?;
                    stdout.flush().map_err(|e| e.to_string())?;
                } else if !live {
                    values.push(prev);
                }
            }
            Ok(())
        };

    loop {
        let count = match reader.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            res => res.map_err(|e| e.to_string())?,
        };
        let eof = count == 0;
        pending.extend_from_slice(&buf[..count]);

        loop {
            let start = pending
                .iter()
                .position(|b| !b.is_ascii_whitespace())
                .unwrap_or(pending.len());
            pending.drain(..start);
            if pending.is_empty() {
                break;
            }
            let mut de = serde_json::Deserializer::from_slice(&pending).into_iter::<Value>();
            match de.next() {
                Some(Ok(val)) => {
                    let consumed = de.byte_offset();
                    if consumed == pending.len() && val.is_number() && !eof {
                        break;
                    }
                    flush_pending(&mut pending_last, &mut values)?;
                    let wrapped = match val {
                        Value::Object(_) => val,
                        Value::Array(_) => json!({ "items": val }),
                        _ => json!({ "value": val }),
                    };
                    let sent =
                        live && (wrapped.get("event").is_some() || wrapped.get("ok").is_some());
                    if sent {
                        let mut stdout = io::stdout();
                        writeln!(stdout, "{wrapped}").map_err(|e| e.to_string())?;
                        stdout.flush().map_err(|e| e.to_string())?;
                    }
                    pending_last = Some((wrapped, sent));
                    pending.drain(..consumed);
                    continue;
                }
                Some(Err(e)) if e.is_eof() && !eof => break,
                _ => {}
            }
            let end = match pending.iter().position(|b| *b == b'\n') {
                Some(idx) => idx + 1,
                None if eof => pending.len(),
                None => break,
            };
            diag.push_str(&String::from_utf8_lossy(&pending[..end]));
            if eof && pending[end - 1] != b'\n' {
                diag.push('\n');
            }
            pending.drain(..end);
        }
        if eof {
            break;
        }
    }

    let mut last_sent = false;
    if let Some((last, sent)) = pending_last.take() {
        values.push(last);
        last_sent = sent;
    }
    Ok((values, diag, last_sent))
}

fn read_stderr_stream(mut reader: impl Read, live: bool) -> Result<String, String> {
    let mut buf = [0u8; 8192];
    let mut out = Vec::new();
    loop {
        let count = match reader.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            res => res.map_err(|e| e.to_string())?,
        };
        if count == 0 {
            break;
        }
        out.extend_from_slice(&buf[..count]);
        if live {
            let mut stderr = io::stderr();
            let _ = stderr.write_all(&buf[..count]);
            let _ = stderr.flush();
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn normalize_legacy_keys(spec: &LegacySpec, values: &mut Map<String, Value>) {
    let mut known: Vec<String> = spec
        .positionals
        .iter()
        .map(|p| p.field.to_owned())
        .collect();
    for opt in spec.options {
        known.push(opt.name.replace('-', "_"));
    }
    let keys: Vec<String> = values.keys().cloned().collect();
    for key in keys {
        if known.contains(&key) {
            continue;
        }
        let snake = camel_to_snake(&key);
        if known.contains(&snake)
            && !values.contains_key(&snake)
            && let Some(v) = values.remove(&key)
        {
            values.insert(snake, v);
        }
    }
}

fn camel_to_snake(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (idx, ch) in s.chars().enumerate() {
        if ch == '-' {
            out.push('_');
        } else if ch.is_ascii_uppercase() {
            if idx > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn build_legacy_argv(
    spec: &LegacySpec,
    values: &Map<String, Value>,
    include_json: bool,
    passthrough: &[String],
) -> Result<Vec<String>, OgCliError> {
    let mut out = Vec::new();
    for pos in spec.positionals {
        match values.get(pos.field) {
            None | Some(Value::Null) if !pos.required => {}
            Some(Value::String(s)) if !pos.variadic => out.push(s.clone()),
            Some(Value::Array(items)) if pos.variadic => {
                if pos.required && items.is_empty() {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        format!("missing required positional `{}`", pos.field),
                    ));
                }
                for item in items {
                    let s = item.as_str().ok_or_else(|| {
                        OgCliError::new(
                            "CLI_INVALID_ARGS",
                            format!("positional `{}` entries must be strings", pos.field),
                        )
                    })?;
                    out.push(s.to_owned());
                }
            }
            _ => {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("missing or invalid positional `{}`", pos.field),
                ));
            }
        }
    }
    for opt in spec.options {
        let key = opt.name.replace('-', "_");
        let Some(val) = values.get(&key) else {
            if opt.required {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("missing required option --{}", opt.name),
                ));
            }
            continue;
        };
        if val.is_null() {
            continue;
        }
        let flag = format!("--{}", opt.name);
        match opt.kind {
            OptionKind::Flag => {
                if val.as_bool() == Some(true) {
                    out.push(flag);
                }
            }
            OptionKind::OptionalString => match val {
                Value::Bool(true) => out.push(flag),
                Value::Bool(false) => {}
                Value::String(s) => {
                    out.push(flag);
                    out.push(s.clone());
                }
                _ => {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        format!("--{} must be boolean or string", opt.name),
                    ));
                }
            },
            _ if opt.repeated => {
                let items = val.as_array().ok_or_else(|| {
                    OgCliError::new(
                        "CLI_INVALID_ARGS",
                        format!("--{} must be an array", opt.name),
                    )
                })?;
                for item in items {
                    out.push(flag.clone());
                    out.push(value_to_cli_string(item));
                }
            }
            _ => {
                out.push(flag);
                out.push(value_to_cli_string(val));
            }
        }
    }
    if include_json {
        out.push("--json".into());
    }
    if !passthrough.is_empty() {
        out.push("--".into());
        out.extend(passthrough.iter().cloned());
    }
    Ok(out)
}

fn value_to_cli_string(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn caller_paths_spec(spec: &LegacySpec, values: &Map<String, Value>) -> &'static str {
    match spec.cli_path {
        "create" => "dir",
        "brief" if values.get("target").and_then(Value::as_str) == Some("materials") => "subject",
        "brief" => "reference",
        "inspect frame" => "png",
        "inspect compare" => "reference render mask sheet flip",
        "inspect model" => "input compare=",
        "inspect sprite" | "inspect video" => "input out",
        "inspect ui" | "preview ui" | "preview vfx" | "preview terrain" | "explore" => "out",
        "preview model" => "input out env",
        "process script" => "file input= out",
        "bake materials" => "file",
        "bake textures" => "input from project= out",
        "export model" => "input? out",
        "export sfx" => "out",
        "run" => {
            "input commands_file out audio:null|device content platform_store platform_fake trace perf profile shared_token_file chrome cert key"
        }
        "dev" | "ui" | "check" | "upgrade" | "cost" => "input",
        "test" => "input inputs capture",
        "replay record" => "input commands_file platform_fake platform_journal loads content out",
        "replay compare" => "trace input content",
        "render" => "input commands_file out",
        "build" => "input out",
        "serve" => "input db secret_file world_secret_file server",
        "cook" => "input report",
        "bake lightmaps" | "bake probes" => "input",
        "migrate three" => "file out",
        "world-server" => "cert key config secret_file jwks store",
        "world-server load" | "world-server token" => "secret_file",
        "world-server cert" => "out_cert out_key",
        "api gen" | "api check" => "root",
        "process rig" => "input out skeleton",
        "process program" => "input",
        p if p.starts_with("process ") => "input out",
        "bake projection init" => "level run",
        "bake projection project" => "run image",
        "bake projection export" => "run out",
        p if p.starts_with("bake projection ") => "run",
        _ => "",
    }
}

fn resolve_caller_paths(spec: &LegacySpec, values: &mut Map<String, Value>, cwd: &Path) {
    fn resolve(value: &mut Value, cwd: &Path, mode: &str) {
        match value {
            Value::Array(items) => {
                for item in items {
                    resolve(item, cwd, mode);
                }
            }
            Value::String(s) => {
                let (prefix, path) = if mode == "=" {
                    s.split_once('=')
                        .map_or((None, s.as_str()), |(name, path)| (Some(name), path))
                } else {
                    (None, s.as_str())
                };
                if mode == "?"
                    && !cwd.join(path).exists()
                    && Path::new(path).extension().is_none()
                    && !path.starts_with('.')
                {
                    return;
                }
                if path == "-" || path.starts_with('@') || path.contains("://") {
                    return;
                }
                if let Some(literals) = mode.strip_prefix(':')
                    && literals.split('|').any(|literal| literal == path)
                {
                    return;
                }
                let joined = if Path::new(path).is_absolute() {
                    PathBuf::from(path)
                } else {
                    cwd.join(path)
                };
                let resolved = joined.to_string_lossy().into_owned();
                *s = prefix.map_or_else(|| resolved.clone(), |name| format!("{name}={resolved}"));
            }
            _ => {}
        }
    }
    for field in caller_paths_spec(spec, values).split_whitespace() {
        let name = field
            .split(':')
            .next()
            .unwrap()
            .trim_end_matches(['?', '=']);
        if let Some(val) = values.get_mut(name) {
            resolve(val, cwd, &field[name.len()..]);
        }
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
            let mut keys: Vec<&String> = props.keys().collect();
            keys.sort();
            for key in keys {
                if action.positionals().iter().any(|p| p.field == key) {
                    continue;
                }
                let cli_flag = camel_to_snake(key).replace('_', "-");
                let desc = props[key]
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("");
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
