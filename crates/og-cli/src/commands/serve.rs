//! `og serve [dist|project] [--port P] [--host H] [--db FILE | --database-url URL]
//! [--auth standalone|hs256|jwks] [--secret-file F] [--jwks URL] [--audience A]
//! [--issuer I] [--world-secret-file F] [--server FILE] [--allow-data-loss] [--dev]`:
//! standalone production server hosting the built game (`dist/`) and its Bun backend
//! (`dist/server/server.js` or `project.ts`'s `server.entry`) on the same origin.

use crate::project::{self, Project};
use crate::relay::{self, Target};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: og serve [dist|project] [--port P] [--host H] [--db FILE] [--database-url URL] [--auth standalone|hs256|jwks] [--secret-file F] [--jwks URL] [--audience A] [--issuer I] [--world-secret-file F] [--server FILE] [--allow-data-loss] [--dev]";

fn stop_group(group: Target) {
    #[cfg(unix)]
    if let Target::Group(pgid) = group {
        // SAFETY: pgid is a process group og started.
        unsafe {
            libc::kill(-(pgid as i32), libc::SIGKILL);
        }
    }
    #[cfg(not(unix))]
    let _ = group;
}

pub fn run(args: &[&str]) -> ExitCode {
    let mut target = ".".to_string();
    let mut forward: Vec<String> = Vec::new();
    let mut explicit_server: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--json" => forward.push("--json".into()),
            flag @ ("--allow-data-loss" | "--dev") => {
                forward.push(flag.into());
            }
            flag @ ("--port"
            | "--host"
            | "--db"
            | "--database-url"
            | "--auth"
            | "--secret-file"
            | "--jwks"
            | "--audience"
            | "--issuer"
            | "--world-secret-file"
            | "--server") => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("og serve: {flag} needs a value. {USAGE}");
                    return ExitCode::from(2);
                };
                match flag {
                    "--db" | "--secret-file" | "--world-secret-file" => {
                        let abs = match std::path::absolute(v) {
                            Ok(p) => p,
                            Err(e) => {
                                eprintln!("og serve: {flag} {v}: {e}");
                                return ExitCode::from(2);
                            }
                        };
                        forward.push(flag.into());
                        forward.push(abs.display().to_string());
                    }
                    "--server" => {
                        let abs = match std::path::absolute(v) {
                            Ok(p) => p,
                            Err(e) => {
                                eprintln!("og serve: {flag} {v}: {e}");
                                return ExitCode::from(2);
                            }
                        };
                        explicit_server = Some(abs);
                    }
                    _ => {
                        forward.push(flag.into());
                        forward.push((*v).to_string());
                    }
                }
                i += 1;
            }
            other if other.starts_with('-') => {
                eprintln!("og serve: unknown option `{other}`. {USAGE}");
                return ExitCode::from(2);
            }
            other => target = other.to_string(),
        }
        i += 1;
    }

    let raw_target = match std::path::absolute(&target) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("og serve: {target}: {e}");
            return ExitCode::FAILURE;
        }
    };

    // Determine dist directory and project context (if target is a project root,
    // use its dist/ directory and fall back to its server.entry when dist/server/server.js
    // has not been built yet).
    let (dist_dir, project_root, fallback_server) = if raw_target.join("og-project.json").is_file()
    {
        match Project::open(&raw_target) {
            Ok(p) => {
                let dist = p.root.join(&p.out);
                (dist, Some(p.root), p.server)
            }
            Err(e) => {
                eprintln!("og serve: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        (raw_target.clone(), None, None)
    };

    let Some(package) = project::engine_package(project_root.as_deref()) else {
        eprintln!("og serve: {}", project::NO_ENGINE);
        return ExitCode::FAILURE;
    };

    let mut cmd = project::bun(&package, "src/node/serve.ts");
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    if dist_dir.is_dir() {
        cmd.arg("--dir").arg(&dist_dir);
    } else if explicit_server.is_none() && fallback_server.is_none() {
        eprintln!(
            "og serve: {} does not exist (run `og build` first or pass `--server <entry>`)",
            dist_dir.display()
        );
        return ExitCode::FAILURE;
    }
    if let Some(server) = explicit_server {
        cmd.arg("--server").arg(server);
    } else if !dist_dir.join("server/server.js").is_file()
        && let Some(server) = fallback_server
    {
        cmd.arg("--server").arg(server);
    }
    cmd.args(&forward);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("og serve: {} ({e})", project::NO_BUN);
            return ExitCode::FAILURE;
        }
    };
    let group = Target::Group(child.id());
    relay::start(group);
    loop {
        if let Some(sig) = relay::received() {
            relay::finish(group, sig, Duration::from_secs(5), || {
                matches!(child.try_wait(), Ok(Some(_)))
            });
        }
        if let Ok(Some(status)) = child.try_wait() {
            relay::stop();
            stop_group(group);
            return project::exit_of(status);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
