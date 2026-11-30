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
            let no_examples = rest.contains(&"--no-examples");
            let rest: Vec<&str> = rest
                .iter()
                .copied()
                .filter(|a| *a != "--budget" && *a != "--no-examples")
                .collect();
            match root_option(&rest) {
                Ok(root) => {
                    let drift = api_check(&root, !no_examples);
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
    match reference_pages(root, &files) {
        Ok(extra) => og_idl::extend(&mut files, &extra),
        Err(e) => {
            eprintln!("og api gen: {e}");
            return ExitCode::FAILURE;
        }
    }
    if !wiki {
        files.push(crate::spec::launcher_project_inputs());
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
/// Every worked example ([`examples`]) is added to its file kind's page and
/// to the page of each function in `idl` (the IDL's generated wiki) it calls;
/// a function page with an example is returned in full, replacing the IDL's.
fn reference_pages(
    root: &Path,
    idl: &[og_idl::Generated],
) -> Result<Vec<og_idl::Generated>, String> {
    let examples = examples(root)?;
    let mut files = Vec::new();
    let prefix = format!("{}/", og_idl::WIKI_DIR);
    for page in idl {
        let Some((module, name)) = page
            .path
            .strip_prefix(&prefix)
            .and_then(|p| p.strip_suffix(".md"))
            .and_then(|p| p.split_once("/fn-"))
        else {
            continue;
        };
        let call = format!("{module}.{name}(");
        let shown: String = examples
            .iter()
            .filter(|e| e.source.contains(&call))
            .map(|e| e.text.as_str())
            .collect();
        if !shown.is_empty() {
            files.push(og_idl::Generated {
                path: page.path.clone(),
                contents: format!("{}\n{shown}", page.contents.trim_end()),
            });
        }
    }
    let mut index = String::from(
        "<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->\n\n# File and component reference\n\n",
    );
    let components = crate::ui_components::entries(root)?;
    let catalogues = crate::api_lookup::catalogue::pages(root, idl, &components)?;
    for (kind, entries) in [
        ("file", og_cook::cook::file_types::entries()?),
        ("component", components),
        ("behavior", crate::ui_components::behaviors(root)?),
    ] {
        for (name, mut body) in entries {
            if kind == "file" {
                let shown: String = examples
                    .iter()
                    .filter(|e| e.factory == name)
                    .map(|e| e.text.as_str())
                    .collect();
                body = body.replacen("Checked `file[", &format!("{shown}Checked `file["), 1);
            }
            let query = if kind == "file" {
                format!("file:{name}")
            } else {
                name.clone()
            };
            let path = format!("reference/{kind}-{name}.md");
            index.push_str(&format!("- [`{query}`]({path})\n"));
            files.push(og_idl::Generated {
                path: format!("{}/{path}", og_idl::WIKI_DIR),
                contents: format!("<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->\n\n<a id=\"{kind}-{name}\"></a>\n### `{query}`\n\n{body}"),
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
        index.push_str(&format!("- [`vfx:{name}`]({path})\n"));
        let mut body = format!(
            "<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->\n\n<a id=\"vfx-{name}\"></a>\n### `vfx:{name}`\n\n{} {} pack. Install with `og add vfx {name}`; list effects with `og api list --kind vfx`.\n\n",
            pack.manifest.description,
            if pack.bundled {
                "Bundled"
            } else {
                "Downloadable"
            }
        );
        body.push_str(&format!(
            "```json\n{}\n```\n\n",
            serde_json::to_string_pretty(pack).map_err(|e| e.to_string())?
        ));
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
            body.push_str(&format!("<a id=\"vfx-{}\"></a>\n### `base/vfx/{name}/{path}`\n\n{title}: {category} effect in the {name} pack ({keywords}). Install with `og add vfx {name}`, then preview with `og preview vfx base/vfx/{name}/{path} --no-cost`.\n\n", path.replace('/', "-")));
        }
        files.push(og_idl::Generated {
            path: format!("{}/{path}", og_idl::WIKI_DIR),
            contents: body,
        });
    }
    for page in catalogues {
        let path = page
            .path
            .strip_prefix(&format!("{}/", og_idl::WIKI_DIR))
            .unwrap_or(&page.path);
        for entry in og_idl::search::entries(path.trim_end_matches(".md"), &page.contents) {
            index.push_str(&format!("- [`{}`]({path}) ({})\n", entry.name, entry.kind));
        }
        files.push(page);
    }
    files.push(og_idl::Generated {
        path: format!("{}/reference.md", og_idl::WIKI_DIR),
        contents: index,
    });
    Ok(files)
}

/// The worked examples' project: one content file per example.
const EXAMPLES_DIR: &str = "crates/og-api/examples";

/// One worked example: the factory its file declares, its source, and the
/// section `og api show` prints for it.
struct Example {
    factory: String,
    source: String,
    text: String,
}

/// Every content file of [`EXAMPLES_DIR`], cooked: a copy of the project is
/// cooked in a scratch directory, and an example that does not cook fails
/// generation and the drift check. Each section names what its cook made.
fn examples(root: &Path) -> Result<Vec<Example>, String> {
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let name = e.file_name();
            if matches!(name.to_str(), Some("cooked" | ".og" | "og-out")) {
                continue;
            }
            if e.file_type()?.is_dir() {
                copy(&e.path(), &to.join(&name))?;
            } else if e.file_type()?.is_file() {
                std::fs::copy(e.path(), to.join(&name))?;
            }
        }
        Ok(())
    }
    let scratch = std::env::temp_dir().join(format!("og-api-examples-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let result = copy(&root.join(EXAMPLES_DIR), &scratch)
        .map_err(|e| format!("{EXAMPLES_DIR}: {e}"))
        .and_then(|()| cooked_examples(&scratch));
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

fn cooked_examples(dir: &Path) -> Result<Vec<Example>, String> {
    let fail = |e: String| format!("{EXAMPLES_DIR}: {e}");
    let project =
        og_cook::cook::source_project::Project::open(dir).map_err(|e| fail(e.to_string()))?;
    let index =
        og_cook::cook::source_index::Index::open(dir, &project).map_err(|e| fail(e.to_string()))?;
    let report =
        crate::cook::cook_roots(dir, index.entries.keys().cloned().collect()).map_err(fail)?;
    let mut sources = std::collections::BTreeMap::new();
    for entry in index.entries.values() {
        let source = std::fs::read_to_string(dir.join(&entry.file))
            .map_err(|e| fail(format!("{}: {e}", entry.file)))?;
        sources.insert(entry.id.clone(), source);
    }
    let mut out = Vec::new();
    for entry in index.entries.values() {
        let source = sources[&entry.id].clone();
        let sub = format!("{}#", entry.id);
        let outputs: usize = report
            .assets
            .iter()
            .filter(|a| a.source == entry.id || a.source.starts_with(&sub))
            .map(|a| a.outputs.len())
            .sum();
        // Source-only content (a grammar, a material library) makes no blob
        // of its own: it is checked by the cooks of the examples that read it.
        let cooked = if outputs > 0 {
            format!(
                "{outputs} cooked output{}",
                if outputs == 1 { "" } else { "s" }
            )
        } else {
            let readers: Vec<String> = sources
                .iter()
                .filter(|(_, s)| s.contains(&format!("ref(\"{}\")", entry.id)))
                .map(|(id, _)| format!("`{id}`"))
                .collect();
            if readers.is_empty() {
                return Err(fail(format!(
                    "{} cooked no output and no example reads it",
                    entry.file
                )));
            }
            format!("read by the cook of {}", readers.join(", "))
        };
        out.push(Example {
            factory: entry.factory.clone(),
            text: format!(
                "#### Example: `{}`\n\nA worked example `og api gen` cooks: `{}` ({}, {cooked}).\n\n```ts\n{}\n```\n\n",
                entry.file,
                entry.id,
                entry.kind,
                source.trim_end()
            ),
            source,
        });
    }
    Ok(out)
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

fn api_check(root: &Path, include_examples: bool) -> ExitCode {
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
    ui.push(crate::spec::launcher_project_inputs());
    match author_declarations() {
        Ok(file) => ui.push(file),
        Err(e) => {
            eprintln!("og api check: {e}");
            return ExitCode::FAILURE;
        }
    }
    if include_examples {
        let idl = match og_idl::read(&root.join(og_idl::IDL_PATH)) {
            Ok(api) => og_idl::generate_wiki(&api),
            Err(e) => {
                eprint!("og api check: {e}");
                return ExitCode::FAILURE;
            }
        };
        match reference_pages(root, &idl) {
            Ok(files) => ui.extend(files),
            Err(e) => {
                eprintln!("og api check: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        let packs = match super::ui::extensions::vfx_catalogue(root) {
            Ok(packs) => packs,
            Err(e) => {
                eprintln!("og api check: {e}");
                return ExitCode::FAILURE;
            }
        };
        match serde_json::to_string_pretty(&packs) {
            Ok(json) => ui.push(og_idl::Generated {
                path: "packages/knowledge/vfx/catalogue.json".into(),
                contents: json + "\n",
            }),
            Err(e) => {
                eprintln!("og api check: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let result = if include_examples {
        og_idl::check(root, &ui)
    } else {
        og_idl::check_core(root, &ui)
    };
    match result.map(|d| stale.into_iter().chain(d).collect::<Vec<_>>()) {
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
