//! `og preview terrain <terrain> [--project <dir>] [--stage NAME|all] [--out DIR]
//! [--json]`: a generated terrain seen without a GPU or the game
//! (og-cook's `cook::preview`). The terrain is made as the cook makes it,
//! stage by stage, from the project's checked content; nothing is cooked
//! and no project file is written.
//!
//! It writes under `--out` (default `og-out/gen-preview/<id>/`, the id's
//! slashes as `_`):
//!
//! - `preview.json`: the terrain's samples, size, cell, sea level, land
//!   fraction, river length and height histogram; `final`, the cooked
//!   surface's heights (min, max, mean), volume above 0 m in m³ and slopes
//!   (mean, p50, p90, max, the shares under 5° `flat` and over 35°
//!   `steep`); `stages`, the same figures after each stage that ran
//!   (`noise` or `source`, `erosion`, `thermal`, `terraces`, `shore`,
//!   `rivers`, `channels`, `preserve`, `materials`, `edit`, `streets`)
//!   with its time in ms and its `change` from the stage before (net and
//!   mean metres per sample, the largest, volume in m³); each layer's
//!   coverage; each scatter projected onto it (points, per hectare, points
//!   outside or in holes); and the timings.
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
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::contact_sheet;

const USAGE: &str =
    "usage: og preview terrain <terrain> [--project <dir>] [--stage NAME|all] [--out DIR] [--json]";

pub fn preview(args: &[&str]) -> ExitCode {
    match render(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("og preview terrain: {e}");
            ExitCode::FAILURE
        }
    }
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

fn render(args: &[&str]) -> Result<(), String> {
    let (mut positional, mut stage, mut out, mut as_json) = (Vec::new(), None, None, false);
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        match a {
            "--stage" => stage = Some(it.next().ok_or(USAGE)?.to_string()),
            "--out" => out = Some(PathBuf::from(it.next().ok_or(USAGE)?)),
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            f if f.starts_with('-') => return Err(format!("unknown flag {f}\n{USAGE}")),
            _ => positional.push(a.to_string()),
        }
    }
    let (asset, dir) = match positional.as_slice() {
        [asset] => (asset.clone(), None),
        [asset, dir] => (asset.clone(), Some(dir.clone())),
        _ => return Err(USAGE.into()),
    };
    let start = std::path::absolute(dir.as_deref().unwrap_or(".")).map_err(|e| e.to_string())?;
    let root = start
        .ancestors()
        .find(|d| d.join("og-project.json").is_file())
        .ok_or_else(|| format!("{} is not under a project", start.display()))?
        .to_path_buf();
    // A path to the terrain's file counts from the working directory.
    let asset = match std::path::absolute(&asset)
        .ok()
        .filter(|p| p.is_file())
        .and_then(|p| p.strip_prefix(&root).ok().map(Path::to_path_buf))
    {
        Some(rel) => rel.to_string_lossy().replace('\\', "/"),
        None => asset,
    };
    let preview = og_cook::cook::preview::terrain(&root, &asset, stage.as_deref())?;
    let id = preview.report["terrain"]
        .as_str()
        .unwrap_or("terrain")
        .to_owned();
    let out = out.unwrap_or_else(|| root.join("og-out/gen-preview").join(id.replace('/', "_")));
    if out.starts_with(root.join("assets")) || out.starts_with(root.join("content")) {
        return Err(format!(
            "{}: previews are for review, not sources: write them outside assets/ and content/",
            out.display()
        ));
    }
    let mut cells = Vec::new();
    for img in &preview.images {
        let path = out.join(&img.file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        img.image
            .save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let (w, h) = img.image.dimensions();
        cells.push((
            contact_sheet::thumbnail(w, h, img.image.as_raw().clone()),
            img.label.clone(),
        ));
    }
    let sheet = out.join("sheet.png");
    contact_sheet::sheet(&cells, 4)
        .save(&sheet)
        .map_err(|e| format!("{}: {e}", sheet.display()))?;
    let mut report = preview.report;
    report["images"]
        .as_array_mut()
        .expect("the images' list")
        .push("sheet.png".into());
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::write(out.join("preview.json"), text + "\n").map_err(|e| e.to_string())?;
    if as_json {
        report["out"] = out.display().to_string().into();
        println!("{report}");
    } else {
        let f = &report["final"];
        println!(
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
            println!(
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
        println!("wrote {} ({})", out.display(), sheet.display());
    }
    Ok(())
}
