//! `og apply`'s `importAsset`: any asset file becomes a checked content declaration. The
//! extension says what a file is, or `kind` where an image may be several things.

use super::apply::declaration;
use crate::action::ProjectCtx;
use crate::commands::authoring::paths;
use crate::output_error::OgCliError;
use og_author::source_transaction::{self as transaction, Plan};
use og_cook::cook::source_project::Project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// Import asset files, whatever they are: each is declared in `content/` and cooked, and the
/// answer's `assets` gives its ID and what it measures. Everything but `paths` may be left out.
///
/// What a file becomes: `.glb .gltf .vox` a model; `.wav .ogg .mp3 .flac .opus` a sound;
/// `.mp4 .webm .mov` a video; `.gif` a flipbook; `.ttf .otf` a font; `.png .jpg .jpeg .webp .svg
/// .ktx2` a texture; `.hdr` a `file.environment` (sky and light). An `.exr` needs `kind`.
///
/// A file outside the module is copied to `assets/`; one already under its `assets/` stays where
/// it is. For example `{op: "importAsset", paths: ["downloads/asset.glb"], to: "base/props",
/// name: "well", credit: {licence: "CC-BY-4.0", source: "https://example.com/well"}}` makes
/// `base/props/well`.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportAsset {
    /// The files, from the caller's directory. The other fields hold for each of them; give files
    /// that differ an operation each.
    pub paths: Vec<String>,
    /// Where the IDs go: `module/directory`, or a directory of `base`. Left out, `base/imports`,
    /// and for a file already under `assets/` the directories it lies in there.
    #[serde(default)]
    pub to: Option<String>,
    /// The last part of the ID, for one file. Left out, the file's name. What an ID cannot hold,
    /// such as a space, becomes `-`.
    #[serde(default)]
    pub name: Option<String>,
    /// What an image file is, when it is not what its extension says.
    #[serde(default)]
    pub kind: Option<ImageKind>,
    /// What a texture's texels hold: `color` (the default), `cutout`, `normal`, `linear`, `single`
    /// or `pixel`. For a GIF `color`, `linear` or `pixel`.
    #[serde(default)]
    pub role: Option<String>,
    /// A heightmap's heights in metres where the image is 0 and 1. Left out, [0, 100] for a PNG;
    /// an EXR's values are metres.
    #[serde(default)]
    pub height: Option<[f32; 2]>,
    /// A heightmap's extent along x and z in metres. Left out, a metre per sample.
    #[serde(default)]
    pub size: Option<[f32; 2]>,
    /// Whose work it is and what it may be used under. Written beside the file as
    /// `NOTICE-<file>.txt`, which `og build` puts into the game's `licences/`.
    #[serde(default)]
    pub credit: Option<Credit>,
    /// Replace the declaration, the copy and the notice when they exist.
    #[serde(default)]
    pub force: bool,
}

/// What an image file is imported as.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ImageKind {
    /// A `file.import` texture: `.png .jpg .jpeg .webp .svg .ktx2`.
    Texture,
    /// An equirectangular sky, a `file.environment`: `.hdr .exr .png .jpg .jpeg .webp`.
    Environment,
    /// Ground heights in the first channel, a `file.terrain`: `.png .exr`.
    Heightmap,
}

/// Whose work an asset is. Give at least one field.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Credit {
    /// The credit line its author asks for.
    #[serde(default)]
    pub text: Option<String>,
    /// Its licence: an SPDX identifier (`CC-BY-4.0`) or the licence's name.
    #[serde(default)]
    pub licence: Option<String>,
    /// Where it was taken from: a URL, or the author and title. With `licence` too, a model,
    /// texture, sound or font also carries both as its `provenance`.
    #[serde(default)]
    pub source: Option<String>,
}

impl Credit {
    /// The notice of `file`.
    fn notice(&self, file: &str) -> String {
        let mut out = format!("{file}\n");
        for (label, value) in [
            ("", &self.text),
            ("Licence: ", &self.licence),
            ("Source: ", &self.source),
        ] {
            if let Some(value) = value {
                out += &format!("{label}{}\n", value.trim());
            }
        }
        out
    }
}

const TEXTURES: &[&str] = &["png", "jpg", "jpeg", "webp", "svg", "ktx2"];
const ENVIRONMENTS: &[&str] = &["hdr", "exr", "png", "jpg", "jpeg", "webp"];
const HEIGHTMAPS: &[&str] = &["png", "exr"];

/// The kind of asset `file` becomes.
fn kind_of(file: &str, extension: &str, asked: Option<ImageKind>) -> Result<&'static str, String> {
    if let Some(asked) = asked {
        let (kind, name, reads) = match asked {
            ImageKind::Texture => ("texture", "texture", TEXTURES),
            ImageKind::Environment => ("environment", "environment", ENVIRONMENTS),
            ImageKind::Heightmap => ("terrain", "heightmap", HEIGHTMAPS),
        };
        return if reads.contains(&extension) {
            Ok(kind)
        } else {
            Err(format!("{file}: kind {name} reads .{}", reads.join(", .")))
        };
    }
    Ok(match extension {
        "hdr" => "environment",
        "exr" => {
            return Err(format!(
                "{file}: an .exr may hold a sky or the heights of a ground; say which with `kind`: \"environment\" or \"heightmap\""
            ));
        }
        "gif" => "flipbook",
        "glb" | "gltf" | "vox" => "model",
        "wav" | "ogg" | "mp3" | "flac" | "opus" => "sound",
        "mp4" | "webm" | "mov" => "video",
        "ttf" | "otf" => "font",
        e if TEXTURES.contains(&e) => "texture",
        _ => {
            return Err(format!(
                "{file}: .{extension} is not an asset the cook reads; convert it to an image (.png .jpg .jpeg .webp .svg .ktx2 .gif .hdr .exr), model (.glb .gltf .vox), sound (.wav .ogg .mp3 .flac .opus), video (.mp4 .webm .mov) or font (.ttf .otf)"
            ));
        }
    })
}

/// `name` as a part of a content ID: as it is when it can be one, with `-` for each run of
/// spaces and signs an ID cannot hold.
fn id_part(name: &str) -> String {
    let bad = |c: char| c.is_whitespace() || c.is_control() || "#*:\\/".contains(c);
    let part = (name.split(bad).filter(|s| !s.is_empty()))
        .collect::<Vec<_>>()
        .join("-");
    let part = part.trim_start_matches('.').trim_end_matches('.');
    // `rock.d.ts` would be TypeScript's own declaration file.
    match part.strip_suffix(".d") {
        Some(stem) => format!("{stem}-d"),
        None => part.into(),
    }
}

/// The module whose `assets/` holds `file`, and its path in there.
fn owned(root: &Path, project: &Project, file: &Path) -> Option<(String, String)> {
    let file = file.canonicalize().ok()?;
    project.modules.iter().find_map(|(id, module)| {
        let assets = root.join(&module.root).join("assets").canonicalize().ok()?;
        let within = file.strip_prefix(assets).ok()?.to_str()?;
        Some((id.clone(), within.replace('\\', "/")))
    })
}

/// Plans the copies and declarations of `import`; answers each one's content ID and kind.
pub(super) fn stage(
    ctx: &ProjectCtx,
    root: &Path,
    project: &Project,
    plan: &mut Plan,
    import: ImportAsset,
) -> Result<Vec<(String, &'static str)>, OgCliError> {
    let args = |e: String| OgCliError::new("CLI_INVALID_ARGS", e);
    if import.paths.is_empty() {
        return Err(args("importAsset requires at least one source path".into()));
    }
    if import.name.is_some() && import.paths.len() > 1 {
        return Err(args(
            "`name` names one file; give each file an importAsset of its own".into(),
        ));
    }
    let given = |v: &Option<String>| v.as_ref().is_some_and(|v| !v.trim().is_empty());
    if let Some(c) = &import.credit {
        if [&c.text, &c.licence, &c.source]
            .iter()
            .any(|v| v.is_some() && !given(v))
        {
            return Err(args("a field of `credit` is empty; leave it out".into()));
        }
        if c.text.is_none() && c.licence.is_none() && c.source.is_none() {
            return Err(args("`credit` needs `text`, `licence` or `source`".into()));
        }
    }
    let mut imported = Vec::new();
    for path in &import.paths {
        imported.push(stage_file(ctx, root, project, plan, &import, path)?);
    }
    Ok(imported)
}

fn stage_file(
    ctx: &ProjectCtx,
    root: &Path,
    project: &Project,
    plan: &mut Plan,
    import: &ImportAsset,
    path: &str,
) -> Result<(String, &'static str), OgCliError> {
    let source = |e: String| OgCliError::new("CLI_SOURCE_ERROR", e);
    let args = |e: String| OgCliError::new("CLI_INVALID_ARGS", e);
    let force = import.force;
    let from = ctx.resolve_caller_path(path);
    let part = |s: Option<&std::ffi::OsStr>| s.and_then(|s| s.to_str()).unwrap_or("").to_owned();
    let extension = part(from.extension()).to_ascii_lowercase();
    let kind = kind_of(path, &extension, import.kind).map_err(source)?;
    let owned = owned(root, project, &from);

    let stem = part(from.file_stem());
    let name = id_part(import.name.as_deref().unwrap_or(&stem));
    if name.is_empty() {
        return Err(args(format!(
            "{path}: no ID can be made of its name; give `name`"
        )));
    }
    let id = match (&import.to, &owned) {
        (Some(to), _) => {
            let to = to.trim_end_matches('/');
            if to
                .split_once('/')
                .is_some_and(|(m, _)| project.modules.contains_key(m))
            {
                format!("{to}/{name}")
            } else {
                format!("base/{}/{name}", to.trim_start_matches("assets/"))
            }
        }
        (None, Some((module, within))) => {
            let mut parts: Vec<_> = within.split('/').map(id_part).collect();
            *parts.last_mut().expect("a file's path") = name;
            format!("{module}/{}", parts.join("/"))
        }
        (None, None) => format!("base/imports/{name}"),
    };
    let file = paths::content_file(project, &id).map_err(source)?;
    let (module, stem) = id.split_once('/').expect("a content ID");
    let in_module = |path: &str| match project.modules[module].root.as_str() {
        "" => path.to_owned(),
        root => format!("{root}/{path}"),
    };
    // A declaration reads its own module's files: one of another module is copied.
    let in_place = owned.filter(|(m, _)| m == module);
    let raw = match &in_place {
        Some((_, within)) => format!("assets/{within}"),
        None => format!("assets/{stem}.{extension}"),
    };
    let raw_file = in_module(&raw);
    for new in [Some(&file), in_place.is_none().then_some(&raw_file)]
        .into_iter()
        .flatten()
    {
        if plan.contains_key(new) {
            return Err(source(format!(
                "{path}: two assets map to {new}; give each its own `name` or `to`"
            )));
        }
        if !force && transaction::read(root, new).map_err(source)?.is_some() {
            return Err(source(format!(
                "{path}: {new} exists; give another `name` or `to`, or `force: true` to replace it"
            )));
        }
    }
    if in_place.is_none() {
        let bytes = fs::read(&from).map_err(|e| source(format!("{}: {e}", from.display())))?;
        transaction::put(plan, root, &raw_file, Some(bytes), force).map_err(source)?;
        if matches!(extension.as_str(), "gltf" | "glb") {
            stage_gltf_deps(root, &from, &raw_file, force, plan).map_err(source)?;
        }
    }

    let (factory, mut data) = match kind {
        "video" => (kind, json!({"source": raw})),
        "flipbook" => (kind, json!({"sources": [{"source": raw}]})),
        "environment" => (kind, json!({"source": {"equirect": raw}})),
        "terrain" => (kind, json!({"source": {"kind": "image", "source": raw}})),
        _ => ("import", json!({"kind": kind, "source": raw})),
    };
    if let Some(role) = import.role.as_deref() {
        match (kind, role) {
            ("texture", "color" | "cutout" | "normal" | "linear" | "single" | "pixel") => {
                data["usage"] = json!(role);
            }
            ("flipbook", "color" | "linear" | "pixel") => {
                data["filter"] = json!(if role == "pixel" { "nearest" } else { "linear" });
            }
            _ => {
                return Err(args(format!(
                    "{path}: role accepts texture usage: color/cutout/normal/linear/single/pixel; GIF accepts color/linear/pixel"
                )));
            }
        }
    }
    if kind == "terrain" {
        if let Some(height) = import.height {
            data["source"]["height"] = json!(height);
        }
        if let Some(size) = import.size {
            data["size"] = json!(size);
        }
    } else if import.height.is_some() || import.size.is_some() {
        return Err(args(format!(
            "{path}: `height` and `size` are a heightmap's; this is a {kind}"
        )));
    }
    if let Some(credit) = &import.credit {
        if let (Some(licence), Some(from), "import") = (&credit.licence, &credit.source, factory) {
            data["provenance"] = json!({"licence": licence.trim(), "source": from.trim()});
        }
        let (directory, name) = raw_file.rsplit_once('/').expect("a file under assets/");
        let notice = format!("{directory}/NOTICE-{name}.txt");
        let text = credit.notice(name).into_bytes();
        // A file declared again with the credit it has keeps its notice.
        if transaction::read(root, &notice).map_err(source)?.as_ref() != Some(&text) {
            transaction::put(plan, root, &notice, Some(text), force).map_err(source)?;
        }
    }
    transaction::put(
        plan,
        root,
        &file,
        Some(declaration(factory, &data).into_bytes()),
        force,
    )
    .map_err(source)?;
    Ok((id, kind))
}

fn stage_gltf_deps(
    root: &Path,
    from: &Path,
    raw_file: &str,
    force: bool,
    plan: &mut Plan,
) -> Result<(), String> {
    let document = gltf::Gltf::open(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut dependencies = std::collections::BTreeSet::new();
    for buffer in document.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source() {
            dependencies.insert(uri.to_owned());
        }
    }
    for image in document.images() {
        if let gltf::image::Source::Uri { uri, .. } = image.source() {
            dependencies.insert(uri.to_owned());
        }
    }
    for uri in dependencies {
        if uri.starts_with("data:") {
            continue;
        }
        let local = uri.strip_prefix("./").unwrap_or(&uri);
        let destination = Path::new(raw_file)
            .parent()
            .unwrap()
            .join(local)
            .to_string_lossy()
            .replace('\\', "/");
        transaction::editable_path(root, &destination)?;
        if Path::new(local).is_absolute() || local.split('/').any(|p| p == "." || p == "..") {
            return Err(format!(
                "{}: dependency {uri:?} must stay under the model directory; use a self-contained GLB for external paths",
                from.display()
            ));
        }
        let parent = from
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let dependency = parent
            .join(local)
            .canonicalize()
            .map_err(|e| format!("{}: dependency {uri}: {e}", from.display()))?;
        if !dependency.starts_with(&parent) {
            return Err(format!(
                "{}: dependency {uri:?} escapes the model directory through a symlink",
                from.display()
            ));
        }
        let bytes = fs::read(dependency)
            .map_err(|e| format!("{}: dependency {uri}: {e}", from.display()))?;
        if let Some(change) = plan.get(&destination) {
            if change.after.as_ref() != Some(&bytes) {
                return Err(format!(
                    "models disagree on shared dependency {destination}"
                ));
            }
        } else if transaction::read(root, &destination)?.as_ref() != Some(&bytes) {
            transaction::put(plan, root, &destination, Some(bytes), force)?;
        }
    }
    Ok(())
}

/// What the cook made of each import.
pub(super) fn facts(
    root: &Path,
    asset_inputs: &[(String, &'static str)],
) -> Result<Vec<Value>, String> {
    use og_anim::cooked::BundleAnim;
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
    let mut facts = Vec::new();
    for (id, import_kind) in asset_inputs {
        let mut fact = json!({"id": id, "kind": import_kind});
        match *import_kind {
            "texture" => {
                let texture = bundle.load_texture(id).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!([texture.meta.width, texture.meta.height]);
            }
            "model" => {
                let model = bundle.load_model(id).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!((model.max - model.min).to_array());
                fact["faces"] = json!(
                    model
                        .primitives
                        .iter()
                        .map(|p| p.triangle_count(0) as u64)
                        .sum::<u64>()
                );
            }
            "sound" => {
                let sound = bundle.load_sound(id).map_err(|e| e.to_string())?;
                fact["duration"] =
                    json!(sound.meta.frames as f64 / f64::from(sound.meta.sample_rate));
            }
            "video" => {
                let bytes = bundle.read(id).map_err(|e| e.to_string())?;
                let video = bundle.video(id, &bytes).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!([video.width, video.height]);
                fact["duration"] = json!(video.seconds);
            }
            "flipbook" => {
                let sheet = bundle.load_flipbook(id).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!(sheet.frames.first().map(|f| [f.rect[2], f.rect[3]]));
                fact["duration"] = json!(sheet.clips.first().map(|c| c.duration()));
                fact["frames"] = json!(sheet.clips.first().map(|c| c.frames.len()));
            }
            "environment" => {
                let map = bundle.load_environment(id).map_err(|e| e.to_string())?;
                fact["faceSize"] = json!(map.size);
            }
            "terrain" => {
                let terrain = bundle.load_terrain(id).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!(terrain.layout.size.to_array());
                fact["heights"] = json!(terrain.range);
            }
            _ => {}
        }
        facts.push(fact);
    }
    Ok(facts)
}
