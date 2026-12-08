//! `og run --device chrome|safari|android[:serial]|iphone[:udid] [project] [--seconds N]
//! [--port P] [--out DIR] [--size WxH] [--headed] [--chrome <path>]
//! [--cert <pem> --key <pem>] [--host <ip>] [--json]`
//!
//! The game on a real browser: cooks, exports the publish build into
//! `<project>/.og/device` (as `og build --publish`), then
//! `packages/engine/src/node/device.ts` serves it with COOP/COEP on
//! 127.0.0.1 (for the iPhone on 0.0.0.0, at the LAN address it prints or
//! `--host`), opens it in the target (local Chrome over the
//! DevTools protocol, this Mac's Safari or Safari on an iPhone over
//! safaridriver, Chrome on Android over adb), passes the play gate with a real tap and times the first
//! frame and --seconds of played frames; the target's tools (Chrome, adb,
//! safaridriver) are checked before the build. The report is
//! `report.md` and `device.json` in `--out` (default
//! `<project>/og-out/device`). A missing prerequisite exits 1 with its fix.
//! SIGINT, SIGTERM and SIGHUP to og are passed on to the bun process, which
//! undoes its adb forwards, Chrome profile, WebDriver session and server and
//! exits 130, 143 or 129; og waits for it and exits with its code.

use crate::action::subprocess::run_bun_action;
use crate::action::{ActionOutput, ProjectCtx};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use crate::relay;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

/// What `og run --device` was asked: the target, and the options handed to device.ts.
pub struct DeviceArgs {
    pub target: String,
    pub forward: Vec<String>,
}

pub fn run_typed(
    project: &Path,
    out: Option<PathBuf>,
    port: Option<u16>,
    a: &DeviceArgs,
    ctx: &ProjectCtx,
) -> Result<ActionOutput<Value>, OgCliError> {
    let p = match Project::open(project) {
        Ok(p) if p.manifest => p,
        Ok(p) => {
            return Err(OgCliError::new(
                "CLI_PROJECT_ERROR",
                format!(
                    "{} is not a project (no og-project.json); the device plays the exported page of a project",
                    p.root.display()
                ),
            ));
        }
        Err(e) => return Err(OgCliError::new("CLI_PROJECT_ERROR", e)),
    };
    let settings = crate::publish::settings(&p.root)
        .map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
    let package = project::engine_package(Some(&p.root))
        .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;

    let human_direct = !ctx.json && ctx.fields.is_none() && ctx.stream_to_stdout;

    // The target's tools and the options first: a missing Chrome, adb or
    // safaridriver is told before a build is spent on it.
    let mut preflight = project::bun(&package, "src/node/device.ts");
    preflight
        .arg("--preflight")
        .arg("--device")
        .arg(&a.target)
        .args(&a.forward);
    if human_direct {
        match status(&mut preflight) {
            Ok(s) if s.success() => {}
            Ok(s) => {
                return Ok(ActionOutput::new(json!({ "ok": false }))
                    .with_human("")
                    .with_exit_code(s.code().unwrap_or(1) as u8));
            }
            Err(e) => {
                return Err(OgCliError::new(
                    "CLI_NO_BUN",
                    format!("{} ({e})", project::NO_BUN),
                ));
            }
        }
    } else {
        let pre = run_bun_action(&mut preflight, ctx, &[])?;
        if pre.exit_code != 0 {
            return Ok(pre);
        }
    }

    let mut events = Vec::new();
    crate::bundle::prepare_web_ctx(
        &p,
        &package,
        true,
        true,
        ctx,
        &mut events,
        "og run --device",
    )
    .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;

    // The device plays the publish build.
    let dist = p.work_dir().join("device");
    let built = status(
        crate::bundle::web_build(&p, &package, &settings, &dist, true)
            .arg("--json")
            .stdout(std::process::Stdio::null()),
    );
    match built {
        Ok(s) if s.success() => {}
        Ok(s) => {
            return Err(OgCliError::new(
                "CLI_BUILD_ERROR",
                format!(
                    "the publish build failed (exit {})",
                    s.code().unwrap_or(1)
                ),
            ));
        }
        Err(e) => {
            return Err(OgCliError::new(
                "CLI_NO_BUN",
                format!("{} ({e})", project::NO_BUN),
            ));
        }
    }

    let mut cmd = project::bun(&package, "src/node/device.ts");
    cmd.arg("--dist")
        .arg(&dist)
        .arg("--project")
        .arg(&p.root)
        .arg("--device")
        .arg(&a.target)
        .arg("--out")
        .arg(out.unwrap_or_else(|| p.root.join("og-out").join("device")))
        .args(&a.forward);
    if let Some(port) = port {
        cmd.arg("--port").arg(port.to_string());
    }

    if human_direct {
        match status(&mut cmd) {
            Ok(s) => {
                let code = s.code().unwrap_or(1) as u8;
                Ok(ActionOutput::new(json!({ "ok": code == 0 }))
                    .with_human("")
                    .with_exit_code(code))
            }
            Err(e) => Err(OgCliError::new(
                "CLI_NO_BUN",
                format!("{} ({e})", project::NO_BUN),
            )),
        }
    } else {
        let mut result = run_bun_action(&mut cmd, ctx, &["/outputs", "/screenshots"])?;
        if !events.is_empty() {
            events.extend(result.events);
            result.events = events;
        }
        Ok(result)
    }
}

/// Runs a bun child to its end with SIGINT, SIGTERM and SIGHUP passed on to
/// it (crate::relay), so og neither dies before the child has cleaned up nor
/// leaves it running.
fn status(cmd: &mut Command) -> std::io::Result<ExitStatus> {
    let mut child = cmd.spawn()?;
    relay::start(relay::Target::Process(child.id()));
    let s = child.wait();
    relay::stop();
    s
}
