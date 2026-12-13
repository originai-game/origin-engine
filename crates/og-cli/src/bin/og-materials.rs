//! `og-materials <library.ts> [--json]` writes periodic maps from drawn
//! images, reporting seam measurements and rewriting only changed files.
//! Missing sources are listed after processing all available images.

#[path = "../commands/materials/library.rs"]
mod library;

use library::{asset_path, library};
use og_cook::cook::materials::{cache_key, hash, make};
use serde_json::{Value, json};
use std::process::ExitCode;

const HELP: &str = "Usage: og-materials <library.ts> [--json]
Write material maps under the owning module's assets/. Exit 1 if any source is missing.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|s| s == "-h" || s == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|s| s == "--json");
    let mut paths = args.iter().filter(|s| *s != "--json");
    let result = match (paths.next(), paths.next()) {
        (Some(path), None) if !path.starts_with('-') => make_all(path),
        _ => Err(HELP.to_string()),
    };
    match result {
        Ok((ok, report, human)) => {
            if json {
                println!("{report}");
            } else {
                print!("{human}");
            }
            if ok {
                return ExitCode::SUCCESS;
            }
        }
        Err(error) if json => println!("{}", json!({"ok": false, "error": error})),
        Err(error) => eprintln!("og-materials: {error}"),
    }
    ExitCode::FAILURE
}

fn make_all(path: &str) -> Result<(bool, Value, String), String> {
    use std::fmt::Write as _;
    let (rs, assets, root) = library(path)?;
    let cache = root.join(".og/materials");
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let (mut done, mut missing) = (Vec::new(), Vec::new());
    let mut human = String::new();
    for r in &rs {
        let src = asset_path(&assets, &r.source)?;
        let bytes = match std::fs::read(&src) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                missing.push(r.source.clone());
                continue;
            }
            Err(e) => return Err(format!("{}: {e}", src.display())),
        };
        let stamp_path = cache.join(format!("{}.json", cache_key(r, &bytes)));
        let stamp: Option<Value> = std::fs::read(&stamp_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        let intact = if let Some(s) = &stamp {
            let mut intact = s["report"].is_object();
            for id in r.destinations() {
                let path = asset_path(&assets, id)?;
                intact &= std::fs::read(&path).is_ok_and(|b| s["hashes"][id] == hash(&b));
            }
            intact
        } else {
            false
        };
        if intact {
            let mut report = stamp.expect("an intact stamp")["report"].clone();
            report["cached"] = true.into();
            report["written"] = json!([]);
            let _ = writeln!(human, "{}: cached (outputs verified)", r.material);
            done.push(report);
            continue;
        }
        let m = make(r, &bytes)?;
        let mut written = Vec::new();
        let mut hashes = serde_json::Map::new();
        for (id, data) in &m.files {
            let out = asset_path(&assets, id)?;
            hashes.insert(id.clone(), hash(data).into());
            if std::fs::read(&out).ok().as_deref() != Some(data.as_slice()) {
                if let Some(dir) = out.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                }
                std::fs::write(&out, data).map_err(|e| format!("{}: {e}", out.display()))?;
                written.push(id.clone());
            }
        }
        let _ = writeln!(
            human,
            "{}: {} x {} ({:.0} x {:.0} texels per metre), seam {:.4} -> {:.4} (inside {:.4}), {}",
            r.material,
            m.width,
            m.height,
            m.density[0],
            m.density[1],
            m.seam_before,
            m.seam_after,
            m.interior,
            if written.is_empty() {
                "unchanged".to_string()
            } else {
                format!("wrote {}", written.join(", "))
            }
        );
        let report = json!({
            "material": r.material, "width": m.width, "height": m.height,
            "density": m.density, "seamBefore": m.seam_before, "seamAfter": m.seam_after,
            "interior": m.interior,
            "files": m.files.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            "written": written,
            "cached": false,
        });
        std::fs::write(
            stamp_path,
            serde_json::to_vec(&json!({ "report": report, "hashes": hashes }))
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        done.push(report);
    }
    for s in &missing {
        let _ = writeln!(
            human,
            "missing: assets/{s} (not drawn yet: `og brief materials` lists it)"
        );
    }
    let ok = missing.is_empty();
    Ok((
        ok,
        json!({ "ok": ok, "made": done, "missing": missing }),
        human,
    ))
}
