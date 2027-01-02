//! `og preview terrain <terrain> [--project <dir>] [--stage NAME|all] [--out DIR]
//! [--json]`: a generated terrain, or a place's own (`<place>#terrain`), seen
//! without a GPU or the game (og-cook's `cook::preview`). The terrain is made as the cook makes it,
//! stage by stage, from the project's checked content; nothing is cooked
//! and no project file is written.
//!
//! Stderr says which part is done and which runs, once one takes long. An
//! earlier preview of the terrain is removed first, so what is there after a
//! run that failed is not its result.
//!
//! It writes under `--out` (default `og-out/gen-preview/<id>/`, the id's
//! slashes as `_`):
//!
//! - `preview.json`, written last: the terrain's samples, size, cell, sea level, land
//!   fraction, river length and height histogram; `final`, the cooked
//!   surface's heights (min, max, mean), volume above 0 m in m³ and slopes
//!   (mean, p50, p90, max, the shares under 5° `flat` and over 35°
//!   `steep`); `stages`, the same figures after each stage that ran
//!   (`noise` or `source`, `erosion`, `thermal`, `terraces`, `dunes`, `beach`, `shore`,
//!   `rivers`, `channels`, `preserve`, `materials`, `edit`, `streets`)
//!   with its time in ms and its `change` from the stage before (net and
//!   mean metres per sample, the largest, volume in m³); each layer's
//!   coverage; its `rivers`, each from its start to its end with its length, the
//!   water it carries (m³/s) and its width at both, and its `falls` (the lip, the
//!   drop, the width and the water); its `lakes`; `fedFalls`, the falls asked of the
//!   water stage, each with the water `added` for it (m³/s) and the `head` it rises
//!   at; `dryLedges`, the drops of 3 m or
//!   more no river reaches, with the ground that `drains` over them (m²) beside
//!   the water stage's `source`; its `roads`, each with its length, its `steepest` ten metres, its
//!   height every 25 m (`profile`) and where it fords or bridges water (and
//!   the flow there, by which `ford` and `deep` choose); its `cliffs`' faces,
//!   triangles and megabytes; each scatter projected onto it (points, per
//!   hectare, points outside or in holes); and the timings.
//! - `hillshade.png` (sun from the top left), `height.png` (low green to
//!   high white, sea blue, contours about ten over the range), `slope.png`
//!   (green flat to purple at 60° and over), `layers.png` (the layers'
//!   colours as the renderer blends them, shaded) and `layer-<n>.png`
//!   (each layer's share, white full), `scatter.png` (projected scatter
//!   density over the hillshade) and `sheet.png`, all of them labelled on
//!   one contact sheet. Image top is -z, left -x; images are 512 to 1024
//!   pixels on their longer side.
//! - With `--stage NAME` (or `all`): `stages/<n>-<name>.hillshade.png`
//!   and `.delta.png` (lowered blue, raised red, over the stage's largest
//!   change, which the report names `imageScale`).
//!
//! `--json` prints the report (with `out`, the directory) on stdout.
//!
use std::path::Path;

use crate::contact_sheet;

/// The most falls of a river printed: a steep stream steps down dozens.
const SHOWN: usize = 5;

/// Removes the preview in `dir` if it is one of `asset` (any, without), by the
/// files its report lists.
fn remove_preview(dir: &Path, asset: Option<&str>) -> Result<(), String> {
    let json = dir.join("preview.json");
    let Some(report) = std::fs::read(&json)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .filter(|r| r["terrain"].is_string())
    else {
        return Ok(());
    };
    if asset.is_some_and(|a| report["terrain"] != a && report["file"] != a) {
        return Ok(());
    }
    let images = report["images"].as_array().into_iter().flatten();
    let own = |f: &&str| {
        Path::new(f)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    };
    let files = images.filter_map(|f| f.as_str()).filter(own);
    for path in files.map(|f| dir.join(f)).chain([json]) {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{}: {e}", path.display()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The current scatter placements expressed as one authored pin edit.
/// This computes facts only; `og set` owns the transaction and cook.
pub(crate) fn pin_edit(
    root: &Path,
    id: &str,
    at: Option<&str>,
    area: Option<&str>,
    within: Option<&str>,
    clear: Option<&str>,
) -> Result<serde_json::Value, String> {
    let numbers = |v: &str, n: usize| -> Result<Vec<f32>, String> {
        let out: Vec<f32> = v
            .split(',')
            .map(|x| {
                x.trim()
                    .parse::<f32>()
                    .map_err(|_| format!("{v}: expected {n} numbers"))
            })
            .collect::<Result<_, _>>()?;
        if out.len() != n || out.iter().any(|x| !x.is_finite()) {
            return Err(format!("{v}: expected {n} finite numbers, comma-separated"));
        }
        Ok(out)
    };
    let at = at.map(|v| numbers(v, 2)).transpose()?;
    let area = area.map(|v| numbers(v, 3)).transpose()?;
    let within = numbers(within.unwrap_or("10"), 1)?[0];
    let clear = clear.map(|v| numbers(v, 1).map(|v| v[0])).transpose()?;
    if within < 0.0 || clear.is_some_and(|v| v < 0.0) || area.as_ref().is_some_and(|a| a[2] < 0.0) {
        return Err("pin distances must be nonnegative".into());
    }
    let (copies, radius) = og_cook::cook::preview::scatter_copies(root, id)?;
    // Millimetres and the instance format's own precision, so the
    // source stays legible.
    let round = |v: f32, places: i32| {
        let k = 10f64.powi(places);
        (f64::from(v) * k).round() / k
    };
    let pinned = |c: &og_cook::cook::preview::Copy| {
        let [x, y, z, w] = c.rotation.map(|v| round(v, 5));
        serde_json::json!({
            "position": { "x": round(c.position[0], 3), "y": 0, "z": round(c.position[2], 3) },
            "quaternion": { "x": x, "y": y, "z": z, "w": w },
            "scale": round(c.scale, 4),
            "kind": c.kind,
            "tags": c.tags,
        })
    };
    let d2 = |c: &og_cook::cook::preview::Copy, x: f32, z: f32| {
        (c.position[0] - x).powi(2) + (c.position[2] - z).powi(2)
    };
    let edit = match (at, area) {
        (Some(p), None) => {
            let near = copies
                .iter()
                .filter(|c| d2(c, p[0], p[1]) <= within * within)
                .min_by(|a, b| d2(a, p[0], p[1]).total_cmp(&d2(b, p[0], p[1])))
                .ok_or_else(|| {
                    format!(
                        "{id} places no copy within {within} m of {}, {}",
                        p[0], p[1]
                    )
                })?;
            serde_json::json!({
                "kind": "pin",
                "clear": clear.unwrap_or(*radius.get(near.kind as usize).ok_or("scatter copy has no layer radius")?),
                "kinds": [near.kind],
                "pins": [pinned(near)],
            })
        }
        (None, Some(a)) => serde_json::json!({
            "kind": "pin",
            "area": { "kind": "circle", "centre": { "x": a[0], "y": a[1] }, "radius": a[2] },
            "clear": clear.unwrap_or(0.0),
            "pins": copies
                .iter()
                .filter(|c| d2(c, a[0], a[1]) <= a[2] * a[2])
                .map(pinned)
                .collect::<Vec<_>>(),
        }),
        _ => return Err("give one of --pin-at or --pin-area".into()),
    };
    Ok(edit)
}

use og_core::reflect::source::schemars::{self, JsonSchema};

#[derive(Clone, Debug, serde::Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewTerrainReq {
    /// Terrain asset ID or file path.
    pub id: String,
    /// Optional stage name to stop at.
    #[serde(default)]
    pub stage: Option<String>,
    /// Output directory for stage PNGs, `sheet.png`, and `preview.json`.
    #[serde(default)]
    pub out: Option<String>,
}

pub struct PreviewTerrainAction;

impl crate::action::Action for PreviewTerrainAction {
    type Req = PreviewTerrainReq;
    type Resp = serde_json::Value;

    const NAME: &'static str = "preview.terrain";
    const CLI_PATH: &'static str = "preview terrain";
    const SUMMARY: &'static str = "Render terrain generation stages and measurements";
    const SCOPE: crate::action::Scope = crate::action::Scope::Author;
    const POSITIONALS: &'static [crate::action::PositionalArg] = &[crate::action::PositionalArg {
        field: "id",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &crate::action::ProjectCtx,
        req: PreviewTerrainReq,
    ) -> Result<crate::action::ActionOutput<serde_json::Value>, crate::output_error::OgCliError>
    {
        use crate::output_error::OgCliError;
        use std::fmt::Write as _;

        let root = ctx.require_root()?;
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        let candidate = ctx.resolve_caller_path(&req.id);
        let asset = if candidate.is_file()
            && let Ok(rel) = candidate.strip_prefix(&root)
        {
            rel.to_string_lossy().replace('\\', "/")
        } else {
            req.id.clone()
        };
        let previews = root.join("og-out/gen-preview");
        let given = req.out.as_deref().map(|o| ctx.resolve_caller_path(o));
        if let Some(out) = &given
            && (out.starts_with(root.join("assets")) || out.starts_with(root.join("content")))
        {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                format!(
                    "{}: previews are for review, not sources: write them outside assets/ and content/",
                    out.display()
                ),
            ));
        }
        match &given {
            Some(out) => remove_preview(out, None),
            None => std::fs::read_dir(&previews)
                .into_iter()
                .flatten()
                .flatten()
                .try_for_each(|dir| {
                    remove_preview(&dir.path(), Some(asset.trim_start_matches("./")))
                }),
        }
        .map_err(|e| OgCliError::new("CLI_IO_ERROR", e))?;
        let preview = og_cook::cook::preview::terrain(&root, &asset, req.stage.as_deref())
            .map_err(|e| OgCliError::new("CLI_PREVIEW_ERROR", e))?;
        let id = preview.report["terrain"]
            .as_str()
            .unwrap_or("terrain")
            .to_owned();
        let out = given.unwrap_or_else(|| previews.join(id.replace('/', "_")));
        let mut cells = Vec::new();
        let mut written_images = Vec::new();
        for img in &preview.images {
            let path = out.join(&img.file);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", parent.display()))
                })?;
            }
            img.image
                .save(&path)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", path.display())))?;
            if path.extension().is_some_and(|e| e == "png") {
                written_images.push(path);
            }
            let (w, h) = img.image.dimensions();
            cells.push((
                contact_sheet::thumbnail(w, h, img.image.as_raw().clone()),
                img.label.clone(),
            ));
        }
        let sheet = out.join("sheet.png");
        contact_sheet::sheet(&cells, 4)
            .save(&sheet)
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", sheet.display())))?;
        written_images.push(sheet.clone());
        let mut report = preview.report;
        report["images"]
            .as_array_mut()
            .expect("the images' list")
            .push("sheet.png".into());
        let text = serde_json::to_string_pretty(&report)
            .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
        std::fs::write(out.join("preview.json"), text + "\n")
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", e.to_string()))?;

        let mut human = String::new();
        let f = &report["final"];
        let _ = writeln!(
            human,
            "{id}: {} x {} samples, heights {} to {} m, slope mean {} deg (p90 {}), {} stage(s) in {} ms",
            report["samples"][0],
            report["samples"][1],
            f["height"]["min"],
            f["height"]["max"],
            f["slope"]["mean"],
            f["slope"]["p90"],
            report["stages"].as_array().map_or(0, Vec::len),
            report["timings"]["stagesMs"],
        );
        for s in report["stages"].as_array().into_iter().flatten() {
            let _ = writeln!(
                human,
                "  {:<10} {:>9} ms  heights {} to {} m  change {}",
                s["stage"].as_str().unwrap_or(""),
                s["ms"],
                s["height"]["min"],
                s["height"]["max"],
                s.get("change").map_or("-".into(), |c| format!(
                    "net {} m, max {} m",
                    c["net"], c["maxAbs"]
                )),
            );
        }
        if let Some(c) = report["cliffs"].as_object() {
            let _ = writeln!(
                human,
                "  rock faces (cliffs, falls, river steps): {}, {} triangles, {} MB as cooked; {}",
                c["faces"],
                c["triangles"],
                c["megabytes"],
                og_cook::cook::preview::FEWER_CLIFFS
            );
        }
        for (k, river) in report["rivers"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let falls = river["falls"].as_array().map_or(&[][..], Vec::as_slice);
            let _ = writeln!(
                human,
                "  river {k}: {} m from x {} z {} to x {} z {}, {} to {} m wide, {} to {} m3/s, {}",
                river["length"],
                river["from"][0],
                river["from"][1],
                river["to"][0],
                river["to"][1],
                river["width"][0],
                river["width"][1],
                river["flow"][0],
                river["flow"][1],
                match falls.len() {
                    0 => "no falls".into(),
                    n if n > SHOWN => format!("{n} falls, the highest"),
                    n => format!("{n} fall(s)"),
                },
            );
            let mut falls: Vec<_> = falls.iter().collect();
            falls.sort_by(|a, b| {
                b["drop"]
                    .as_f64()
                    .partial_cmp(&a["drop"].as_f64())
                    .expect("finite")
            });
            for f in falls.into_iter().take(SHOWN) {
                let _ = writeln!(
                    human,
                    "    fall at x {} z {}: {} m high, {} m wide, {} m3/s",
                    f["at"][0], f["at"][1], f["drop"], f["width"], f["flow"],
                );
            }
        }
        for f in report["fedFalls"].as_array().into_iter().flatten() {
            let _ = writeln!(
                human,
                "  fall asked for at x {} z {}: {} m3/s added, {} at x {} z {}",
                f["lip"][0],
                f["lip"][1],
                f["added"],
                match f["from"].as_str() {
                    Some("edge") => "a river from beyond the terrain,",
                    _ => "a spring",
                },
                f["head"][0],
                f["head"][1],
            );
        }
        for l in report["dryLedges"].as_array().into_iter().flatten() {
            let _ = writeln!(
                human,
                "  no water falls at x {} z {}, a drop of {} m: {} m2 of ground drain over it, and a river starts at {} m2 (the water stage's `source`); its `falls` brings one here",
                l["at"][0], l["at"][1], l["drop"], l["drains"], l["source"],
            );
        }
        for (k, road) in report["roads"].as_array().into_iter().flatten().enumerate() {
            let steepest = &road["steepest"];
            let _ = writeln!(
                human,
                "  road {k}: {} m, steepest {:.0}% over 10 m from {} m along, at x {} z {}",
                road["length"],
                steepest["grade"].as_f64().unwrap_or(0.0) * 100.0,
                steepest["from"],
                steepest["x"],
                steepest["z"],
            );
            for c in road["crossings"].as_array().into_iter().flatten() {
                let _ = writeln!(
                    human,
                    "    {} {} to {} m along, at x {} z {}{}",
                    c["kind"].as_str().unwrap_or(""),
                    c["from"],
                    c["to"],
                    c["x"],
                    c["z"],
                    c.get("flow").map_or(String::new(), |flow| format!(
                        ": a river {} m wide, {} m deep, {flow} samples of flow",
                        c["width"], c["depth"]
                    )),
                );
            }
        }
        let _ = writeln!(human, "wrote {} ({})", out.display(), sheet.display());
        report["out"] = out.display().to_string().into();
        report["ok"] = serde_json::json!(true);
        Ok(crate::action::ActionOutput::new(report)
            .with_human(human)
            .with_images(written_images))
    }
}
