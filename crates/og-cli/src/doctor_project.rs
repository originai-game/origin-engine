//! Cooked asset facts for `og check` and inspection. Reads the last cook
//! report against today's project budgets without cooking or measuring layout.
//! Authored budgets are warnings; invalid inputs and device limits are errors.

use og_cook::cook::stats::{self, Budgets};
use serde_json::{Value, json};
use std::path::Path;

fn finding(severity: &str, code: &str, message: String, fix: &str) -> Value {
    json!({ "severity": severity, "code": code, "message": message, "fix": fix })
}

/// The findings for the project at `root`.
pub fn findings(root: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    let budgets = match crate::cook::budgets(root) {
        Ok(b) => b,
        Err(e) => {
            out.push(finding(
                "error",
                "budgets",
                e,
                "fix the budgets object in project.ts",
            ));
            Budgets::default()
        }
    };
    let path = root.join(crate::cook::COOK_REPORT);
    let report: Value = match std::fs::read_to_string(&path) {
        Ok(t) => match serde_json::from_str(&t) {
            Ok(v) => v,
            Err(e) => {
                out.push(finding(
                    "error",
                    "report-unreadable",
                    format!("{}: {e}", path.display()),
                    "run `og cook --report` to refresh asset facts",
                ));
                return out;
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            out.push(finding(
                "info",
                "no-report",
                format!(
                    "{} has no cook report ({})",
                    root.display(),
                    crate::cook::COOK_REPORT
                ),
                "run `og cook --report` to collect asset facts",
            ));
            return out;
        }
        Err(e) => {
            out.push(finding(
                "error",
                "report-unreadable",
                format!("{}: {e}", path.display()),
                "make the cook report readable, or run `og cook --report` to refresh asset facts",
            ));
            return out;
        }
    };
    // A cook after the report: its numbers may be old.
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if let (Some(r), Some(c)) = (
        modified(&path),
        modified(&root.join("cooked").join(og_cook::runtime::MANIFEST)),
    ) && c > r
    {
        out.push(finding(
            "warning",
            "stale-report",
            "cooked/ changed after the cook report was written".into(),
            "run `og cook --report` to refresh asset facts",
        ));
    }
    for a in report["assets"].as_array().into_iter().flatten() {
        let source = a["source"].as_str().unwrap_or("");
        if let Some(e) = a["error"].as_str() {
            let mut f = finding(
                "error",
                "cook-failed",
                format!("{source}: {e}"),
                "fix the source asset",
            );
            f["asset"] = json!(source);
            out.push(f);
        }
        for u in a["unread"].as_array().into_iter().flatten() {
            let mut f = finding(
                "warning",
                "unreadable-output",
                u.as_str().unwrap_or("").to_string(),
                "cook again; if it persists the cooked blob is damaged",
            );
            f["asset"] = json!(source);
            out.push(f);
        }
        // Warnings (a model's raycast BVH past budgets.bvhShare), read
        // again with the budgets of now, as the flags are.
        for w in stats::asset_warnings(a, &budgets) {
            let mut f = finding(
                "warning",
                "bvh-share",
                w["message"].as_str().unwrap_or("").to_string(),
                "set `options: { raycast: false }` in the model's file.import declaration if nothing raycasts against it, or raise budgets.bvhShare in project.ts",
            );
            f["asset"] = json!(source);
            for k in ["budget", "limit", "value"] {
                f[k] = w[k].clone();
            }
            out.push(f);
        }
        for fl in stats::asset_flags(a, &budgets) {
            // Budgets are reported numbers, not gates; only the texture size is a
            // device limit (the budget's size, cook/pipeline/stats.rs `Budgets`).
            let severity = if fl["budget"].as_str() == Some("textureSize") {
                "error"
            } else {
                "warning"
            };
            let mut f = finding(
                severity,
                "over-budget",
                fl["message"].as_str().unwrap_or("").to_string(),
                fix_for(fl["budget"].as_str().unwrap_or("")),
            );
            f["asset"] = json!(source);
            for k in ["budget", "limit", "value"] {
                f[k] = fl[k].clone();
            }
            out.push(f);
        }
    }
    // Scenes that draw unbaked (static models or light volumes without a
    // matching bake).
    for (scene, reason) in crate::bake_lightmaps::status(root) {
        let mut f = finding(
            "warning",
            "unbaked",
            format!("{reason}: it renders unbaked"),
            "run `og bake lightmaps` in the project",
        );
        f["asset"] = json!(scene);
        out.push(f);
    }
    // Baked reflection probes whose room changed since (`og bake probes`).
    let code = crate::bake_probes::code_hash(root);
    for (probe, reason) in og_cook::cook::probes::status(root, code) {
        let mut f = finding(
            "warning",
            "stale-probe",
            format!("{reason}: it draws its own capture on first use"),
            "run `og bake probes` in the project again, with the commands that reach the probe",
        );
        f["asset"] = json!(probe);
        out.push(f);
    }
    for fl in stats::total_flags(&report, &budgets) {
        let mut f = finding(
            "warning",
            "over-budget",
            fl["message"].as_str().unwrap_or("").to_string(),
            fix_for(fl["budget"].as_str().unwrap_or("totalBytes")),
        );
        for k in ["budget", "limit", "value"] {
            f[k] = fl[k].clone();
        }
        out.push(f);
    }
    out
}

fn fix_for(budget: &str) -> &'static str {
    match budget {
        "triangles" | "vertices" => {
            "decimate the model in its source, or raise budgets.triangles/vertices in project.ts"
        }
        "textureSize" => "resize the image in its source, or raise budgets.textureSize",
        "bones" => "reduce the skin's joints in its source, or raise budgets.bones",
        "clips" => "split the clips across models, or raise budgets.clips",
        "assetBytes" => "reduce the asset's content, or raise budgets.assetBytes",
        "soundSeconds" => "shorten the sound in its source, or raise budgets.soundSeconds",
        "videoSeconds" => "shorten the video in its source, or raise budgets.videoSeconds",
        "navPolygons" => {
            "raise the navmesh's cellSize or maxError, narrow its bounds, or raise budgets.navPolygons"
        }
        "sceneEntities" => "split the scene, or raise budgets.sceneEntities",
        "emitterParticles" => {
            "lower the emitter's max_particles (or its rate), or raise budgets.emitterParticles"
        }
        "gpuBytes" => {
            "resize the largest textures, cook them compressed (not rgba8), stream levels in groups (og.stream), or raise budgets.gpuBytes"
        }
        _ => "reduce the project's assets, or raise budgets.totalBytes",
    }
}
