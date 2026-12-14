//! One material sample and an optional animated model under the same sky.
use super::{Bundle, Host, content_hash, indices, prepare, project, size, sources};
use crate::action::{Action, ActionOutput, ProjectCtx};
use crate::output_error::OgCliError;
use og_anim::cooked::BundleAnim;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewLiveReq {
    /// Watch a JSON object, e.g. {"color":[1,0.3,0],"roughness":0.4,"metalness":0,"weather":"rain","intensity":1}. RGB, roughness and metalness 0..1, weather is og.Weather.kind, intensity 0..2. Write {} to reset. Invalid edits emit rejected and keep the last preview.
    params_file: String,
    /// Probe port (default 0 picks a free one). After ready use `og probe capture --port PORT`. Parameter edits keep the connection. Reconnect using the new ready event after an asset contentHash change.
    port: Option<u16>,
    /// Base colour texture content ID for the material sphere. Saving the texture or model recooks the selected dependencies, without rebundling the stage.
    texture: Option<String>,
    /// Animated glTF model content ID beside the sphere. Adds JSON fields clip (name, default first), speed (-10..10), time (seek seconds >= 0), weight (0..1), loop (boolean). Each revision restarts playback from time.
    model: Option<String>,
    /// Capture up to 60 ascending revision-relative 60 Hz ticks, e.g. 1,8-12. Tick 0 precedes simulation; use 1 or later for weather and poses. Each frame event names its PNG.
    ticks: Option<String>,
    /// Render size WxH (default 960x540).
    size: Option<String>,
    /// Directory for per-revision PNGs (default og-out/live-preview).
    out: Option<String>,
}

pub struct PreviewLiveAction;

impl Action for PreviewLiveAction {
    type Req = PreviewLiveReq;
    type Resp = Value;
    const NAME: &'static str = "preview.live";
    const CLI_PATH: &'static str = "preview live";
    const SUMMARY: &'static str = "Tune material, weather and animation in one resident stage without cooking or bundling parameter edits (CLI only)";
    const BLOCKING: bool = true;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: PreviewLiveReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let invalid = |e: String| OgCliError::new("CLI_INVALID_ARGS", e);
        if !ctx.stream_to_stdout || ctx.fields.is_some() {
            return Err(invalid(
                "preview live requires a standalone CLI without --fields".into(),
            ));
        }
        let size = size(req.size.as_deref()).map_err(invalid)?;
        if u64::from(size.0) * u64::from(size.1) > 64 * 1024 * 1024 {
            return Err(invalid("--size exceeds 64 megapixels".into()));
        }
        let ticks = req
            .ticks
            .as_deref()
            .map(|s| indices(s, "--ticks", 60))
            .transpose()
            .map_err(invalid)?;
        let fail = |e: String| OgCliError::new("CLI_PREVIEW_ERROR", e);
        let params = ctx
            .resolve_caller_path(&req.params_file)
            .canonicalize()
            .map_err(|e| fail(format!("{}: {e}", req.params_file)))?;
        let p = project::Project::open(ctx.require_root()?).map_err(fail)?;
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| fail(project::NO_ENGINE.into()))?;
        let scratch = p.work_dir().join(format!("live-{}", std::process::id()));
        let out = req
            .out
            .map(|s| ctx.resolve_caller_path(&s))
            .unwrap_or_else(|| p.root.join("og-out/live-preview"));
        let roots: Vec<_> = req.texture.iter().chain(&req.model).cloned().collect();
        std::fs::create_dir_all(&out).map_err(|e| fail(format!("{}: {e}", out.display())))?;
        let seen = sources(&p.root, Some(&params), &out).map_err(fail)?;
        let mut assets = None;
        let mut rebuild = |recook: bool| -> Result<Value, String> {
            if recook {
                assets = None;
            }
            // Cache only the cooked identity and clip names, never decode a GLB on a slider edit.
            if assets.is_none() {
                let report = crate::cook::cook_roots(&p.root, roots.clone(), Default::default())?;
                eprintln!("og preview live: {}", crate::cook::summary(&report));
                let bundle = Bundle::open(&p.root.join("cooked")).map_err(|e| e.to_string())?;
                if let Some(id) = &req.texture {
                    bundle.load_texture(id).map_err(|e| e.to_string())?;
                }
                let mut clips = Vec::new();
                if let Some(id) = &req.model {
                    let anim = bundle.load_animation(id).map_err(|e| e.to_string())?;
                    clips.extend(anim.clips.into_iter().map(|c| c.name));
                    if clips.is_empty() {
                        return Err(format!("{id}: no animation clips"));
                    }
                }
                assets = Some((content_hash(&bundle, &report), clips));
            }
            let (hash, clips) = assets.as_ref().unwrap();
            let values = read_params(&params, clips)?;
            Ok(
                json!({"size":size,"ticks":ticks,"out":out,"contentHash":hash,"events":[],
                "setup":[["mount",req.texture.as_deref().unwrap_or(""),req.model.as_deref().unwrap_or("")]],
                "warm":true,"apply":["tune",values.to_string()]}),
            )
        };
        let initial = rebuild(true).map_err(fail)?;
        let result = (|| {
            prepare(&p, &scratch, "3d")?;
            let entry = scratch.join("studio.ts");
            std::fs::write(&entry, include_str!("studio.ts")).map_err(|e| e.to_string())?;
            let bundle =
                project::bundle_native(&project::Project { entry, ..p.clone() }, &package)?;
            super::run(
                Host {
                    root: &p.root,
                    package: &package,
                    scratch: &scratch,
                },
                &bundle,
                req.port.unwrap_or(0),
                seen,
                initial,
                rebuild,
            )
        })();
        let _ = std::fs::remove_dir_all(scratch);
        result.map_err(fail)?;
        Ok(ActionOutput::new(json!({"ok":true})).with_human("Live preview closed"))
    }
}

fn read_params(path: &Path, clips: &[String]) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let values = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    validate(&values, clips)?;
    Ok(values)
}

fn validate(values: &Value, clips: &[String]) -> Result<(), String> {
    let unit = |v: &Value| v.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x));
    for (name, v) in values
        .as_object()
        .ok_or("--params-file requires a JSON object")?
    {
        let valid = match name.as_str() {
            "color" => v
                .as_array()
                .is_some_and(|rgb| rgb.len() == 3 && rgb.iter().all(unit)),
            "roughness" | "metalness" => unit(v),
            "weather" => {
                og_api::wire::WeatherKind::parse(
                    v.as_str().ok_or("weather requires a kind name")?,
                )?;
                true
            }
            "intensity" => v.as_f64().is_some_and(|x| (0.0..=2.0).contains(&x)),
            "clip" | "speed" | "time" | "weight" | "loop" if clips.is_empty() => {
                return Err(format!("{name} requires --model"));
            }
            "clip" => {
                if clips.iter().any(|c| c == v) {
                    true
                } else {
                    return Err(format!("unknown clip {v}; choose from {clips:?}"));
                }
            }
            "speed" => v.as_f64().is_some_and(|x| (-10.0..=10.0).contains(&x)),
            "time" => v
                .as_f64()
                .is_some_and(|x| (0.0..=f64::from(f32::MAX)).contains(&x)),
            "weight" => unit(v),
            "loop" => v.is_boolean(),
            _ => return Err(format!("unknown preview parameter {name}")),
        };
        if !valid {
            return Err(format!("invalid {name}: {v}; see og preview live --help"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revisions_validate_the_whole_edit_against_loaded_clips() {
        let clips = ["walk".into()];
        let edit = json!({"color":[0,0.3,1],"weather":"snow","intensity":2,"clip":"walk","speed":-1,"loop":false});
        assert!(validate(&edit, &clips).is_ok());
        assert!(validate(&edit, &[]).is_err());
        for bad in [
            json!({"roughness":0.2,"weather":"wet"}),
            json!({"color":[1,0]}),
            json!({"clip":"run"}),
            json!({"time":-1}),
            json!({"weight":1.1}),
            json!({"loop":0}),
            json!({"typo":1}),
        ] {
            assert!(validate(&bad, &clips).is_err(), "{bad}");
        }
    }
}
