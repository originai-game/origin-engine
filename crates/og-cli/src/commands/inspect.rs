//! Read-only fact queries. Each target calls the subsystem that owns its facts.
use super::{model as mesh, style};
use std::process::ExitCode;

pub fn art(args: &[&str]) -> ExitCode {
    if let Some(at) = args.iter().position(|a| *a == "--builtin-style") {
        let Some(id) = args.get(at + 1) else {
            return ExitCode::from(2);
        };
        return match style::inspect(id) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("og: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let code = crate::style_check::run(args);
    // Measurements are facts, not a taste gate. A contract miss is still
    // a successfully measured frame; unreadable inputs remain failures.
    if code == ExitCode::from(3) {
        ExitCode::SUCCESS
    } else {
        code
    }
}

pub fn model(args: &[&str]) -> ExitCode {
    let compare = args.contains(&"--compare");
    let a = args
        .iter()
        .map(|arg| if *arg == "--compare" { "--image" } else { arg })
        .collect::<Vec<_>>();
    mesh::execute(
        &a,
        if compare {
            mesh::compare::run
        } else {
            mesh::measure::run
        },
    )
}
