//! The command tree, argument contract and transport shared by CLI and MCP.
use crate::commands::*;
use crate::project;
use serde_json::{Map, Value, json};
use std::{path::PathBuf, process::ExitCode};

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

pub fn commands() -> Vec<CommandSpec> {
    macro_rules! concat_api_options {
        ($extra:literal) => {
            concat!("kind=module|fn|record|type|member|const|value|column|component|behavior|file|screen|control|layout|system|kit|look|theme|vfx|font|sfx|commands|creation", $extra)
        };
    }
    macro_rules! c {
        ($path:expr, $pos:literal, $opts:expr, $summary:literal, $run:expr) => {
            CommandSpec {
                path: $path,
                positional: $pos,
                options: $opts,
                summary: $summary,
                scope: Scope::Author,
                execute: $run,
            }
        };
    }
    let mut commands = vec![
        c!(
            "create",
            "dir?",
            "name=string id=string premise=string form=2d|2.5d|3d genre=string view=string look=string variant=string ui=string platform=string input=string players=string lang=string music=string kit=string force no-prompt",
            "Create a navigation shell, optionally installing a project-owned kit",
            create::run
        ),
        c!(
            "set",
            "values*",
            "batch=string unset pin-at=string pin-area=string within=number clear=number",
            "Edit project or content literals in one checked transaction",
            |a| source::run(a, true)
        ),
        c!(
            "mv",
            "from to",
            "",
            "Move assets or content and rewrite static references",
            source::run_move
        ),
        c!(
            "rm",
            "targets+",
            "force",
            "Remove project files, refusing referenced content unless forced",
            source::run_remove
        ),
        c!(
            "check",
            "input?",
            "tool=tsrs|tsgo checkers=integer require-checked",
            "Check types, content, localization, flow, styles and authored budgets",
            check::run
        ),
        c!(
            "doctor",
            "",
            "require-checked",
            "Inspect host tools and engine pin compatibility",
            doctor::run
        ),
        c!(
            "api list",
            "",
            concat_api_options!(""),
            "List API entries and built-in catalogues",
            |a| api::run(&prepend(&["list"], a))
        ),
        c!(
            "api find",
            "words+",
            concat_api_options!(" limit=integer"),
            "Find API entries and built-in assets",
            |a| api::run(&prepend(&["find"], a))
        ),
        c!(
            "api show",
            "entry",
            concat_api_options!(" all"),
            "Read an API entry, catalogue, creation matrix or command vocabulary",
            |a| api::run(&prepend(&["show"], a))
        ),
        c!(
            "brief",
            "target subject?",
            "reference=string... metres=number aspect=string role=string premise=string",
            "Produce an art, audio or material creation brief from the project look",
            brief::run
        ),
        c!(
            "inspect project",
            "",
            "",
            "Read checked author configuration and host startup facts",
            project::run
        ),
        c!(
            "inspect assets",
            "query?",
            "kind=string group=string unused refs by dupes near=integer no-cook",
            "Query declarations or cooked assets and their references",
            assets::run
        ),
        c!(
            "inspect prefab",
            "id",
            "scene=string instance=string",
            "Read a flattened prefab and value provenance",
            prefab::inspect
        ),
        c!(
            "inspect flow",
            "",
            "routes",
            "Read story segments and reachable routes",
            flow::inspect
        ),
        c!(
            "inspect i18n",
            "",
            "tables builtins index",
            "Read string usage or checked string tables",
            i18n::inspect
        ),
        c!(
            "inspect ui",
            "",
            "screen=string... show=string styles=string layouts=string style-cmd=string breakpoints=string locales=string scales=string high-contrast settle=number out=string require-checked",
            "Measure UI layout across screens, locales and breakpoints",
            ui::inspect
        ),
        c!(
            "inspect art",
            "",
            "title=string play=string results=string sizes=string size=string no-frames builtin-style=string",
            "Measure art against the project's authored look contract",
            inspect::art
        ),
        c!(
            "inspect frame",
            "png",
            "region=string against=string units=px|fraction metric=string rows=integer require-checked",
            "Measure objective frame facts",
            frame::run
        ),
        c!(
            "inspect compare",
            "reference render",
            "mask=string align key=number sheet=string flip=string ppd=number regions=integer",
            "Compare silhouettes, colour and perceptual error",
            compare::run
        ),
        c!(
            "inspect model",
            "input",
            "posed axes compare=string... view=string intersections unit-mm=number up=string front=string z-up uvs",
            "Measure a model and compare requested views",
            inspect::model
        ),
        c!(
            "inspect sprite",
            "input",
            "key=string tolerance=number holes out=string",
            "Measure sprite frames, alpha and loop seams",
            sprite::inspect
        ),
        c!(
            "inspect video",
            "input",
            "edges interval=number at=string window=number cut-change=number out=string",
            "Study video frames or extract its edges",
            video::inspect
        ),
        c!(
            "preview ui",
            "",
            "screen=string... show=string styles=string layouts=string style-cmd=string breakpoints=string locales=string scales=string high-contrast settle=number film=string at=string out=string require-checked",
            "Render UI contact sheets or a timed filmstrip",
            ui::preview
        ),
        c!(
            "preview style",
            "",
            "styles=string only=string sizes=string schemes=string out=string no-art",
            "Render component and shell style sheets",
            style::review::run
        ),
        c!(
            "preview vfx",
            "effects+",
            "out=string size=string stage=dusk|day project-look look=string scene=string position=string camera=string quality=low|medium|high no-cost cost-only together keep",
            "Render effects and report their measured extent and cost",
            vfx_preview::run
        ),
        c!(
            "preview terrain",
            "id",
            "stage=string out=string",
            "Render terrain generation stages and measurements",
            gen_preview::preview
        ),
        c!(
            "preview model",
            "input",
            MODEL_PREVIEW,
            "Render model turntables, views or UV layouts",
            |a| model::execute(a, model::preview::run)
        ),
        c!(
            "process script",
            "file",
            "params=json seed=integer input=string... out=string",
            "Run a deterministic TypeScript asset generator",
            script::run
        ),
        c!(
            "bake materials",
            "file",
            "",
            "Bake periodic material maps from authored source images",
            materials::bake
        ),
        c!(
            "bake textures",
            "input",
            "project=string... from=string size=integer view-size=integer out=string",
            "Bake concept views into model UVs",
            |a| model::execute(a, model::bake::run)
        ),
        c!(
            "bake lightmaps",
            "input?",
            "scene=string samples=integer bounces=integer texels-per-metre=number max-size=integer seconds=number threads=integer sky=string",
            "Bake authored static lighting",
            bake_lightmaps::run
        ),
        c!(
            "bake probes",
            "input?",
            "commands=string at=number size=string",
            "Bake reflection probe captures",
            bake_probes::run
        ),
        c!(
            "export model",
            "input",
            "out=string! lod=integer density=number effort=number velocity=number atlas=integer uvs unit-mm=number up=string front=string z-up",
            "Export a cooked asset or raw model to an interchange file",
            export::run
        ),
        c!(
            "export sfx",
            "preset",
            "out=string! seed=integer pitch=number length=number volume=number",
            "Synthesize a procedural sound to WAV",
            sfx::run
        ),
        c!(
            "run",
            "input?",
            RUN_OPTIONS,
            "Cook, check and run a game with its probe",
            run::run
        ),
        c!(
            "dev",
            "input?",
            "web port=integer host=string exit-after=integer engine reset-db allow-data-loss",
            "Watch, rebuild and hot-reload the project",
            dev::run
        ),
        c!(
            "probe",
            "method params?",
            "port=integer out=string timeout=integer raw",
            "Call the running game's probe",
            probe::run
        ),
        c!(
            "test",
            "input?",
            "filter=string skip=string... affected=string jobs=integer no-check require-checked host=web ticks=integer seed=integer inputs=string capture=string size=string frames=integer setup=string...",
            "Run project tests or validate the web host",
            test::run
        ),
        c!(
            "explore",
            "input?",
            "seconds=number ticks=integer memory=integer jobs=integer seed=integer horizon=integer out=string web=auto|on|off first no-shrink",
            "Explore game state and minimize reproducible failures",
            explore::run
        ),
        c!(
            "replay record",
            "input?",
            "commands=string commands-file=string ticks=integer seed=integer clock=integer locale=string platform-fake=string platform-journal=string keyframe-every=integer loads=string content=string out=string!",
            "Record a deterministic replay",
            |a| replay::run(&prepend(&["record"], a))
        ),
        c!(
            "replay compare",
            "trace input?",
            "content=string",
            "Replay a trace and report its first divergent tick",
            |a| replay::run(&prepend(&["compare"], a))
        ),
        c!(
            "render",
            "input?",
            "commands=string commands-file=string timeline=string fps=integer from=number to=number size=string out=string frames=png|jpg audio contact-sheet=integer keyframes keyframe-change=number keyframe-gap=number jobs=integer seed=integer no-check",
            "Render a scripted run to frames, video and a contact sheet",
            render::run
        ),
        c!(
            "cost",
            "input?",
            "off=string on=string runs=integer ticks=string",
            "Measure the frame cost of an authored feature",
            cost::run
        ),
        c!(
            "build",
            "input?",
            "publish out=string assets=string content=string modules=cdn|local no-check",
            "Cook, check and build a web distribution",
            bundle::run
        ),
        c!(
            "serve",
            "input?",
            "port=integer host=string db=string database-url=string auth=standalone|hs256|jwks secret-file=string jwks=string audience=string issuer=string world-secret-file=string server=string allow-data-loss dev",
            "Serve a built game and its standalone backend on one origin",
            serve::run
        ),
        c!(
            "upgrade",
            "input?",
            "to=string dry-run",
            "Update the engine pin and apply current changelog edits",
            upgrade::run
        ),
        c!(
            "migrate three",
            "file",
            "out=string write",
            "Rewrite supported three.js constructs to engine APIs",
            |a| migrate::run(&prepend(&["three"], a))
        ),
        c!(
            "cook",
            "input?",
            "threads=integer report=string watch exit-after=integer",
            "Incrementally prepare project content",
            cook::run
        ),
        c!(
            "cache gc",
            "",
            "max-bytes=integer",
            "Trim the shared content cache",
            |a| cache::run(&prepend(&["gc"], a))
        ),
        c!(
            "mcp",
            "",
            "",
            "Serve the same author commands as typed MCP tools",
            mcp::run
        ),
    ];
    macro_rules! add {
        ($kind:literal, $pos:literal, $opts:literal, $summary:literal) => {
            commands.push(c!(concat!("add ", $kind), $pos, $opts, $summary, |a| {
                source::run(&prepend(&[$kind], a), false)
            }));
        };
    }
    add!(
        "system",
        "name destination?",
        "force",
        "Copy a built-in system as project-owned TypeScript"
    );
    add!(
        "ui",
        "name",
        "force",
        "Copy a built-in UI component or control"
    );
    add!(
        "screen",
        "name",
        "builtin=string force",
        "Create and wire a project screen"
    );
    add!(
        "hud",
        "name",
        "builtin=string force",
        "Create a project HUD component"
    );
    add!(
        "layout",
        "preset",
        "into=string force",
        "Install a typed presentation layout"
    );
    add!(
        "look",
        "id",
        "extends=string mood=string value=json from=string wire=string activate force",
        "Create an authored look, optionally activating it"
    );
    add!(
        "style",
        "name",
        "from=string value=json wire=string parts activate force",
        "Derive or install an authored UI style"
    );
    add!(
        "scene",
        "id",
        "value=json from=string wire=string activate force",
        "Create and register a scene"
    );
    add!(
        "prefab",
        "id entity?",
        "from=string value=json force",
        "Create a prefab or extract an entity"
    );
    add!(
        "asset",
        "paths+",
        "to=string role=color|normal|linear|single|pixel force",
        "Import raw media into checked content declarations"
    );
    add!(
        "vfx",
        "pack",
        "any-engine from=string value=json force",
        "Install an effect pack"
    );
    add!(
        "font",
        "pack",
        "from=string value=json force",
        "Install a script or emoji font pack"
    );
    add!(
        "sfx",
        "preset",
        "id=string seed=integer pitch=number length=number volume=number force",
        "Create procedural sound declarations"
    );
    add!(
        "strings",
        "",
        "locale=string sync force",
        "Create or synchronize localization tables"
    );
    add!(
        "content",
        "id kind",
        "value=json from=string force",
        "Create a checked content declaration"
    );
    add!(
        "server",
        "",
        "db force",
        "Scaffold and wire a standalone game backend"
    );
    add!(
        "source",
        "path",
        "from=string! force",
        "Create or replace parsed project source"
    );
    add!(
        "test",
        "path",
        "from=string force",
        "Create a project smoke playtest"
    );
    commands.push(c!(
        "add kit",
        "name",
        "force",
        "Install project-owned gameplay, content, HUD and smoke playtest",
        kit::run
    ));
    for (path, step, options) in [
        (
            "process mesh",
            "process",
            "out=string budget=integer ratio=number merge-charts=number cross-color-borders intersections unwrap max-texture=integer ktx2 etc1s webp ktx2-rdo=number bake=integer bake-distance=number unit-mm=number up=string front=string z-up holes-through weld=number weld-all floaters=number floater-size=number non-manifold holes=integer thicken=number fuse min-edge=number angle=number resolution=integer padding=number shared conformal seams turn=number size=string pivot=string longest=string height=string width=string depth=string scale=number",
        ),
        (
            "process repair",
            "repair",
            "out=string intersections unit-mm=number up=string front=string z-up holes-through weld=number weld-all floaters=number floater-size=number non-manifold holes=integer thicken=number fuse min-edge=number",
        ),
        (
            "process decimate",
            "decimate",
            "out=string ratio=number target=integer max-error=number lock-border merge-charts=number cross-color-borders lods=integer lod-ratios=string unit-mm=number up=string front=string z-up",
        ),
        (
            "process unwrap",
            "unwrap",
            "out=string angle=number resolution=integer padding=number shared conformal seams unit-mm=number up=string front=string z-up",
        ),
        (
            "process place",
            "place",
            "out=string turn=number size=string pivot=string longest=string height=string width=string depth=string scale=number unit-mm=number up=string front=string z-up",
        ),
        (
            "process collide",
            "collide",
            "out=string hulls=integer concavity=number max-vertices=integer unit-mm=number up=string front=string z-up",
        ),
        (
            "process rig",
            "rig",
            "out=string skeleton=string check-clip unit-mm=number up=string front=string z-up",
        ),
        (
            "process compress",
            "compress",
            "out=string! draco sequential keep-order quantize position-bits=integer normal-bits=integer uv-bits=integer color-bits=integer weight-bits=integer",
        ),
        ("process program", "build", "uvs"),
    ] {
        commands.push(CommandSpec {
            path,
            positional: "input",
            options,
            summary: "Process deterministic model geometry",
            scope: Scope::Author,
            execute: match step {
                "process" => |a| model::execute(a, model::process::run),
                "repair" => |a| model::execute(a, model::repair::run),
                "decimate" => |a| model::execute(a, model::decimate::run),
                "unwrap" => |a| model::execute(a, model::unwrap::run),
                "place" => |a| model::execute(a, model::place::run),
                "collide" => |a| model::execute(a, model::collide::run),
                "rig" => |a| model::execute(a, model::rig::run),
                "compress" => |a| model::execute(a, model::compress::run),
                _ => |a| model::execute(a, model::build::run),
            },
        });
    }
    for (path, positional, options) in [
        (
            "bake projection init",
            "level",
            "run=string! threads=integer size=integer view-size=integer ratio=number",
        ),
        (
            "bake projection plan",
            "",
            "run=string! threads=integer views=integer spacing=number aerial=integer roofs=integer seed=integer",
        ),
        (
            "bake projection prepare",
            "",
            "run=string! threads=integer view=integer!",
        ),
        (
            "bake projection project",
            "",
            "run=string! threads=integer view=integer! image=string!",
        ),
        (
            "bake projection holes",
            "",
            "run=string! threads=integer max=integer",
        ),
        (
            "bake projection export",
            "",
            "run=string! threads=integer out=string padding=integer",
        ),
    ] {
        commands.push(CommandSpec {
            path,
            positional,
            options,
            summary: "Bake scene textures through authored projection views",
            scope: Scope::Author,
            execute: projection,
        });
    }
    for (path, execute) in [
        ("session start", session::start as fn(&[&str]) -> ExitCode),
        ("session status", session::status),
        ("session logs", session::logs),
        ("session stop", session::stop),
        ("session warm", session::run),
    ] {
        commands.push(CommandSpec {
            path,
            positional: "",
            options: "port=integer",
            summary: "Manage the project's persistent local game session",
            scope: Scope::Author,
            execute,
        });
    }
    for (path, options, execute) in [
        (
            "relay",
            "port=integer host=string latency=integer jitter=integer loss=integer seed=integer",
            serve_relay::run as fn(&[&str]) -> ExitCode,
        ),
        (
            "world-server",
            "listen=string wt-listen=string cert=string key=string config=string auth=hs256|jwks|none dev secret-file=string jwks=string audience=string issuer=string max-lifetime=integer max-players=integer metrics=string store=string quiet",
            world_server::run,
        ),
        (
            "world-server load",
            "url=string cert-hash=string bots=integer area=number centre=string areas=integer spacing=number speed=number warmup=number seconds=number secret-file=string audience=string world=string batch=integer latency=integer loss=integer metrics=string gate",
            |a| world_server::run(&prepend(&["load"], a)),
        ),
        (
            "world-server token",
            "secret-file=string! audience=string! sub=string! name=string world=string ttl=integer",
            |a| world_server::run(&prepend(&["token"], a)),
        ),
        (
            "world-server cert",
            "out-cert=string! out-key=string! name=string... days=integer",
            |a| world_server::run(&prepend(&["cert"], a)),
        ),
    ] {
        commands.push(CommandSpec {
            path,
            positional: "",
            options,
            summary: "Run a standalone multiplayer service",
            scope: Scope::Server,
            execute,
        });
    }
    for (path, opts, execute) in [
        (
            "api gen",
            "wiki root=string",
            api_gen as fn(&[&str]) -> ExitCode,
        ),
        ("api check", "root=string budget no-examples", api_check),
    ] {
        commands.push(CommandSpec {
            path,
            positional: "",
            options: opts,
            summary: "Maintain generated engine API files",
            scope: Scope::EngineRepo,
            execute,
        });
    }
    commands
}

fn prepend<'a>(head: &[&'a str], tail: &[&'a str]) -> Vec<&'a str> {
    head.iter().chain(tail).copied().collect()
}
fn api_gen(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["gen"], a))
}
fn api_check(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["check"], a))
}
fn projection(a: &[&str]) -> ExitCode {
    bake_projection::run(a)
}

fn object_schema(properties: Value) -> Value {
    json!({"type":"object","properties":properties,"additionalProperties":true})
}

fn array_schema(items: Value) -> Value {
    json!({"type":"array","items":items})
}

fn nullable_schema(schema: Value) -> Value {
    json!({"anyOf":[schema,{"type":"null"}]})
}

const RUN_OPTIONS: &str = "headless commands=string commands-file=string seed=integer port=integer ticks=integer out=string size=string setup=string... audio=string content=string platform-store=string platform-fake=string server=string player=string clock=integer locale=string trace=string perf=string budget=string... gpu-serial profile=string room=string shared=string shared-token-file=string shared-cert-hash=string no-render capture-only forks=integer restart-at=number restart-keep=string... no-check require-checked device=string seconds=number headed chrome=string cert=string key=string host=string";
const MODEL_PREVIEW: &str = "out=string! views=string width=integer height=integer columns=integer elevation=number azimuth=number no-edges no-ground fov=number unlit each uv uv-size=integer clip=string morph=string time=number frames=integer env=string axes unit-mm=number up=string front=string z-up uvs";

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
            "dev" | "check" | "upgrade" | "cost" => "input",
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

    pub fn name(&self) -> String {
        self.path.replace(' ', "_")
    }
    pub fn output_schema(&self) -> Value {
        let s = json!({"type":"string"});
        let n = json!({"type":"number"});
        let i = json!({"type":"integer"});
        let b = json!({"type":"boolean"});
        let strings = array_schema(s.clone());
        let numbers = array_schema(n.clone());
        let record = json!({"type":"object"});
        let records = array_schema(record.clone());
        let written = object_schema(json!({"path":s,"bytes":i}));
        let diagnostic = object_schema(json!({
            "file":nullable_schema(s.clone()),"line":nullable_schema(i.clone()),
            "col":nullable_schema(i.clone()),"code":{"oneOf":[i,s]},"message":s
        }));
        let entry = object_schema(json!({
            "kind":s,"name":s,"summary":s,"page":s,"text":s,"data":{},
            "members":s,"score":n,"bm25":nullable_schema(n.clone()),"cosine":n
        }));
        let measure = object_schema(json!({
            "triangles":i,"vertices":i,"size":numbers,"bounds":record,
            "area":n,"volume":n
        }));
        let material = object_schema(json!({
            "name":s,"color_space":s,"color":numbers,"opacity":n,
            "metalness":n,"roughness":n,"emissive":numbers,
            "double_sided":b,"maps":records,"defaults":strings,"dropped":strings
        }));
        let imported = object_schema(json!({
            "format":s,"parts":array_schema(object_schema(json!({
                "name":s,"material":s,"triangles":i,"vertices":i,"uvs":b,
                "colors":b,"look":material
            }))),"triangles":i,"skinned":b,"clips":records,"images":records,"skipped":strings
        }));
        let repair = object_schema(json!({
            "welded":i,"degenerate":i,"duplicates":i,"floaters":i,
            "holes_filled":i,"holes_left":i,"flipped":i,
            "non_manifold":nullable_schema(record.clone()),
            "thickened":nullable_schema(record.clone()),"fused":nullable_schema(record.clone())
        }));
        let decimate = object_schema(json!({
            "triangles_before":i,"triangles":i,"target":i,"error":n,
            "folds_refused":i,"uv_islands":i,"uv_charts":i,
            "blocked":object_schema(json!({"fixed":i,"error":i,"link":i,"turn":i,"uv":i,"fold":i,"not_retried":i}))
        }));
        let unwrap = object_schema(json!({"charts":i,"scale":n}));
        // Success payloads are operation-specific. Only `ok` is unconditional:
        // any operation can instead terminate with a transport/usage error.
        // Open records below represent authored or host-dependent data, not an
        // invented closed schema for values the owning subsystem may extend.
        let properties = match self.path {
            "create" => json!({"dir":s,"name":s,"id":s,"files":strings,"choices":record,"kit":s}),
            path if path.starts_with("add ") || path == "set" || path == "mv" || path == "rm" => {
                let mut properties = json!({
                    "kind":s,"ids":strings,"files":strings,"wired":strings,"cooked":b,
                    "code":s,"referencedBy":strings,"findings":records
                });
                match path {
                    "add asset" => {
                        // Texture/video dimensions are pixels; model dimensions
                        // are metres. Empty flipbooks report null facts.
                        let mut asset = object_schema(json!({
                            "id":s,"kind":s,
                            "dimensions":nullable_schema(json!({"type":"array","items":n,"minItems":2,"maxItems":3})),
                            "faces":i,"duration":nullable_schema(n.clone()),
                            "frames":nullable_schema(i.clone())
                        }));
                        asset["required"] = json!(["id", "kind"]);
                        properties["assets"] = array_schema(asset);
                    }
                    "add kit" => {
                        properties["entry"] = s.clone();
                        properties["guidance"] = s.clone();
                    }
                    "rm" => {
                        properties["validated"] = b.clone();
                        properties["diagnostics"] = array_schema(diagnostic.clone());
                    }
                    _ => {}
                }
                properties
            }
            "check" => json!({
                "event":s,"uncheckedCount":i,"tool":s,"version":nullable_schema(s.clone()),
                "config":s,"ms":n,"diagnostics":array_schema(diagnostic),
                "findings":array_schema(object_schema(json!({"severity":s,"code":s,"message":s,"file":s,"line":i})))
            }),
            "doctor" => json!({
                "og":s,"repository":nullable_schema(s.clone()),"problems":i,"uncheckedCount":i,
                "checks":array_schema(object_schema(json!({"status":s,"name":s,"detail":s,"fix":s}))),
                "engine":nullable_schema(object_schema(json!({"version":s,"path":s}))),
                "pin":object_schema(json!({"pinned":nullable_schema(s.clone()),"installed":nullable_schema(s.clone()),"compatible":b})),
                "renderer":record
            }),
            "api list" => {
                let mut groups = Map::new();
                for kind in [
                    "module",
                    "fn",
                    "record",
                    "type",
                    "member",
                    "const",
                    "value",
                    "column",
                    "component",
                    "behavior",
                    "file",
                    "screen",
                    "control",
                    "layout",
                    "system",
                    "kit",
                    "look",
                    "theme",
                    "vfx",
                    "font",
                    "sfx",
                    "commands",
                    "creation",
                ] {
                    let group = if matches!(kind, "commands" | "creation" | "vfx" | "sfx") {
                        kind.into()
                    } else {
                        format!("{kind}s")
                    };
                    groups.insert(group, array_schema(entry.clone()));
                }
                Value::Object(groups)
            }
            "api find" | "api show" => json!({
                "query":s,"total":i,"entries":array_schema(entry)
            }),
            "brief" => json!({
                "kind":s,"subject":s,"style":nullable_schema(s.clone()),"medium":s,"prompt":s,"avoid":strings,"palette":records,
                "references":array_schema(object_schema(json!({"role":s,"path":s}))),"image":record,"model":record,"ui":record,
                "music":record,"mood":s,"genre":s,"premise":s,"direction":s,
                "cues":array_schema(object_schema(json!({"id":s,"role":s,"prompt":s,"bpm":n,"seconds":n,"loop":b,"stems":strings,"file":s}))),
                "sfx":array_schema(object_schema(json!({"id":s,"event":s,"prompt":s,"seconds":n,"bus":s,"variants":i,"preset":nullable_schema(s.clone()),"file":s}))),
                "presets":array_schema(object_schema(json!({"id":s,"preset":s,"seed":i,"pitch":n,"length":n,"volume":n,"file":s,"ts":s}))),
                "requests":array_schema(object_schema(json!({"material":s,"source":s,"tile":{},"requestHash":s,"brief":record})))
            }),
            "inspect project" => json!({
                "engine":s,"input":object_schema(json!({"name":s,"id":s,"entry":s,"look":{},"ui":record,"create":record})),
                "startup":object_schema(json!({"profile":s,"tick":i,"seed":i,"scene":s,"scenes":record,"look":s,"ui":record,"flow":record,"saveVersion":i})),
                "publish":record,"dependencies":strings
            }),
            "inspect assets" => json!({
                "assets":array_schema(object_schema(json!({"id":s,"source":s,"kind":s,"factory":s,"unused":b,"refs":strings,"by":strings,"perceptual":nullable_schema(s.clone())}))),
                "duplicates":array_schema(object_schema(json!({"left":s,"right":s,"exact":b,"distance":i}))),
                "cooked":b,"computed":array_schema(object_schema(json!({"source":s,"line":i,"prefix":s,"reason":s}))),"references":s
            }),
            "inspect prefab" => json!({
                "prefab":s,"scene":nullable_schema(s.clone()),"instance":nullable_schema(s.clone()),
                "tree":object_schema(json!({"name":s,"components":record,"children":records,"origins":records,"link":nullable_schema(record.clone())})),
                "orphans":array_schema(object_schema(json!({"source":s,"line":i,"instance":s,"node":i,"field":s})))
            }),
            "inspect flow" => {
                json!({"flows":array_schema(object_schema(json!({"dialogue":s,"file":s,"declared":b,"nodes":records,"routes":records,"truncated":b,"unreached":strings,"unreachableNodes":strings,"cycles":records})))})
            }
            "inspect i18n" => json!({
                "keys":record,"uses":array_schema(object_schema(json!({"key":s,"args":strings,"source":s}))),
                "tables":array_schema(object_schema(json!({"id":s,"path":s,"locale":s,"base":b,"direction":s,"fallback":nullable_schema(s.clone()),"fonts":strings,"entries":record,"missing":strings}))),
                "errors":array_schema(object_schema(json!({"path":s,"error":s}))),"stories":i,"complete":b
            }),
            "inspect ui" | "preview ui" => json!({
                "cells":i,"findings":{"oneOf":[i,array_schema(record.clone())]},"measures":i,
                "frames":records,"report":s,"sheets":strings,"index":s,"film":s,"uncheckedCount":i
            }),
            "inspect art" => json!({
                "contract":nullable_schema(object_schema(json!({"look":s,"extends":strings,"sets":record,"palette":nullable_schema(record.clone()),"art":record,"style":nullable_schema(record.clone())}))),
                "message":s,"coverage":record,
                "assets":array_schema(object_schema(json!({"asset":s,"role":s,"optedOut":b,"measures":record,"checks":records,"notes":strings,"ok":b}))),
                "frames":records,"optOuts":array_schema(object_schema(json!({"asset":s,"why":s}))),"frameErrors":strings,
                "texelsPerPixel":nullable_schema(i.clone()),"densitySpread":nullable_schema(n.clone()),"summary":object_schema(json!({"assets":i,"offContract":i,"optOuts":i}))
            }),
            "inspect frame" => json!({
                "image":s,"size":numbers,"region":numbers,"against":nullable_schema(numbers.clone()),
                "metrics":object_schema(json!({
                    "contrast":object_schema(json!({"ratio":n,"ground":object_schema(json!({"luminance":n,"colour":s,"from":s})),"ink":object_schema(json!({"luminance":n,"colour":s,"side":s}))})),
                    "highpass":object_schema(json!({"energy":n,"sigma":n,"against":n,"ratio":nullable_schema(n.clone())})),
                    "mean":object_schema(json!({"rgb":numbers,"colour":s,"grey":n,"greyStdDev":n,"luminance":n})),
                    "ramp":object_schema(json!({"rows":i,"bands":array_schema(object_schema(json!({"y":numbers,"grey":n}))),"maxStep":nullable_schema(object_schema(json!({"step":n,"from":numbers,"to":numbers})))}))
                }))
            }),
            "inspect compare" => json!({
                "width":i,"height":i,"iou":n,"referencePixels":i,"renderPixels":i,"bothPixels":i,
                "deltaE00":object_schema(json!({"mean":n,"p95":n})),
                "regions":array_schema(object_schema(json!({"name":s,"pixels":i,"both":i,"iou":n,"deltaE00":object_schema(json!({"mean":n,"p95":n}))}))),
                "sheet":s,"flip":object_schema(json!({"ppd":n,"mean":n,"p50":n,"p95":n,"p99":n,"max":n,"heatMap":s,"regions":records}))
            }),
            "inspect model" => json!({
                "name":s,"parts":records,"whole":nullable_schema(measure.clone()),"axes":record,
                "size":numbers,"triangles":i,"vertices":i,"partCount":i,"colours":i,"materials":records,"look":record,
                "views":array_schema(object_schema(json!({"view":s,"iou":n,"iouOnePixel":n,"aspect":object_schema(json!({"model":nullable_schema(n.clone()),"image":nullable_schema(n.clone()),"ratio":nullable_schema(n.clone())})),"parts":records}))),
                "view":s,"iou":n,"iouOnePixel":n,"aspect":record,"byIou":records,"byAspect":records,"byColour":records,"byWidth":records
            }),
            "inspect sprite" => json!({
                "out":s,"format":s,"width":i,"height":i,"duration":n,"clampedDelays":i,"border":record,"keyed":nullable_schema(record.clone()),"alphaLevels":i,
                "frames":array_schema(object_schema(json!({"delay":n,"bounds":nullable_schema(numbers.clone()),"centroid":nullable_schema(numbers.clone()),"coverage":nullable_schema(n.clone()),"duplicateOf":nullable_schema(i.clone())}))),
                "seam":n,"stepMean":n,"stepMax":n,"fringe":record
            }),
            "inspect video" => json!({
                "sheet":s,"first":s,"last":s,"source":s,"media":record,"duration":n,"samples":records,"at":records,"cuts":records,"changes":records,"windows":records,"palette":record
            }),
            "preview style" => json!({"out":s,"index":s,"runs":records}),
            "preview vfx" => json!({"items":array_schema(object_schema(json!({
                "effect":s,"type":s,"sheet":s,"durationSeconds":n,"loop":b,"impactSeconds":nullable_schema(n.clone()),"shownSeconds":n,"frameSeconds":numbers,
                "bounds":nullable_schema(record.clone()),"core":nullable_schema(record.clone()),"draws":i,"peakParticles":i,"warnings":strings,"cost":nullable_schema(record.clone())
            })))}),
            "preview terrain" => {
                json!({"id":s,"images":strings,"out":s,"final":record,"stages":records})
            }
            "preview model" => json!({
                "images":array_schema(object_schema(json!({"output":written,"shows":record}))),"undrawn":array_schema(object_schema(json!({"part":s,"why":s}))),"views":records
            }),
            "process script" => json!({"key":s,"output":nullable_schema(s.clone()),"data":{}}),
            "process mesh" | "process repair" | "process decimate" | "process unwrap"
            | "process place" | "process collide" | "process rig" | "process compress"
            | "process program" => json!({
                "import":imported,"repair":repair,"decimate":nullable_schema(decimate.clone()),"unwrap":nullable_schema(unwrap.clone()),"place":record,
                "material":material,"textures":records,"measures":measure,"output":nullable_schema(written.clone()),
                "triangles_in":i,"levels":array_schema(object_schema(json!({"decimate":decimate,"output":nullable_schema(written.clone())}))),
                "units":s,"skeleton":object_schema(json!({"joints":records})),"fit":nullable_schema(record.clone()),"bind":record,"check":record,
                "name":s,"parts":records,"booleans":records,"bytes_before":i,"bytes_after":i,"file_before":i,"reordered":i,"views":i,"compressed":i,"quantized":nullable_schema(record.clone()),"settings":written,"collider":written
            }),
            "bake materials" => json!({
                "made":array_schema(object_schema(json!({"material":s,"width":i,"height":i,"density":numbers,"seamBefore":n,"seamAfter":n,"interior":n,"files":strings,"written":strings,"cached":b}))),"missing":strings
            }),
            "bake textures" => json!({
                "size":i,"views":records,"coverage":records,"output":object_schema(json!({"textures":array_schema(written.clone()),"model":nullable_schema(written.clone())}))
            }),
            "bake lightmaps" => {
                json!({"target":s,"project":s,"scene":nullable_schema(s.clone()),"samples":i,"bounces":i})
            }
            "bake probes" => json!({"target":s,"count":i,"out":s}),
            path if path.starts_with("bake projection ") => json!({
                "step":s,"seconds":n,"run":record,"points":i,"views":i,"view":nullable_schema(i.clone()),"unpaintedProbePixels":i,"texture":s,"glb":s,"coverage":n,
                "kind":s,"mode":s,"skip":b,"unknownFraction":n,"parts":{},"roofShare":n,"floorShare":n,"state":s,"edit":s,"castSeconds":n,"claySeconds":n,"seen":i,"written":i,"left":i,"projectSeconds":n
            }),
            "export model" => json!({
                "path":s,"format":s,"id":s,"lod":i,"levels":i,"primitives":i,"triangles":i,"materials":i,"textures":{"oneOf":[i,strings]},"bytes":i,
                "geometry":s,"meshes":strings,"not_written":strings,"atlas":record,"own_uvs":strings
            }),
            "export sfx" => json!({"preset":s,"path":s,"sampleRate":i,"bytes":i}),
            "serve" => json!({"event":s,"url":s,"port":i,"server":b,"auth":s}),
            "run" => json!({
                "entry":s,"ticks":i,"tick":i,"hash":s,"netHash":s,"entities":i,"facts":{},"advanceMs":n,
                "frames":object_schema(json!({"stepped":i,"rendered":i,"stepMedianMs":n,"stepP95Ms":n,"renderMedianMs":n,"renderP95Ms":n})),
                "timings":object_schema(json!({"frameMs":nullable_schema(object_schema(json!({"p50":n,"p95":n,"frames":i}))),"gpuPasses":nullable_schema(records.clone()),"missing":record})),
                "systems":array_schema(object_schema(json!({"name":s,"meanMs":n,"totalMs":n,"runs":i}))),
                "runtime":s,"tier":s,"renderer":s,"adapterError":nullable_schema(s.clone()),"gpuTimestamps":b,"quit":b,"unchecked":strings,"uncheckedCount":i,
                "audio":record,"outputs":strings,"warnings":strings,"expectations":record,"assertions":record,"forks":records,"restart":record
            }),
            "dev" => {
                json!({"event":s,"url":s,"build":i,"restarts":i,"check":record,"report":record,"tick":i,"rendered":b,"timings":record,"latencyMs":n})
            }
            "probe" => {
                json!({"jsonrpc":s,"id":{},"result":{},"value":{},"items":array_schema(json!({})),"code":i,"message":s,"data":{}})
            }
            "test" => json!({
                "event":s,"suites":i,"failed":i,"passed":i,"uncheckedSuites":i,"uncheckedCount":i,"skipped":i,
                "renderer":nullable_schema(s.clone()),"adapterError":nullable_schema(s.clone()),"adapterErrors":strings,
                "check":nullable_schema(object_schema(json!({"ok":b,"ms":n,"errors":i,"error":s}))),
                "host":s,"capture":s,"frames":i,"ticks":i
            }),
            "explore" => json!({
                "kind":s,"engine":s,"entry":s,"seed":i,
                "budget":object_schema(json!({"ticks":i,"seconds":n,"memoryMb":n,"jobs":i,"horizon":i})),
                "used":object_schema(json!({"ticks":i,"searchMs":n,"totalMs":n,"iterations":i,"restores":i,"peakRssMb":n,"archiveMb":n,"stopped":strings})),
                "inputs":records,"cells":record,"coverage":record,"findings":records,"workers":records
            }),
            "replay record" => json!({"trace":s,"ticks":i,"hashes":i,"keyframes":i,"engine":s}),
            "replay compare" => json!({
                "same":b,"recorded":object_schema(json!({"engine":s,"ticks":i})),"replayed":object_schema(json!({"engine":s,"ticks":i})),
                "sourceChanged":b,"ticksCompared":i,"firstDivergentTick":nullable_schema(i.clone()),"keyframe":nullable_schema(record.clone()),"divergentKeyframes":records
            }),
            "render" => {
                json!({"event":s,"frames":i,"expected":i,"seconds":n,"framesPerSecond":n,"framesJson":s,"video":nullable_schema(s.clone()),"contactSheet":nullable_schema(s.clone()),"timeline":nullable_schema(s.clone()),"audio":nullable_schema(s.clone()),"ffmpeg":nullable_schema(s.clone()),"warnings":strings})
            }
            "cost" => {
                let timing = object_schema(
                    json!({"median":n,"min":n,"max":n,"runs":array_schema(object_schema(json!({"median":n,"frames":i,"load":nullable_schema(n.clone())}))),"load":nullable_schema(object_schema(json!({"min":n,"max":n})))}),
                );
                json!({"ticks":nullable_schema(numbers.clone()),"on":timing,"off":timing,"cost":object_schema(json!({"median":n,"min":n,"max":n}))})
            }
            "build" => {
                json!({"event":s,"out":s,"publish":b,"files":array_schema(object_schema(json!({"path":s,"bytes":i,"compressed":i}))),"total":object_schema(json!({"bytes":i,"compressed":i})),"probe":nullable_schema(object_schema(json!({"build":s,"members":strings}))),"manifest":record})
            }
            "upgrade" => {
                json!({"status":s,"project":s,"from":s,"to":s,"installed":s,"kind":s,"simulation":s,"versions":strings,"dryRun":b,"edited":strings,"codemods":records,"manual":records,"review":records,"reason":s})
            }
            "migrate three" => {
                json!({"event":s,"file":s,"out":nullable_schema(s.clone()),"rewritten":i,"removed":i,"manual":i,"items":array_schema(object_schema(json!({"line":i,"kind":s,"three":s,"og":s,"reference":s}))),"output":s})
            }
            "cook" => {
                json!({"event":s,"root":s,"n":i,"changed":strings,"assets":records,"errors":strings,"ms":n,"budgetMs":n,"withinBudget":b,"detectMs":n,"walkMs":n,"reportMs":n,"stages":array_schema(json!({"type":"array"})),"cooker":s,"budgets":record,"totals":object_schema(json!({"assets":i,"sourceBytes":i,"cookedBytes":i,"triangles":i,"gpuBytes":i,"flagged":i,"warned":i})),"flags":records,"conform":records})
            }
            "cache gc" => json!({"path":s,"max_bytes":i,"before":i,"after":i,"removed":i}),
            path if path.starts_with("session ") => {
                json!({"port":i,"warmed":b,"prepared":b,"running":b,"stopped":b,"session":nullable_schema(object_schema(json!({"pid":i,"port":i,"running":b,"ready":b,"stopping":b,"code":nullable_schema(i.clone())}))),"stderr":s,"hello":record,"log":s})
            }
            "world-server load" => {
                json!({"bots":i,"joined":i,"refused":i,"transport":s,"shaping":object_schema(json!({"latencyMs":n,"lossPercent":n})),"delivery":record,"area":n,"areas":i,"speed":n,"seconds":n,"downBytesPerSecond":record,"upBytesPerSecond":record,"inSight":record,"othersMax":i,"updatesPerSecond":n,"corrections":i,"errors":i,"early":i,"stale":i,"moved":i,"server":nullable_schema(record.clone()),"gate":nullable_schema(object_schema(json!({"pass":b,"failures":strings})))})
            }
            "world-server token" => json!({"aud":s,"sub":s,"iat":i,"exp":i,"name":s,"world":s}),
            // These commands are transports, long-running services or repository
            // maintenance, with no additional terminal result payload today.
            "mcp" | "relay" | "world-server" | "world-server cert" | "api gen" | "api check" => {
                json!({})
            }
            path => panic!("missing output schema for {path}"),
        };
        let mut schema = object_schema(properties);
        schema["properties"]["ok"] = b;
        schema["properties"]["error"] = if self.path == "probe" {
            // The external JSON-RPC probe's error is a structured value.
            json!({"oneOf":[s,object_schema(json!({"code":i,"message":s,"data":{}}))]})
        } else {
            s
        };
        schema["required"] = json!(["ok"]);
        schema
    }
    fn fields(&self) -> Vec<(&str, &str, bool)> {
        self.options
            .split_whitespace()
            .map(|field| {
                let (name, ty) = field.split_once('=').unwrap_or((field, "boolean"));
                let ty = ty.trim_end_matches('!');
                (name, ty.trim_end_matches("..."), ty.ends_with("..."))
            })
            .chain((self.path != "bake textures").then_some(("project", "string", false)))
            .chain([("json", "boolean", false)])
            .collect()
    }
    fn positional_enum(&self, name: &str) -> Option<Vec<&'static str>> {
        if matches!(self.path, "add sfx" | "export sfx") && name == "preset" {
            let mut presets = og_cook::cook::sfx::PRESETS
                .iter()
                .map(|p| p.0)
                .collect::<Vec<_>>();
            if self.path == "add sfx" {
                presets.push("library");
            }
            return Some(presets);
        }
        if self.path != "add content" || name != "kind" {
            return None;
        }
        let mut kinds = og_cook::cook::source_schemas::all()
            .map(|kind| kind.name)
            .chain(["scene", "prefab", "table"])
            .collect::<Vec<_>>();
        kinds.sort_unstable();
        kinds.dedup();
        Some(kinds)
    }
    pub fn schema(&self) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for p in self.positional.split_whitespace() {
            let name = p.trim_end_matches(['?', '*', '+']);
            let array = p.ends_with(['*', '+']);
            properties.insert(
                name.into(),
                if array {
                    json!({"type":"array","items":{"type":"string"},"minItems":usize::from(p.ends_with('+'))})
                } else {
                    json!({"type":"string"})
                },
            );
            if let Some(choices) = self.positional_enum(name) {
                properties[name]["enum"] = json!(choices);
            }
            if !p.ends_with(['?', '*']) {
                required.push(name.to_string());
            }
        }
        for (name, ty, repeated) in self.fields() {
            if name == "json" {
                continue;
            }
            let value = if ty.contains('|') {
                json!({"type":"string","enum":ty.split('|').collect::<Vec<_>>()})
            } else if ty == "json" {
                json!({})
            } else if matches!(ty, "string" | "boolean" | "integer" | "number") {
                json!({"type":ty})
            } else {
                json!({"type":"string","const":ty})
            };
            properties.insert(
                name.replace('-', "_"),
                if repeated {
                    json!({"type":"array","items":value,"minItems":1})
                } else {
                    value
                },
            );
        }
        for field in self.options.split_whitespace().filter(|f| f.ends_with('!')) {
            required.push(
                field
                    .split_once('=')
                    .expect("required valued option")
                    .0
                    .replace('-', "_"),
            );
        }
        let mut schema = json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
        match self.path {
            "process script" => {
                schema["properties"]["params"] = json!({"type":"object"});
            }
            "add content" => {
                schema["anyOf"] = json!([{"required":["value"]},{"required":["from"]}]);
                let mut definitions = Map::new();
                let mut branches = Vec::new();
                for kind in og_cook::cook::source_schemas::all() {
                    let mut document = (kind.schema)().document().clone();
                    // A factory's local references must still point into that
                    // factory after its document is embedded in the tool schema.
                    relocate_refs(&mut document, &format!("#/$defs/{}", kind.name));
                    definitions.insert(kind.name.into(), document);
                    branches.push(json!({
                        "if":{"properties":{"kind":{"const":kind.name}},"required":["kind"]},
                        "then":{"properties":{"value":{"$ref":format!("#/$defs/{}",kind.name)}}}
                    }));
                }
                schema["$defs"] = json!(definitions);
                schema["allOf"] = json!(branches);
                schema["properties"]["value"]["description"] = json!(
                    "The selected factory's authored fields. Scene, prefab and table fields are checked against project-local record schemas when the declaration is added."
                );
            }
            "replay record" => {
                schema["anyOf"] = json!([{"required":["commands"]},{"required":["commands_file"]}]);
            }
            "run" => {
                let device_only = ["seconds", "headed", "chrome", "cert", "key", "host"];
                let shared = [
                    "device",
                    "port",
                    "out",
                    "size",
                    "require-checked",
                    "project",
                    "json",
                ];
                let mut native = Vec::new();
                let mut device = Vec::new();
                for (name, ty, _) in self.fields() {
                    if shared.contains(&name) {
                        continue;
                    }
                    let key = name.replace('-', "_");
                    let present = if ty == "boolean" {
                        json!({"properties":{(key.clone()):{"const":true}},"required":[key]})
                    } else {
                        json!({"required":[key]})
                    };
                    if device_only.contains(&name) {
                        device.push(present);
                    } else {
                        native.push(present);
                    }
                }
                schema["allOf"] = json!([{
                    "if":{"required":["device"]},
                    "then":{"not":{"anyOf":native}},
                    "else":{"not":{"anyOf":device}}
                }]);
            }
            "inspect model" => {
                schema["allOf"] = json!([{
                    "if":{"properties":{"compare":{"minItems":1}},"required":["compare"]},
                    "then":{"not":{"anyOf":[
                        {"properties":{"posed":{"const":true}},"required":["posed"]},
                        {"properties":{"axes":{"const":true}},"required":["axes"]},
                        {"properties":{"intersections":{"const":true}},"required":["intersections"]}
                    ]}},
                    "else":{"not":{"required":["view"]}}
                }]);
            }
            "test" => {
                // Native playtests and web replay use different harnesses, not
                // one permissive union of options accepted by neither host.
                schema["allOf"] = json!([{
                    "if":{"required":["host"]},
                    "then":{"not":{"anyOf":[
                        {"required":["filter"]},{"required":["skip"]},
                        {"required":["affected"]},{"required":["jobs"]},
                        {"properties":{"require_checked":{"const":true}},"required":["require_checked"]}
                    ]}},
                    "else":{"not":{"anyOf":[
                        {"required":["ticks"]},{"required":["seed"]},{"required":["inputs"]},
                        {"required":["capture"]},{"required":["size"]},{"required":["frames"]},
                        {"properties":{"setup":{"minItems":1}},"required":["setup"]}
                    ]}}
                }]);
            }
            _ => {}
        }
        schema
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

fn relocate_refs(schema: &mut Value, prefix: &str) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::String(reference)) = fields.get_mut("$ref")
                && let Some(local) = reference.strip_prefix('#')
            {
                *reference = format!("{prefix}{local}");
            }
            for value in fields.values_mut() {
                relocate_refs(value, prefix);
            }
        }
        Value::Array(values) => {
            for value in values {
                relocate_refs(value, prefix);
            }
        }
        _ => {}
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
