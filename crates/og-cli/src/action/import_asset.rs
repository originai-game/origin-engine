//! `og apply`'s `importAsset`: raw media files become checked content declarations.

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

/// The fields of an `importAsset` operation.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportAsset {
    pub paths: Vec<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub force: bool,
}

/// Plans the copies and declarations of `import`; answers each one's content ID and kind.
pub(super) fn stage(
    ctx: &ProjectCtx,
    root: &Path,
    project: &Project,
    plan: &mut Plan,
    import: ImportAsset,
) -> Result<Vec<(String, &'static str)>, OgCliError> {
    let ImportAsset {
        paths: raw_paths,
        to,
        role,
        force,
    } = import;
    if raw_paths.is_empty() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "importAsset requires at least one source path",
        ));
    }
    let mut imported = Vec::new();
    for raw_src in raw_paths {
        let from_path = ctx.resolve_caller_path(&raw_src);
        let extension = from_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let import_kind = match extension.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "avif" | "svg" | "ktx2" | "hdr" | "exr" => "texture",
            "gif" => "flipbook",
            "glb" | "gltf" | "vox" => "model",
            "wav" | "ogg" | "mp3" | "flac" | "opus" => "sound",
            "mp4" | "webm" | "mov" => "video",
            _ => {
                return Err(OgCliError::new(
                    "CLI_SOURCE_ERROR",
                    format!(
                        "unsupported raw asset extension .{extension}; expected image, mesh, audio or video"
                    ),
                ));
            }
        };
        let stem = from_path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| OgCliError::new("CLI_SOURCE_ERROR", "asset name must be UTF-8"))?;
        let target = to.as_deref().unwrap_or("base/imports");
        let id = if target
            .split_once('/')
            .is_some_and(|(m, _)| project.modules.contains_key(m))
        {
            format!("{}/{stem}", target.trim_end_matches('/'))
        } else {
            let target = target.trim_start_matches("assets/").trim_end_matches('/');
            format!("base/{target}/{stem}")
        };
        let file = paths::content_file(project, &id)
            .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
        let (module, stem_rel) = id.split_once('/').unwrap();
        let module_root = &project.modules[module].root;
        let raw = format!("assets/{stem_rel}.{extension}");
        let raw_file = if module_root.is_empty() {
            raw.clone()
        } else {
            format!("{module_root}/{raw}")
        };
        if plan.contains_key(&file) || plan.contains_key(&raw_file) {
            return Err(OgCliError::new(
                "CLI_SOURCE_ERROR",
                format!(
                    "multiple assets map to {file}; use distinct names or separate `to` directories"
                ),
            ));
        }
        let bytes = fs::read(&from_path).map_err(|e| {
            OgCliError::new("CLI_SOURCE_ERROR", format!("{}: {e}", from_path.display()))
        })?;
        transaction::put(plan, root, &raw_file, Some(bytes), force)
            .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
        if matches!(extension.as_str(), "gltf" | "glb") {
            stage_gltf_deps(root, &from_path, &raw_file, force, plan)
                .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
        }
        let mut data = match import_kind {
            "video" => json!({"source": raw}),
            "flipbook" => json!({"sources": [{"source": raw}]}),
            _ => json!({"kind": import_kind, "source": raw}),
        };
        if let Some(role_val) = role.as_deref() {
            if import_kind == "texture"
                && ["color", "cutout", "normal", "linear", "single", "pixel"].contains(&role_val)
            {
                data["usage"] = json!(role_val);
            } else if import_kind == "flipbook" && ["color", "linear", "pixel"].contains(&role_val)
            {
                data["filter"] = json!(if role_val == "pixel" {
                    "nearest"
                } else {
                    "linear"
                });
            } else {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "role accepts texture usage: color/cutout/normal/linear/single/pixel; GIF accepts color/linear/pixel",
                ));
            }
        }
        let factory = match import_kind {
            "video" | "flipbook" => import_kind,
            _ => "import",
        };
        transaction::put(
            plan,
            root,
            &file,
            Some(declaration(factory, &data).into_bytes()),
            force,
        )
        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
        imported.push((id, import_kind));
    }
    Ok(imported)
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
            _ => {}
        }
        facts.push(fact);
    }
    Ok(facts)
}
