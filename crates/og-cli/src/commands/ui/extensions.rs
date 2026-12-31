//! Directory extensions; discovery never evaluates an extension's code.
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub kind: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// Lowest engine release a downloadable pack needs (x.y.z).
    #[serde(rename = "minEngine", default, skip_serializing_if = "Option::is_none")]
    pub min_engine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<VfxTags>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<String>>,
    /// Font catalogue selection tags, not runtime membership. The checked
    /// content/fonts/<name>/index.ts declaration owns faces and dictionaries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scripts: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
}

/// A vfx pack's tags: its style and dimension, and the union of its
/// effects' categories and elements.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct VfxTags {
    pub style: String,
    pub dim: String,
    #[serde(default)]
    pub category: Vec<String>,
    #[serde(default)]
    pub element: Vec<String>,
}

/// A pack's previews (sheets, clips, cost files): stored with the pack,
/// never installed into a game.
const PREVIEW_DIR: &str = "preview";

/// A materials pack's review sheet: stored with the pack, never installed
/// into a game, so no game cooks the sheet's sample art or a second
/// project beside its own.
const SHEET_DIR: &str = "sheet";

/// Whether `file` (relative to the package) goes into a game on install.
fn installs(kind: &str, file: &Path) -> bool {
    match kind {
        "vfx" | "anim" => !file.starts_with(PREVIEW_DIR),
        "materials" => !file.starts_with(SHEET_DIR),
        _ => true,
    }
}

fn semver(v: &str) -> bool {
    v.split('.').count() == 3
        && v.split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}

fn lower_word(w: &str) -> bool {
    !w.trim().is_empty() && !w.chars().any(|c| c.is_uppercase())
}

#[derive(Debug, serde::Serialize)]
pub struct Extension {
    pub manifest: Manifest,
    pub directory: PathBuf,
    pub installed: bool,
}

impl Extension {
    pub fn family(&self) -> &str {
        match self.manifest.kind.as_str() {
            "font" => "fonts",
            kind => kind,
        }
    }
}

/// The release's complete catalogue, including packs not installed in a game.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct VfxPack {
    pub manifest: Manifest,
    pub bundled: bool,
    pub effects: Vec<serde_json::Value>,
}

/// Source-backed catalogue shared by listing and API reference generation.
pub fn vfx_catalogue(root: &Path) -> Result<Vec<VfxPack>, String> {
    let mut packs = Vec::new();
    for (directory, bundled) in [
        ("packages/engine/extensions", true),
        ("packages/vfx-packs", false),
    ] {
        // A checkout with no downloadable pack has no directory of them.
        let directory = root.join(directory);
        if !bundled && !directory.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(directory).map_err(|e| e.to_string())? {
            let dir = entry.map_err(|e| e.to_string())?.path();
            if !dir.join("extension.json").is_file() {
                continue;
            }
            let extension = read(&dir, false)?;
            if extension.manifest.kind != "vfx" {
                continue;
            }
            let metadata: serde_json::Value = serde_json::from_slice(
                &std::fs::read(dir.join("assets.json")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            packs.push(VfxPack {
                manifest: extension.manifest,
                bundled,
                effects: metadata["effects"].as_array().cloned().unwrap_or_default(),
            });
        }
    }
    packs.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    Ok(packs)
}

pub(super) fn files(root: &Path) -> Result<Vec<PathBuf>, String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let ty = entry.file_type().map_err(|e| e.to_string())?;
            if ty.is_symlink() {
                return Err(format!(
                    "{}: extension symlinks are not supported",
                    path.display()
                ));
            }
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if ty.is_dir() {
                walk(root, &path, out)?;
            } else if ty.is_file() {
                out.push(path.strip_prefix(root).unwrap().to_path_buf());
            } else {
                return Err(format!("{}: expected an ordinary file", path.display()));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

pub fn read(directory: &Path, installed: bool) -> Result<Extension, String> {
    if std::fs::symlink_metadata(directory)
        .map_err(|e| e.to_string())?
        .file_type()
        .is_symlink()
    {
        return Err(format!(
            "{}: extension symlinks are not supported",
            directory.display()
        ));
    }
    let path = directory.join("extension.json");
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let m = &manifest;
    if !matches!(m.kind.as_str(), "materials" | "vfx" | "anim" | "font")
        || !m.name.starts_with(|c: char| {
            c.is_ascii_lowercase() || (m.kind == "anim" && c.is_ascii_digit())
        })
        || !m
            .name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || !semver(&m.version)
        || m.description.trim().is_empty()
        || (!matches!(m.kind.as_str(), "vfx" | "anim") && m.min_engine.is_some())
        || (m.kind != "vfx" && (m.tags.is_some() || m.keywords.is_some()))
        || m.min_engine.as_deref().is_some_and(|v| !semver(v))
        || m.tags.as_ref().is_some_and(|t| {
            !matches!(t.style.as_str(), "stylised" | "realistic" | "pixel")
                || !matches!(t.dim.as_str(), "2d" | "3d")
                || !t.category.iter().chain(&t.element).all(|w| lower_word(w))
        })
        || m.keywords
            .as_ref()
            .is_some_and(|k| !k.iter().all(|w| lower_word(w)))
        || (m.kind == "font") != (m.scripts.is_some() || m.languages.is_some())
        || (m.kind == "font"
            && (m.languages.is_none() || m.scripts.as_ref().is_none_or(|v| v.is_empty())))
        || m.scripts.as_ref().is_some_and(|s| {
            !s.iter().all(|s| {
                s.len() == 4
                    && s.starts_with(|c: char| c.is_ascii_uppercase())
                    && s[1..].bytes().all(|c| c.is_ascii_lowercase())
            })
        })
    {
        return Err(format!("{}: invalid extension manifest", path.display()));
    }
    files(directory)?;
    Ok(Extension {
        manifest,
        directory: directory.into(),
        installed,
    })
}

pub fn discover(project: &Path) -> Result<Vec<Extension>, String> {
    let mut roots = Vec::new();
    if let Some(package) = crate::project::engine_package(Some(project)) {
        roots.push((package.join("extensions"), false));
        // A checkout keeps its downloadable packs beside the engine package, so their names
        // install there as they do from a release; a release ships them apart (`fetch_pack`).
        if let Some(packages) = package.parent() {
            roots.push((packages.join("vfx-packs"), false));
            roots.push((packages.join("anim-packs"), false));
        }
    }
    if let Some(fonts) = og_cook::cook::look::fonts_dir() {
        roots.push((fonts.to_path_buf(), false));
    }
    roots.push((project.join("assets/materials"), true));
    roots.push((project.join("assets/vfx"), true));
    roots.push((project.join("assets/anim"), true));
    roots.push((project.join("assets/fonts"), true));
    let mut extensions = Vec::new();
    for (root, installed) in roots {
        if !root.exists() {
            continue;
        }
        let mut dirs = std::fs::read_dir(&root)
            .map_err(|e| format!("{}: {e}", root.display()))?
            .map(|e| e.map(|e| e.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        dirs.sort();
        for dir in dirs {
            if !dir.join("extension.json").is_file() {
                continue;
            }
            let extension = read(&dir, installed)?;
            if dir.file_name().and_then(|n| n.to_str()) != Some(&extension.manifest.name) {
                return Err(format!(
                    "{}: directory must match manifest name",
                    dir.display()
                ));
            }
            extensions.push(extension);
        }
    }
    Ok(extensions)
}

/// The files of a vfx pack that `effects` need: each effect's declaration (named by its path
/// under `content/` without `.ts`, with or without the pack's `base/vfx/<pack>/` prefix), every
/// declaration of the pack those reference (emitters, textures, sounds, other effects), the files
/// they import, and the pack's top-level files. Never evaluates the pack's code: a reference is
/// the quoted `base/vfx/<pack>/...` or `assets/vfx/<pack>/...` path a declaration states.
pub(crate) fn vfx_selection(
    extension: &Extension,
    effects: &[String],
) -> Result<BTreeSet<PathBuf>, String> {
    let dir = &extension.directory;
    let pack = &extension.manifest.name;
    let declared = format!("base/vfx/{pack}/");
    let imported = format!("assets/vfx/{pack}/");
    let known: BTreeSet<String> = pack_assets(dir)?
        .effects
        .iter()
        .filter_map(|e| e["path"].as_str())
        .filter_map(|p| p.strip_prefix("content/")?.strip_suffix(".ts"))
        .map(str::to_owned)
        .collect();
    let mut selected = BTreeSet::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_type().map_err(|e| e.to_string())?.is_file() {
            selected.insert(PathBuf::from(entry.file_name()));
        }
    }
    let mut queue = Vec::new();
    for effect in effects {
        let name = effect.strip_prefix(&declared).unwrap_or(effect);
        if !known.contains(name) {
            return Err(format!(
                "{pack} has no effect `{name}`; it has {}",
                known.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        queue.push(PathBuf::from(format!("content/{name}.ts")));
    }
    while let Some(file) = queue.pop() {
        if !file.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("{pack}: {} leaves the pack", file.display()));
        }
        if !dir.join(&file).is_file() {
            return Err(format!(
                "{pack}: {} is missing from the pack",
                file.display()
            ));
        }
        if !selected.insert(file.clone()) || file.extension().is_none_or(|e| e != "ts") {
            continue;
        }
        let text = std::fs::read_to_string(dir.join(&file))
            .map_err(|e| format!("{pack}: {}: {e}", file.display()))?;
        for (prefix, declaration) in [(&declared, true), (&imported, false)] {
            for (at, _) in text.match_indices(prefix.as_str()) {
                let rest = &text[at + prefix.len()..];
                let Some(end) = rest.find(['"', '\'', '`']) else {
                    continue;
                };
                queue.push(PathBuf::from(if declaration {
                    format!("content/{}.ts", &rest[..end])
                } else {
                    rest[..end].to_owned()
                }));
            }
        }
    }
    Ok(selected)
}

/// A vfx pack's `assets.json`: every installed file with its provenance, and its effects.
#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct PackAssets {
    engine: serde_json::Value,
    files: Vec<serde_json::Value>,
    pub(crate) effects: Vec<serde_json::Value>,
}

pub(crate) fn pack_assets(directory: &Path) -> Result<PackAssets, String> {
    let path = directory.join("assets.json");
    serde_json::from_slice(&std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Installs `extension` into `project`; with `only`, those of its files (`vfx_selection`), its
/// `assets.json` listing no more than them.
pub(crate) fn install(
    extension: &Extension,
    project: &Path,
    only: Option<&BTreeSet<PathBuf>>,
) -> Result<PathBuf, String> {
    if !project.join("og-project.json").is_file() {
        return Err(format!("{}: no og-project.json", project.display()));
    }
    let family = extension.family();
    let target = project
        .join("assets")
        .join(family)
        .join(&extension.manifest.name);
    // Materials have checked declarations and external WGSL, not author data
    // under assets/. Keep metadata at the discovery path; install each source
    // root as a new directory, never overwrite any part of an existing pack.
    let mut destinations = vec![
        ("metadata", target.clone()),
        (
            "content",
            project
                .join("content")
                .join(family)
                .join(&extension.manifest.name),
        ),
    ];
    if family == "materials" {
        destinations.push((
            "sources",
            project
                .join("sources/materials")
                .join(&extension.manifest.name),
        ));
    }
    if let Some((_, path)) = destinations.iter().find(|(_, p)| p.exists()) {
        return Err(format!(
            "{} already exists; nothing written",
            path.display()
        ));
    }
    let all: Vec<PathBuf> = files(&extension.directory)?
        .into_iter()
        .filter(|f| installs(&extension.manifest.kind, f))
        .filter(|f| only.is_none_or(|only| only.contains(f)))
        .collect();
    // A pack whose listed files are not all there (a checkout without its pinned textures)
    // would install effects that cook to nothing.
    if extension.manifest.kind == "vfx" && extension.directory.join("assets.json").is_file() {
        for listed in &pack_assets(&extension.directory)?.files {
            let path = PathBuf::from(listed["path"].as_str().unwrap_or_default());
            if only.is_none_or(|only| only.contains(&path)) && !all.contains(&path) {
                return Err(format!(
                    "{}: {} is missing from the pack; nothing written",
                    extension.manifest.name,
                    path.display()
                ));
            }
        }
    }
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    // Stage next to the destination: a failed copy cannot leave an installed half-pack.
    let staging = target.with_file_name(format!(
        ".{}-{}",
        extension.manifest.name,
        std::process::id()
    ));
    std::fs::create_dir(&staging).map_err(|e| e.to_string())?;
    let mut installed = Vec::new();
    let result = (|| -> Result<PathBuf, String> {
        for (name, _) in &destinations {
            std::fs::create_dir(staging.join(name)).map_err(|e| e.to_string())?;
        }
        let font_content = PathBuf::from("content/fonts").join(&extension.manifest.name);
        let font_assets = PathBuf::from("assets/fonts").join(&extension.manifest.name);
        for file in all {
            let (part, local) = if extension.manifest.kind == "font" {
                if let Ok(local) = file.strip_prefix(&font_content) {
                    ("content", local)
                } else if let Ok(local) = file.strip_prefix(&font_assets) {
                    ("metadata", local)
                } else if file.starts_with("content") || file.starts_with("assets") {
                    return Err(format!(
                        "{}: font source outside content/fonts/<name> or assets/fonts/<name>",
                        file.display()
                    ));
                } else {
                    ("metadata", file.as_path())
                }
            } else if let Ok(local) = file.strip_prefix("content") {
                ("content", local)
            } else if family == "materials"
                && let Ok(local) = file.strip_prefix("sources")
            {
                ("sources", local)
            } else {
                ("metadata", file.as_path())
            };
            let dest = staging.join(part).join(local);
            std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::copy(extension.directory.join(file), dest).map_err(|e| e.to_string())?;
        }
        if let Some(only) = only {
            let mut assets = pack_assets(&extension.directory)?;
            let kept = |v: &serde_json::Value| {
                v["path"]
                    .as_str()
                    .is_some_and(|p| only.contains(Path::new(p)))
            };
            assets.files.retain(kept);
            assets.effects.retain(kept);
            let mut text = serde_json::to_string_pretty(&assets).map_err(|e| e.to_string())?;
            text.push('\n');
            std::fs::write(staging.join("metadata/assets.json"), text)
                .map_err(|e| e.to_string())?;
        }
        for (name, path) in &destinations {
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::rename(staging.join(name), path).map_err(|e| e.to_string())?;
            installed.push(path);
        }
        Ok(target)
    })();
    if result.is_err() {
        for path in installed {
            let _ = std::fs::remove_dir_all(path);
        }
    }
    let _ = std::fs::remove_dir_all(staging);
    result
}

/// Downloads pack `name` of this engine's release into a fresh temporary
/// directory, verified and unpacked (`src/node/pack.ts` in the engine
/// package: the signed SHA256SUMS, the archive's sha256, safe paths only);
/// returns that directory, which holds `<name>/`. Leaves nothing on failure.
pub(crate) fn fetch_pack(kind: &str, name: &str, project: &Path) -> Result<PathBuf, String> {
    let package = crate::project::engine_package(Some(project)).ok_or(crate::project::NO_ENGINE)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let download =
        std::env::temp_dir().join(format!("og-{kind}-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir(&download).map_err(|e| format!("{}: {e}", download.display()))?;
    // Downloadable packs remain part of the signed release, even for a development build.
    let release = env!("CARGO_PKG_VERSION");
    let out = crate::project::bun(&package, "src/node/pack.ts")
        .args(["fetch", kind, name, release])
        .arg(&download)
        .stdin(std::process::Stdio::null())
        .output();
    let failed = match out {
        Ok(out) if out.status.success() => {
            eprint!("{}", String::from_utf8_lossy(&out.stderr));
            return Ok(download);
        }
        Ok(out) => String::from_utf8_lossy(&out.stderr).trim().to_string(),
        Err(_) => crate::project::NO_BUN.to_string(),
    };
    let _ = std::fs::remove_dir_all(&download);
    Err(format!(
        "`{name}` is no bundled or installed {kind} pack, and downloading it from engine {release}'s release failed: {failed}; nothing written"
    ))
}
