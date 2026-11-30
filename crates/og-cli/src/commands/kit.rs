//! Install a project-owned kit using the creator beside this engine.
use crate::project;
use std::process::ExitCode;

pub fn run(args: &[&str]) -> ExitCode {
    let Some(engine) = project::engine_package(None) else {
        eprintln!("og add kit: {}", project::NO_ENGINE);
        return ExitCode::FAILURE;
    };
    let script = engine.join("../create/bin/kits.ts");
    if !script.is_file() {
        eprintln!(
            "og add kit: no adapter at {}; reinstall the engine distribution",
            script.display()
        );
        return ExitCode::FAILURE;
    }
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("og add kit: cannot locate running engine: {error}");
            return ExitCode::FAILURE;
        }
    };
    match project::bun(&engine, "../create/bin/kits.ts")
        .env("OG_KIT_OG", executable)
        .args(args)
        .status()
    {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!("og add kit: {} ({error})", project::NO_BUN);
            ExitCode::FAILURE
        }
    }
}
