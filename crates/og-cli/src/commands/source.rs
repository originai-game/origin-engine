//! Transactional project authoring. The command kernel only dispatches here.
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf, process::ExitCode};

#[path = "authoring/add.rs"]
mod add;
#[path = "authoring/layout.rs"]
mod layout;
#[path = "authoring/paths.rs"]
mod paths;
#[path = "authoring/screen.rs"]
mod screen;
#[path = "authoring/set.rs"]
mod set;
#[path = "authoring/transaction.rs"]
mod transaction;

#[derive(Default)]
struct Options {
    root: PathBuf,
    words: Vec<String>,
    flags: std::collections::BTreeMap<String, String>,
    force: bool,
    unset: bool,
}

impl Options {
    fn parse(args: &[&str]) -> Result<Self, String> {
        let mut out = Self {
            root: PathBuf::from("."),
            ..Self::default()
        };
        let mut it = args.iter().copied();
        while let Some(arg) = it.next() {
            match arg {
                "--" => {
                    out.words.extend(it.map(str::to_owned));
                    break;
                }
                "--json" => {}
                "--force" => out.force = true,
                "--unset" => out.unset = true,
                "--activate" | "--sync" | "--any-engine" | "--db" => {
                    out.flags.insert(arg.into(), "true".into());
                }
                "--project" => out.root = it.next().ok_or("--project needs a directory")?.into(),
                "--from" | "--value" | "--batch" | "--pin-at" | "--pin-area" | "--within"
                | "--clear" | "--wire" | "--builtin" | "--into" | "--extends" | "--mood"
                | "--to" | "--role" | "--id" | "--seed" | "--pitch" | "--length" | "--volume"
                | "--locale" => {
                    let value = it.next().ok_or_else(|| format!("{arg} needs a value"))?;
                    if out.flags.insert(arg.into(), value.into()).is_some() {
                        return Err(format!("duplicate option {arg}"));
                    }
                }
                a if a.starts_with('-') => return Err(format!("unknown option {a}")),
                a => out.words.push(a.into()),
            }
        }
        Ok(out)
    }

    fn flag(&self, name: &str) -> Option<&str> {
        self.flags.get(name).map(String::as_str)
    }

    fn allow(&self, names: &[&str]) -> Result<(), String> {
        for key in self.flags.keys() {
            if !names.contains(&key.as_str()) {
                return Err(format!("unknown option {key} for this operation"));
            }
        }
        Ok(())
    }
}

fn input(file: &str) -> Result<String, String> {
    if file != "-" {
        return std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"));
    }
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

fn outcome(args: &[&str], operation: &str, result: Result<Value, String>) -> ExitCode {
    match result {
        Ok(value) => {
            println!("{value}");
            if value["ok"] == false {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            if args.contains(&"--json") {
                let err = crate::output::OgCliError::new("CLI_SOURCE_ERROR", error).to_value();
                println!("{}", json!({"ok":false,"error":err}));
            } else {
                eprintln!("og {operation}: {error}");
            }
            ExitCode::from(2)
        }
    }
}

pub fn run(args: &[&str], editing: bool) -> ExitCode {
    if editing {
        return set(args);
    }
    add(args)
}

pub fn add(args: &[&str]) -> ExitCode {
    outcome(args, "add", Options::parse(args).and_then(add::execute))
}

pub fn set(args: &[&str]) -> ExitCode {
    let options = match Options::parse(args) {
        Ok(o) => o,
        Err(e) => return outcome(args, "set", Err(e)),
    };
    if options.flag("--pin-at").is_some() || options.flag("--pin-area").is_some() {
        return outcome(args, "set", set::pin(options));
    }
    outcome(args, "set", set::execute(options))
}

pub fn run_move(args: &[&str]) -> ExitCode {
    outcome(
        args,
        "mv",
        Options::parse(args).and_then(paths::move_source),
    )
}

pub fn run_remove(args: &[&str]) -> ExitCode {
    outcome(args, "rm", Options::parse(args).and_then(paths::remove))
}
