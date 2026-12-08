//! `og serve [dist|project] [--port P] [--host H] [--db FILE | --database-url URL]
//! [--auth standalone|hs256|jwks] [--secret-file F] [--jwks URL] [--audience A]
//! [--issuer I] [--world-secret-file F] [--server FILE] [--allow-data-loss] [--dev]`:
//! standalone production server hosting the built game (`dist/`) and its Bun backend
//! (`dist/server/server.js` or `project.ts`'s `server.entry`) on the same origin.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use crate::relay::{self, Target};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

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

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServeReq {
    /// Optional built `dist/` or project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// HTTP listen port.
    #[serde(default)]
    pub port: Option<u16>,
    /// Bind host address.
    #[serde(default)]
    pub host: Option<String>,
    /// SQLite database file path.
    #[serde(default)]
    pub db: Option<String>,
    /// External database URL.
    #[serde(default)]
    pub database_url: Option<String>,
    /// Auth mode: `"standalone"`, `"hs256"`, or `"jwks"`.
    #[serde(default)]
    pub auth: Option<String>,
    /// HS256 signing secret file.
    #[serde(default)]
    pub secret_file: Option<String>,
    /// JWKS endpoint URL or file path.
    #[serde(default)]
    pub jwks: Option<String>,
    /// Expected JWT audience.
    #[serde(default)]
    pub audience: Option<String>,
    /// Expected JWT issuer.
    #[serde(default)]
    pub issuer: Option<String>,
    /// World-server signing secret file.
    #[serde(default)]
    pub world_secret_file: Option<String>,
    /// Explicit server entry file path.
    #[serde(default)]
    pub server: Option<String>,
    /// Allow destructive schema changes on startup.
    #[serde(default)]
    pub allow_data_loss: bool,
    /// Enable development mode.
    #[serde(default)]
    pub dev: bool,
}

pub struct ServeAction;

impl Action for ServeAction {
    type Req = ServeReq;
    type Resp = Value;

    const NAME: &'static str = "serve";
    const CLI_PATH: &'static str = "serve";
    const SUMMARY: &'static str = "Serve a built game and its standalone backend on one origin";
    const SCOPE: Scope = Scope::Author;
    const BLOCKING: bool = true;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: ServeReq) -> Result<ActionOutput<Value>, OgCliError> {
        let mut forward: Vec<String> = Vec::new();
        if ctx.json {
            forward.push("--json".into());
        }
        if req.allow_data_loss {
            forward.push("--allow-data-loss".into());
        }
        if req.dev {
            forward.push("--dev".into());
        }
        if let Some(p) = req.port {
            forward.extend(["--port".into(), p.to_string()]);
        }
        for (flag, val) in [
            ("--host", &req.host),
            ("--database-url", &req.database_url),
            ("--auth", &req.auth),
            ("--jwks", &req.jwks),
            ("--audience", &req.audience),
            ("--issuer", &req.issuer),
        ] {
            if let Some(v) = val {
                forward.extend([flag.into(), v.clone()]);
            }
        }
        for (flag, val) in [
            ("--db", &req.db),
            ("--secret-file", &req.secret_file),
            ("--world-secret-file", &req.world_secret_file),
        ] {
            if let Some(v) = val {
                forward.extend([
                    flag.into(),
                    ctx.resolve_caller_path(v).display().to_string(),
                ]);
            }
        }
        let explicit_server = req.server.as_deref().map(|s| ctx.resolve_caller_path(s));
        let raw_target = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };

        let (dist_dir, project_root, fallback_server) =
            if raw_target.join("og-project.json").is_file() {
                let p = Project::open(&raw_target)
                    .map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
                let dist = p.root.join(&p.out);
                (dist, Some(p.root), p.server)
            } else {
                (raw_target.clone(), None, None)
            };

        let package = project::engine_package(project_root.as_deref())
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;

        let mut cmd = project::bun(&package, "src/node/serve.ts");
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        if dist_dir.is_dir() {
            cmd.arg("--dir").arg(&dist_dir);
        } else if explicit_server.is_none() && fallback_server.is_none() {
            return Err(OgCliError::new(
                "CLI_SERVE_ERROR",
                format!(
                    "{} does not exist (run `og build` first or pass `--server <entry>`)",
                    dist_dir.display()
                ),
            ));
        }
        if let Some(server) = explicit_server {
            cmd.arg("--server").arg(server);
        } else if !dist_dir.join("server/server.js").is_file()
            && let Some(server) = fallback_server
        {
            cmd.arg("--server").arg(server);
        }
        cmd.args(&forward);

        let mut child = cmd
            .spawn()
            .map_err(|e| OgCliError::new("CLI_NO_BUN", format!("{} ({e})", project::NO_BUN)))?;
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
                let code = status.code().unwrap_or(1) as u8;
                return Ok(ActionOutput::new(json!({ "ok": code == 0 }))
                    .with_human("")
                    .with_terminal_emitted(ctx.json)
                    .with_exit_code(code));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
