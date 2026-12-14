//! One native host, one bundle in flight. Snapshot before rebuilding so a save
//! during a slow capture becomes the next revision, never a concurrent cook.
use super::{ActionOutput, OgCliError, Project, ProjectCtx, Value, json, prepare, project};
use crate::relay;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

fn sources(root: &Path, pointer: &Path) -> io::Result<Vec<(PathBuf, SystemTime, u64)>> {
    og_cook::cook::source_project::files(root)?
        .into_iter()
        .filter(|file| file != pointer)
        .map(|file| {
            let meta = file.metadata()?;
            Ok((file, meta.modified()?, meta.len()))
        })
        .collect()
}

// Only remove directories created by this session. A failed render (including
// --require-checked) or pointer write cannot replace any published files.
#[derive(Default)]
struct Published {
    current: Option<(u64, PathBuf)>,
    previous: Option<PathBuf>,
}

impl Published {
    fn update(
        &mut self,
        pointer: &Path,
        revision: u64,
        render: impl FnOnce(&Path) -> Result<Value, String>,
    ) -> Value {
        let dir = pointer.with_file_name(format!(".ui-live-{}-{revision}", std::process::id()));
        let result = fs::create_dir(&dir)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                let result = render(&dir).and_then(|mut event| {
                    event["event"] = json!("ready");
                    event["revision"] = json!(revision);
                    og_cook::cook::atomic_write(pointer, event.to_string().as_bytes())
                        .map_err(|e| e.to_string())?;
                    Ok(event)
                });
                if result.is_err() {
                    let _ = fs::remove_dir_all(&dir);
                }
                result
            });
        match result {
            Ok(event) => {
                if let Some(old) = self.previous.take() {
                    let _ = fs::remove_dir_all(old);
                }
                self.previous = self.current.replace((revision, dir)).map(|(_, path)| path);
                event
            }
            Err(error) => json!({"event":"rejected", "revision":revision, "error":error,
                "retained":self.current.as_ref().map(|(rev, _)| rev)}),
        }
    }
}

// Game console output is diagnostic, never part of the event stream.
fn receive(
    replies: &mut impl Iterator<Item = io::Result<String>>,
    revision: u64,
) -> Result<Value, String> {
    for line in replies {
        let line = line.map_err(|e| e.to_string())?;
        if let Some(reply) = line.strip_prefix("ui-result:")
            && let Ok(reply) = serde_json::from_str::<Value>(reply)
            && reply["revision"] == revision
        {
            if let Some(error) = reply["error"].as_str() {
                return Err(error.to_owned());
            }
            if reply["index"]
                .as_str()
                .is_some_and(|index| Path::new(index).is_file())
            {
                return Ok(reply);
            }
            return Err("UI preview produced no index".into());
        }
        if !line.is_empty() {
            eprintln!("{line}");
        }
    }
    Err("UI preview host disconnected".into())
}

pub(super) fn run(
    ctx: &ProjectCtx,
    out: Option<&str>,
    forward: &[String],
) -> Result<ActionOutput<Value>, OgCliError> {
    if !ctx.stream_to_stdout || ctx.fields.is_some() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "--live requires a standalone CLI process without --fields",
        ));
    }
    let transport = |e: io::Error| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string());
    let root = ctx.require_root()?.canonicalize().map_err(transport)?;
    let package = project::engine_package(Some(&root))
        .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
    let out = out.map_or_else(
        || root.join("og-out/ui-preview"),
        |o| ctx.resolve_caller_path(o),
    );
    fs::create_dir_all(&out).map_err(transport)?;
    let pointer = out.canonicalize().map_err(transport)?.join("live.json");
    let mut seen = sources(&root, &pointer).map_err(transport)?;
    let mut host = project::bun(&package, "src/node/ui-live.ts")
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(transport)?;
    let mut input = host.stdin.take().unwrap();
    let mut replies = BufReader::new(host.stdout.take().unwrap()).lines();
    relay::start(relay::Target::Process(host.id()));
    let mut published = Published::default();
    let mut revision = 0u64;
    let result = (|| -> io::Result<()> {
        let mut dirty = true;
        loop {
            if relay::received().is_some() {
                return Ok(());
            }
            if let Some(status) = host.try_wait()? {
                return Err(io::Error::other(format!("UI preview host: {status}")));
            }
            let now = match sources(&root, &pointer) {
                Ok(files) => files,
                Err(e) => {
                    eprintln!("og preview ui: {e}");
                    std::thread::sleep(Duration::from_millis(120));
                    continue;
                }
            };
            if now != seen {
                seen = now;
                dirty = true;
            } else if dirty {
                dirty = false;
                revision += 1;
                let event = published.update(&pointer, revision, |dir| {
                    let p = Project::open(&root)?;
                    if revision == 1 && let Some(n) = project::pin_notice(&p, &package) {
                        eprintln!("UI: {n}");
                    }
                    let mut args = forward.to_vec();
                    let bundle = prepare(&p, &package, &mut args).map_err(|e| e.message)?;
                    let plan = json!({"revision":revision,"root":p.root,"entry":&*bundle,"out":dir,"args":args});
                    writeln!(input, "{plan}").map_err(|e| e.to_string())?;
                    receive(&mut replies, revision)
                });
                writeln!(io::stdout(), "{event}")?;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
    })();
    drop(input);
    let _ = host.wait();
    relay::stop();
    result.map_err(transport)?;
    Ok(ActionOutput::new(json!({"ok":true}))
        .with_human("")
        .with_terminal_emitted(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_requires_standalone_cli_without_fields() {
        let mut ctx = ProjectCtx::from_env(None, false, None, true).unwrap();
        assert_eq!(run(&ctx, None, &[]).unwrap_err().code, "CLI_INVALID_ARGS");
        ctx.stream_to_stdout = true;
        ctx.fields = Some(crate::action::FieldMask::parse("index").unwrap());
        assert_eq!(run(&ctx, None, &[]).unwrap_err().code, "CLI_INVALID_ARGS");
    }

    #[test]
    fn failed_save_retains_last_index_and_outputs_do_not_trigger_rebuilds() {
        let root = std::env::temp_dir().join(format!("og-ui-live-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let pointer = root.join("live.json");
        let mut published = Published::default();
        let render = |dir: &Path| {
            let index = dir.join("index.json");
            fs::write(&index, "{}").unwrap();
            Ok(json!({"index": index}))
        };
        let first = published.update(&pointer, 1, render);
        assert_eq!(first["event"], "ready");
        let failed = published.update(&pointer, 2, |dir| {
            render(dir)?;
            Err("bad edit".into())
        });
        assert_eq!(
            failed,
            json!({"event":"rejected", "revision":2, "retained":1, "error":"bad edit"})
        );
        assert_eq!(fs::read_to_string(&pointer).unwrap(), first.to_string());
        let index = Path::new(first["index"].as_str().unwrap());
        assert_eq!(published.update(&pointer, 3, render)["revision"], 3);
        assert!(index.is_file());
        published.update(&pointer, 4, render);
        assert!(!index.exists());
        assert!(sources(&root, &pointer).unwrap().is_empty());
        fs::write(root.join("menu.tsx"), "").unwrap();
        assert_eq!(sources(&root, &pointer).unwrap().len(), 1);
        fs::remove_dir_all(root).unwrap();
    }
}
