//! `og preview style`: the standard review gallery of the UI styles. Every
//! fixture of every built-in component, control and screen (the shell's
//! screens among them), each on its declared ground, and every component
//! of the game's own that exports `fixtures`, under each style: the
//! engine's default pack and the game's own (`content/styles/<name>.ts`,
//! as `base/styles/<name>`). Each size is shot on the key art and, with
//! `--no-art` or by default as well, on each style's fallback ground. It
//! runs packages/engine/src/node/gallery.ts once per size and ground into
//! `<out>/<art|noart>-<WxH>/` (default `<project>/og-out/style-review`)
//! with an `index.html` each and a `defects.txt` (a mount that threw, a
//! glyph no face draws, a raw string key, a broken word, text under the
//! contrast bar), and an `index.html` over all of them. A run draws on the
//! GPU og finds. It exits 0 when every run drew without defects, 1 when
//! one found a defect, 2 when one could not run.

use crate::project;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const DEFAULT_SIZES: &str = "1280x720,720x1280";

pub fn run(args: &[&str]) -> ExitCode {
    match review(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("og preview style: {e}");
            ExitCode::from(2)
        }
    }
}

fn review(args: &[&str]) -> Result<ExitCode, String> {
    let mut root = ".";
    let (mut styles, mut only, mut out) = (None, None, None);
    let mut sizes = DEFAULT_SIZES;
    let mut grounds: &[bool] = &[true, false];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().copied().ok_or(format!("{a} takes a value"));
        match *a {
            "--json" => {}
            "--styles" => styles = Some(value()?),
            "--only" => only = Some(value()?),
            "--sizes" => sizes = value()?,
            "--out" => out = Some(value()?),
            "--no-art" => grounds = &[false],
            "--art" => grounds = &[true],
            a if a.starts_with('-') => return Err(format!("unknown option `{a}`")),
            a => root = a,
        }
    }
    let root = std::fs::canonicalize(root).map_err(|e| format!("{root}: {e}"))?;
    if !root.join("og-project.json").is_file() {
        return Err(format!("{}: no og-project.json", root.display()));
    }
    let package = project::engine_package(Some(&root)).ok_or(project::NO_ENGINE)?;
    let out: PathBuf = match out {
        Some(o) => std::env::current_dir().unwrap_or_default().join(o),
        None => root.join("og-out").join("style-review"),
    };
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let og = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut worst = 0u8;
    let mut runs = Vec::new();
    for size in sizes.split(',').filter(|s| !s.is_empty()) {
        for &art in grounds {
            let name = format!("{}-{size}", if art { "art" } else { "noart" });
            let dir = out.join(&name);
            let mut cmd = project::bun(&package, "src/node/gallery.ts");
            cmd.arg("--og").arg(&og).arg("--project").arg(&root);
            cmd.args(["--size", size]).arg("--out").arg(&dir);
            if !art {
                cmd.arg("--no-art");
            }
            for (flag, v) in [("--packs", styles), ("--only", only)] {
                if let Some(v) = v {
                    cmd.args([flag, v]);
                }
            }
            println!("og preview style: {name}");
            let code = cmd
                .status()
                .map_err(|e| format!("bun: {e}"))?
                .code()
                .unwrap_or(2);
            worst = worst.max(code.clamp(0, 2) as u8);
            runs.push((name, code));
        }
    }
    let escape_html = |s: &str| -> String {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&#39;"),
                _ => out.push(ch),
            }
        }
        out
    };
    let links: String = runs
        .iter()
        .map(|(n, c)| {
            let state = match c {
                0 => "no defects",
                1 => "defects (defects.txt)",
                _ => "did not run",
            };
            let safe = escape_html(n);
            format!("<li><a href=\"{safe}/index.html\">{safe}</a>: {state}</li>")
        })
        .collect();
    let index = out.join("index.html");
    std::fs::write(
        &index,
        format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Style review</title><ul>{links}</ul>\n"
        ),
    )
    .map_err(|e| e.to_string())?;
    println!("og preview style: {}", rel(&index));
    println!(
        "{}",
        serde_json::json!({"out":out,"index":index,"runs":runs})
    );
    Ok(ExitCode::from(worst))
}

fn rel(p: &Path) -> String {
    let here = std::env::current_dir().unwrap_or_default();
    p.strip_prefix(&here).unwrap_or(p).display().to_string()
}
