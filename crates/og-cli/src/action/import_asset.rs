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
/// What a file becomes: `.glb .gltf .fbx .vox` a model, `.bvh` its clips alone; `.wav .ogg .mp3 .flac .opus` a sound;
/// `.mp4 .webm .mov` a video; `.gif` a flipbook; `.ttf .otf` a font; `.png .jpg .jpeg .webp .svg
/// .ktx2` a texture; `.hdr` a `file.environment` (sky and light). An `.exr` needs `kind`.
///
/// A file outside the module is copied to `assets/`; one already under its `assets/` stays where
/// it is.
///
/// A material of several images is one operation with `maps` in place of `paths`, and becomes one
/// `file.surface`.
///
/// For example `{op: "importAsset", paths: ["downloads/asset.glb"], to: "base/props",
/// name: "well", credit: {licence: "CC-BY-4.0", source: "https://example.com/well"}}` makes
/// `base/props/well`.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportAsset {
    /// The files, from the caller's directory. The other fields hold for each of them; give files
    /// that differ an operation each.
    #[serde(default)]
    pub paths: Vec<String>,
    /// The images of one material, by what each holds, in place of `paths`. They become one
    /// `file.surface`, for a `file.model` material's `surface` or, as `<id>` and `<id>#normal`,
    /// a terrain layer's textures.
    #[serde(default)]
    pub maps: Option<MaterialMaps>,
    /// Which way green points in `maps.normal`: `up` (OpenGL, the default) or `down` (DirectX).
    #[serde(default)]
    pub normal_green: Option<Green>,
    /// Where the IDs go: `module/directory`, or a directory of `base`. Left out, `base/imports`,
    /// and for a file already under `assets/` the directories it lies in there.
    #[serde(default)]
    pub to: Option<String>,
    /// The last part of the ID, for one file or for `maps`. Left out, the name of the file, or of
    /// the colour's. What an ID cannot hold,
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
    /// Metres: a heightmap's extent along x and z, a metre per sample when left out; or what one
    /// repeat of `maps` covers, across and up, which a model part that wears them needs.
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

/// A material's images, one shape, square or not. A grey image holds its value in every channel;
/// one with occlusion, roughness and metalness packed into red, green and blue is named for all
/// three.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MaterialMaps {
    /// Base colour or albedo.
    pub color: String,
    #[serde(default)]
    pub normal: Option<String>,
    #[serde(default)]
    pub roughness: Option<String>,
    #[serde(default)]
    pub metalness: Option<String>,
    /// Ambient occlusion.
    #[serde(default)]
    pub occlusion: Option<String>,
    /// Height or displacement, white the highest.
    #[serde(default)]
    pub height: Option<String>,
}

/// The way green points in a normal map.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Green {
    Up,
    Down,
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
/// A material's maps, which are composed texel by texel.
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp"];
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
        "glb" | "gltf" | "fbx" | "bvh" | "vox" => "model",
        "wav" | "ogg" | "mp3" | "flac" | "opus" => "sound",
        "mp4" | "webm" | "mov" => "video",
        "ttf" | "otf" => "font",
        e if TEXTURES.contains(&e) => "texture",
        _ => {
            return Err(format!(
                "{file}: .{extension} is not an asset the cook reads; convert it to an image (.png .jpg .jpeg .webp .svg .ktx2 .gif .hdr .exr), model (.glb .gltf .fbx .bvh .vox), sound (.wav .ogg .mp3 .flac .opus), video (.mp4 .webm .mov) or font (.ttf .otf)"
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
    if import.paths.is_empty() == import.maps.is_none() {
        return Err(args(
            "importAsset takes `paths`, files of their own, or `maps`, the images of one material"
                .into(),
        ));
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
    let mut to = Destination {
        root,
        project,
        plan,
        import: &import,
    };
    if let Some(maps) = &import.maps {
        return Ok(vec![to.material(ctx, maps)?]);
    }
    if import.normal_green.is_some() {
        return Err(args(
            "`normalGreen` is of `maps.normal`; give `maps`".into(),
        ));
    }
    (import.paths.iter())
        .map(|path| to.file(ctx, path))
        .collect()
}

fn source_error(e: String) -> OgCliError {
    OgCliError::new("CLI_SOURCE_ERROR", e)
}

fn args_error(e: String) -> OgCliError {
    OgCliError::new("CLI_INVALID_ARGS", e)
}

/// A file to import: as the caller wrote it, where it is, its extension, and the module whose
/// `assets/` holds it already with its path in there.
struct File<'a> {
    given: &'a str,
    at: std::path::PathBuf,
    extension: String,
    owned: Option<(String, String)>,
}

/// The declaration an import writes.
struct Declared {
    id: String,
    /// Its TypeScript file.
    file: String,
    module: String,
    /// Its ID in the module.
    stem: String,
}

/// Where imports go, and the plan their files are added to.
struct Destination<'a> {
    root: &'a Path,
    project: &'a Project,
    plan: &'a mut Plan,
    import: &'a ImportAsset,
}

impl Destination<'_> {
    fn open<'f>(&self, ctx: &ProjectCtx, given: &'f str) -> File<'f> {
        let at = ctx.resolve_caller_path(given);
        let extension = at.extension().and_then(|e| e.to_str()).unwrap_or("");
        File {
            given,
            extension: extension.to_ascii_lowercase(),
            owned: owned(self.root, self.project, &at),
            at,
        }
    }

    /// The declaration of `file`, named by the operation or by it. Refuses one that exists.
    fn declare(&self, file: &File) -> Result<Declared, OgCliError> {
        let stem = file.at.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let name = id_part(self.import.name.as_deref().unwrap_or(stem));
        if name.is_empty() {
            return Err(args_error(format!(
                "{}: no ID can be made of its name; give `name`",
                file.given
            )));
        }
        let id = match (&self.import.to, &file.owned) {
            (Some(to), _) => {
                let to = to.trim_end_matches('/');
                if to
                    .split_once('/')
                    .is_some_and(|(m, _)| self.project.modules.contains_key(m))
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
        let declaration = paths::content_file(self.project, &id).map_err(source_error)?;
        self.unused(file, &declaration)?;
        let (module, stem) = id.split_once('/').expect("a content ID");
        Ok(Declared {
            module: module.into(),
            stem: stem.into(),
            file: declaration,
            id,
        })
    }

    /// Refuses `path` when another import of the plan writes it, or when it exists without force.
    fn unused(&self, file: &File, path: &str) -> Result<(), OgCliError> {
        let given = file.given;
        if self.plan.contains_key(path) {
            return Err(source_error(format!(
                "{given}: two assets map to {path}; give each its own `name` or `to`"
            )));
        }
        let there = transaction::read(self.root, path).map_err(source_error)?;
        if !self.import.force && there.is_some() {
            return Err(source_error(format!(
                "{given}: {path} exists; give another `name` or `to`, or `force: true` to replace it"
            )));
        }
        Ok(())
    }

    fn put(&mut self, path: &str, bytes: Vec<u8>) -> Result<(), OgCliError> {
        transaction::put(self.plan, self.root, path, Some(bytes), self.import.force)
            .map_err(source_error)
    }

    /// `path` of `module` as a path of the project.
    fn in_project(&self, module: &str, path: &str) -> String {
        match self.project.modules[module].root.as_str() {
            "" => path.to_owned(),
            root => format!("{root}/{path}"),
        }
    }

    /// The module's path of `file`: where it lies, or `assets/<stem>` and its extension, to which
    /// it is copied. A declaration reads its own module's files, so one of another is copied.
    fn place(&mut self, file: &File, module: &str, stem: &str) -> Result<String, OgCliError> {
        if let Some((_, within)) = file.owned.as_ref().filter(|(m, _)| m == module) {
            return Ok(format!("assets/{within}"));
        }
        let raw = format!("assets/{stem}.{}", file.extension);
        let copy = self.in_project(module, &raw);
        self.unused(file, &copy)?;
        let bytes =
            fs::read(&file.at).map_err(|e| source_error(format!("{}: {e}", file.at.display())))?;
        self.put(&copy, bytes)?;
        if matches!(file.extension.as_str(), "gltf" | "glb") {
            stage_gltf_deps(self.root, &file.at, &copy, self.import.force, self.plan)
                .map_err(source_error)?;
        }
        Ok(raw)
    }

    /// Writes the credit of `raws`, a module's files, beside the first.
    fn credit(&mut self, module: &str, raws: &[&str]) -> Result<(), OgCliError> {
        let Some(credit) = &self.import.credit else {
            return Ok(());
        };
        let name = |raw: &str| raw.rsplit('/').next().expect("a file").to_owned();
        let files: Vec<_> = raws.iter().map(|raw| name(raw)).collect();
        let first = self.in_project(module, raws[0]);
        let (directory, _) = first.rsplit_once('/').expect("a file under assets/");
        let notice = format!("{directory}/NOTICE-{}.txt", files[0]);
        let text = credit.notice(&files.join("\n")).into_bytes();
        // A file declared again with the credit it has keeps its notice.
        if transaction::read(self.root, &notice)
            .map_err(source_error)?
            .as_ref()
            == Some(&text)
        {
            return Ok(());
        }
        self.put(&notice, text)
    }

    /// One file, declared by what it is.
    fn file(
        &mut self,
        ctx: &ProjectCtx,
        given: &str,
    ) -> Result<(String, &'static str), OgCliError> {
        let import = self.import;
        let file = self.open(ctx, given);
        let kind = kind_of(given, &file.extension, import.kind).map_err(source_error)?;
        let declared = self.declare(&file)?;
        let raw = self.place(&file, &declared.module, &declared.stem)?;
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
                    return Err(args_error(format!(
                        "{given}: role accepts texture usage: color/cutout/normal/linear/single/pixel; GIF accepts color/linear/pixel"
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
            return Err(args_error(format!(
                "{given}: `height` and `size` are a heightmap's; this is a {kind}"
            )));
        }
        if let Some(Credit {
            licence: Some(licence),
            source: Some(source),
            ..
        }) = &import.credit
            && factory == "import"
        {
            data["provenance"] = json!({"licence": licence.trim(), "source": source.trim()});
        }
        self.credit(&declared.module, &[&raw])?;
        self.put(&declared.file, declaration(factory, &data).into_bytes())?;
        Ok((declared.id, kind))
    }

    /// The images of one material, declared as a surface.
    fn material(
        &mut self,
        ctx: &ProjectCtx,
        maps: &MaterialMaps,
    ) -> Result<(String, &'static str), OgCliError> {
        let import = self.import;
        for (given, field) in [
            (import.kind.is_some(), "kind"),
            (import.role.is_some(), "role"),
            (import.height.is_some(), "height"),
        ] {
            if given {
                return Err(args_error(format!(
                    "`{field}` is of files in `paths`; `maps` says what each image is"
                )));
            }
        }
        let declared = self.declare(&self.open(ctx, &maps.color))?;
        let mut data = json!({"maps": {}});
        // One image may hold several of the maps.
        let mut placed: Vec<(&str, String)> = Vec::new();
        for (role, given) in [
            ("color", Some(&maps.color)),
            ("normal", maps.normal.as_ref()),
            ("roughness", maps.roughness.as_ref()),
            ("metalness", maps.metalness.as_ref()),
            ("occlusion", maps.occlusion.as_ref()),
            ("height", maps.height.as_ref()),
        ] {
            let Some(given) = given else { continue };
            let raw = match placed.iter().find(|(g, _)| g == given) {
                Some((_, raw)) => raw.clone(),
                None => {
                    let file = self.open(ctx, given);
                    let exr = file.extension == "exr" && role != "color";
                    if !exr && !IMAGES.contains(&file.extension.as_str()) {
                        return Err(source_error(format!(
                            "{given}: `maps.{role}` reads .{}{}",
                            IMAGES.join(", ."),
                            if role == "color" { "" } else { ", .exr" }
                        )));
                    }
                    let stem = format!("{}/{role}", declared.stem);
                    let raw = self.place(&file, &declared.module, &stem)?;
                    placed.push((given, raw.clone()));
                    raw
                }
            };
            data["maps"][role] = json!(raw);
        }
        if let Some(green) = import.normal_green {
            data["normalGreen"] = json!(green);
        }
        if let Some([x, y]) = import.size {
            data["size"] = json!({"x": x, "y": y});
        }
        let raws: Vec<_> = placed.iter().map(|(_, raw)| raw.as_str()).collect();
        self.credit(&declared.module, &raws)?;
        self.put(&declared.file, declaration("surface", &data).into_bytes())?;
        Ok((declared.id, "surface"))
    }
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
            "texture" | "surface" => {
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
