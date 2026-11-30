//! Requests for asset generators, using the knowledge package's one brief
//! implementation. This command never generates or installs an asset.

use std::path::Path;
use std::process::ExitCode;

pub const USAGE: &str = "usage: og brief <art-kind> <subject> [--reference <path>]... [--metres N] [--aspect W:H] [--project <dir>] [--json]\n       og brief audio [--role <role>] [--premise <line>] [--project <dir>] [--json]\n       og brief materials <library.ts> [--project <dir>] [--json]";

pub fn run(args: &[&str]) -> ExitCode {
    match request(args) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("og brief: {error}");
            ExitCode::from(2)
        }
    }
}

fn request(args: &[&str]) -> Result<ExitCode, String> {
    let [kind, tail @ ..] = args else {
        return Err(USAGE.into());
    };
    let audio = *kind == "audio";
    let materials = *kind == "materials";
    let (subject, rest) = if audio {
        (None, tail)
    } else {
        let [subject, rest @ ..] = tail else {
            return Err(USAGE.into());
        };
        if subject.starts_with('-') {
            return Err(USAGE.into());
        }
        (Some(*subject), rest)
    };
    if kind.starts_with('-') {
        return Err(USAGE.into());
    }
    let mut project = ".";
    let mut flags = rest.iter();
    while let Some(flag) = flags.next() {
        match *flag {
            "--json" => {}
            "--project" | "--role" | "--premise" | "--reference" | "--metres" | "--aspect" => {
                if (matches!(*flag, "--role" | "--premise") && !audio)
                    || (audio && matches!(*flag, "--reference" | "--metres" | "--aspect"))
                    || (materials && *flag != "--project")
                {
                    return Err(format!("{flag} is not an option for {kind}. {USAGE}"));
                }
                let value = flags
                    .next()
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("{flag} needs a value. {USAGE}"))?;
                if *flag == "--project" {
                    project = value;
                }
            }
            _ => return Err(format!("unexpected argument {flag}. {USAGE}")),
        }
    }
    if materials {
        let library = Path::new(project).join(subject.expect("material file checked above"));
        let path = library.to_string_lossy();
        let mut forwarded = vec![path.as_ref()];
        if rest.contains(&"--json") {
            forwarded.push("--json");
        }
        return Ok(super::materials::brief(&forwarded));
    }
    let engine = crate::project::engine_package(Some(Path::new(project)))
        .ok_or(crate::project::NO_ENGINE)?;
    let script = [
        "knowledge/scripts/brief.ts",
        "../knowledge/scripts/brief.ts",
    ]
    .into_iter()
    .find(|script| engine.join(script).is_file())
    .ok_or("engine package has no knowledge/scripts/brief.ts")?;
    let status = crate::project::bun(&engine, script)
        .args(args)
        .status()
        .map_err(|e| format!("{}: {e}", crate::project::NO_BUN))?;
    Ok(ExitCode::from(status.code().unwrap_or(1) as u8))
}
