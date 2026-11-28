//! `og api gen [--wiki]` and `og api check`: the IDL's generated files
//! (crates/og-api/README.md), including the wiki the knowledge package ships
//! (`packages/knowledge/wiki/`), and the look presets flattened by og-cook
//! for its art brief (`packages/knowledge/presets/`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// `og api gen [--wiki] [--root <dir>]` or `og api check [--root <dir>]`.
pub fn run(args: &[&str]) -> ExitCode {
    match args {
        ["gen", rest @ ..] => {
            let wiki = rest.contains(&"--wiki");
            let rest: Vec<&str> = rest.iter().copied().filter(|a| *a != "--wiki").collect();
            match root_option(&rest) {
                Ok(root) => api_gen(&root, wiki),
                Err(code) => code,
            }
        }
        [cmd @ ("find" | "show" | "list"), rest @ ..] => crate::api_lookup::run(cmd, rest),
        ["check", rest @ ..] => {
            let list = rest.contains(&"--budget");
            let rest: Vec<&str> = rest.iter().copied().filter(|a| *a != "--budget").collect();
            match root_option(&rest) {
                Ok(root) => {
                    let drift = api_check(&root);
                    let budget = api_budget(&root, list);
                    if drift == ExitCode::SUCCESS {
                        budget
                    } else {
                        drift
                    }
                }
                Err(code) => code,
            }
        }
        _ => {
            eprintln!(
                "og api: expected `og api find`, `og api show`, `og api list`, `og api gen` or `og api check`; run `og --help` for the options."
            );
            ExitCode::from(2)
        }
    }
}

/// `--root <dir>`, or the nearest ancestor of the current directory that holds the IDL.
fn root_option(rest: &[&str]) -> Result<PathBuf, ExitCode> {
    match rest {
        [] => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            crate::find_root(&cwd).ok_or_else(|| {
                eprintln!(
                    "og api: no {} above {}; run inside the engine repository or pass --root <dir>.",
                    og_idl::IDL_PATH,
                    cwd.display()
                );
                ExitCode::from(2)
            })
        }
        ["--root", dir] => Ok(PathBuf::from(dir)),
        _ => {
            eprintln!(
                "og api: unexpected arguments `{}`; the options are --root <dir> (and --wiki for `og api gen`).",
                rest.join(" ")
            );
            Err(ExitCode::from(2))
        }
    }
}

/// Writes every generated file, or with `wiki` only the wiki pages, and
/// removes wiki pages the IDL no longer generates (a deleted module's page).
fn api_gen(root: &Path, wiki: bool) -> ExitCode {
    // The flattened look presets the art brief reads.
    if !wiki {
        let presets = match presets(root) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("og api gen: {e}");
                return ExitCode::FAILURE;
            }
        };
        for (path, text) in &presets.files {
            if std::fs::read_to_string(root.join(path)).ok().as_deref() != Some(text.as_str()) {
                if let Err(e) = std::fs::create_dir_all(root.join(PRESETS_DIR))
                    .and_then(|()| std::fs::write(root.join(path), text))
                {
                    eprintln!("og api gen: cannot write {path}: {e}");
                    return ExitCode::FAILURE;
                }
                println!("wrote {path}");
            }
        }
        for path in &presets.stale {
            let stale = root.join(path);
            let removed = if stale.is_dir() {
                std::fs::remove_dir_all(&stale)
            } else {
                std::fs::remove_file(&stale)
            };
            if let Err(e) = removed {
                eprintln!("og api gen: cannot remove the stale preset {path}: {e}");
                return ExitCode::FAILURE;
            }
            println!("removed {path}");
        }
    }
    let api = match og_idl::read(&root.join(og_idl::IDL_PATH)) {
        Ok(api) => api,
        Err(e) => {
            eprint!("og api gen: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut files = if wiki {
        og_idl::generate_wiki(&api)
    } else {
        og_idl::generate(&api)
    };
    match reference_pages(root) {
        Ok(extra) => og_idl::extend(&mut files, &extra),
        Err(e) => {
            eprintln!("og api gen: {e}");
            return ExitCode::FAILURE;
        }
    }
    if !wiki {
        match author_declarations() {
            Ok(file) => files.push(file),
            Err(e) => {
                eprintln!("og api gen: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let write = |files: &[og_idl::Generated]| -> Result<Vec<String>, ExitCode> {
        og_idl::write(root, files)
            .map(|w| w.into_iter().map(str::to_string).collect())
            .map_err(|e| {
                eprintln!("og api gen: cannot write under {}: {e}", root.display());
                ExitCode::FAILURE
            })
    };
    // The IDL's files first: the UI declarations are emitted by type-checking
    // src/ui against them (types/index.d.ts, src/generated/calls.ts), so a
    // stale copy of either never blocks its own regeneration.
    let mut written = match write(&files) {
        Ok(w) => w,
        Err(code) => return code,
    };
    if !wiki {
        let ui = match ui_declarations(root) {
            Ok(ui) => ui,
            Err(e) => {
                eprintln!("og api gen: {e}");
                return ExitCode::FAILURE;
            }
        };
        match write(&ui) {
            Ok(w) => written.extend(w),
            Err(code) => return code,
        }
        files.extend(ui);
    }
    for path in &written {
        println!("wrote {path}");
    }
    // Unchanged files keep their modification time, so cargo rebuilds only
    // the crates whose generated Rust changed.
    println!(
        "{} of {} generated files unchanged",
        files.len() - written.len(),
        files.len()
    );
    // Pages the IDL no longer generates, at any depth (a deleted module's
    // page and its items' pages, a removed type's page).
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    let mut found = Vec::new();
    walk(&root.join(og_idl::WIKI_DIR), &mut found);
    let mut stale: Vec<PathBuf> = found
        .into_iter()
        .filter(|p| {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/");
            !files.iter().any(|f| f.path == rel)
        })
        .collect();
    stale.sort();
    for p in stale {
        if let Err(e) = std::fs::remove_file(&p) {
            eprintln!(
                "og api gen: cannot remove the stale page {}: {e}",
                p.display()
            );
            return ExitCode::FAILURE;
        }
        println!("removed {}", p.display());
    }
    // The ignored TS build output must exist before the package is checked,
    // including when this command runs in a fresh checkout with a cached og.
    let identity = std::process::Command::new("bun")
        .arg(root.join("scripts/build-identity.ts"))
        .arg(root)
        .output();
    match identity {
        Ok(output) if output.status.success() => {}
        Ok(output) => {
            eprint!(
                "og api gen: build identity: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("og api gen: build identity: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// `@origingame/engine/ui`'s declarations (`og_idl::ui_declarations`), emitted
/// with the tsrs `og check` uses.
fn ui_declarations(root: &Path) -> Result<Vec<og_idl::Generated>, String> {
    let tsrs = crate::commands::check::locate_tsrs(Some(&root.join("packages/engine")))?
        .ok_or_else(|| crate::commands::check::NO_TSRS.to_string())?;
    og_idl::ui_declarations(root, &tsrs.path)
}

/// Where `og api gen` writes the flattened look presets: the knowledge
/// package's `presets/` (og-cook's `look::preset_documents`).
const PRESETS_DIR: &str = "packages/knowledge/presets";

/// The preset files `og api gen` writes, as (path, text), and the files
/// under [`PRESETS_DIR`] it no longer writes.
struct Presets {
    files: Vec<(String, String)>,
    stale: Vec<String>,
}

fn presets(root: &Path) -> Result<Presets, String> {
    let files: Vec<(String, String)> = og_cook::cook::look::preset_documents()?
        .into_iter()
        .map(|(name, text)| (format!("{PRESETS_DIR}/{name}"), text))
        .collect();
    let mut stale: Vec<String> = std::fs::read_dir(root.join(PRESETS_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| format!("{PRESETS_DIR}/{}", e.file_name().to_string_lossy()))
        .filter(|p| !files.iter().any(|(f, _)| f == p))
        .collect();
    stale.sort();
    Ok(Presets { files, stale })
}

/// Small reference pages, not author manuals: fields come from the checked
/// input schemas and props from the components' own TypeScript declarations.
fn reference_pages(root: &Path) -> Result<Vec<og_idl::Generated>, String> {
    let mut files = Vec::new();
    let mut index = String::from(
        "<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->\n\n# File and component reference\n\n",
    );
    for (kind, entries) in [
        ("file", og_cook::cook::file_types::entries()?),
        ("component", crate::ui_components::entries(root)?),
        ("behavior", crate::ui_components::behaviors(root)?),
    ] {
        for (name, body) in entries {
            let query = if kind == "file" {
                format!("file:{name}")
            } else {
                name.clone()
            };
            let path = format!("reference/{kind}-{name}.md");
            index.push_str(&format!("- [`{query}`]({path})\n"));
            files.push(og_idl::Generated {
                path: format!("{}/{path}", og_idl::WIKI_DIR),
                contents: format!("<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->\n\n<a id=\"{kind}-{name}\"></a>\n### `{query}`\n\n{body}"),
            });
        }
    }
    let packs = super::ui::extensions::vfx_catalogue(root)?;
    files.push(og_idl::Generated {
        path: "packages/knowledge/vfx/catalogue.json".into(),
        contents: serde_json::to_string_pretty(&packs).map_err(|e| e.to_string())? + "\n",
    });
    for pack in &packs {
        let name = &pack.manifest.name;
        let path = format!("reference/vfx-{name}.md");
        index.push_str(&format!("- [`og vfx add {name}`]({path})\n"));
        let mut body = format!(
            "<!-- Generated from crates/og-api/api.ogt and checked effect pack catalogues by og api gen. -->\n\n<a id=\"pack-{name}\"></a>\n### `vfx:{name}`\n\n{} {} pack. Install with `og vfx add {name}`; list every effect with `og vfx list`.\n\n",
            pack.manifest.description,
            if pack.bundled {
                "Bundled"
            } else {
                "Downloadable"
            }
        );
        for effect in &pack.effects {
            let path = effect["path"]
                .as_str()
                .ok_or("effect catalogue entry has no path")?
                .trim_start_matches("content/")
                .trim_end_matches(".ts");
            let title = effect["title"].as_str().unwrap_or(path);
            let category = effect["category"].as_str().unwrap_or("effect");
            let keywords = effect["keywords"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            body.push_str(&format!("<a id=\"vfx-{}\"></a>\n### `base/vfx/{name}/{path}`\n\n{title}: {category} effect in the {name} pack ({keywords}). Install with `og vfx add {name}`, then preview with `og vfx preview base/vfx/{name}/{path} --no-cost`.\n\n", path.replace('/', "-")));
        }
        files.push(og_idl::Generated {
            path: format!("{}/{path}", og_idl::WIKI_DIR),
            contents: body,
        });
    }
    files.push(og_idl::Generated {
        path: format!("{}/reference.md", og_idl::WIKI_DIR),
        contents: index,
    });
    Ok(files)
}

/// The description budget (`og_idl::budget`): a summary, or with `--budget`
/// every description over it; a failure when more are over than the backlog.
fn api_budget(root: &Path, list: bool) -> ExitCode {
    use og_idl::budget::{BACKLOG, FIELD, ITEM, over};
    let Ok(api) = og_idl::read(&root.join(og_idl::IDL_PATH)) else {
        return ExitCode::FAILURE;
    };
    let over = over(&api);
    let items = over.iter().filter(|o| o.budget == ITEM).count();
    if list {
        for o in &over {
            let (part, line) = api.locate(o.line);
            println!(
                "{part}:{line}: {} has {} characters of {}",
                o.entry, o.chars, o.budget
            );
        }
    }
    println!(
        "og api check: {} description(s) over budget ({items} over {ITEM} characters for modules, functions and types; {} over {FIELD} for fields, parameters and the rest), backlog {BACKLOG}{}",
        over.len(),
        over.len() - items,
        if list || over.is_empty() {
            ""
        } else {
            "; `og api check --budget` lists them"
        }
    );
    if over.len() > BACKLOG {
        eprintln!(
            "og api check: more descriptions are over budget than the backlog of {BACKLOG}: keep each entry's description focused on its contract (crates/og-idl/src/budget.rs states the rule)"
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn author_declarations() -> Result<og_idl::Generated, String> {
    Ok(og_idl::Generated {
        path: "packages/engine/types/author-inputs.d.ts".into(),
        contents: og_cook::cook::source_schemas::declarations()?,
    })
}

fn api_check(root: &Path) -> ExitCode {
    let presets = match presets(root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("og api check: {e}");
            return ExitCode::FAILURE;
        }
    };
    let stale: Vec<og_idl::Drift> = presets
        .files
        .into_iter()
        .filter(|(path, text)| {
            std::fs::read_to_string(root.join(path)).ok().as_deref() != Some(text.as_str())
        })
        .map(|(path, _)| og_idl::Drift::Differs { path, line: 1 })
        .chain(presets.stale.into_iter().map(og_idl::Drift::Unexpected))
        .collect();
    let mut ui = match ui_declarations(root) {
        Ok(ui) => ui,
        Err(e) => {
            eprintln!("og api check: {e}");
            return ExitCode::FAILURE;
        }
    };
    match author_declarations() {
        Ok(file) => ui.push(file),
        Err(e) => {
            eprintln!("og api check: {e}");
            return ExitCode::FAILURE;
        }
    }
    match reference_pages(root) {
        Ok(files) => ui.extend(files),
        Err(e) => {
            eprintln!("og api check: {e}");
            return ExitCode::FAILURE;
        }
    }
    match og_idl::check(root, &ui).map(|d| stale.into_iter().chain(d).collect::<Vec<_>>()) {
        Err(e) => {
            eprint!("og api check: {e}");
            ExitCode::FAILURE
        }
        Ok(drift) if drift.is_empty() => {
            println!(
                "og api check: the generated files match {}.",
                og_idl::IDL_PATH
            );
            ExitCode::SUCCESS
        }
        Ok(drift) => {
            eprintln!(
                "og api check: {} file(s) differ from what {} generates:",
                drift.len(),
                og_idl::IDL_PATH
            );
            for d in &drift {
                eprintln!("  {d}");
            }
            ExitCode::FAILURE
        }
    }
}
