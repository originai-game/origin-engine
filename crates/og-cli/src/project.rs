//! The CLI's checked TS project, its pinned engine package and host scripts.
//! Only og-project.json marks a project. Bootstrap configuration is evaluated
//! by og-cook's restricted reader, never by importing the game's entry.

use og_cook::cook::{source_metadata, source_project};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What `og` runs.
#[derive(Clone, Debug)]
pub struct Project {
    /// The project directory (the entry's directory for a bare entry).
    pub root: PathBuf,
    /// Whether the entry belongs to an og-project.json project.
    pub manifest: bool,
    pub entry: PathBuf,
    /// Optional standalone TypeScript server entry declared in `project.ts`.
    pub server: Option<PathBuf>,
    pub out: String,
    /// The ordinary JSON project's exact engine pin; absent for a bare entry.
    pub engine: Option<String>,
    pub locales: Vec<String>,
    /// project.ts's named median-time limits in milliseconds.
    pub budgets: Vec<(String, f64)>,
}

// Bun imports and TypeScript do not understand canonicalize's Win32 verbatim
// paths. Nor may a verbatim root be joined with '/' by the native host.
pub(crate) fn typescript_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    if cfg!(windows) {
        let s = if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{unc}")
        } else {
            s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
        };
        s.replace('\\', "/")
    } else {
        s.into_owned()
    }
}

/// Game code only, using the cook's output/install and symlink boundaries.
pub(crate) fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    out.extend(
        source_project::files(dir)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| {
                p.extension().is_some_and(|e| e == "ts" || e == "tsx")
                    && !p.to_string_lossy().ends_with(".d.ts")
            }),
    );
}

impl Project {
    /// A project directory/config, a nested directory, or a bare game entry.
    pub fn open(path: &Path) -> Result<Project, String> {
        let absolute = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let directory = if absolute.is_dir() {
            absolute.as_path()
        } else {
            absolute.parent().unwrap_or(Path::new("."))
        };
        let config = absolute
            .file_name()
            .is_some_and(|f| f == source_metadata::FILE || f == "project.ts");
        let entry = absolute.is_file()
            && !config
            && absolute
                .extension()
                .is_some_and(|e| matches!(e.to_str(), Some("ts" | "tsx" | "js" | "jsx")));
        if !absolute.is_dir() && !config && !entry {
            return Err(format!(
                "{} is neither a game entry nor a project directory",
                path.display()
            ));
        }
        let root = directory
            .ancestors()
            .find(|root| root.join(source_metadata::FILE).exists());
        let Some(root) = root else {
            if entry {
                return Ok(Project {
                    root: PathBuf::from(typescript_path(directory)),
                    manifest: false,
                    entry: PathBuf::from(typescript_path(&absolute)),
                    server: None,
                    out: "dist".into(),
                    engine: None,
                    locales: Vec::new(),
                    budgets: Vec::new(),
                });
            }
            return Err(format!(
                "{}: no og-project.json; scaffold a project with `og create <dir>` or pass a game entry file",
                directory.display()
            ));
        };
        let root = PathBuf::from(typescript_path(root));
        let checked = source_project::Project::open(&root).map_err(|e| e.to_string())?;
        let out = checked
            .input
            .publish
            .as_ref()
            .and_then(|p| p.out.clone())
            .unwrap_or_else(|| "dist".into());
        let server = checked.input.server.as_ref().map(|s| root.join(&s.entry));
        Ok(Project {
            entry: if entry {
                PathBuf::from(typescript_path(&absolute))
            } else {
                root.join(&checked.input.entry)
            },
            server,
            root,
            manifest: true,
            out,
            engine: Some(checked.metadata.engine),
            locales: checked
                .input
                .create
                .and_then(|c| c.lang)
                .unwrap_or_else(|| vec!["en".into()]),
            budgets: checked.input.perf.into_iter().collect(),
        })
    }

    /// Where `og` keeps its own build products (`.og/` in the project).
    pub fn work_dir(&self) -> PathBuf {
        self.root.join(".og")
    }

    /// A TS project cooks its declared content even without binary assets.
    pub fn has_assets(&self) -> bool {
        self.manifest
    }
}

/// Checked bootstrap data for host tools. No game or content entry executes,
/// and nothing is written back to the ordinary JSON project file.
pub fn snapshot(root: &Path) -> Result<serde_json::Value, String> {
    let project = source_project::Project::open(root).map_err(|e| e.to_string())?;
    snapshot_of(root, &project)
}

fn snapshot_of(
    root: &Path,
    project: &source_project::Project,
) -> Result<serde_json::Value, String> {
    use og_api::wire::{ProjectStartup, ToJson};
    use og_cook::cook::source_schemas::procedural::LookBase;
    use serde_json::json;

    let assets = og_cook::cook::project_assets(root, project).map_err(|e| e.to_string())?;
    let asset = |id: &str, kind: &str| -> Result<String, String> {
        let output = assets
            .get(id)
            .ok_or_else(|| format!("project ref {id}: no scanned {kind} output"))?;
        if output.kind != kind {
            return Err(format!(
                "project ref {id}: expected {kind}, got {}",
                output.kind
            ));
        }
        Ok(output.asset.clone())
    };
    let input = project.data.root().into_json();
    let is_2d = matches!(
        project.input.create.as_ref().and_then(|c| c.form.as_ref()),
        Some(og_cook::cook::source_schemas::project::Form::TwoD)
    );
    let mut startup = json!({"profile": if is_2d { "2d" } else { "3d" }});
    if let Some(name) = input["name"].as_str() {
        startup["name"] = json!(name);
    }
    if let Some(tick) = project.input.tick {
        startup["tick"] = json!(tick);
    }
    if let Some(seed) = project.input.seed {
        startup["seed"] = json!(seed);
    }
    if let Some(scene) = &project.input.scene {
        startup["scene"] = json!(scene);
    }
    if let Some(save_version) = project.input.save_version {
        startup["saveVersion"] = json!(save_version);
    }
    if !project.input.scenes.is_empty() {
        startup["scenes"] = json!(
            project
                .input
                .scenes
                .iter()
                .map(|(name, reference)| Ok((name, asset(&reference.id, "scene")?)))
                .collect::<Result<std::collections::BTreeMap<_, _>, String>>()?
        );
    }
    if let Some(look) = &project.input.look {
        startup["look"] = json!(match look {
            LookBase::Asset(reference) => asset(&reference.id, "look")?,
            LookBase::Preset(name) => format!("@looks/{name}"),
        });
    }
    if let Some(value) = input
        .pointer("/publish/loading")
        .filter(|value| !value.is_null())
    {
        // The component draws the cooked texture of the file the page and the
        // window show before it.
        // `page` is for the page alone.
        if value.is_object() {
            startup["loading"] = {
                let mut look = serde_json::Map::new();
                if let Some(image) = value["image"].as_str() {
                    look.insert("image".into(), json!(og_cook::LOADING_IMAGE));
                    look.insert("file".into(), json!(image));
                }
                if let Some(color) = value["color"].as_str() {
                    look.insert("color".into(), json!(color));
                }
                serde_json::Value::Object(look)
            };
        }
    }
    if let Some(flow) = &project.input.flow {
        let mut value = json!({"dialogue": asset(&flow.source.id, "dialogue")?});
        if let Some(screen) = input
            .pointer("/flow/screen")
            .filter(|value| !value.is_null())
        {
            value["screen"] = screen.clone();
        }
        if let Some(fit) = input.pointer("/flow/fit").filter(|value| !value.is_null()) {
            value["fit"] = fit.clone();
        }
        startup["flow"] = value;
    }
    // The generated host type is the startup contract, not a second handwritten
    // wire struct. Its writer also omits unset fields on both hosts.
    let bytes = og_api::wire::encode_value(&og_api::wire::WireValue::from(startup));
    let startup: ProjectStartup = og_api::wire::decode(Some(&bytes), "project startup")?;
    Ok(json!({
        "engine": project.metadata.engine,
        "input": input,
        "startup": startup.to_json(),
        "publish": crate::publish::normalize(&input["publish"])?,
        "dependencies": project.dependencies,
    }))
}

use og_core::reflect::source::schemars::{self, JsonSchema};

#[derive(Clone, Debug, Default, serde::Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectProjectReq {}

pub struct InspectProjectAction;

impl crate::action::Action for InspectProjectAction {
    type Req = InspectProjectReq;
    type Resp = serde_json::Value;

    const NAME: &'static str = "inspect.project";
    const CLI_PATH: &'static str = "inspect project";
    const SUMMARY: &'static str = "Read checked author configuration and host startup facts";
    const SCOPE: crate::action::Scope = crate::action::Scope::Author;

    fn run(
        &self,
        ctx: &crate::action::ProjectCtx,
        _req: InspectProjectReq,
    ) -> Result<crate::action::ActionOutput<serde_json::Value>, crate::output_error::OgCliError>
    {
        let root = ctx.require_root()?;
        let value = snapshot(root)
            .map_err(|e| crate::output_error::OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let human = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
        Ok(
            crate::action::ActionOutput::new(crate::action::subprocess::stamp_ok(value, true))
                .with_human(human),
        )
    }
}

/// The engine package that runs games: `OG_ENGINE_PACKAGE` (what the `og`
/// launcher and the platform's runner set: a dist's `engine/`), the
/// project's link to it ([`LINK`]) or one in a `node_modules` above it
/// (an engine checkout's own), or `packages/engine` of the origin-engine
/// checkout `og` runs in or from. A game found with a package that no
/// `node_modules` above it resolves gets its link pointed at it
/// ([`link_engine`]).
pub fn engine_package(project: Option<&Path>) -> Option<PathBuf> {
    let ok = |p: &Path| p.join("src/node/run.ts").is_file();
    let found = |p: PathBuf| {
        if let Some(root) = project {
            link_engine(root, &p);
        }
        Some(p)
    };
    if let Ok(p) = std::env::var("OG_ENGINE_PACKAGE") {
        return found(PathBuf::from(p));
    }
    if let Some(root) = project {
        // Through the link to where it points: tsrs is looked for beside the package.
        if let Ok(p) = root.join(LINK).canonicalize()
            && ok(&p)
        {
            return Some(p);
        }
        // A `node_modules` above the project already resolves it (an
        // engine checkout's own link): no link of the game's.
        for dir in root.ancestors() {
            if let Ok(p) = dir.join(LINK).canonicalize()
                && ok(&p)
            {
                return Some(p);
            }
        }
        if let Some(repo) = crate::find_root(root) {
            let p = repo.join("packages/engine");
            if ok(&p) {
                return found(p);
            }
        }
    }
    let cwd = std::env::current_dir().ok()?;
    let repo = crate::find_root(&cwd).or_else(|| {
        let exe = std::env::current_exe().ok()?;
        crate::find_root(&exe)
    })?;
    // The checkout og runs in or from (a game outside it, run by a checkout's
    // og): linked like any other package, or the game's type check cannot
    // resolve `@origingame/engine`.
    let p = repo.join("packages/engine");
    if ok(&p) { found(p) } else { None }
}

/// The link beside a game to the engine package og runs it with, where a
/// package manager would install it: TypeScript (`moduleResolution
/// "bundler"`), the bundler and an editor resolve `@origingame/engine` and
/// its subpaths through it, by the package's `exports`, so package.json is
/// the one map from specifier to file. Ignored by Git
/// as `node_modules/`.
pub const LINK: &str = "node_modules/@origingame/engine";

/// Points `<root>/node_modules/@origingame/engine` at `package` when `root`
/// is a game (`og-project.json`), no `node_modules` above it resolves that
/// package, and the link is missing or points elsewhere: a symlink,
/// a junction on Windows. A directory there (not a link) is left alone.
/// Best effort: a game without the link still runs (the bundler resolves
/// the engine from inside the package); its type check needs it.
pub fn link_engine(root: &Path, package: &Path) {
    if !root.join(source_metadata::FILE).is_file() {
        return;
    }
    let link = root.join(LINK);
    let Ok(target) = package.canonicalize() else {
        return;
    };
    // A `node_modules` above the game that resolves this package already
    // serves it (an engine checkout's own link).
    if root
        .ancestors()
        .skip(1)
        .any(|d| d.join(LINK).canonicalize().ok().as_deref() == Some(target.as_path()))
    {
        return;
    }
    match std::fs::symlink_metadata(&link) {
        Ok(m) if m.file_type().is_symlink() || is_junction(&link) => {
            if link.canonicalize().ok().as_deref() == Some(target.as_path()) {
                return;
            }
            if std::fs::remove_file(&link)
                .or_else(|_| std::fs::remove_dir(&link))
                .is_err()
            {
                return;
            }
        }
        Ok(_) => return,
        Err(_) => {}
    }
    if let Some(dir) = link.parent()
        && std::fs::create_dir_all(dir).is_err()
    {
        return;
    }
    #[cfg(unix)]
    let _ = std::os::unix::fs::symlink(&target, &link);
    #[cfg(windows)]
    let _ = std::os::windows::fs::symlink_dir(&target, &link).or_else(|_| {
        Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .map(|_| ())
    });
}

/// Whether `p` is a Windows junction (a mount-point reparse point, which
/// `symlink_metadata` does not call a symlink).
fn is_junction(p: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        std::fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & REPARSE_POINT != 0)
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        false
    }
}

/// The installed engine package's version: `version` of its package.json.
pub fn package_version(package: &Path) -> Option<String> {
    let text = std::fs::read_to_string(package.join("package.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v["version"].as_str().map(str::to_string)
}

/// A concrete version's numbers (major, minor, patch).
pub fn semver(v: &str) -> Option<(u64, u64, u64)> {
    if !og_cook::cook::source_metadata::version(v) {
        return None;
    }
    let release = v.split_once('+').map_or(v, |(base, _)| base);
    let mut it = release.split('.').map(|p| p.parse::<u64>().ok());
    let r = (it.next()??, it.next()??, it.next()??);
    it.next().is_none().then_some(r)
}

/// Whether a game pinned at `pinned` runs as written on `installed`, the
/// version of the engine package at `package`: the same
/// minor (major too), not older, and no version after the pin up to the
/// installed one carries a breaking entry in the package's changelog.json.
/// `Err` says why not, naming the breaking versions crossed.
pub fn compatible(pinned: &str, installed: &str, package: &Path) -> Result<(), String> {
    if pinned == installed {
        return Ok(());
    }
    if pinned.contains('+') || installed.contains('+') {
        return Err("different engine builds".into());
    }
    let p = semver(pinned).ok_or("not a version")?;
    let i = semver(installed).ok_or("not a version")?;
    if (p.0, p.1) != (i.0, i.1) {
        return Err("another minor".into());
    }
    if i < p {
        return Err("older".into());
    }
    let log: serde_json::Value = std::fs::read_to_string(package.join("changelog.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("the engine package has no readable changelog.json")?;
    let breaks = |e: &serde_json::Value| e["breaking"].as_array().is_some_and(|b| !b.is_empty());
    let mut crossed: Vec<&str> = log["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| {
            breaks(e)
                && e["version"]
                    .as_str()
                    .and_then(semver)
                    .is_some_and(|v| v > p && v <= i)
        })
        .filter_map(|e| e["version"].as_str())
        .collect();
    crossed.reverse();
    match crossed.as_slice() {
        [] => Ok(()),
        [v] => Err(format!("{v} carries breaking changes")),
        vs => Err(format!("{} carry breaking changes", vs.join(", "))),
    }
}

/// A development archive pins the CLI and its engine package together.
/// Checkout binaries have no distribution next to them.
pub fn own_version() -> &'static str {
    static PIN: std::sync::LazyLock<Option<String>> = std::sync::LazyLock::new(|| {
        let exe = std::env::current_exe().ok()?;
        let dist = exe.parent()?.parent()?;
        dist.join("origin-engine.json").is_file().then_some(())?;
        package_version(&dist.join("engine"))
    });
    PIN.as_deref().unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// What `og run`, `og test`, `og build` and `og dev` print to
/// stderr when the project pins another engine version than the installed
/// package: the installed package runs; the pin is the
/// author's record of what the game was written against, and moving it is
/// an explicit edit (`og upgrade`). `None` when they agree, when the
/// installed one is compatible, or either is unknown.
pub fn pin_notice(project: &Project, package: &Path) -> Option<String> {
    let pinned = project.engine.as_deref()?;
    let installed = package_version(package)?;
    if pinned == installed {
        return None;
    }
    let why = compatible(pinned, &installed, package).err()?;
    Some(format!(
        "og-project.json pins engine \"{pinned}\" and og runs engine {installed}, not compatible ({why}): {installed} runs; `og upgrade --to {installed}` moves the game to it, applies the changelog's codemods and lists what to edit, or run the pinned version through the og launcher"
    ))
}

pub const NO_ENGINE: &str = "no engine package: run og through its launcher (curl -fsSL https://origin-engine-builds.s3.bhs.io.cloud.ovh.net/main/install.sh | sh), which runs the version og-project.json pins, set OG_ENGINE_PACKAGE to an engine (a dist's engine/, or packages/engine of an origin-engine checkout), or run inside a checkout";

/// Bun's switch (1.3.14, on Windows 1.4) for a process that ends with its
/// parent, however that ends, and takes what it started with it. Every bun
/// that may host a game has it, so none outlives og.
pub const NO_ORPHANS: &str = "BUN_FEATURE_FLAG_NO_ORPHANS";

/// JavaScriptCore's switch for how many threads mark in a collection. By
/// default they grow with the machine's cores; a game's heap is some ten
/// megabytes, and waking and awaiting many costs a frame more than they mark.
pub const GC_MARKERS: (&str, &str) = ("BUN_JSC_numberOfGCMarkers", "2");

/// `bun <script> <args>` with the script resolved in the engine package.
pub fn bun(package: &Path, script: &str) -> Command {
    let mut c = Command::new("bun");
    c.env(ENGINE_BUILD, og_core::build_identity::engine());
    c.env(NO_ORPHANS, "1");
    c.env(GC_MARKERS.0, GC_MARKERS.1);
    if let Ok(binary) = std::env::current_exe() {
        c.env("OG_BIN", binary);
    }
    c.arg(package.join(script));
    c
}

/// This og's exact source-derived identity, checked before any addon call.
pub const ENGINE_BUILD: &str = "OG_ENGINE_BUILD";

pub const NO_BUN: &str = "cannot start bun; install it: curl -fsSL https://bun.sh/install | bash";

/// A command owns its bundle until its last run completes. Another command
/// cannot replace it while it waits for the resident host.
pub struct NativeBundle(PathBuf);

impl std::ops::Deref for NativeBundle {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<std::ffi::OsStr> for NativeBundle {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.0.as_os_str()
    }
}

impl Drop for NativeBundle {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

pub fn bundle_native(project: &Project, package: &Path) -> Result<NativeBundle, String> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    #[cfg_attr(not(unix), expect(unused_mut))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    let dir = loop {
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("og-bundle-{}-{serial}", std::process::id()));
        match builder.create(&dir) {
            Ok(()) => break dir,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("{}: {error}", dir.display())),
        }
    };
    let bundle = NativeBundle(dir.join("game.native.js"));
    bundle_native_to(project, package, &bundle)?;
    Ok(bundle)
}

/// The import graph the bundler wrote beside the bundle at `out`
/// (`<out>.graph.json`, og-cook's `CodeGraph`).
pub fn graph_of(out: &Path) -> PathBuf {
    let mut name = out.as_os_str().to_owned();
    name.push(".graph.json");
    PathBuf::from(name)
}

/// Preloads checked project metadata and string-table index into a child Bun
/// bundler command so it does not spawn recursive `og inspect` subprocesses.
pub fn attach_preloaded(command: &mut Command, project: &Project) {
    if !project.manifest {
        return;
    }
    let Ok(checked) = source_project::Project::open(&project.root) else {
        return;
    };
    if let Ok(snap) = snapshot_of(&project.root, &checked) {
        let payload = serde_json::json!({ "root": project.root, "data": snap });
        command.env("OG_PRELOADED_PROJECT_JSON", payload.to_string());
    }
    if let Ok(index) = og_cook::cook::source_index::Index::open(&project.root, &checked) {
        let tables: Vec<_> = index
            .entries
            .values()
            .filter(|entry| entry.factory == "strings")
            .map(|entry| serde_json::json!({ "id": entry.id, "path": entry.file }))
            .collect();
        let payload = serde_json::json!({ "root": project.root, "data": tables });
        command.env("OG_PRELOADED_STRINGS_JSON", payload.to_string());
    }
}

/// Only a live watch session replaces its own bundle.
pub fn bundle_native_to(project: &Project, package: &Path, out: &Path) -> Result<(), String> {
    let cache = crate::bundle_cache::BundleCache::open(project, package, out);
    if cache.as_ref().is_some_and(|cache| cache.restore(out)) {
        return Ok(());
    }
    let mut command = bun(package, "src/node/build.ts");
    attach_preloaded(&mut command, project);
    command
        .arg("--entry")
        .arg(&project.entry)
        .arg("--out")
        .arg(out)
        .arg("--target")
        .arg("native")
        .stdout(std::process::Stdio::null());
    let cache = cache.filter(|cache| cache.configure(&mut command).is_ok());
    let status = command.status().map_err(|e| format!("{NO_BUN} ({e})"))?;
    if !status.success() {
        return Err(format!(
            "{} does not bundle (the error is above)",
            project.entry.display()
        ));
    }
    if let Some(cache) = &cache {
        cache.save(out);
    }
    Ok(())
}

/// The exit code of a child, as og's own.
pub fn exit_of(status: std::process::ExitStatus) -> std::process::ExitCode {
    if status.success() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(status.code().map_or(1, |c| c.clamp(1, 255) as u8))
    }
}
