//! `og process script`: the cook's deterministic TS executor, without a world.
use og_cook::cook::generator::{Program, Spec};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

pub fn run(args: &[&str]) -> ExitCode {
    let result = execute(args);
    match result {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("og process script: {e}");
            ExitCode::FAILURE
        }
    }
}

fn execute(args: &[&str]) -> Result<serde_json::Value, String> {
    let Some(file) = args.first().filter(|s| !s.starts_with('-')) else {
        return Err("usage: og process script <file.ts> [--project DIR] [--params JSON] [--seed N] [--input name=path] [--out FILE] [--json]".into());
    };
    let mut spec = Spec {
        script: (*file).into(),
        params: serde_json::json!({}),
        seed: 1,
        inputs: BTreeMap::new(),
    };
    let mut root = ".";
    let mut output = None;
    let mut it = args[1..].iter();
    while let Some(flag) = it.next() {
        if *flag == "--json" {
            continue;
        }
        let value = it.next().ok_or_else(|| format!("{flag} takes a value"))?;
        match *flag {
            "--project" => root = value,
            "--params" => {
                spec.params = serde_json::from_str(value).map_err(|e| format!("--params: {e}"))?;
                if !spec.params.is_object() {
                    return Err("--params must be a JSON object".into());
                }
            }
            "--seed" => spec.seed = value.parse().map_err(|_| "--seed is a u32")?,
            "--input" => {
                let (name, path) = value.split_once('=').ok_or("--input takes name=path")?;
                if name.is_empty() || spec.inputs.insert(name.into(), path.into()).is_some() {
                    return Err(format!("empty or duplicate input name: {name}"));
                }
            }
            "--out" => output = Some(*value),
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    let root = Path::new(root).canonicalize().map_err(|e| e.to_string())?;
    // The action dispatcher resolves caller files; the deterministic realm names its
    // captured inputs relative to a closed root, including in the cache key.
    for path in std::iter::once(&mut spec.script).chain(spec.inputs.values_mut()) {
        if Path::new(path).is_absolute() {
            *path = Path::new(path)
                .strip_prefix(&root)
                .map_err(|_| format!("generator path leaves its input root: {path}"))?
                .to_string_lossy()
                .into_owned();
        }
    }
    let program = Program::prepare(&root, "", &spec)?;
    let data = program.run()?;
    if let Some(path) = output {
        let bytes = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
        og_cook::cook::cache::atomic_write(Path::new(path), &bytes)
            .map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(
        serde_json::json!({"key": program.key, "output": output, "data": output.is_none().then_some(data)}),
    )
}
