//! `og api gen [--index]` and `og api check`: the IDL's generated files
//! (crates/og-api/src/lib.rs), the single-file API index shipped in the
//! knowledge package (`packages/knowledge/api.tsv`), and the look presets
//! flattened by og-cook for its art brief (`packages/knowledge/presets/`).

use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiGenReq {
    /// Regenerate only the single-file API index (`packages/knowledge/api.tsv`) and VFX catalogue.
    #[serde(default)]
    pub index: bool,
    /// Optional engine repository root directory.
    #[serde(default)]
    pub root: Option<String>,
}

pub struct ApiGenAction;

impl Action for ApiGenAction {
    type Req = ApiGenReq;
    type Resp = Value;

    const NAME: &'static str = "api.gen";
    const CLI_PATH: &'static str = "api gen";
    const SUMMARY: &'static str =
        "Regenerate IDL, author schemas, API index and launcher project inputs";
    const SCOPE: Scope = Scope::EngineRepo;
    const BLOCKING: bool = true;

    fn run(&self, ctx: &ProjectCtx, req: ApiGenReq) -> Result<ActionOutput<Value>, OgCliError> {
        let root = resolve_repo_root(ctx, req.root.as_deref())?;
        let code = api_gen(&root, req.index);
        let ok = code == ExitCode::SUCCESS;
        Ok(ActionOutput::new(json!({ "ok": ok }))
            .with_human("")
            .with_terminal_emitted(ctx.json)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiCheckReq {
    /// Optional engine repository root directory.
    #[serde(default)]
    pub root: Option<String>,
    /// Skip checking worked examples.
    #[serde(default)]
    pub no_examples: bool,
}

pub struct ApiCheckAction;

impl Action for ApiCheckAction {
    type Req = ApiCheckReq;
    type Resp = Value;

    const NAME: &'static str = "api.check";
    const CLI_PATH: &'static str = "api check";
    const SUMMARY: &'static str =
        "Validate IDL, author schemas, UI declarations and worked examples";
    const SCOPE: Scope = Scope::EngineRepo;
    const BLOCKING: bool = true;

    fn run(&self, ctx: &ProjectCtx, req: ApiCheckReq) -> Result<ActionOutput<Value>, OgCliError> {
        let root = resolve_repo_root(ctx, req.root.as_deref())?;
        let code = api_check(&root, !req.no_examples);
        let ok = code == ExitCode::SUCCESS;
        Ok(ActionOutput::new(json!({ "ok": ok }))
            .with_human("")
            .with_terminal_emitted(ctx.json)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

fn resolve_repo_root(ctx: &ProjectCtx, root: Option<&str>) -> Result<PathBuf, OgCliError> {
    if let Some(dir) = root {
        return Ok(ctx.resolve_caller_path(dir));
    }
    crate::find_root(&ctx.caller_cwd).ok_or_else(|| {
        OgCliError::new(
            "CLI_INVALID_ARGS",
            format!(
                "no {} above {}; run inside the engine repository or pass --root <dir>.",
                og_idl::IDL_PATH,
                ctx.caller_cwd.display()
            ),
        )
    })
}

/// Writes every generated file, or with `index_only` only `packages/knowledge/api.tsv`
/// and `packages/knowledge/vfx/catalogue.json`.
fn api_gen(root: &Path, index_only: bool) -> ExitCode {
    // The flattened look presets the art brief reads.
    if !index_only {
        let presets = match presets(root) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("og api gen: {e}");
                return ExitCode::FAILURE;
            }
        };
        for (path, text) in &presets.files {
            if std::fs::read_to_string(root.join(path)).ok().as_deref() != Some(text.as_str()) {
                if let Err(e) = std::fs::create_dir_all(root.join(PRESETS_DIR))
                    .and_then(|()| std::fs::write(root.join(path), text))
                {
                    eprintln!("og api gen: cannot write {path}: {e}");
                    return ExitCode::FAILURE;
                }
                println!("wrote {path}");
            }
        }
        for path in &presets.stale {
            let stale = root.join(path);
            let removed = if stale.is_dir() {
                std::fs::remove_dir_all(&stale)
            } else {
                std::fs::remove_file(&stale)
            };
            if let Err(e) = removed {
                eprintln!("og api gen: cannot remove the stale preset {path}: {e}");
                return ExitCode::FAILURE;
            }
            println!("removed {path}");
        }
    }
    let api = match og_idl::read(&root.join(og_idl::IDL_PATH)) {
        Ok(api) => api,
        Err(e) => {
            eprint!("og api gen: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut files = if index_only {
        Vec::new()
    } else {
        og_idl::generate_core(&api)
    };
    let mut entries = og_idl::api_entries(&api);
    match extend_reference_entries(root, &mut entries) {
        Ok(vfx_catalogue_file) => {
            files.push(og_idl::build_api_index(&entries));
            files.push(vfx_catalogue_file);
        }
        Err(e) => {
            eprintln!("og api gen: {e}");
            return ExitCode::FAILURE;
        }
    }
    if !index_only {
        files.push(crate::action::schema::launcher_project_inputs());
        match author_declarations() {
            Ok(file) => files.push(file),
            Err(e) => {
                eprintln!("og api gen: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let write = |files: &[og_idl::Generated]| -> Result<Vec<String>, ExitCode> {
        og_idl::write(root, files)
            .map(|w| w.into_iter().map(str::to_string).collect())
            .map_err(|e| {
                eprintln!("og api gen: cannot write under {}: {e}", root.display());
                ExitCode::FAILURE
            })
    };
    // The IDL's files first: the UI declarations are emitted by type-checking
    // src/ui against them (types/index.d.ts, src/generated/calls.ts), so a
    // stale copy of either never blocks its own regeneration.
    let mut written = match write(&files) {
        Ok(w) => w,
        Err(code) => return code,
    };
    if !index_only {
        let ui = match ui_declarations(root) {
            Ok(ui) => ui,
            Err(e) => {
                eprintln!("og api gen: {e}");
                return ExitCode::FAILURE;
            }
        };
        match write(&ui) {
            Ok(w) => written.extend(w),
            Err(code) => return code,
        }
        files.extend(ui);
    }
    for path in &written {
        println!("wrote {path}");
    }
    // Unchanged files keep their modification time, so cargo rebuilds only
    // the crates whose generated Rust changed.
    println!(
        "{} of {} generated files unchanged",
        files.len() - written.len(),
        files.len()
    );
    // Clean up any legacy generated wiki directory on disk.
    let old_wiki = root.join("packages/knowledge/wiki");
    if old_wiki.exists() {
        let _ = std::fs::remove_dir_all(&old_wiki);
    }
    // The ignored TS build output must exist before the package is checked,
    // including when this command runs in a fresh checkout with a cached og.
    if let Err(e) = og_build_id::write_ts_module(root) {
        eprintln!("og api gen: build identity: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// `@origingame/engine/ui`'s declarations (`og_idl::ui_declarations`), emitted
/// with the tsrs `og check` uses.
fn ui_declarations(root: &Path) -> Result<Vec<og_idl::Generated>, String> {
    let tsrs = crate::commands::check::locate_tsrs(Some(&root.join("packages/engine")))?
        .ok_or_else(|| crate::commands::check::NO_TSRS.to_string())?;
    og_idl::ui_declarations(root, &tsrs.path)
}

/// Where `og api gen` writes the flattened look presets: the knowledge
/// package's `presets/` (og-cook's `look::preset_documents`).
const PRESETS_DIR: &str = "packages/knowledge/presets";

/// The preset files `og api gen` writes, as (path, text), and the files
/// under [`PRESETS_DIR`] it no longer writes.
struct Presets {
    files: Vec<(String, String)>,
    stale: Vec<String>,
}

fn presets(root: &Path) -> Result<Presets, String> {
    let files: Vec<(String, String)> = og_cook::cook::look::preset_documents()?
        .into_iter()
        .map(|(name, text)| (format!("{PRESETS_DIR}/{name}"), text))
        .collect();
    let mut stale: Vec<String> = std::fs::read_dir(root.join(PRESETS_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| format!("{PRESETS_DIR}/{}", e.file_name().to_string_lossy()))
        .filter(|p| !files.iter().any(|(f, _)| f == p))
        .collect();
    stale.sort();
    Ok(Presets { files, stale })
}

/// Enriches IDL entries with worked examples and appends schema/source-backed
/// file, UI component, behavior, VFX, catalogue, and genre entries directly in
/// memory (plus returns the generated `packages/knowledge/vfx/catalogue.json`).
fn extend_reference_entries(
    root: &Path,
    entries: &mut Vec<og_idl::search::Entry>,
) -> Result<og_idl::Generated, String> {
    use og_idl::search::{Entry, first_sentence};
    let examples = examples(root)?;
    for entry in entries.iter_mut() {
        if entry.kind != "fn" {
            continue;
        }
        let fn_name = entry.name.rsplit('.').next().unwrap_or(&entry.name);
        let call = format!("{}.{fn_name}(", entry.module);
        let shown: String = examples
            .iter()
            .filter(|e| e.source.contains(&call))
            .map(|e| e.text.as_str())
            .collect();
        if !shown.is_empty() {
            entry.body = format!("{}\n\n{}", entry.body.trim_end(), shown.trim_end());
        }
    }
    let components = crate::ui_components::entries(root)?;
    let file_kinds = og_cook::cook::file_types::entries()?;
    let behaviors = crate::ui_components::behaviors(root)?;
    let runtime_ui = crate::ui_components::runtime(root)?;
    let playtest = crate::ui_components::playtest(root)?;
    let mut extra = crate::api_lookup::catalogue::entries(root, entries)?;
    // Each is found by what it makes, too: a wall's stones are not what the
    // page of its file kind is about.
    extra.extend(examples.iter().map(|e| {
        let (known, about): (Vec<&str>, Vec<&str>) = (e.source.lines())
            .skip_while(|l| !l.starts_with("//"))
            .map_while(|l| l.strip_prefix("//"))
            .map(str::trim)
            .partition(|l| l.starts_with(og_idl::search::ALSO_KNOWN_AS));
        let page = format!(
            "{}\n\n{}\n\nWritten with `file:{}`.\n\n{}",
            about.join(" "),
            known.join("\n"),
            e.factory,
            e.text
        );
        crate::api_lookup::catalogue::entry("example", &format!("example:{}", e.name), &page)
    }));
    extra.push(Entry {
        name: "ogMaterial".into(), kind: "member".into(), module: "reference".into(),
        summary: "Set skin, hair, iris, thin-hair and car paint shading, a detail normal map and windows lit at night in a glTF material's extras.ogMaterial.".into(),
        body: r#"### glTF `materials[].extras.ogMaterial`

Set `subsurface` and `hair` from 0 (off) to 1. `subsurfaceRadius` is three nonnegative scattering distances in metres, in linear RGB order. `irisRadius` is 0 (off) to 0.5 in UV space, centred at (0.5, 0.5); `irisDepth` is 0 to 2 iris radii. `minWidth` is 0 (off) to 16 pixels, for a mesh of tubes whose uv x is their radius in metres (StandardMaterialDesc.minWidth). `paintDetail` is 0 (off) to 1: how far the material is kept as drawn under a style's paint and its dots in the shade (StandardMaterialDesc.paintDetail). `carPaint` is 0 (off) to 1: how wavy the lacquer of a car is (StandardMaterialDesc.carPaint), with the coat itself in `KHR_materials_clearcoat`. `leafDepth` true reads the optical thickness of a leaf (`KHR_materials_diffuse_transmission`) from the red of `metallicRoughnessTexture`: 0 lets through the whole factor, 1 a twentieth of it. `thickness` is a nonnegative distance in metres; it overrides `KHR_materials_volume.thicknessFactor` and exports as that field. `detailNormalTexture` is `{ index, scale, repeat }`: a glTF texture with the fine grain of the surface, laid over `normalTexture` and repeated that often over one repeat of it (StandardMaterialDesc.detailNormalMap). `windowRooms` is for the glass of a building's windows (`alphaMode` BLEND, `baseColorFactor` alpha below 1): how many rooms its panes are before, which og.WindowLight lights at night; at most 24 are told apart. A pane is about a metre wide and its uv says which it is: u is twice its room's number, from 0, plus 0 to 1 across it, v twice a number of its own plus 0 to 1 up it. Values clamp to these ranges.

```json
{"extras":{"ogMaterial":{"subsurface":0.6,"subsurfaceRadius":[0.004,0.002,0.001]}}}
```

Re-cook existing GLB and glTF sources with `og cook` when upgrading. Sources without these extras need no edits."#.into(),
    });
    for (name, summary, id, fields) in [
        (
            "crowdAtlas",
            "Inspect a CrowdAnimation member's eligibility for distant cards.",
            "walker",
            "tick, resolved settings (views, frames, size in pixels, elevation in degrees) or meshReason. Eligibility does not imply visibility or distance selection. `og probe memory` reports shared gpu.crowdAtlases and gpu.crowdWorkspace in bytes.",
        ),
        (
            "rootMotion",
            "Compare requested skeleton travel with the controller sweep.",
            "player",
            "tick, requested (model delta or null), controller (entity bits or null), physicsTick and controllerTravel (world metres, zero during hit stop, null without a step). Inspect the controller separately when it lives on another entity.",
        ),
        (
            "footContact",
            "Inspect a FootLock entity's heel and ball before IK, after solving and at presentation.",
            "leftFoot",
            "tick, skeleton (entity bits), support, space, preIk, pivot and anchor in support or world space. solvedModel is in model space. drawnWorld uses the last submitted pose at drawnTick. Each pair contains heel and ball XYZ in metres. Missing samples are null; these landmarks are not mesh minima.",
        ),
        (
            "drawnPose",
            "Identify the last submitted skeletal pose, not visibility.",
            "player",
            "source (anim or motion), tick, simulationTick and interpolation alpha (null for an unblended pose).",
        ),
        (
            "skinIssue",
            "Explain a rejected skin binding.",
            "player",
            "model, skin index, paletteJoints and reason. Absent when no binding issue was reported.",
        ),
        (
            "busMeters",
            "Inspect the audio link's bus levels.",
            "",
            "link.busMeters lists bus, name, peak and rms (linear), peakDb and rmsDb (dB), and clipping. The link can be null.",
        ),
    ] {
        let method = "dump";
        let (params, path) = if id.is_empty() {
            (
                serde_json::json!({"what":"audio"}),
                "link.busMeters".to_string(),
            )
        } else {
            (
                serde_json::json!({"what":"entity","id":id}),
                format!("render.{name}"),
            )
        };
        let metadata =
            serde_json::json!({"method":method,"params":params,"path":path,"readOnly":true});
        extra.push(Entry {
            name: name.into(), kind: "diagnostic".into(), module: "reference".into(), summary: summary.into(),
            body: format!("### `{name}`\n\n{summary}\n\n`og probe {method} '{params}'` → `{path}`. {fields} Read-only; never drive simulation from presentation.\n\n```json\n{metadata}\n```"),
        });
    }
    for (name, page) in crate::commands::check::codes::entries() {
        extra.push(crate::api_lookup::catalogue::entry(
            "diagnostic",
            &name,
            page,
        ));
    }
    extra.push(Entry {
        name: "bearingTo".into(), kind: "member".into(), module: "reference".into(),
        summary: "Compass heading between ground points in radians.".into(),
        body: "### `bearingTo(fromX, fromZ, toX, toZ)`\n\nImport alongside `Compass` from `@origingame/engine/ui/controls`. Clockwise from −Z: north is 0, east is π/2.".into(),
    });
    extra.extend(crate::api_lookup::genres::entries(
        root,
        entries,
        &file_kinds,
        &components,
        &behaviors,
        &runtime_ui,
    )?);
    for (kind, items) in [
        ("file", file_kinds),
        ("component", components),
        ("behavior", behaviors),
        ("ui", runtime_ui),
        ("fn", playtest),
    ] {
        for (name, mut body) in items {
            if name == "Switch" {
                body.insert_str(0, if kind == "ui" {
                    "Conditional UI branch. For the input toggle use `og api show Switch --kind control`.\n\n"
                } else {
                    "Input toggle. For conditional rendering use `og api show Switch --kind ui`.\n\n"
                });
            }
            if kind == "file" {
                let shown: String = examples
                    .iter()
                    .filter(|e| e.factory == name)
                    .map(|e| e.text.as_str())
                    .collect();
                // Before the declaration; a scene, prefab or table prints its schema.
                let at = ["Checked `file[", "```json"]
                    .iter()
                    .find_map(|t| body.find(t));
                if let Some(at) = at {
                    body.insert_str(at, &shown);
                }
            }
            let query = if kind == "file" {
                format!("file:{name}")
            } else {
                name
            };
            // A component of the controls kit is a control: one entry, one kind.
            let kind = if kind == "component" && body.contains("(kit `controls`") {
                "control"
            } else {
                kind
            };
            let trimmed = body.trim();
            let summary =
                first_sentence(trimmed.lines().find(|l| !l.trim().is_empty()).unwrap_or(""));
            extra.push(Entry {
                name: query.clone(),
                kind: kind.to_string(),
                module: "reference".to_string(),
                summary,
                body: format!("### `{query}`\n\n{trimmed}"),
            });
        }
    }
    let packs = super::ui::extensions::vfx_catalogue(root)?;
    let vfx_catalogue = og_idl::Generated {
        path: "packages/knowledge/vfx/catalogue.json".into(),
        contents: serde_json::to_string_pretty(&packs).map_err(|e| e.to_string())? + "\n",
    };
    for pack in &packs {
        let name = &pack.manifest.name;
        let pack_summary = format!(
            "{} {} pack. Install via `og apply` (`installPack` kind `vfx`, pack `{name}`); list effects with `og api list --kind vfx`.",
            pack.manifest.description,
            if pack.bundled {
                "Bundled"
            } else {
                "Downloadable"
            }
        );
        let pack_json = serde_json::to_string_pretty(pack).map_err(|e| e.to_string())?;
        extra.push(Entry {
            name: format!("vfx:{name}"),
            kind: "vfx".to_string(),
            module: "reference".to_string(),
            summary: first_sentence(&pack_summary),
            body: format!("### `vfx:{name}`\n\n{pack_summary}\n\n```json\n{pack_json}\n```"),
        });
        for effect in &pack.effects {
            let path = effect["path"]
                .as_str()
                .ok_or("effect catalogue entry has no path")?
                .trim_start_matches("content/")
                .trim_end_matches(".ts");
            let title = effect["title"].as_str().unwrap_or(path);
            let category = effect["category"].as_str().unwrap_or("effect");
            let keywords = effect["keywords"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let eff_name = format!("base/vfx/{name}/{path}");
            let eff_desc = format!(
                "{title}: {category} effect in the {name} pack ({keywords}). Install it with what it references via `og apply` (`installPack` kind `vfx`, pack `{name}`, effects [`{path}`]; without effects, the whole pack), then preview with `og preview vfx {eff_name} --no-cost`."
            );
            extra.push(Entry {
                name: eff_name.clone(),
                kind: "vfx".to_string(),
                module: "reference".to_string(),
                summary: first_sentence(&eff_desc),
                body: format!("### `{eff_name}`\n\n{eff_desc}"),
            });
        }
    }
    extra.extend(animation_entries(root)?);
    entries.extend(extra);
    Ok(vfx_catalogue)
}

/// Index the small catalogue even when no library GLBs are installed.
fn animation_entries(root: &Path) -> Result<Vec<og_idl::search::Entry>, String> {
    use std::collections::BTreeMap;
    #[derive(Deserialize)]
    struct Catalogue {
        libraries: BTreeMap<String, Library>,
    }
    #[derive(Deserialize)]
    struct Library {
        variants: BTreeMap<String, String>,
        categories: BTreeMap<String, Vec<String>>,
    }
    let mut entries = Vec::new();
    for dir in std::fs::read_dir(root.join("packages/anim-packs")).map_err(|e| e.to_string())? {
        let dir = dir.map_err(|e| e.to_string())?.path();
        if !dir.join("extension.json").is_file() {
            continue;
        }
        let pack = super::ui::extensions::read(&dir, false)?.manifest.name;
        let path = dir.join("assets.json");
        let catalogue: Catalogue =
            serde_json::from_slice(&std::fs::read(&path).map_err(|e| e.to_string())?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        for (library, data) in catalogue.libraries {
            for variant in data.variants.keys() {
                let source = if data.variants.len() == 1 {
                    format!("base/anim/{pack}/{library}")
                } else {
                    format!("base/anim/{pack}/{library}-{variant}")
                };
                for (category, clips) in &data.categories {
                    for clip in clips {
                        let name = format!("{source}#{clip}");
                        let summary = format!(
                            "{clip}: {category}, {variant} humanoid character animation ({pack})."
                        );
                        entries.push(og_idl::search::Entry {
                            body: format!(
                                "### `{name}`\n\n{summary}\n\n\
                                 Install with `og apply` (`installPack` kind `anim`, pack `{pack}`). \
                                 With `target` from `og.load.animation` on the character, use:\n\n\
                                 ```ts\n\
                                 const r = og.anim.libraryClip(w, {{ id: {name:?}, target: target.skeleton }});\n\
                                 if (r.ok) w.insert(e, og.AnimationPlayer, {{ clip: r.value.clip }});\n\
                                 ```\n\n\
                                 The full ID selects this variant even when names match. \
                                 For root travel set Skeleton.rootMotion to `planar` and rootJoint to the hips joint index. \
                                 For game-driven travel choose in-place and `off`. \
                                 To bake the whole library instead, add `ref('{source}')` to `animation.libraries` (first duplicate wins)."
                            ),
                            name,
                            kind: "animation".into(),
                            module: "reference".into(),
                            summary,
                        });
                    }
                }
            }
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

/// The worked examples' project: its content files and the game that draws the valley.
const EXAMPLES_DIR: &str = "crates/og-api/examples";

/// One worked example: its place in the project, the factory its file
/// declares, its source, and the section `og api show` prints for it.
struct Example {
    name: String,
    factory: String,
    source: String,
    text: String,
}

/// Every content file of [`EXAMPLES_DIR`], cooked: a persistent copy of the
/// project under `target/og-api-examples` is synced incrementally and cooked,
/// keeping `cooked/` across runs so unchanged examples are instant.
fn examples(root: &Path) -> Result<Vec<Example>, String> {
    fn sync(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        let mut expected = std::collections::HashSet::new();
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let name = e.file_name();
            if matches!(name.to_str(), Some("cooked" | ".og" | "og-out")) {
                continue;
            }
            expected.insert(name.clone());
            let dst = to.join(&name);
            if e.file_type()?.is_dir() {
                sync(&e.path(), &dst)?;
            } else if e.file_type()?.is_file() {
                let bytes = std::fs::read(e.path())?;
                if std::fs::read(&dst).ok().as_deref() != Some(bytes.as_slice()) {
                    std::fs::write(&dst, bytes)?;
                }
            }
        }
        for e in std::fs::read_dir(to)? {
            let e = e?;
            let name = e.file_name();
            if matches!(name.to_str(), Some("cooked" | ".og" | "og-out"))
                || expected.contains(&name)
            {
                continue;
            }
            let path = e.path();
            if e.file_type()?.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
    let scratch = root.join("target/og-api-examples");
    sync(&root.join(EXAMPLES_DIR), &scratch).map_err(|e| format!("{EXAMPLES_DIR}: {e}"))?;
    cooked_examples(&scratch)
}

fn cooked_examples(dir: &Path) -> Result<Vec<Example>, String> {
    let fail = |e: String| format!("{EXAMPLES_DIR}: {e}");
    let project =
        og_cook::cook::source_project::Project::open(dir).map_err(|e| fail(e.to_string()))?;
    let index =
        og_cook::cook::source_index::Index::open(dir, &project).map_err(|e| fail(e.to_string()))?;
    let report = crate::cook::cook_roots(
        dir,
        index.entries.keys().cloned().collect(),
        Default::default(),
    )
    .map_err(fail)?;
    let mut sources = std::collections::BTreeMap::new();
    for entry in index.entries.values() {
        let source = std::fs::read_to_string(dir.join(&entry.file))
            .map_err(|e| fail(format!("{}: {e}", entry.file)))?;
        sources.insert(entry.id.clone(), source);
    }
    let mut out = Vec::new();
    for entry in index.entries.values() {
        let source = sources[&entry.id].clone();
        let sub = format!("{}#", entry.id);
        let outputs: usize = report
            .assets
            .iter()
            .filter(|a| a.source == entry.id || a.source.starts_with(&sub))
            .map(|a| a.outputs.len())
            .sum();
        // Source-only content (a material library) makes no blob
        // of its own: it is checked by the cooks of the examples that read it.
        let cooked = if outputs > 0 {
            format!(
                "{outputs} cooked output{}",
                if outputs == 1 { "" } else { "s" }
            )
        } else {
            let readers: Vec<String> = sources
                .iter()
                .filter(|(_, s)| s.contains(&format!("ref(\"{}\")", entry.id)))
                .map(|(id, _)| format!("`{id}`"))
                .collect();
            if readers.is_empty() {
                return Err(fail(format!(
                    "{} cooked no output and no example reads it",
                    entry.file
                )));
            }
            format!("read by the cook of {}", readers.join(", "))
        };
        out.push(Example {
            name: entry.id.strip_prefix("base/").unwrap_or(&entry.id).into(),
            factory: entry.factory.clone(),
            text: format!(
                "#### Example: `{}`\n\nA worked example `og api gen` cooks: `{}` ({}, {cooked}).\n\n```ts\n{}\n```\n\n",
                entry.file,
                entry.id,
                entry.kind,
                source.trim_end()
            ),
            source,
        });
    }
    let source =
        std::fs::read_to_string(dir.join("src/main.ts")).map_err(|e| fail(e.to_string()))?;
    out.push(Example {
        name: "src/main".into(),
        factory: "terrain".into(),
        text: format!(
            "#### Example: `src/main.ts`\n\n```ts\n{}\n```\n\n",
            source.trim_end()
        ),
        source,
    });
    Ok(out)
}

fn author_declarations() -> Result<og_idl::Generated, String> {
    Ok(og_idl::Generated {
        path: "packages/engine/types/author-inputs.d.ts".into(),
        contents: og_cook::cook::source_schemas::declarations()?,
    })
}

fn api_check(root: &Path, include_examples: bool) -> ExitCode {
    // Validate the actual API inputs and their consumers, not whether a
    // developer happens to have retained the last generated build outputs.
    let validate = || -> Result<(), String> {
        og_idl::read(&root.join(og_idl::IDL_PATH)).map_err(|e| e.to_string())?;
        ui_declarations(root)?;
        author_declarations()?;
        crate::ui_components::entries(root)?;
        crate::ui_components::behaviors(root)?;
        crate::ui_components::runtime(root)?;
        crate::ui_components::playtest(root)?;
        if include_examples {
            examples(root)?;
        }
        Ok(())
    };
    match validate() {
        Err(e) => {
            eprintln!("og api check: {e}");
            ExitCode::FAILURE
        }
        Ok(()) => {
            println!("og api check: IDL, author declarations and UI component docs validated.");
            ExitCode::SUCCESS
        }
    }
}
