//! Origin Engine `og-idl`: the IDL (`crates/og-api/api/`), its model,
//! validator and generators. See `crates/og-api/README.md` for the grammar
//! and the rules, `docs/design.md` §3 for what the API is.
//!
//! The flow is [`read`] (text → validated [`Api`]) then [`generate`] (model →
//! files under `packages/engine/` and the hosts' generated Rust). [`check`]
//! regenerates into a temporary directory and compares, which is the drift
//! check behind `og api check`.
//!
//! No host or runtime depends on this crate: they compile what it wrote
//! (`og_api::host` and each host's `src/generated/glue.rs`), so a change here
//! rebuilds only this crate and `og`, and [`write`] leaves a file whose bytes
//! did not change untouched, so an IDL edit rebuilds only the crates whose
//! generated Rust it changes.

pub mod budget;
pub mod embed;
mod r#gen;
mod index;
mod json;
mod load;
pub mod model;
pub mod search;
mod validate;
mod values;

pub use r#gen::wiki::CORE_PREFIX;
pub use index::Index;
pub use model::Api;

use std::fmt;
use std::path::{Path, PathBuf};

/// The IDL directory, relative to the repository root.
pub const IDL_PATH: &str = "crates/og-api/api";

/// Directories whose every file is generated from the IDL, relative to the
/// repository root. A file in them that the generator does not write is drift.
pub const OUTPUT_DIRS: &[&str] = &[
    "packages/engine/types",
    "packages/engine/schema",
    "packages/engine/src/generated",
    "crates/og-api/src/generated",
    "crates/og-generation/src/generated",
    "crates/og-records/src/generated",
    "crates/og-host-web/src/generated",
    "crates/og-host-node/src/generated",
    "crates/og-host-c/src/generated",
    "crates/og-runtime/src/host/generated",
    "packages/knowledge/wiki",
];

/// One problem in an IDL, with the 1-based line it was found on.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Parse, load and validate single-file Rust IDL text. Every problem found is
/// returned, in line order; an API is returned only when there are none.
pub fn parse(text: &str) -> Result<Api, Vec<Diagnostic>> {
    let mut loader = load::Loader::default();
    let mut api = Api::default();
    loader.load_file(text, 0, &mut api);
    api.source = text.lines().map(str::to_string).collect();
    let mut diags = loader.diags;
    diags.extend(validate::validate(&api));
    diags.sort_by_key(|d| d.line);
    if diags.is_empty() {
        Ok(api)
    } else {
        Err(diags)
    }
}

/// Why an IDL file could not be turned into an API.
#[derive(Debug)]
pub enum ReadError {
    Io(PathBuf, std::io::Error),
    Invalid(PathBuf, Vec<(PathBuf, Diagnostic)>),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Io(p, e) => write!(f, "cannot read {}: {e}", p.display()),
            ReadError::Invalid(p, diags) => {
                writeln!(
                    f,
                    "{} is not a valid API ({} problem(s)):",
                    p.display(),
                    diags.len()
                )?;
                for (p, d) in diags {
                    writeln!(f, "  {}:{}: {}", p.display(), d.line, d.message)?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ReadError {}

/// Read the parts listed in `mod.rs` (`pub const PARTS: &[&str]`) and validate
/// the whole API. Model lines remain global for generated quotes; diagnostics
/// name the part file and its local 1-based line.
pub fn read(path: &Path) -> Result<Api, ReadError> {
    let manifest = path.join("mod.rs");
    let manifest_src =
        std::fs::read_to_string(&manifest).map_err(|e| ReadError::Io(manifest.clone(), e))?;
    let part_names = load::read_parts_manifest(&manifest_src).map_err(|diags| {
        ReadError::Invalid(
            path.to_path_buf(),
            diags.into_iter().map(|d| (manifest.clone(), d)).collect(),
        )
    })?;
    let mut loader = load::Loader::default();
    let mut api = Api::default();
    let mut sources = vec![(0usize, path.to_path_buf())];
    let mut offset = 0usize;
    for name in part_names {
        let part = path.join(&name);
        let source = std::fs::read_to_string(&part).map_err(|e| ReadError::Io(part.clone(), e))?;
        sources.push((offset, part));
        loader.load_file(&source, offset, &mut api);
        let line_count = source.lines().count();
        api.source.extend(source.lines().map(str::to_string));
        offset += line_count;
    }
    let mut diags = loader.diags;
    diags.extend(validate::validate(&api));
    diags.sort_by_key(|d| d.line);
    if !diags.is_empty() {
        let mapped = diags
            .into_iter()
            .map(|mut d| {
                let (off, part) = sources
                    .iter()
                    .rev()
                    .find(|(n, _)| *n < d.line)
                    .unwrap_or(&sources[0]);
                d.line = d.line.saturating_sub(*off).max(1);
                (part.clone(), d)
            })
            .collect();
        return Err(ReadError::Invalid(path.to_path_buf(), mapped));
    }
    api.parts = sources
        .iter()
        .skip(1)
        .map(|(n, p)| {
            (
                *n,
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect();
    Ok(api)
}

/// One generated file: its path relative to the repository root and its bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub path: String,
    pub contents: String,
}

/// Every file the IDL generates, in a fixed order.
pub fn generate(api: &Api) -> Vec<Generated> {
    let ix = Index::new(api);
    vec![
        Generated {
            path: "packages/engine/types/index.d.ts".to_string(),
            contents: r#gen::ts::dts(&ix),
        },
        Generated {
            path: "packages/engine/types/bindings.json".to_string(),
            contents: r#gen::tables::bindings(&ix),
        },
        Generated {
            path: "packages/engine/schema/api.schema.json".to_string(),
            contents: r#gen::tables::schema(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/abi.ts".to_string(),
            contents: r#gen::host::abi_ts(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/calls.ts".to_string(),
            contents: r#gen::calls::calls_ts(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/exports.ts".to_string(),
            contents: r#gen::ts::exports_ts(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/vocabulary.ts".to_string(),
            contents: r#gen::ts::vocabulary_ts(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/consts.ts".to_string(),
            contents: r#gen::ts::consts_ts(&ix),
        },
        Generated {
            path: "crates/og-api/src/generated/host.rs".to_string(),
            contents: r#gen::host::host_rs(&ix),
        },
        Generated {
            path: "crates/og-api/src/generated/consts.rs".to_string(),
            contents: r#gen::host::consts_rs(&ix),
        },
        Generated {
            path: "crates/og-records/src/generated/records.rs".to_string(),
            contents: r#gen::host::records_rs(&ix),
        },
        Generated {
            path: "crates/og-api/src/generated/wire.rs".to_string(),
            contents: r#gen::wire::wire_rs(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/ui-wire.ts".to_string(),
            contents: r#gen::wire::wire_ts(&ix),
        },
        Generated {
            path: "packages/engine/src/generated/wire-value.ts".to_string(),
            contents: r#gen::wire::primitive_ts(&ix),
        },
        Generated {
            path: "crates/og-generation/src/generated/dispatch.rs".to_string(),
            contents: r#gen::generation::rust(&ix),
        },
        Generated {
            path: "crates/og-host-web/src/generated/glue.rs".to_string(),
            contents: r#gen::host::glue(&ix, r#gen::host::Target::Web),
        },
        Generated {
            path: "crates/og-host-node/src/generated/glue.rs".to_string(),
            contents: r#gen::host::glue(&ix, r#gen::host::Target::Node),
        },
        Generated {
            path: "crates/og-host-c/src/generated/glue.rs".to_string(),
            contents: r#gen::host::glue(&ix, r#gen::host::Target::C),
        },
    ]
    .into_iter()
    .chain(wiki_pages(&ix))
    .collect()
}

/// The wiki pages alone (`og api gen --wiki`): one page per module and an
/// index, under [`WIKI_DIR`].
/// The JSON Schema (2020-12) of every IDL data type under `$defs`, the text
/// of `packages/engine/schema/api.schema.json`. og-cook's build reads it so
/// an author input can take an IDL desc as its one schema.
pub fn type_schema(api: &Api) -> String {
    r#gen::tables::schema(&Index::new(api))
}

pub fn generate_wiki(api: &Api) -> Vec<Generated> {
    wiki_pages(&Index::new(api))
}

/// Add schema/source-backed reference pages, replacing a generated page of
/// the same path, and rebuild the shipped index.
/// Generation and drift checking use the same combined page set.
pub fn extend(files: &mut Vec<Generated>, extra: &[Generated]) {
    if extra
        .iter()
        .any(|f| f.path == format!("{WIKI_DIR}/reference.md"))
    {
        files
            .iter_mut()
            .find(|f| f.path == format!("{WIKI_DIR}/index.md"))
            .expect("generated wiki index")
            .contents
            .push_str("\n[File and component reference](reference.md)\n");
    }
    // A page given again (a generated page with its examples) replaces it.
    for page in extra {
        match files.iter_mut().find(|f| f.path == page.path) {
            Some(f) => f.contents.clone_from(&page.contents),
            None => files.push(page.clone()),
        }
    }
    let index_path = format!("{WIKI_DIR}/{}", search::INDEX_FILE);
    let prefix = format!("{WIKI_DIR}/");
    let mut pages: Vec<_> = files
        .iter()
        .filter_map(|f| {
            f.path
                .strip_prefix(&prefix)
                .and_then(|p| p.strip_suffix(".md"))
                .map(|p| (p, f.contents.as_str()))
        })
        .collect();
    pages.sort();
    let entries: Vec<_> = pages
        .into_iter()
        .flat_map(|(p, text)| search::entries(p, text))
        .collect();
    let contents = search::SearchIndex::build(&entries).to_text();
    files
        .iter_mut()
        .find(|f| f.path == index_path)
        .expect("generated search index")
        .contents = contents;
}

/// Where the wiki is generated, relative to the repository root: the
/// knowledge package (`@origingame/engine-knowledge`) ships it.
pub const WIKI_DIR: &str = "packages/knowledge/wiki";

fn wiki_pages(ix: &Index<'_>) -> Vec<Generated> {
    let pages = r#gen::wiki::pages(ix);
    // `og api find`'s index of every entry on those pages, shipped beside them.
    // In page-name order, the order `og api find` reads the pages back in.
    let mut named: Vec<(&str, &str)> = pages
        .iter()
        .map(|(name, text)| (name.trim_end_matches(".md"), text.as_str()))
        .collect();
    named.sort();
    let entries: Vec<search::Entry> = named
        .into_iter()
        .flat_map(|(page, text)| search::entries(page, text))
        .collect();
    let index = Generated {
        path: format!("{WIKI_DIR}/{}", search::INDEX_FILE),
        contents: search::SearchIndex::build(&entries).to_text(),
    };
    pages
        .into_iter()
        .map(|(name, contents)| Generated {
            path: format!("{WIKI_DIR}/{name}"),
            contents,
        })
        .chain(std::iter::once(index))
        .collect()
}

/// Write generated files under `root`, creating directories as needed. A
/// file whose bytes are already what it would get is not rewritten: cargo
/// rebuilds on a modification time, so rewriting the hosts' Rust unchanged
/// would rebuild both hosts and the wasm for nothing. Returns the paths it
/// wrote.
pub fn write<'a>(root: &Path, files: &'a [Generated]) -> std::io::Result<Vec<&'a str>> {
    let mut written = Vec::new();
    for file in files {
        let path = root.join(&file.path);
        if std::fs::read(&path).is_ok_and(|have| have == file.contents.as_bytes()) {
            continue;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, &file.contents)?;
        written.push(file.path.as_str());
    }
    Ok(written)
}

/// How one file differs from what the IDL generates.
#[derive(Debug, Clone, PartialEq)]
pub enum Drift {
    /// The generator writes this file and it is absent.
    Missing(String),
    /// The file differs; `line` is the first differing 1-based line.
    Differs { path: String, line: usize },
    /// A file in a generated directory that the generator does not write.
    Unexpected(String),
}

impl Drift {
    pub fn path(&self) -> &str {
        match self {
            Drift::Missing(p) | Drift::Unexpected(p) => p,
            Drift::Differs { path, .. } => path,
        }
    }
}

impl fmt::Display for Drift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Drift::Missing(p) => write!(f, "{p}: missing; run `og api gen`"),
            Drift::Differs { path, line } => write!(
                f,
                "{path}: differs from what {IDL_PATH}/ generates, first at line {line}; generated files are not edited by hand: change {IDL_PATH}/ and run `og api gen`"
            ),
            Drift::Unexpected(p) => write!(
                f,
                "{p}: not generated from {IDL_PATH}/; delete it, or declare what it holds in {IDL_PATH}/"
            ),
        }
    }
}

/// The drift check: read `root`'s IDL, regenerate in memory and compare with
/// the files under `root`, together with `also` (the UI's declarations,
/// [`ui_declarations`]). An empty list means no drift.
pub fn check(root: &Path, also: &[Generated]) -> Result<Vec<Drift>, ReadError> {
    check_filtered(root, also, true)
}

/// Core drift check without wiki pages (used by `og api check --no-examples`
/// to validate all declarations, schemas, bindings and host glue without
/// cooking worked examples).
pub fn check_core(root: &Path, also: &[Generated]) -> Result<Vec<Drift>, ReadError> {
    check_filtered(root, also, false)
}

fn check_filtered(
    root: &Path,
    also: &[Generated],
    include_wiki: bool,
) -> Result<Vec<Drift>, ReadError> {
    let api = read(&root.join(IDL_PATH))?;
    let mut files = generate(&api);
    extend(&mut files, also);
    if !include_wiki {
        let wiki_prefix = format!("{WIKI_DIR}/");
        files.retain(|f| !f.path.starts_with(&wiki_prefix) && f.path != WIKI_DIR);
    }
    Ok(compare(root, &files, include_wiki))
}

fn compare(root: &Path, files: &[Generated], include_wiki: bool) -> Vec<Drift> {
    let mut drift = Vec::new();
    for file in files {
        let want = file.contents.as_bytes();
        match std::fs::read(root.join(&file.path)) {
            Err(_) => drift.push(Drift::Missing(file.path.to_string())),
            Ok(have) if have != want => drift.push(Drift::Differs {
                path: file.path.to_string(),
                line: first_difference(&have, want),
            }),
            Ok(_) => {}
        }
    }
    for dir in OUTPUT_DIRS {
        if !include_wiki && *dir == WIKI_DIR {
            continue;
        }
        let mut found = Vec::new();
        list_files(&root.join(dir), &mut found);
        for path in found {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if !files.iter().any(|f| f.path == rel) {
                drift.push(Drift::Unexpected(rel));
            }
        }
    }
    drift
}

fn list_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            list_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn first_difference(a: &[u8], b: &[u8]) -> usize {
    let a = String::from_utf8_lossy(a);
    let b = String::from_utf8_lossy(b);
    let mut la = a.split('\n');
    let mut lb = b.split('\n');
    let mut n = 1;
    loop {
        match (la.next(), lb.next()) {
            (None, None) => return n,
            (x, y) if x != y => return n,
            _ => n += 1,
        }
    }
}

fn scratch_dir() -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "og-api-check-{}-{nanos}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ))
}

/// The UI's source, whose declarations `@origingame/engine/ui` is.
pub const UI_SOURCE: &str = "packages/engine/src/ui/index.ts";

/// `@origingame/engine/ui` as a game's type check reads it: the declarations
/// tsrs (`tsrs`, the pinned checker) emits from [`UI_SOURCE`] and the modules
/// it imports, as `packages/engine/types/ui.d.ts` and `types/ui/<name>.d.ts`,
/// with `types/ui/assets.d.ts` declaring particle asset-ID imports.
/// Typed locale imports need no
/// ambient declaration. What is marked `@internal` is left out; an import of
/// anything outside `src/ui/`, which would put the engine's host code in a
/// game's check, is an error.
pub fn ui_declarations(root: &Path, tsrs: &Path) -> Result<Vec<Generated>, String> {
    const HEADER: &str = "// Generated by og api gen from packages/engine/src/ui (a declaration emit). Do not edit.\n";
    let engine = root.join("packages/engine");
    let engine = engine
        .canonicalize()
        .map_err(|e| format!("{}: {e}", engine.display()))?;
    let scratch = scratch_dir();
    let out = scratch.join("out");
    std::fs::create_dir_all(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let path = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let config = format!(
        r#"{{"compilerOptions": {{"target": "ES2022", "module": "ESNext", "moduleResolution": "Bundler", "lib": ["ES2022", "DOM"], "types": [], "strict": true, "exactOptionalPropertyTypes": true, "isolatedModules": true, "verbatimModuleSyntax": true, "allowImportingTsExtensions": true, "declaration": true, "emitDeclarationOnly": true, "stripInternal": true, "skipLibCheck": true, "rootDir": "{e}", "outDir": "{o}", "paths": {{"@origingame/engine": ["{e}/types/index.d.ts"]}}}}, "files": ["{e}/src/ui/index.ts"]}}"#,
        e = path(&engine),
        o = path(&out),
    );
    let result = (|| {
        let tsconfig = scratch.join("tsconfig.json");
        std::fs::write(&tsconfig, config).map_err(|e| e.to_string())?;
        let run = std::process::Command::new(tsrs)
            .arg("-p")
            .arg(&tsconfig)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("cannot start {} ({e})", tsrs.display()))?;
        if !run.status.success() {
            return Err(format!(
                "{} could not emit {UI_SOURCE}'s declarations:\n{}{}",
                tsrs.display(),
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            ));
        }
        let ui = out.join("src/ui");
        // index's imports, transitively: each a module of src/ui.
        let mut todo = vec!["index".to_string()];
        let mut seen = Vec::new();
        let mut files = Vec::new();
        while let Some(name) = todo.pop() {
            if seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            let file = ui.join(format!("{name}.d.ts"));
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let (dir, own) = if name == "index" {
                ("./ui/", "packages/engine/types/ui.d.ts".to_string())
            } else {
                ("./", format!("packages/engine/types/ui/{name}.d.ts"))
            };
            let mut body = String::new();
            let mut rest = text.as_str();
            while let Some(at) = rest.find('"') {
                let (before, after) = rest.split_at(at + 1);
                body.push_str(before);
                let end = after.find('"').unwrap_or(after.len());
                let spec = &after[..end];
                // A module of src/ui, its folders included (`./behaviors/index.ts`),
                // named from src/ui; its declarations keep the same layout.
                let module = (spec.starts_with("./") || spec.starts_with("../"))
                    .then(|| spec.strip_suffix(".ts"))
                    .flatten()
                    .filter(|m| !m.contains(' '))
                    .and_then(|m| {
                        let mut parts: Vec<&str> = name.split('/').collect();
                        parts.pop();
                        for seg in m.split('/') {
                            match seg {
                                "." => {}
                                ".." => {
                                    parts.pop()?;
                                }
                                s => parts.push(s),
                            }
                        }
                        Some(parts.join("/"))
                    });
                match module {
                    Some(m) => {
                        let written = spec.strip_suffix(".ts").unwrap_or(spec);
                        let written = written
                            .strip_prefix("./")
                            .map_or(written.to_string(), |w| format!("{dir}{w}"));
                        todo.push(m);
                        body.push_str(&format!("{written}.js"));
                    }
                    _ if spec.starts_with('.') && !spec.contains(' ') => {
                        return Err(format!(
                            "{UI_SOURCE}'s declarations import {spec} from {name}.ts, outside src/ui: mark what needs it @internal"
                        ));
                    }
                    _ => body.push_str(spec),
                }
                rest = &after[end..];
                if !rest.is_empty() {
                    body.push('"');
                    rest = &rest[1..];
                }
            }
            body.push_str(rest);
            let reference = if name == "index" {
                "/// <reference path=\"./ui/assets.d.ts\" />\n"
            } else {
                ""
            };
            files.push(Generated {
                path: own,
                contents: format!("{HEADER}{reference}{body}"),
            });
        }
        files.push(Generated {
            path: "packages/engine/types/ui/assets.d.ts".into(),
            contents: format!("{HEADER}// The bundler records the checked engine declaration in the cook graph.\n// Its runtime import is the built-in emitter ID, not author data.\ndeclare module \"*.particles.ts?asset\" {{\n  const id: string;\n  export default id;\n}}\n"),
        });
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    })();
    let _ = std::fs::remove_dir_all(&scratch);
    result
}
