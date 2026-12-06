//! Origin Engine `og-idl`: the IDL (`crates/og-api/api/`), its model,
//! validator and generators. See `docs/design.md` §3 for what the API is.
//!
//! The flow is [`read`] (text → validated [`Api`]) then [`generate`] (model →
//! ignored build outputs under `packages/engine/` and the hosts' generated Rust).
//!
//! No host or runtime depends on this crate: they compile what it wrote
//! (`og_api::host` and each host's `src/generated/glue.rs`), so a change here
//! rebuilds only this crate and `og`, and [`write`] leaves a file whose bytes
//! did not change untouched, so an IDL edit rebuilds only the crates whose
//! generated Rust it changes.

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
    let mut files = generate_core(api);
    files.extend(generate_wiki(api));
    files
}

/// Bootstrap inputs for Rust and TypeScript, without building the wiki.
pub fn generate_core(api: &Api) -> Vec<Generated> {
    let ix = Index::new(api);
    vec![
        Generated {
            path: "packages/engine/types/index.d.ts".to_string(),
            contents: r#gen::ts::dts(&ix),
        },
        Generated {
            path: "packages/engine/types/internal.d.ts".to_string(),
            contents: r#gen::ts::internal_dts(&ix),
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
/// Merge the generated pages and refresh the combined search index.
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

#[allow(clippy::disallowed_methods)] // a unique scratch name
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
/// with `types/ui/assets.d.ts` declaring particle asset-ID imports and
/// `types/ui/pack-slots.d.ts` holding `pack_slots`, the default pack's
/// `OgUi.PackSlots` that `packClass` is checked against.
/// Typed locale imports need no
/// ambient declaration. What is marked `@internal` is left out; an import of
/// anything outside `src/ui/`, which would put the engine's host code in a
/// game's check, is an error.
pub fn ui_declarations(
    root: &Path,
    tsrs: &Path,
    pack_slots: &str,
) -> Result<Vec<Generated>, String> {
    const HEADER: &str = "// Generated by og api gen from packages/engine/src/ui (a declaration emit). Do not edit.\n";
    let engine = root.join("packages/engine");
    let engine = engine
        .canonicalize()
        .map_err(|e| format!("{}: {e}", engine.display()))?;
    let scratch = scratch_dir();
    let out = scratch.join("out");
    std::fs::create_dir_all(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    // Windows canonicalizes to a verbatim `\\?\C:\…` path, which tsrs
    // refuses as a network path: name the drive path it stands for.
    let path = |p: &Path| {
        let s = p.to_string_lossy();
        s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/")
    };
    let config = format!(
        r#"{{"compilerOptions": {{"target": "ES2022", "module": "ESNext", "moduleResolution": "Bundler", "lib": ["ES2022", "DOM"], "types": [], "strict": true, "exactOptionalPropertyTypes": true, "isolatedModules": true, "verbatimModuleSyntax": true, "allowImportingTsExtensions": true, "declaration": true, "emitDeclarationOnly": true, "stripInternal": true, "skipLibCheck": true, "rootDir": "{e}", "outDir": "{o}", "paths": {{"@origingame/engine": ["{e}/types/index.d.ts"]}}}}, "files": ["{s}/pack-slots.d.ts", "{e}/src/ui/index.ts", "{e}/src/ui/workbench.ts"]}}"#,
        e = path(&engine),
        o = path(&out),
        s = path(&scratch),
    );
    let result = (|| {
        let tsconfig = scratch.join("tsconfig.json");
        std::fs::write(&tsconfig, config).map_err(|e| e.to_string())?;
        std::fs::write(scratch.join("pack-slots.d.ts"), pack_slots).map_err(|e| e.to_string())?;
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
        // Public UI entrypoints' imports, transitively: each a module of src/ui.
        let mut todo = vec!["index".to_string(), "workbench".to_string()];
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
                "/// <reference path=\"./ui/assets.d.ts\" />\n/// <reference path=\"./ui/pack-slots.d.ts\" />\n"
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
        files.push(Generated {
            path: "packages/engine/types/ui/pack-slots.d.ts".into(),
            contents: pack_slots.to_string(),
        });
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    })();
    let _ = std::fs::remove_dir_all(&scratch);
    result
}
