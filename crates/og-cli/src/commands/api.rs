//! `og api gen [--wiki]` and `og api check`: the IDL's generated files
//! (crates/og-api/src/lib.rs), including the wiki the knowledge package ships
//! (`packages/knowledge/wiki/`), and the look presets flattened by og-cook
//! for its art brief (`packages/knowledge/presets/`).

use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiGenReq {
    /// Regenerate only the wiki pages.
    #[serde(default)]
    pub wiki: bool,
    /// Optional engine repository root directory.
    #[serde(default)]
    pub root: Option<String>,
}

pub struct ApiGenAction;

impl Action for ApiGenAction {
    type Req = ApiGenReq;
    type Resp = Value;

    const NAME: &'static str = "api.gen";
    const CLI_PATH: &'static str = "api gen";
    const SUMMARY: &'static str =
        "Regenerate IDL, author schemas, wiki and launcher project inputs";
    const SCOPE: Scope = Scope::EngineRepo;
    const BLOCKING: bool = true;

    fn run(&self, ctx: &ProjectCtx, req: ApiGenReq) -> Result<ActionOutput<Value>, OgCliError> {
        let root = resolve_repo_root(ctx, req.root.as_deref())?;
        let code = api_gen(&root, req.wiki);
        let ok = code == ExitCode::SUCCESS;
        Ok(ActionOutput::new(json!({ "ok": ok }))
            .with_human("")
            .with_terminal_emitted(ctx.json)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiCheckReq {
    /// Optional engine repository root directory.
    #[serde(default)]
    pub root: Option<String>,
    /// Skip checking worked examples.
    #[serde(default)]
    pub no_examples: bool,
}

pub struct ApiCheckAction;

impl Action for ApiCheckAction {
    type Req = ApiCheckReq;
    type Resp = Value;

    const NAME: &'static str = "api.check";
    const CLI_PATH: &'static str = "api check";
    const SUMMARY: &'static str =
        "Validate IDL, author schemas, UI declarations and worked examples";
    const SCOPE: Scope = Scope::EngineRepo;
    const BLOCKING: bool = true;

    fn run(&self, ctx: &ProjectCtx, req: ApiCheckReq) -> Result<ActionOutput<Value>, OgCliError> {
        let root = resolve_repo_root(ctx, req.root.as_deref())?;
        let code = api_check(&root, !req.no_examples);
        let ok = code == ExitCode::SUCCESS;
        Ok(ActionOutput::new(json!({ "ok": ok }))
            .with_human("")
            .with_terminal_emitted(ctx.json)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

fn resolve_repo_root(ctx: &ProjectCtx, root: Option<&str>) -> Result<PathBuf, OgCliError> {
    if let Some(dir) = root {
        return Ok(ctx.resolve_caller_path(dir));
    }
    crate::find_root(&ctx.caller_cwd).ok_or_else(|| {
        OgCliError::new(
            "CLI_INVALID_ARGS",
            format!(
                "no {} above {}; run inside the engine repository or pass --root <dir>.",
                og_idl::IDL_PATH,
                ctx.caller_cwd.display()
            ),
        )
    })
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
        files.push(crate::action::schema::launcher_project_inputs());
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
    if let Err(e) = og_build_id::write_ts_module(root) {
        eprintln!("og api gen: build identity: {e}");
        return ExitCode::FAILURE;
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
    let file_kinds = og_cook::cook::file_types::entries()?;
    let behaviors = crate::ui_components::behaviors(root)?;
    let mut catalogues = crate::api_lookup::catalogue::pages(root, idl, &components)?;
    catalogues.extend(crate::api_lookup::genres::pages(
        root,
        idl,
        &file_kinds,
        &components,
        &behaviors,
    )?);
    for (kind, entries) in [
        ("file", file_kinds),
        ("component", components),
        ("behavior", behaviors),
        ("ui", crate::ui_components::runtime(root)?),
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
            "<!-- Generated from crates/og-api/api/ and checked effect pack catalogues by og api gen. -->\n\n<a id=\"vfx-{name}\"></a>\n### `vfx:{name}`\n\n{} {} pack. Install via `og apply` (`installPack` kind `vfx`, pack `{name}`); list effects with `og api list --kind vfx`.\n\n",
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
            body.push_str(&format!("<a id=\"vfx-{}\"></a>\n### `base/vfx/{name}/{path}`\n\n{title}: {category} effect in the {name} pack ({keywords}). Install via `og apply` (`installPack` kind `vfx`, pack `{name}`), then preview with `og preview vfx base/vfx/{name}/{path} --no-cost`.\n\n", path.replace('/', "-")));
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

/// Every content file of [`EXAMPLES_DIR`], cooked: a persistent copy of the
/// project under `target/og-api-examples` is synced incrementally and cooked,
/// keeping `cooked/` across runs so unchanged examples are instant.
fn examples(root: &Path) -> Result<Vec<Example>, String> {
    fn sync(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        let mut expected = std::collections::HashSet::new();
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let name = e.file_name();
            if matches!(name.to_str(), Some("cooked" | ".og" | "og-out")) {
                continue;
            }
            expected.insert(name.clone());
            let dst = to.join(&name);
            if e.file_type()?.is_dir() {
                sync(&e.path(), &dst)?;
            } else if e.file_type()?.is_file() {
                let bytes = std::fs::read(e.path())?;
                if std::fs::read(&dst).ok().as_deref() != Some(bytes.as_slice()) {
                    std::fs::write(&dst, bytes)?;
                }
            }
        }
        for e in std::fs::read_dir(to)? {
            let e = e?;
            let name = e.file_name();
            if matches!(name.to_str(), Some("cooked" | ".og" | "og-out"))
                || expected.contains(&name)
            {
                continue;
            }
            let path = e.path();
            if e.file_type()?.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
    let scratch = root.join("target/og-api-examples");
    sync(&root.join(EXAMPLES_DIR), &scratch).map_err(|e| format!("{EXAMPLES_DIR}: {e}"))?;
    cooked_examples(&scratch)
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
        // Source-only content (a material library) makes no blob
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

fn author_declarations() -> Result<og_idl::Generated, String> {
    Ok(og_idl::Generated {
        path: "packages/engine/types/author-inputs.d.ts".into(),
        contents: og_cook::cook::source_schemas::declarations()?,
    })
}

fn api_check(root: &Path, include_examples: bool) -> ExitCode {
    // Validate the actual API inputs and their consumers, not whether a
    // developer happens to have retained the last generated build outputs.
    let validate = || -> Result<(), String> {
        og_idl::read(&root.join(og_idl::IDL_PATH)).map_err(|e| e.to_string())?;
        ui_declarations(root)?;
        author_declarations()?;
        crate::ui_components::entries(root)?;
        crate::ui_components::behaviors(root)?;
        crate::ui_components::runtime(root)?;
        if include_examples {
            examples(root)?;
        }
        Ok(())
    };
    match validate() {
        Err(e) => {
            eprintln!("og api check: {e}");
            ExitCode::FAILURE
        }
        Ok(()) => {
            println!("og api check: IDL, author declarations and UI component docs validated.");
            ExitCode::SUCCESS
        }
    }
}
