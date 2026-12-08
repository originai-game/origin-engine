use super::{CommandSpec, McpExposure, Scope};
use crate::commands::*;
use crate::project;
use std::process::ExitCode;

const NO_IMAGES: &[&str] = &[];
const RENDER_IMAGES: &[&str] = &["/contactSheet", "/frames", "/keyframes"];
const RUN_IMAGES: &[&str] = &["/outputs", "/screenshots"];
const TEST_IMAGES: &[&str] = &["/capture", "/shots"];
const PROBE_IMAGES: &[&str] = &["/image", "/images", "/sheet", "/file", "/png", "/frames"];
const UI_IMAGES: &[&str] = &["/frames", "/sheets", "/film"];
const COMPARE_IMAGES: &[&str] = &["/sheet", "/flip/heatMap"];
const VIDEO_IMAGES: &[&str] = &["/first", "/last", "/sheet"];
const PREVIEW_STYLE_IMAGES: &[&str] = &["/out", "/sheet", "/sheets", "/images"];
const PREVIEW_TERRAIN_IMAGES: &[&str] = &["/images", "/out", "/sheet"];

pub fn commands() -> Vec<CommandSpec> {
    macro_rules! concat_api_options {
        ($extra:literal) => {
            concat!(
                "kind=module|fn|record|type|member|const|value|column|component|behavior|ui|file|screen|control|layout|system|genre|look|theme|dimension|vfx|font|sfx|commands|creation",
                $extra
            )
        };
    }
    macro_rules! direct {
        ($path:expr, $pos:literal, $opts:expr, $summary:literal, $imgs:expr, $run:expr) => {
            CommandSpec {
                path: $path,
                positional: $pos,
                options: $opts,
                summary: $summary,
                scope: Scope::Author,
                mcp: McpExposure::Direct,
                image_pointers: $imgs,
                execute: $run,
            }
        };
    }
    macro_rules! routed {
        ($path:expr, $pos:literal, $opts:expr, $summary:literal, $tool:literal, $disc:literal, $val:expr, $imgs:expr, $run:expr) => {
            CommandSpec {
                path: $path,
                positional: $pos,
                options: $opts,
                summary: $summary,
                scope: Scope::Author,
                mcp: McpExposure::Routed {
                    tool: $tool,
                    discriminator: $disc,
                    value: $val,
                },
                image_pointers: $imgs,
                execute: $run,
            }
        };
    }
    macro_rules! blocking {
        ($path:expr, $pos:literal, $opts:expr, $summary:literal, $alt:literal, $run:expr) => {
            CommandSpec {
                path: $path,
                positional: $pos,
                options: $opts,
                summary: $summary,
                scope: Scope::Author,
                mcp: McpExposure::CliOnlyBlocking { alternative: $alt },
                image_pointers: NO_IMAGES,
                execute: $run,
            }
        };
    }

    let mut commands = vec![
        // ── 15 Direct MCP tools ─────────────────────────────────────────────
        direct!(
            "create",
            "dir?",
            "name=string id=string premise=string form=2d|2.5d|3d genre=string view=string look=string variant=string platform=string input=string players=string lang=string music=string engine=string force no-prompt",
            "Create a project with a connected menu shell",
            NO_IMAGES,
            create::run
        ),
        direct!(
            "set",
            "values*",
            "batch=string unset pin-at=string pin-area=string within=number clear=number",
            "Edit project or content literals in one checked transaction",
            NO_IMAGES,
            |a| source::run(a, true)
        ),
        direct!(
            "mv",
            "from to",
            "",
            "Move assets or content and rewrite static references",
            NO_IMAGES,
            source::run_move
        ),
        direct!(
            "rm",
            "targets+",
            "force",
            "Remove project files, refusing referenced content unless forced",
            NO_IMAGES,
            source::run_remove
        ),
        direct!(
            "check",
            "input?",
            "tool=tsrs|tsgo checkers=integer require-checked",
            "Check types, content, localization, flow, styles, and system access",
            NO_IMAGES,
            check::run
        ),
        direct!(
            "doctor",
            "",
            "require-checked",
            "Inspect host tools and engine pin compatibility",
            NO_IMAGES,
            doctor::run
        ),
        direct!(
            "api list",
            "",
            concat_api_options!(""),
            "List API entries and built-in catalogues",
            NO_IMAGES,
            |a| api::run(&prepend(&["list"], a))
        ),
        direct!(
            "api find",
            "words+",
            concat_api_options!(" limit=integer"),
            "Find API entries and built-in assets",
            NO_IMAGES,
            |a| api::run(&prepend(&["find"], a))
        ),
        direct!(
            "api show",
            "entry",
            concat_api_options!(" all"),
            "Read an API entry, catalogue, creation matrix or command vocabulary",
            NO_IMAGES,
            |a| api::run(&prepend(&["show"], a))
        ),
        direct!(
            "brief",
            "target subject?",
            "reference=string... metres=number aspect=string role=string premise=string",
            "Produce an art, audio or material creation brief from the project look",
            NO_IMAGES,
            brief::run
        ),
        direct!(
            "run",
            "input?",
            RUN_OPTIONS,
            "Cook, check and run a game with its probe",
            RUN_IMAGES,
            run::run
        ),
        direct!(
            "probe",
            "method params?",
            "port=integer out=string timeout=integer raw",
            "Call the running game's typed probe RPC",
            PROBE_IMAGES,
            probe::run
        ),
        direct!(
            "test",
            "input?",
            "filter=string skip=string... affected=string jobs=string no-check require-checked host=web ticks=integer seed=integer inputs=string capture=string size=string frames=integer setup=string...",
            "Run project tests in parallel or validate the web host",
            TEST_IMAGES,
            test::run
        ),
        direct!(
            "render",
            "input?",
            "commands=string commands-file=string timeline=string fps=integer from=number to=number size=string out=string frames=png|jpg audio contact-sheet=integer keyframes keyframe-change=number keyframe-gap=number jobs=integer seed=integer no-check",
            "Render a scripted run to frames, video and a contact sheet",
            RENDER_IMAGES,
            render::run
        ),
        direct!(
            "cook",
            "input?",
            "pack=string threads=integer report=string? watch exit-after=integer ui-only fast",
            "Incrementally prepare project content",
            NO_IMAGES,
            cook::run
        ),
        // ── Routed: inspect (12 -> 1) ───────────────────────────────────────
        routed!(
            "inspect project",
            "",
            "",
            "Read checked author configuration and host startup facts",
            "inspect",
            "target",
            "project",
            NO_IMAGES,
            project::run
        ),
        routed!(
            "inspect assets",
            "query?",
            "kind=string group=string unused refs by dupes near=integer no-cook",
            "Query declarations or cooked assets and their references",
            "inspect",
            "target",
            "assets",
            NO_IMAGES,
            assets::run
        ),
        routed!(
            "inspect prefab",
            "id",
            "scene=string instance=string",
            "Read a flattened prefab and value provenance",
            "inspect",
            "target",
            "prefab",
            NO_IMAGES,
            prefab::inspect
        ),
        routed!(
            "inspect vfx",
            "id",
            "no-cook",
            "Read deterministic VFX composition, budget, and compatibility facts",
            "inspect",
            "target",
            "vfx",
            NO_IMAGES,
            vfx_inspect::inspect
        ),
        routed!(
            "inspect flow",
            "",
            "routes",
            "Read story segments and reachable routes",
            "inspect",
            "target",
            "flow",
            NO_IMAGES,
            flow::inspect
        ),
        routed!(
            "inspect i18n",
            "",
            "tables builtins index",
            "Read string usage or checked string tables",
            "inspect",
            "target",
            "i18n",
            NO_IMAGES,
            i18n::inspect
        ),
        routed!(
            "inspect ui",
            "",
            "screen=string... show=string styles=string layouts=string style-cmd=string breakpoints=string locales=string scales=string high-contrast settle=number out=string require-checked",
            "Measure UI layout across screens, locales and breakpoints",
            "inspect",
            "target",
            "ui",
            UI_IMAGES,
            ui::inspect
        ),
        routed!(
            "inspect art",
            "",
            "title=string play=string results=string sizes=string size=string no-frames builtin-style=string",
            "Measure art against the project's authored look contract",
            "inspect",
            "target",
            "art",
            &["/frames"],
            inspect::art
        ),
        routed!(
            "inspect frame",
            "png",
            "region=string against=string units=px|fraction metric=string rows=integer require-checked",
            "Measure objective frame facts",
            "inspect",
            "target",
            "frame",
            &["/image"],
            frame::run
        ),
        routed!(
            "inspect compare",
            "reference render",
            "mask=string align key=number sheet=string flip=string ppd=number regions=integer",
            "Compare silhouettes, colour and perceptual error",
            "inspect",
            "target",
            "compare",
            COMPARE_IMAGES,
            compare::run
        ),
        routed!(
            "inspect model",
            "input",
            "posed axes compare=string... view=string intersections unit-mm=number up=string front=string z-up uvs",
            "Measure a model and compare requested views",
            "inspect",
            "target",
            "model",
            &["/views"],
            inspect::model
        ),
        routed!(
            "inspect sprite",
            "input",
            "key=string tolerance=number holes out=string",
            "Measure sprite frames, alpha and loop seams",
            "inspect",
            "target",
            "sprite",
            &["/out"],
            sprite::inspect
        ),
        routed!(
            "inspect video",
            "input",
            "edges interval=number at=string window=number cut-change=number out=string",
            "Study video frames or extract its edges",
            "inspect",
            "target",
            "video",
            VIDEO_IMAGES,
            video::inspect
        ),
        // ── Routed: preview (5 -> 1) ────────────────────────────────────────
        routed!(
            "preview ui",
            "",
            "screen=string... show=string styles=string layouts=string style-cmd=string breakpoints=string locales=string scales=string high-contrast settle=number film=string at=string out=string require-checked live list builtin port=integer host=string",
            "Render UI contact sheets or a timed filmstrip",
            "preview",
            "target",
            "ui",
            UI_IMAGES,
            ui::preview
        ),
        routed!(
            "preview style",
            "",
            "styles=string only=string sizes=string out=string art no-art",
            "Render component and shell style sheets",
            "preview",
            "target",
            "style",
            PREVIEW_STYLE_IMAGES,
            style::review::run
        ),
        routed!(
            "preview vfx",
            "effects+",
            "out=string size=string stage=dusk|day project-look look=string scene=string position=string camera=string quality=low|medium|high no-cost cost-only together keep",
            "Render effects and report their measured extent and cost",
            "preview",
            "target",
            "vfx",
            &["/items"],
            vfx_preview::run
        ),
        routed!(
            "preview terrain",
            "id",
            "stage=string out=string",
            "Render terrain generation stages and measurements",
            "preview",
            "target",
            "terrain",
            PREVIEW_TERRAIN_IMAGES,
            gen_preview::preview
        ),
        routed!(
            "preview model",
            "input",
            MODEL_PREVIEW,
            "Render model turntables, views or UV layouts",
            "preview",
            "target",
            "model",
            &["/images"],
            |a| model::execute(a, model::preview::run)
        ),
        // ── Routed: process (9 -> 1) ────────────────────────────────────────
        routed!(
            "process script",
            "file",
            "params=json seed=integer input=string... out=string",
            "Run a deterministic TypeScript asset generator",
            "process",
            "step",
            "script",
            NO_IMAGES,
            script::run
        ),
        // ── Routed: bake (10 -> 1) ──────────────────────────────────────────
        routed!(
            "bake materials",
            "file",
            "",
            "Bake periodic material maps from authored source images",
            "bake",
            "target",
            "materials",
            NO_IMAGES,
            materials::bake
        ),
        routed!(
            "bake textures",
            "input",
            "project=string... from=string size=integer view-size=integer out=string",
            "Bake concept views into model UVs",
            "bake",
            "target",
            "textures",
            NO_IMAGES,
            |a| model::execute(a, model::bake::run)
        ),
        routed!(
            "bake lightmaps",
            "input?",
            "scene=string samples=integer bounces=integer texels-per-metre=number max-size=integer seconds=number threads=integer sky=string preview",
            "Bake authored static lighting",
            "bake",
            "target",
            "lightmaps",
            NO_IMAGES,
            bake_lightmaps::run
        ),
        routed!(
            "bake probes",
            "input?",
            "commands=string at=number size=string",
            "Bake reflection probe captures",
            "bake",
            "target",
            "probes",
            NO_IMAGES,
            bake_probes::run
        ),
        // ── Routed: export (2 -> 1) ─────────────────────────────────────────
        routed!(
            "export model",
            "input",
            "out=string! lod=integer density=number effort=number velocity=number atlas=integer uvs unit-mm=number up=string front=string z-up",
            "Export a cooked asset or raw model to an interchange file",
            "export",
            "kind",
            "model",
            NO_IMAGES,
            export::run
        ),
        routed!(
            "export sfx",
            "preset",
            "out=string! seed=integer pitch=number length=number volume=number",
            "Synthesize a procedural sound to WAV",
            "export",
            "kind",
            "sfx",
            NO_IMAGES,
            sfx::run
        ),
        // ── Routed: verify (4 -> 1) ─────────────────────────────────────────
        routed!(
            "explore",
            "input?",
            "seconds=number ticks=integer memory=integer jobs=integer seed=integer horizon=integer out=string web=auto|on|off first no-shrink",
            "Explore game state and minimize reproducible failures",
            "verify",
            "mode",
            "explore",
            NO_IMAGES,
            explore::run
        ),
        routed!(
            "replay record",
            "input?",
            "commands=string commands-file=string ticks=integer seed=integer clock=integer locale=string platform-fake=string platform-journal=string keyframe-every=integer loads=string content=string out=string!",
            "Record a deterministic replay",
            "verify",
            "mode",
            "replay_record",
            NO_IMAGES,
            |a| replay::run(&prepend(&["record"], a))
        ),
        routed!(
            "replay compare",
            "trace input?",
            "content=string",
            "Replay a trace and report its first divergent tick",
            "verify",
            "mode",
            "replay_compare",
            NO_IMAGES,
            |a| replay::run(&prepend(&["compare"], a))
        ),
        routed!(
            "cost",
            "input?",
            "off=string on=string runs=integer ticks=string",
            "Measure the frame cost of an authored feature",
            "verify",
            "mode",
            "cost",
            NO_IMAGES,
            cost::run
        ),
        // ── Routed: project_ops (4 -> 1) ────────────────────────────────────
        routed!(
            "build",
            "input?",
            "publish out=string assets=string content=string modules=cdn|local no-check",
            "Cook, check and build a web distribution",
            "project_ops",
            "op",
            "build",
            NO_IMAGES,
            bundle::run
        ),
        routed!(
            "upgrade",
            "input?",
            "to=string dry-run",
            "Update the engine pin and apply current changelog edits",
            "project_ops",
            "op",
            "upgrade",
            NO_IMAGES,
            upgrade::run
        ),
        routed!(
            "migrate three",
            "file",
            "out=string write",
            "Rewrite supported three.js constructs to engine APIs",
            "project_ops",
            "op",
            "migrate_three",
            NO_IMAGES,
            |a| migrate::run(&prepend(&["three"], a))
        ),
        routed!(
            "cache gc",
            "",
            "max-bytes=integer",
            "Trim the shared content cache",
            "project_ops",
            "op",
            "cache_gc",
            NO_IMAGES,
            |a| cache::run(&prepend(&["gc"], a))
        ),
        // ── CLI-only blocking daemons (4, excluded from MCP tools/list) ─────
        blocking!(
            "dev",
            "input?",
            "web port=integer host=string host-origin=string exit-after=integer engine reset-db allow-data-loss",
            "Watch, rebuild and hot-reload the project",
            "session(action='start') + probe / test",
            dev::run
        ),
        blocking!(
            "ui",
            "input?",
            "list builtin port=integer host=string",
            "Develop isolated UI fixtures and mocks in a live workbench",
            "preview(target='ui') / inspect(target='ui')",
            ui::live
        ),
        blocking!(
            "serve",
            "input?",
            "port=integer host=string db=string database-url=string auth=standalone|hs256|jwks secret-file=string jwks=string audience=string issuer=string world-secret-file=string server=string allow-data-loss dev",
            "Serve a built game and its standalone backend on one origin",
            "project_ops(op='build') + test",
            serve::run
        ),
        blocking!(
            "mcp",
            "",
            "",
            "Serve the compact author command set as typed MCP tools",
            "already connected over MCP",
            mcp::run
        ),
    ];

    // ── Routed: add (18 -> 1) ───────────────────────────────────────────────
    macro_rules! add {
        ($kind:literal, $pos:literal, $opts:literal, $summary:literal) => {
            commands.push(routed!(
                concat!("add ", $kind),
                $pos,
                $opts,
                $summary,
                "add",
                "kind",
                $kind,
                NO_IMAGES,
                |a| source::run(&prepend(&[$kind], a), false)
            ));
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
        "names+",
        "force",
        "Scaffold a UI recipe or copy built-in UI components/controls"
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
        "from=string value=json wire=string activate force",
        "Write the game's UI recipe or install a style extension"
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

    // ── Routed: process (geometry steps) ────────────────────────────────────
    for (path, step, value, options) in [
        (
            "process mesh",
            "process",
            "mesh",
            "out=string budget=integer ratio=number merge-charts=number cross-color-borders intersections unwrap max-texture=integer ktx2 etc1s webp ktx2-rdo=number bake=integer bake-distance=number unit-mm=number up=string front=string z-up holes-through weld=number weld-all floaters=number floater-size=number non-manifold holes=integer thicken=number fuse min-edge=number angle=number resolution=integer padding=number shared conformal seams turn=number size=string pivot=string longest=string height=string width=string depth=string scale=number",
        ),
        (
            "process repair",
            "repair",
            "repair",
            "out=string intersections unit-mm=number up=string front=string z-up holes-through weld=number weld-all floaters=number floater-size=number non-manifold holes=integer thicken=number fuse min-edge=number",
        ),
        (
            "process decimate",
            "decimate",
            "decimate",
            "out=string ratio=number target=integer max-error=number lock-border merge-charts=number cross-color-borders lods=integer lod-ratios=string unit-mm=number up=string front=string z-up",
        ),
        (
            "process unwrap",
            "unwrap",
            "unwrap",
            "out=string angle=number resolution=integer padding=number shared conformal seams unit-mm=number up=string front=string z-up",
        ),
        (
            "process place",
            "place",
            "place",
            "out=string turn=number size=string pivot=string longest=string height=string width=string depth=string scale=number unit-mm=number up=string front=string z-up",
        ),
        (
            "process collide",
            "collide",
            "collide",
            "out=string hulls=integer concavity=number max-vertices=integer unit-mm=number up=string front=string z-up",
        ),
        (
            "process rig",
            "rig",
            "rig",
            "out=string skeleton=string check-clip unit-mm=number up=string front=string z-up",
        ),
        ("process program", "build", "program", "uvs"),
    ] {
        commands.push(CommandSpec {
            path,
            positional: "input",
            options,
            summary: "Process deterministic model geometry",
            scope: Scope::Author,
            mcp: McpExposure::Routed {
                tool: "process",
                discriminator: "step",
                value,
            },
            image_pointers: NO_IMAGES,
            execute: match step {
                "process" => |a| model::execute(a, model::process::run),
                "repair" => |a| model::execute(a, model::repair::run),
                "decimate" => |a| model::execute(a, model::decimate::run),
                "unwrap" => |a| model::execute(a, model::unwrap::run),
                "place" => |a| model::execute(a, model::place::run),
                "collide" => |a| model::execute(a, model::collide::run),
                "rig" => |a| model::execute(a, model::rig::run),
                _ => |a| model::execute(a, model::build::run),
            },
        });
    }

    // ── Routed: bake projection (6 steps) ───────────────────────────────────
    for (path, value, positional, options) in [
        (
            "bake projection init",
            "projection_init",
            "level",
            "run=string! threads=integer size=integer view-size=integer ratio=number",
        ),
        (
            "bake projection plan",
            "projection_plan",
            "",
            "run=string! threads=integer views=integer spacing=number aerial=integer roofs=integer seed=integer",
        ),
        (
            "bake projection prepare",
            "projection_prepare",
            "",
            "run=string! threads=integer view=integer!",
        ),
        (
            "bake projection project",
            "projection_project",
            "",
            "run=string! threads=integer view=integer! image=string!",
        ),
        (
            "bake projection holes",
            "projection_holes",
            "",
            "run=string! threads=integer max=integer",
        ),
        (
            "bake projection export",
            "projection_export",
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
            mcp: McpExposure::Routed {
                tool: "bake",
                discriminator: "target",
                value,
            },
            image_pointers: NO_IMAGES,
            execute: projection,
        });
    }

    // ── Routed: session (5 -> 1) ────────────────────────────────────────────
    for (path, value, options, execute) in [
        (
            "session start",
            "start",
            "port=integer workers=string",
            session::start as fn(&[&str]) -> ExitCode,
        ),
        ("session status", "status", "port=integer", session::status),
        ("session logs", "logs", "port=integer", session::logs),
        ("session stop", "stop", "port=integer", session::stop),
        ("session warm", "warm", "port=integer", session::run),
    ] {
        commands.push(CommandSpec {
            path,
            positional: "",
            options,
            summary: "Manage the project's persistent local game session pool",
            scope: Scope::Author,
            mcp: McpExposure::Routed {
                tool: "session",
                discriminator: "action",
                value,
            },
            image_pointers: NO_IMAGES,
            execute,
        });
    }

    // ── Server scope ────────────────────────────────────────────────────────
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
            mcp: McpExposure::CliOnlyBlocking {
                alternative: "CLI server runtime",
            },
            image_pointers: NO_IMAGES,
            execute,
        });
    }

    // ── EngineRepo scope ────────────────────────────────────────────────────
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
            mcp: McpExposure::CliOnlyBlocking {
                alternative: "engine repository maintenance CLI",
            },
            image_pointers: NO_IMAGES,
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
