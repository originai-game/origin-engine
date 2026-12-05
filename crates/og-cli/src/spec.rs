//! The command tree, argument contract and transport shared by CLI and MCP.
use serde_json::{Map, Value, json};
use std::{path::PathBuf, process::ExitCode};

mod catalogue;
mod schema;
#[cfg(test)]
mod template;

pub use catalogue::commands;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Author,
    Server,
    EngineRepo,
}

pub struct CommandSpec {
    pub path: &'static str,
    pub summary: &'static str,
    pub positional: &'static str,
    /// `name=type` is valued, `name` is boolean; `...` is repeatable.
    pub options: &'static str,
    pub scope: Scope,
    pub execute: fn(&[&str]) -> ExitCode,
}

/// The validated invocation, independent of CLI option order or transport.
struct Invocation {
    values: Map<String, Value>,
    json: bool,
}

impl CommandSpec {
    /// Files supplied by the caller, not project-owned destinations or asset IDs.
    /// `?` preserves catalogue/asset IDs; `=` resolves a name=file pair;
    /// `:a|b` preserves literal modes alongside file paths.
    fn caller_paths(&self, values: &Map<String, Value>) -> &'static str {
        match self.path {
            "create" => "dir",
            "set" => "batch",
            "brief" if values.get("target").and_then(Value::as_str) == Some("materials") => {
                "subject"
            }
            "brief" => "reference",
            "add asset" => "paths",
            "add prefab" if values.contains_key("entity") => "",
            "add source" | "add test" | "add content" | "add scene" | "add prefab" | "add look" => {
                "from"
            }
            "add vfx" | "add font" => "pack? from",
            "inspect frame" => "png",
            "inspect compare" => "reference render mask sheet flip",
            "inspect model" => "input compare=",
            "inspect sprite" | "inspect video" => "input out",
            "inspect ui" | "preview ui" | "preview style" | "preview vfx" | "preview terrain"
            | "probe" | "explore" => "out",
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
            "replay record" => {
                "input commands_file platform_fake platform_journal loads content out"
            }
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
            path if path.starts_with("process ") => "input out",
            "bake projection init" => "level run",
            "bake projection project" => "run image",
            "bake projection export" => "run out",
            path if path.starts_with("bake projection ") => "run",
            _ => "",
        }
    }

    /// JSON pointers to image output subtrees, recursively scanned for PNGs.
    pub fn image_outputs(&self) -> &'static [&'static str] {
        match self.path {
            "inspect compare" => &["/sheet", "/flip/heatMap"],
            "inspect sprite" => &["/out"],
            "inspect video" => &["/first", "/last", "/sheet"],
            "inspect ui" | "preview ui" => &["/frames", "/sheets", "/film"],
            "preview style" | "preview terrain" => &[""],
            "preview model" => &["/images"],
            "preview vfx" => &["/items"],
            "probe" => &[""],
            _ => &[],
        }
    }

    fn resolve_paths(&self, values: &mut Map<String, Value>, cwd: &std::path::Path) {
        fn resolve(value: &mut Value, cwd: &std::path::Path, mode: &str) {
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
                    // IDs remain IDs. Explicit paths are resolved even if missing,
                    // so a failed read names the caller's file, not another file.
                    if mode == "?"
                        && !cwd.join(path).exists()
                        && std::path::Path::new(path).extension().is_none()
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
                    let path = cwd.join(path).to_string_lossy().into_owned();
                    *s = prefix.map_or_else(|| path.clone(), |name| format!("{name}={path}"));
                }
                _ => {}
            }
        }
        for field in self.caller_paths(values).split_whitespace() {
            let name = field
                .split(':')
                .next()
                .unwrap()
                .trim_end_matches(['?', '=']);
            if let Some(value) = values.get_mut(name) {
                resolve(value, cwd, &field[name.len()..]);
            }
        }
    }

    fn validate(&self, values: &Map<String, Value>) -> Result<(), String> {
        // Both transports validate the very schema advertised to MCP clients.
        og_core::reflect::source::InputSchema::<Value>::from_document(self.schema())?
            .validate(&Value::Object(values.clone()))
            .map_err(|e| e.to_string())
    }
    fn cli_values(&self, rest: &mut [String]) -> Result<Invocation, String> {
        let fields = self.fields();
        let mut values = Map::new();
        let mut positional = Vec::new();
        let mut json = false;
        let mut i = 0;
        while i < rest.len() {
            if rest[i] == "--" {
                positional.extend(rest[i + 1..].iter().cloned());
                break;
            }
            if rest[i] == "-o" {
                rest[i] = "--out".into();
            }
            if let Some(flag) = rest[i].strip_prefix("--") {
                let Some(&(name, ty, repeated)) = fields.iter().find(|(name, _, _)| *name == flag)
                else {
                    return Err(format!("unknown option --{flag}"));
                };
                let value = if ty == "boolean" {
                    Value::Bool(true)
                } else {
                    i += 1;
                    let raw = rest
                        .get(i)
                        .filter(|s| !s.starts_with("--"))
                        .ok_or_else(|| format!("--{name} needs a value"))?;
                    match ty {
                        "integer" => raw
                            .parse::<i64>()
                            .map(Value::from)
                            .or_else(|_| raw.parse::<u64>().map(Value::from))
                            .map_err(|_| format!("--{name}: invalid integer: {raw}"))?,
                        "number" => raw
                            .parse::<f64>()
                            .ok()
                            .and_then(serde_json::Number::from_f64)
                            .map(Value::Number)
                            .ok_or_else(|| format!("--{name}: invalid number: {raw}"))?,
                        "json" => {
                            serde_json::from_str(raw).map_err(|e| format!("--{name}: {e}"))?
                        }
                        _ => Value::String(raw.clone()),
                    }
                };
                if name == "json" {
                    json = true;
                } else {
                    let key = name.replace('-', "_");
                    if repeated {
                        values
                            .entry(key)
                            .or_insert_with(|| json!([]))
                            .as_array_mut()
                            .expect("repeatable option")
                            .push(value);
                    } else if values.insert(key, value).is_some() {
                        return Err(format!("duplicate option --{name}"));
                    }
                }
            } else {
                positional.push(rest[i].clone());
            }
            i += 1;
        }
        let mut positional = positional.into_iter();
        for p in self.positional.split_whitespace() {
            let name = p.trim_end_matches(['?', '*', '+']);
            if p.ends_with(['*', '+']) {
                values.insert(name.into(), json!(positional.by_ref().collect::<Vec<_>>()));
            } else if let Some(value) = positional.next() {
                values.insert(name.into(), Value::String(value));
            }
        }
        if positional.next().is_some() {
            return Err(format!(
                "usage: og {} {} [options]",
                self.path, self.positional
            ));
        }
        self.validate(&values)?;
        Ok(Invocation { values, json })
    }
    pub fn arguments(&self, values: &Map<String, Value>) -> Result<Vec<String>, String> {
        self.argv(values, true, true)
    }
    /// Leaf adapters consume a canonical spelling, never the original argv.
    /// MCP requests JSON; CLI preserves its requested presentation mode.
    fn argv(
        &self,
        values: &Map<String, Value>,
        json: bool,
        include_project: bool,
    ) -> Result<Vec<String>, String> {
        self.validate(values)?;
        let mut out = self
            .path
            .split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>();
        for p in self.positional.split_whitespace() {
            let name = p.trim_end_matches(['?', '*', '+']);
            match values.get(name) {
                Some(Value::String(s)) if !p.ends_with(['*', '+']) => out.push(s.clone()),
                Some(Value::Array(a)) if p.ends_with(['*', '+']) => {
                    if a.is_empty() && p.ends_with('+') {
                        return Err(format!("{name} must not be empty"));
                    }
                    for v in a {
                        out.push(
                            v.as_str()
                                .ok_or("positional array values must be strings")?
                                .into(),
                        );
                    }
                }
                None if p.ends_with(['?', '*']) => {}
                _ => return Err(format!("missing or invalid {name}")),
            }
        }
        for (name, ty, repeated) in self.fields() {
            if name == "json"
                || name == "project" && self.path != "bake textures" && !include_project
            {
                continue;
            }
            let Some(value) = values.get(&name.replace('-', "_")) else {
                continue;
            };
            let vs = if repeated {
                value
                    .as_array()
                    .ok_or_else(|| format!("{name} must be an array"))?
                    .iter()
                    .collect::<Vec<_>>()
            } else {
                vec![value]
            };
            for v in vs {
                if ty == "boolean" {
                    if v.as_bool().ok_or("expected boolean")? {
                        out.push(format!("--{name}"));
                    }
                } else {
                    out.push(format!("--{name}"));
                    out.push(if ty == "json" {
                        v.to_string()
                    } else if ty == "integer" && v.is_f64() {
                        // JSON Schema accepts 1.0 as an integer; Rust leaf
                        // parsers require its integral command-line spelling.
                        format!("{:.0}", v.as_f64().expect("JSON number"))
                    } else if let Some(s) = v.as_str() {
                        s.into()
                    } else {
                        v.to_string()
                    });
                }
            }
        }
        if json {
            out.push("--json".into());
        }
        Ok(out)
    }
}

pub fn help(prefix: &[&str]) -> Option<String> {
    let prefix = prefix.join(" ");
    let internal = std::env::current_dir()
        .ok()
        .and_then(|p| crate::find_root(&p))
        .is_some();
    let mut text = String::from("og: the Origin Engine tool\n\nusage: og <command> [options]\n\n");
    if prefix.is_empty() {
        for (section, group) in [
            ("Author workflows", 0),
            ("Infrastructure", 1),
            ("Engine repository", 2),
        ] {
            if group == 2 && !internal {
                continue;
            }
            text.push_str(&format!("{section}:\n"));
            let mut shown = std::collections::BTreeSet::new();
            for spec in commands() {
                let verb = spec.path.split_whitespace().next().unwrap();
                let infrastructure =
                    matches!(verb, "mcp" | "cook" | "cache" | "relay" | "world-server");
                let section = if spec.scope == Scope::EngineRepo {
                    2
                } else if infrastructure {
                    1
                } else {
                    0
                };
                let name = if group == 2 { spec.path } else { verb };
                if section == group && shown.insert(name) {
                    text.push_str(&format!("  {name}\n"));
                }
            }
            text.push('\n');
        }
        text.push_str("Use og <command> --help for targets and options. --json emits NDJSON; --project selects a project.\n");
        return Some(text);
    }
    let mut count = 0;
    for spec in commands().iter().filter(|s| {
        (s.scope != Scope::EngineRepo || internal)
            && (prefix.is_empty() || s.path == prefix || s.path.starts_with(&format!("{prefix} ")))
    }) {
        count += 1;
        text.push_str(&format!(
            "  {} {}\n      {}\n",
            spec.path, spec.positional, spec.summary
        ));
        for positional in spec.positional.split_whitespace() {
            let name = positional.trim_end_matches(['?', '*', '+']);
            if let Some(choices) = spec.positional_enum(name) {
                text.push_str(&format!("      <{name}>: {}\n", choices.join("|")));
            }
        }
        for (name, ty, repeat) in spec.fields() {
            let required = spec.options.split_whitespace().any(|field| {
                field.ends_with('!') && field.split_once('=').is_some_and(|(n, _)| n == name)
            });
            text.push_str(&format!(
                "      --{name}{}{}{}\n",
                if ty == "boolean" {
                    String::new()
                } else {
                    format!(" <{ty}>")
                },
                if repeat { " (repeatable)" } else { "" },
                if required { " (required)" } else { "" }
            ));
        }
        match spec.path {
            "add content" => text.push_str("      Supply --value JSON or --from a source file. --value fields follow the selected kind's author schema.\n"),
            "replay record" => text.push_str("      Supply --commands or --commands-file.\n"),
            "run" => text.push_str("      With --device: --seconds, --port, --out, --size, --headed, --chrome, --cert, --key, --host, --require-checked. Other run options are native-only.\n"),
            "test" => text.push_str("      Native: --filter, --skip, --affected, --jobs, --require-checked.\n      With --host web: --ticks, --seed, --inputs, --capture, --size, --frames, --setup.\n"),
            _ => {}
        }
    }
    (count > 0).then_some(text)
}

/// Resolve once for both transports; implementations receive only their arguments.
pub fn dispatch(args: &[&str]) -> ExitCode {
    let specs = commands();
    let Some(spec) = specs
        .iter()
        .filter(|s| {
            let p = s.path.split_whitespace().collect::<Vec<_>>();
            args.starts_with(&p)
        })
        .max_by_key(|s| s.path.split_whitespace().count())
    else {
        eprintln!("og: unknown command `{}`; use og --help", args.join(" "));
        return ExitCode::from(2);
    };
    let n = spec.path.split_whitespace().count();
    let mut rest = args[n..].iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut invocation = match spec.cli_values(&mut rest) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("og {}: {error}", spec.path);
            return ExitCode::from(2);
        }
    };
    // Project-owned edits use the root; external files retain the caller's cwd.
    // Texture projection's --project names a view/image pair, not a directory.
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    spec.resolve_paths(&mut invocation.values, &cwd);
    let selected = (spec.path != "bake textures")
        .then(|| invocation.values.get("project").and_then(Value::as_str))
        .flatten()
        .map(PathBuf::from);
    let start = selected
        .as_ref()
        .map(|p| {
            if p.is_absolute() {
                p.clone()
            } else {
                cwd.join(p)
            }
        })
        .unwrap_or_else(|| cwd.clone());
    let root = start
        .ancestors()
        .find(|p| p.join("og-project.json").is_file())
        .map(PathBuf::from);
    if selected.is_some() && root.is_none() {
        eprintln!("{}: no og-project.json", start.display());
        return ExitCode::FAILURE;
    }
    struct RestoreDirectory(PathBuf);
    impl Drop for RestoreDirectory {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }
    let _restore = RestoreDirectory(cwd);
    if (selected.is_some()
        || spec.scope == Scope::Author && spec.path != "create" && spec.path != "mcp")
        && let Some(root) = root
        && let Err(e) = std::env::set_current_dir(root)
    {
        eprintln!("og: {e}");
        return ExitCode::FAILURE;
    }
    let canonical = match spec.argv(
        &invocation.values,
        invocation.json && spec.scope != Scope::EngineRepo,
        false,
    ) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("og {}: {error}", spec.path);
            return ExitCode::from(2);
        }
    };
    let mut rest = canonical[n..].to_vec();
    if spec.path.starts_with("bake projection ") {
        rest.insert(0, spec.path.split_whitespace().last().unwrap().into());
    }
    let rest = rest.iter().map(String::as_str).collect::<Vec<_>>();
    (spec.execute)(&rest)
}

/// The launcher's bootstrap parser is generated from this same command tree.
pub fn launcher_project_inputs() -> og_idl::Generated {
    let inputs = commands()
        .into_iter()
        .filter_map(|command| {
            let input = command
                .positional
                .split_whitespace()
                .position(|p| p == "input?")?;
            let flags = command
                .fields()
                .into_iter()
                .filter(|(_, ty, _)| *ty == "boolean")
                .map(|(name, _, _)| name)
                .collect::<Vec<_>>();
            Some((
                command.path.to_string(),
                json!({"input":input,"flags":flags}),
            ))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    og_idl::Generated {
        path: "packages/launcher/project-inputs.json".into(),
        contents: serde_json::to_string_pretty(&inputs).expect("launcher command metadata") + "\n",
    }
}

/// The advertised CLI/MCP contracts must themselves be valid JSON Schemas,
/// even for commands whose handlers are not exercised by a particular test.
#[test]
fn command_schemas_are_structurally_valid() {
    use og_core::reflect::source::InputSchema;

    for command in commands() {
        for (direction, document) in [
            ("input", command.schema()),
            ("output", command.output_schema()),
        ] {
            // This existing API compiles the schema with JSON Schema's default
            // meta-schema validation enabled, and resolves every local $ref.
            InputSchema::<Value>::from_document(document)
                .unwrap_or_else(|error| panic!("og {} {direction} schema: {error}", command.path));
        }
    }
}
