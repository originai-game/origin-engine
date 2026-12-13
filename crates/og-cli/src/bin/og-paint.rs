//! Offline sprite export. The generated declaration is ordinary author TS;
//! keep it in content/ and the unprocessed original outside assets/.

use og_cook::cook::conform::paint_sprite;
use serde_json::{Value, json};
use std::{fs, path::Path, process::ExitCode};

const HELP: &str = "Usage: og-paint <source> assets/<sprite>.png [--json]
Run from a project root. Apply project.ts's look to a single sprite, not a sheet.
Writes a new PNG (never replaces different bytes). Save the printed file.import
declaration under content/ to skip repeat processing. No index or rotations.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|s| s == "-h" || s == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|s| s == "--json");
    let mut paths = args.iter().filter(|s| *s != "--json");
    let result = match (paths.next(), paths.next(), paths.next()) {
        (Some(src), Some(dst), None) if !src.starts_with('-') => export(src, dst),
        _ => Err(HELP.into()),
    };
    match result {
        Ok(report) => {
            if json {
                println!("{report}");
            } else {
                eprintln!(
                    "{}: {}x{}",
                    report["output"], report["width"], report["height"]
                );
                print!("{}", report["declaration"].as_str().unwrap());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if json {
                println!("{}", json!({"ok": false, "error": error}));
            } else {
                eprintln!("og-paint: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

fn export(src: &str, dst: &str) -> Result<Value, String> {
    if !dst.starts_with("assets/") || !dst.ends_with(".png") {
        return Err("expected assets/<sprite>.png".into());
    }
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let out = og_author::source_path::editable(&root, dst).map_err(|e| e.to_string())?;
    let source = Path::new(src)
        .canonicalize()
        .map_err(|e| format!("{src}: {e}"))?;
    if out.canonicalize().is_ok_and(|p| p == source) {
        return Err("the source and painted PNG must be different files".into());
    }
    let bytes = fs::read(source).map_err(|e| format!("{src}: {e}"))?;
    let sprite = paint_sprite(&root, &bytes)?;
    let written = match fs::read(&out) {
        Ok(old) if old == sprite.png => false,
        Ok(_) => return Err(format!("{dst} exists; choose a new destination")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
            use std::io::Write;
            let mut file = fs::File::create_new(out).map_err(|e| format!("{dst}: {e}"))?;
            file.write_all(&sprite.png)
                .map_err(|e| format!("{dst}: {e}"))?;
            true
        }
        Err(e) => return Err(format!("{dst}: {e}")),
    };
    let declaration = sprite.declaration(dst);
    Ok(
        json!({"ok": true, "output": dst, "written": written, "width": sprite.width,
        "height": sprite.height, "steps": sprite.steps, "declaration": declaration}),
    )
}
