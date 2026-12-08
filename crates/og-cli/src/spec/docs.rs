//! Strongly typed CLI/MCP metadata (`McpExposure`, `ValueType`, `ArgSpec`,
//! `OptionSpec`) and mandatory option/argument documentation lookup.

/// Controls how a [`super::CommandSpec`] is exposed in MCP `tools/list`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpExposure {
    /// Exposed as a top-level MCP tool (name = `path` with spaces replaced by `_`).
    Direct,
    /// Folded into a parent family tool routed by `discriminator == value`.
    Routed {
        tool: &'static str,
        discriminator: &'static str,
        value: &'static str,
    },
    /// Blocking daemon (`dev`, `serve`, `ui`) or transport itself (`mcp`):
    /// never listed in MCP `tools/list` and refused if invoked synchronously.
    CliOnlyBlocking { alternative: &'static str },
}

/// Canonical parameter value type for CLI parsing, `--help`, and JSON Schema.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueType {
    Flag,
    String,
    Integer,
    Number,
    JsonObject,
    OptionalString,
    Enum(&'static [&'static str]),
    Repeated(&'static ValueType),
}

/// Positional argument specification with mandatory non-empty documentation.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ArgSpec {
    pub name: &'static str,
    pub ty: ValueType,
    pub required: bool,
    pub variadic: bool,
    pub doc: &'static str,
    pub example: Option<&'static str>,
}

/// Option/flag specification with mandatory non-empty documentation.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct OptionSpec {
    pub name: &'static str,
    pub ty: ValueType,
    pub required: bool,
    pub doc: &'static str,
    pub example: Option<&'static str>,
}

/// Returns a non-empty description (>= 8 chars) for any positional argument.
pub fn positional_doc(path: &str, name: &str) -> &'static str {
    match (path, name) {
        ("create", "dir") => "Target directory for the new project (defaults to slugified --name).",
        ("set", "values") => {
            "Literal assignments of the form `<target>=<value>` to edit atomically."
        }
        ("mv", "from") => "Existing project-relative asset or content path to move.",
        ("mv", "to") => "Destination project-relative path; static references are rewritten.",
        ("rm", "targets") => "Project-relative file or content paths to remove.",
        ("check", "input") => {
            "Project directory, entry file, or tsconfig.json to type- and contract-check."
        }
        ("api find", "words") => {
            "Search terms matched across engine API symbols, components, and catalogues."
        }
        ("api show", "entry") => {
            "Exact API entry, file schema (`file:<kind>`), or catalogue name to display."
        }
        ("brief", "target") => "Creation brief domain: art kind, `audio`, or `materials`.",
        ("brief", "subject") => "Subject name or materials library file path for the brief.",
        ("inspect assets", "query") => {
            "Optional substring or asset ID filter for declared/cooked assets."
        }
        ("inspect prefab", "id") => "Prefab content ID to flatten and inspect with provenance.",
        ("inspect vfx", "id") => {
            "VFX, emitter, effect, or vfx2d content ID or source path to inspect."
        }
        ("inspect frame", "png") => "Path to the PNG frame image to measure objectively.",
        ("inspect compare", "reference") => {
            "Reference PNG image path for perceptual and silhouette comparison."
        }
        ("inspect compare", "render") => "Rendered PNG image path compared against the reference.",
        ("inspect model", "input") => "Model file path or content ID to measure.",
        ("inspect sprite", "input") => {
            "Sprite image, GIF, WebP, or sheet declaration path to inspect."
        }
        ("inspect video", "input") => "Video file path to sample frames and measure cuts.",
        ("preview vfx", "effects") => {
            "One or more VFX content IDs or effect source paths to render."
        }
        ("preview terrain", "id") => "Terrain declaration ID to render stage-by-stage.",
        ("preview model", "input") => "Model path or content ID to render turntables or UV views.",
        ("process script", "file") => "Deterministic TypeScript asset generator script to execute.",
        ("bake materials", "file") => {
            "Authored material library TypeScript file to bake periodic maps from."
        }
        ("bake textures", "input") => {
            "Target model file whose UVs receive projected concept views."
        }
        ("export model", "input") => "Cooked asset ID, mesh file, or ModelProgram to export.",
        ("export sfx", "preset") => "Built-in procedural SFX preset name to synthesize.",
        ("probe", "method") => {
            "Probe JSON-RPC method name (e.g. `state`, `query`, `capture`, `run`)."
        }
        ("probe", "params") => "Optional JSON object payload for the probe RPC method.",
        ("replay compare", "trace") => {
            "Recorded replay trace JSON file to compare against a fresh run."
        }
        ("migrate three", "file") => {
            "TypeScript file containing three.js code to migrate to Origin Engine."
        }
        ("add system", "name") => "Built-in engine system name to copy into project-owned source.",
        ("add system", "destination") => "Optional destination TypeScript path inside `src/`.",
        ("add ui", "names") => {
            "UI recipe names (from `templates/ui-recipes/recipes.json`) or built-in UI component/control names."
        }
        ("add screen", "name") => "Project screen name to scaffold and wire into the shell.",
        ("add hud", "name") => "Project HUD component name to scaffold and mount.",
        ("add layout", "preset") => "Presentation layout preset name to install.",
        ("add look", "id") => "Authored look identifier to create under `content/looks/`.",
        ("add style", "name") => "UI style recipe or extension name to install.",
        ("add scene", "id") => "Scene content identifier to create and register.",
        ("add prefab", "id") => "Prefab content identifier to create.",
        ("add prefab", "entity") => {
            "Optional entity name to extract from an existing scene into the prefab."
        }
        ("add asset", "paths") => {
            "One or more raw media file paths to import into checked content."
        }
        ("add vfx", "pack") => "VFX pack ID or source declaration to install.",
        ("add font", "pack") => "Font or emoji pack ID to install.",
        ("add sfx", "preset") => "Procedural SFX preset name (or `library`) to declare.",
        ("add content", "id") => "Content declaration identifier to create.",
        ("add content", "kind") => {
            "Content factory kind (inspect fields via `og api show file:<kind>`)."
        }
        ("add source", "path") => "Destination project-relative TypeScript/TSX source path.",
        ("add test", "path") => "Destination playtest file path (e.g. `tests/smoke.og.ts`).",
        ("bake projection init", "level") => {
            "Level mesh or scene file to initialize a projection bake run from."
        }
        (_, "input") => "Optional project directory, entry file, or input asset path.",
        _ => "Positional argument required by this command.",
    }
}

/// Returns a non-empty description (>= 8 chars) for any CLI option/flag.
pub fn option_doc(path: &str, name: &str) -> &'static str {
    match (path, name) {
        ("create", "engine") => "Pin or override the Origin Engine version or local package path.",
        ("test", "jobs") => {
            "Parallel playtest worker count: `auto` (default) or a positive integer."
        }
        ("session start", "workers") => {
            "Isolated OS worker processes in the session pool (`auto` or 1..16)."
        }
        ("run", "size") => "Render viewport dimensions as `<width>x<height>` (e.g. `1280x720`).",
        ("render", "size") => "Output video/frame dimensions as `<width>x<height>`.",
        ("preview vfx", "size") => "Preview frame dimensions as `<width>x<height>`.",
        ("bake textures", "project") => {
            "View/image projection pair `<view>=<image.png>` (repeatable)."
        }
        _ => global_option_doc(name),
    }
}

fn global_option_doc(name: &str) -> &'static str {
    match name {
        "project" => {
            "Select the target Origin Engine project directory containing `og-project.json`."
        }
        "json" => "Emit machine-readable NDJSON events and a structured terminal JSON object.",
        "name" => "Human-readable name for the project, entity, or generated entry.",
        "id" => "Stable identifier (slug, entity ID, or content ID).",
        "premise" => "Short one-sentence description of the game premise or art direction.",
        "form" => "Dimensional form of the game (`2d`, `2.5d`, or `3d`).",
        "genre" => "Game genre template selector (e.g. `action-3d`, `racing`, `rpg`, `puzzle`).",
        "view" => "Camera view preset or named inspection view angle.",
        "look" => "Authored or built-in visual look identifier.",
        "variant" => "Look or template variant identifier.",
        "platform" => "Target distribution platform profile (e.g. `desktop`, `web`, `mobile`).",
        "input" => "Input scheme or source file path for this operation.",
        "players" => "Player count / multiplayer mode (e.g. `single`, `local`, `online`).",
        "lang" => "Default project locale tag (e.g. `en`, `zh-CN`, `ja`).",
        "music" => "Music mood or procedural soundtrack preset.",
        "engine" => "Engine version pin or local engine checkout path.",
        "force" => "Overwrite existing target files or force removal of referenced content.",
        "no-prompt" => "Run non-interactively without prompting for confirmation or defaults.",
        "batch" => "Path to a JSON file containing batched literal edits.",
        "unset" => "Remove the targeted optional property instead of setting a value.",
        "pin-at" => "Pin an authored entity position at `x,y,z` world coordinates.",
        "pin-area" => "Pin an authored area bounds as `x0,z0,x1,z1`.",
        "within" => "Constraint radius or bounding margin in metres.",
        "clear" => "Minimum clearance distance in metres around pinned placement.",
        "tool" => "TypeScript checker backend to run (`tsrs` or `tsgo`).",
        "checkers" => "Maximum parallel type-checker worker count.",
        "require-checked" => "Fail instead of reporting unchecked when a GPU/renderer is absent.",
        "kind" => "Filter or select by API entry kind or content category.",
        "limit" => "Maximum number of results to return.",
        "all" => "Show full details including all members and extended fields.",
        "reference" => "Reference image or file path guiding the generated brief (repeatable).",
        "metres" => "Target physical scale in metres.",
        "aspect" => "Target image aspect ratio (e.g. `16:9`, `1:1`).",
        "role" => {
            "Asset semantic role (`color`, `normal`, `linear`, `single`, `pixel`, or audio role)."
        }
        "group" => "Filter assets by bundle/streaming group name.",
        "unused" => "Show only declared assets with zero static references.",
        "refs" => "Include outgoing asset references in the report.",
        "by" => "Include incoming reverse-reference callers in the report.",
        "dupes" => "Detect exact and perceptually near-duplicate assets.",
        "near" => "Perceptual hash Hamming distance threshold for duplicate detection.",
        "no-cook" => "Inspect source declarations without triggering a cook pass.",
        "scene" => "Scene content identifier to target.",
        "instance" => "Named entity instance inside the selected scene.",
        "routes" => "Enumerate all reachable dialogue/story routes in the flow graph.",
        "tables" => "Output resolved localization string tables.",
        "builtins" => "Include engine built-in string tables.",
        "index" => "Output the string key usage index.",
        "screen" => "Screen name (optionally `<name>=<commands>`) to inspect or preview.",
        "show" => "Command template executed to navigate to each screen.",
        "styles" => "Comma-separated list of UI style recipes to render.",
        "layouts" => "Comma-separated presentation layout identifiers to test.",
        "style-cmd" => "Command template used to switch UI styles at runtime.",
        "breakpoints" => "Comma-separated viewport breakpoints (`desktop`, `phonePortrait`, etc.).",
        "locales" => "Comma-separated locales (`game`, `pseudo`, `zh-CN`, `ar`, etc.).",
        "scales" => "Comma-separated UI text/DPI scale percentages (e.g. `100,150`).",
        "high-contrast" => "Include high-contrast accessibility mode checks.",
        "settle" => "Simulation seconds to settle before capturing UI layout.",
        "out" => "Destination file or directory path for generated outputs.",
        "title" => "Command script reaching the title screen for art inspection.",
        "play" => "Command script reaching active gameplay for art inspection.",
        "results" => "Command script reaching the results screen for art inspection.",
        "sizes" => "Comma-separated viewport presets or `WxH` dimensions.",
        "size" => "Dimensions as `WxH` or target resolution integer.",
        "no-frames" => "Skip rendering frames and inspect static asset contracts only.",
        "builtin-style" => "Override with a named built-in UI style.",
        "region" => "Sub-rectangle `x,y,w,h` of the frame to measure.",
        "against" => "Comparison background rectangle `x,y,w,h` for contrast/highpass.",
        "units" => "Region coordinate units (`px` or `fraction`).",
        "metric" => {
            "Comma-separated objective frame metrics (`contrast`, `highpass`, `mean`, `ramp`)."
        }
        "rows" => "Number of horizontal bands sampled for ramp analysis.",
        "mask" => "Optional mask PNG restricting pixels included in comparison.",
        "align" => "Align render to reference silhouette before measuring difference.",
        "key" => "Chroma key mode (`auto`, `off`, or `#rrggbb`) or ΔE00 key threshold.",
        "sheet" => "Output path for a side-by-side comparison contact sheet PNG.",
        "flip" => "Output path for a perceptual FLIP error heat-map PNG.",
        "ppd" => "Pixels per degree viewing distance parameter for FLIP.",
        "regions" => "Number of highest-error regions to report.",
        "posed" => "Measure the model in its default skinned pose.",
        "axes" => "Report bounding-box axis extents and orientation.",
        "compare" => "Named reference view comparison `<view>=<image.png>` (repeatable).",
        "intersections" => "Detect and report self-intersecting mesh triangles.",
        "unit-mm" => "Override source model units in millimetres.",
        "up" => "Override source model up-axis vector (`+y`, `+z`, etc.).",
        "front" => "Override source model forward-axis vector (`-z`, `+y`, etc.).",
        "z-up" => "Interpret source model geometry as Z-up.",
        "uvs" => "Inspect or validate UV charts, coverage, and overlaps.",
        "tolerance" => "Colour key tolerance threshold for sprite background removal.",
        "holes" => "Detect or fill interior alpha/geometry holes.",
        "edges" => "Extract edge maps from sampled video frames.",
        "interval" => "Fixed sampling interval in seconds.",
        "at" => "Comma-separated timestamps in seconds to capture.",
        "window" => "Temporal analysis window length in seconds.",
        "cut-change" => "Minimum inter-frame delta threshold to classify a video cut.",
        "list" => "List available UI fixtures or workbench targets.",
        "builtin" => "Include or select a built-in engine fixture/template.",
        "port" => "Loopback TCP port number for the probe or local server.",
        "host" => "Bind hostname/IP address or target test host (`web`).",
        "film" => "Command script captured as a timed filmstrip.",
        "live" => "Launch an interactive live preview server (CLI-only, non-MCP).",
        "only" => "Restrict style preview to specific component/screen names.",
        "art" => "Include art-backed style variations in the preview.",
        "no-art" => "Exclude art-backed style variations from the preview.",
        "stage" => "Lighting stage (`dusk`, `day`) or terrain pipeline stage name.",
        "project-look" => "Render preview using the project's active look.",
        "position" => "World-space placement coordinates `x,y,z`.",
        "camera" => "Explicit camera `px,py,pz,tx,ty,tz,fov` framing.",
        "quality" => "Effect or render quality tier (`low`, `medium`, `high`).",
        "no-cost" => "Skip per-effect frame cost timing measurements.",
        "cost-only" => "Measure effect cost without writing preview images.",
        "together" => "Render all requested effects simultaneously in one scene.",
        "keep" => "Retain intermediate staging files on disk.",
        "params" => "JSON object of deterministic parameters passed to the script.",
        "seed" => "Deterministic PRNG seed integer.",
        "from" => "Source file path or start timestamp in seconds.",
        "view-size" => "Per-view render resolution in pixels.",
        "samples" => "Ray-traced lightmap sample count per texel.",
        "bounces" => "Maximum indirect light bounce depth.",
        "texels-per-metre" => "Lightmap density in texels per world metre.",
        "max-size" => "Maximum baked lightmap atlas dimension in pixels.",
        "seconds" => "Simulation or capture duration in seconds.",
        "threads" => "Worker thread count for baking or cooking.",
        "sky" => "Uniform sky radiance override as `R,G,B`.",
        "preview" => "Run a fast low-sample preview pass.",
        "commands" => "Inline semicolon-separated command channel script (`0:action;...`).",
        "lod" => "Target level-of-detail index (`0` = highest detail).",
        "density" => "Mesh or scatter density factor.",
        "effort" => "Compression or optimization effort level.",
        "velocity" => "Motion/velocity parameter for synthesis or export.",
        "atlas" => "Texture atlas resolution in pixels.",
        "pitch" => "Procedural SFX pitch multiplier.",
        "length" => "Procedural SFX duration in seconds.",
        "volume" => "Procedural SFX output gain (0..1).",
        "web" => "Run the web target or toggle web verification (`auto|on|off`).",
        "exit-after" => "Exit cleanly after completing this many reloads/cycles.",
        "reset-db" => "Reset the local development database on startup.",
        "allow-data-loss" => "Permit destructive database schema migrations in development.",
        "timeout" => "RPC or operation timeout in seconds.",
        "raw" => "Print the raw JSON-RPC 2.0 response envelope without post-processing.",
        "filter" => "Case-sensitive substring selecting matching test suite paths.",
        "skip" => "Case-sensitive substring excluding matching test suites (repeatable).",
        "affected" => "Run only suites affected since the given Git revision.",
        "jobs" => "Maximum parallel worker count (`auto` or positive integer).",
        "no-check" => "Skip the pre-flight `og check` type and contract gate.",
        "ticks" => "Number of fixed simulation ticks to advance (or `A..B` range).",
        "inputs" => "Path to a recorded input journal JSON file.",
        "capture" => "Output path for captured verification frame PNG.",
        "frames" => "Number of frames to capture or output image format (`png|jpg`).",
        "setup" => "Setup command action (`action[:arg]`) executed before tick 0 (repeatable).",
        "memory" => "Maximum memory budget in MiB for exploration.",
        "horizon" => "Maximum tick horizon per exploration episode.",
        "first" => "Stop exploration immediately after the first reproducible failure.",
        "no-shrink" => "Skip trace minimization after finding a failure.",
        "commands-file" => "Path to a command channel script file.",
        "clock" => "Deterministic initial wall-clock UTC timestamp in milliseconds.",
        "locale" => "Locale tag used during simulation or string generation.",
        "platform-fake" => "JSON file supplying deterministic fake platform service responses.",
        "platform-journal" => "JSON journal recording/replaying platform service calls.",
        "keyframe-every" => "Record a full state hash keyframe every N ticks.",
        "loads" => "Path to a deterministic asset-load timing journal.",
        "content" => "Override cooked content directory or CDN base URL.",
        "timeline" => "Named timeline asset to render.",
        "fps" => "Output video frame rate in frames per second.",
        "to" => "End timestamp in seconds, destination directory, or target version.",
        "audio" => "Audio output mode (`null`, `device`, or `<out.wav>`) or include audio track.",
        "contact-sheet" => "Generate a PNG contact sheet with the given number of columns.",
        "keyframes" => "Extract visually distinct keyframes from the rendered run.",
        "keyframe-change" => "Minimum frame-change score to emit a keyframe.",
        "keyframe-gap" => "Minimum gap in seconds between extracted keyframes.",
        "off" => "Feature-off `og run` option string for A/B frame cost measurement.",
        "on" => "Feature-on `og run` option string for A/B frame cost measurement.",
        "runs" => "Number of repeated measurement runs for median/min/max stats.",
        "publish" => "Build with `--features publish` stripping dev probe and diagnostics.",
        "assets" => "Base URL prefix for published asset bundles.",
        "modules" => "Capability WASM delivery mode (`cdn` or `local`).",
        "db" => "SQLite database file path or enable database scaffolding.",
        "database-url" => "External database connection URL for standalone server.",
        "auth" => "Authentication verification mode (`standalone`, `hs256`, `jwks`, or `none`).",
        "secret-file" => "Path to the HS256 signing secret file.",
        "jwks" => "JWKS endpoint URL or local file for JWT verification.",
        "audience" => "Expected JWT `aud` claim.",
        "issuer" => "Expected JWT `iss` claim.",
        "world-secret-file" => "Path to the shared world-server HMAC secret file.",
        "server" => "Game server entry file or base URL.",
        "dev" => "Run in development mode with relaxed local defaults.",
        "dry-run" => "Preview planned upgrades without modifying files on disk.",
        "write" => "Overwrite the source file in place with migrated code.",
        "pack" => "Cook only the specified content pack ID.",
        "report" => "Write a cook report (`true` or destination `.md`/`.json` path).",
        "watch" => "Continuously watch and re-cook changed files (CLI-only).",
        "ui-only" => "Cook only UI styles, fonts, and string tables.",
        "fast" => "Skip slow lossless compression passes during local iteration.",
        "max-bytes" => "Maximum shared cache size in bytes to retain after GC.",
        "into" => "Target directory or module path for the installed layout.",
        "extends" => "Parent look ID inherited by the new look.",
        "mood" => "Lighting and atmosphere mood preset.",
        "value" => "JSON object payload matching the entry's author schema.",
        "wire" => "Automatically wire the new entry into the named target.",
        "activate" => "Set the newly created entry as the project's active default.",
        "any-engine" => "Allow installing a pack regardless of engine version pin.",
        "sync" => "Synchronize missing translation keys across all locale tables.",
        "budget" => "Target triangle budget or `<stage>=<ms>` performance budget.",
        "ratio" => "Decimation triangle ratio or aspect factor (0..1).",
        "merge-charts" => "UV chart merge angle threshold in degrees.",
        "cross-color-borders" => "Allow decimation across vertex-colour boundaries.",
        "unwrap" => "Generate fresh UV unwrapping during mesh processing.",
        "max-texture" => "Maximum texture edge size in pixels.",
        "ktx2" => "Encode textures as KTX2 Basis Universal.",
        "etc1s" => "Use ETC1S compression profile for KTX2 textures.",
        "webp" => "Encode textures as WebP.",
        "ktx2-rdo" => "Rate-distortion optimization quality factor for KTX2.",
        "bake" => "Bake normal/AO maps at the given resolution.",
        "bake-distance" => "Cage ray distance for high-to-low map baking.",
        "holes-through" => "Allow hole filling across through-cavities.",
        "weld" => "Vertex weld distance threshold.",
        "weld-all" => "Weld coincident vertices across attribute seams.",
        "floaters" => "Remove disconnected floating components below triangle count.",
        "floater-size" => "Maximum bounding size of floating islands to remove.",
        "non-manifold" => "Repair non-manifold edges and vertices.",
        "thicken" => "Solidify thin shells by the given thickness in metres.",
        "fuse" => "Boolean-fuse intersecting mesh shells.",
        "min-edge" => "Minimum edge length threshold for cleanup.",
        "angle" => "Chart split crease angle in degrees.",
        "resolution" => "UV packing grid resolution.",
        "padding" => "Texel padding between UV islands.",
        "shared" => "Share UV packing space or connect to a shared world-server URL.",
        "conformal" => "Use conformal (angle-preserving) UV parameterization.",
        "seams" => "Preserve existing UV seams during unwrap.",
        "turn" => "Rotate model around Y axis by degrees.",
        "pivot" => "Pivot alignment mode (`bottom`, `center`, etc.).",
        "longest" => "Scale model so its longest axis matches this dimension.",
        "height" => "Target height in pixels or metres.",
        "width" => "Target width in pixels or metres.",
        "depth" => "Target depth in metres.",
        "scale" => "Uniform scale multiplier.",
        "target" => "Target triangle count for decimation.",
        "max-error" => "Maximum quadric geometric error allowed during decimation.",
        "lock-border" => "Keep open mesh boundary vertices fixed during decimation.",
        "lods" => "Number of LOD levels to generate.",
        "lod-ratios" => "Comma-separated triangle ratios for each generated LOD.",
        "hulls" => "Maximum convex hull count for collision decomposition.",
        "concavity" => "Maximum concavity tolerance for convex decomposition.",
        "max-vertices" => "Maximum vertices per generated convex hull.",
        "skeleton" => "Reference skeleton file for rigging or clip validation.",
        "check-clip" => "Validate animation clip joint bindings against the skeleton.",
        "run" => "Projection bake working directory path.",
        "views" => "Comma-separated camera view names or count of generated views.",
        "spacing" => "Camera spacing distance in metres for view planning.",
        "aerial" => "Number of elevated aerial camera views to plan.",
        "roofs" => "Number of top-down roof camera views to plan.",
        "image" => "Input concept or painted PNG image path.",
        "max" => "Maximum number of items or holes to process.",
        "workers" => "Number of isolated OS worker processes (`auto` or positive integer).",
        "headless" => "Run offscreen without opening a desktop window.",
        "platform-store" => "Local JSON file persisting simulated platform storage.",
        "player" => "Player identifier used for multiplayer/auth sessions.",
        "trace" => "Output path for Chrome/Perfetto trace JSON.",
        "perf" => "Output directory for per-frame performance telemetry reports.",
        "gpu-serial" => "Serialize GPU submissions for deterministic timing attribution.",
        "profile" => "Write a JS CPU profile (`.cpuprofile` or `.md`).",
        "room" => "Relay WebSocket room URL for lockstep multiplayer testing.",
        "shared-token-file" => "File containing bearer token for the shared world-server.",
        "shared-cert-hash" => "Pinned TLS certificate SHA-256 hash for WebTransport.",
        "no-render" => "Disable GPU renderer attachment (`OG_RENDERER=none`).",
        "capture-only" => "Skip display pacing and render frames only on capture steps.",
        "forks" => "Number of deterministic branch forks to execute.",
        "restart-at" => "Simulation timestamp in seconds to trigger a mid-run hot restart.",
        "restart-keep" => "Comma-separated `Type.field` paths asserted unchanged across restart.",
        "device" => "Remote/browser test device (`chrome`, `safari`, `android`, `iphone`).",
        "headed" => "Launch browser visibly instead of headless mode.",
        "chrome" => "Explicit path to the Chrome/Chromium executable.",
        "cert" => "TLS certificate PEM path for HTTPS/WebTransport serving.",
        "columns" => "Number of columns in the rendered contact sheet.",
        "elevation" => "Camera elevation angle in degrees.",
        "azimuth" => "Camera azimuth angle in degrees.",
        "no-edges" => "Hide wireframe edge overlay in model preview.",
        "no-ground" => "Hide reference ground plane in model preview.",
        "fov" => "Camera vertical field of view in degrees.",
        "unlit" => "Render model albedo unlit without directional lighting.",
        "each" => "Write each view as its own individual PNG file.",
        "uv" => "Render UV wireframe layout view.",
        "uv-size" => "Resolution in pixels for rendered UV layout.",
        "clip" => "Animation clip name to evaluate during preview.",
        "morph" => "Morph target weights to apply during preview.",
        "time" => "Animation evaluation timestamp in seconds.",
        "env" => "Environment HDR/IBL file path for model preview lighting.",
        "latency" => "Simulated one-way network latency in milliseconds.",
        "jitter" => "Simulated network latency jitter in milliseconds.",
        "loss" => "Simulated packet loss percentage (0..100).",
        "listen" => "TCP/UDP listen address (`host:port`).",
        "wt-listen" => "WebTransport UDP listen address (`host:port`).",
        "config" => "Path to server configuration file.",
        "max-lifetime" => "Maximum session lifetime in seconds.",
        "max-players" => "Maximum concurrent players allowed.",
        "metrics" => "Metrics endpoint bind address or output file.",
        "store" => "Persistent state directory for the world server.",
        "quiet" => "Suppress non-error informational log lines.",
        "url" => "Target server URL for load testing.",
        "cert-hash" => "Expected TLS certificate SHA-256 hash.",
        "bots" => "Number of simulated bot clients to spawn.",
        "area" => "World area extent in metres.",
        "centre" => "World centre coordinate `x,z` for bot distribution.",
        "areas" => "Number of spatial interest areas.",
        "speed" => "Bot movement speed in metres per second.",
        "warmup" => "Warmup duration in seconds before measuring.",
        "world" => "Target world identifier.",
        "gate" => "Exit non-zero if load-test latency or error gates fail.",
        "sub" => "JWT subject (`sub`) claim for generated token.",
        "ttl" => "Token time-to-live in seconds.",
        "out-cert" => "Output path for generated self-signed TLS certificate.",
        "out-key" => "Output path for generated TLS private key.",
        "wiki" => "Regenerate wiki API pages alongside generated bindings.",
        "root" => "Repository root directory for API generation/checking.",
        "no-examples" => "Skip checking code examples during `og api check`.",
        _ => "Command option controlling execution behaviour.",
    }
}
