//! `og brief materials <library.ts> [--json]` lists the art requests and
//! source paths relative to the owning module's assets/. The platform draws
//! the images; `og-materials` writes maps from them offline.

mod library;

use library::{asset_path, library};
use og_cook::cook::materials::hash;
use serde_json::json;

pub(crate) fn brief_data(path: &str) -> Result<(serde_json::Value, String), String> {
    use std::fmt::Write as _;
    let (rs, assets, root) = library(path)?;
    let package = crate::project::engine_package(Some(&root)).ok_or(crate::project::NO_ENGINE)?;
    let script = [
        package.join("knowledge/scripts/brief.ts"),
        package.join("../knowledge/scripts/brief.ts"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .ok_or("engine package has no knowledge/scripts/brief.ts")?;
    let mut list = Vec::new();
    let mut human = String::new();
    for r in &rs {
        asset_path(&assets, &r.source)?;
        // Use the one public artBrief, including the project's look and
        // accepted style. Never keep a second prompt builder in Rust.
        let span = r.tile[0].max(r.tile[1]);
        let aspect = r
            .tile
            .map(|v| ((v / span * 1_000_000.0).round() as u64).max(1));
        let output = std::process::Command::new("bun")
            .arg(&script)
            .args([r.kind, &r.subject, "--project"])
            .arg(&root)
            .args([
                "--metres",
                &r.tile[0].to_string(),
                "--aspect",
                &format!("{}:{}", aspect[0], aspect[1]),
                "--json",
            ])
            .output()
            .map_err(|e| format!("{}: {e}", crate::project::NO_BUN))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        let art: serde_json::Value =
            serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
        let _ = writeln!(
            human,
            "{} -> assets/{}\n{}\n",
            r.material,
            r.source,
            art["prompt"].as_str().unwrap_or("")
        );
        let request_hash = hash(&serde_json::to_vec(&art).map_err(|e| e.to_string())?);
        list.push(json!({ "material": r.material, "source": r.source, "tile": r.tile, "requestHash": request_hash, "brief": art }));
    }
    if rs.is_empty() {
        let _ = writeln!(human, "og materials: no material states a brief");
    }
    Ok((json!({ "ok": true, "requests": list }), human))
}
