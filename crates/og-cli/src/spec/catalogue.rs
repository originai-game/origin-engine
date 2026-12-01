use super::{CommandSpec, Scope};
use crate::commands::*;
use crate::project;
use std::process::ExitCode;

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
            "Check types, content, localization, flow and styles",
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
            "ui",
            "input?",
            "list builtin port=integer host=string",
            "Develop isolated UI fixtures and mocks in a live workbench",
            ui::live
        ),
        c!(
            "preview ui",
            "",
            "screen=string... show=string styles=string layouts=string style-cmd=string breakpoints=string locales=string scales=string high-contrast settle=number film=string at=string out=string require-checked live builtin port=integer host=string",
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
            "threads=integer report=string watch exit-after=integer ui-only",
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
        ("api check", "root=string no-examples", api_check),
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

const RUN_OPTIONS: &str = "headless commands=string commands-file=string seed=integer port=integer ticks=integer out=string size=string setup=string... audio=string content=string platform-store=string platform-fake=string server=string player=string clock=integer locale=string trace=string perf=string budget=string... gpu-serial profile=string room=string shared=string shared-token-file=string shared-cert-hash=string no-render capture-only forks=integer restart-at=number restart-keep=string... no-check require-checked device=string seconds=number headed chrome=string cert=string key=string host=string";
const MODEL_PREVIEW: &str = "out=string! views=string width=integer height=integer columns=integer elevation=number azimuth=number no-edges no-ground fov=number unlit each uv uv-size=integer clip=string morph=string time=number frames=integer env=string axes unit-mm=number up=string front=string z-up uvs";
