//! `og api find <words>`, `og api show <name>` and `og api list`: the API
//! reference one entry at a time. The wiki pages `og api gen` writes (the
//! knowledge package's `wiki/`, shipped in @origingame/engine) give every
//! function, component, type, member, constant, value and file input an
//! anchor (`og_idl::search::entries`). `find` ranks entries with the index
//! `og api gen` ships beside the pages (`search.tsv`, `og_idl::search`: BM25F
//! and static embeddings, fused); `show` loads only the matched page(s) and
//! prints one entry without its IDL source, so an agent reads a few kilobytes
//! instead of a whole wiki.

use og_idl::search::{Doc, Entry, Hit, SearchIndex, bare, entries};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub mod catalogue;
pub mod genres;

/// The ranked entries for `query`, best first, with their scores.
pub fn find<'a>(ix: &'a SearchIndex, query: &str, kind: Option<&str>) -> Vec<(&'a Doc, Hit)> {
    ix.search(query, kind)
        .into_iter()
        .map(|h| (&ix.docs[h.doc], h))
        .collect()
}

/// The core items a module overview names (`og_idl`'s core line), or none
/// when the module declares no tiers.
fn core(overview: &str) -> Option<Vec<&str>> {
    let line = overview
        .lines()
        .find_map(|l| l.strip_prefix(og_idl::CORE_PREFIX))?;
    let names = line.split_once("; ").map_or(line, |(n, _)| n);
    Some(names.split(", ").map(|n| n.trim_matches('`')).collect())
}

/// A module's members by kind (subpages for fn/record/type, and row entries on
/// the module page for value/const/column), one line each: what `og api show
/// <module>` lists after the overview. With a core tier, only the core ones
/// unless `all`.
fn members(ix: &SearchIndex, module: &str, overview: &str, all: bool) -> String {
    let core = core(overview).filter(|_| !all);
    let mut out = String::new();
    let mut hidden = 0;
    for kind in ["fn", "record", "type", "value", "const", "column"] {
        let on_module_page = matches!(kind, "value" | "const" | "column");
        let mut names: Vec<&str> = ix
            .docs
            .iter()
            .filter(|d| {
                d.kind == kind
                    && if on_module_page {
                        d.page == module
                    } else {
                        d.page.split_once('/').is_some_and(|(m, _)| m == module)
                    }
            })
            .map(|d| d.name.as_str())
            .collect();
        names.dedup();
        if let Some(core) = &core {
            let before = names.len();
            names.retain(|n| core.contains(n));
            hidden += before - names.len();
        }
        if !names.is_empty() {
            let _ = writeln!(out, "{kind}: {}", names.join(", "));
        }
    }
    if !out.is_empty() {
        out.insert_str(
            0,
            if core.is_some() {
                "\nCore members (`og api show <name>` for one):\n"
            } else {
                "\nMembers (`og api show <name>` for one):\n"
            },
        );
    }
    if hidden > 0 {
        let _ = writeln!(
            out,
            "… {hidden} advanced; `og api show {module} --all` lists them."
        );
    }
    out
}

/// The module an entry's page belongs to (`physics` for `physics/fn-raycast`).
fn module_of(page: &str) -> &str {
    page.split('/').next().unwrap_or(page)
}

/// The entries named `name` (with or without `og.`, any case), matched
/// against the already-loaded index: a module overview, an exact name,
/// then a member's last part (`castRay` for `og.physics.castRay`).
fn match_docs<'a>(ix: &'a SearchIndex, name: &str, kind: Option<&str>) -> Vec<&'a Doc> {
    let trimmed = name.trim();
    let whole = |want: &str| -> Vec<&'a Doc> {
        ix.docs
            .iter()
            .filter(|d| d.kind == want && d.name == trimmed && kind.is_none_or(|k| k == want))
            .collect()
    };
    let found = whole("module");
    if !found.is_empty() {
        return found;
    }
    let want = bare(name);
    let items: Vec<&Doc> = ix
        .docs
        .iter()
        .filter(|d| d.kind != "module" && kind.is_none_or(|k| d.kind == k))
        .collect();
    let exact: Vec<&Doc> = items
        .iter()
        .copied()
        .filter(|d| bare(&d.name) == want)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    items
        .iter()
        .copied()
        .filter(|d| bare(&d.name).rsplit('.').next() == Some(want.as_str()))
        .collect()
}

fn load_page(dir: &Path, page: &str) -> std::io::Result<(String, Vec<Entry>)> {
    let path = dir.join(format!("{page}.md"));
    let text = std::fs::read_to_string(&path)?;
    let parsed = entries(page, &text);
    Ok((text, parsed))
}

/// An entry's body without the IDL source block and the binding line, which
/// only the engine's own tools read.
fn clean_body(body: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in body.lines() {
        if line.starts_with("```rust") {
            skip = true;
            continue;
        }
        if skip {
            if line.starts_with("```") {
                skip = false;
            }
            continue;
        }
        if line.starts_with("Binding symbol ") || line.starts_with("<a id=\"") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_string()
}

/// An entry as `show` prints it.
pub fn render(e: &Entry) -> String {
    let text = clean_body(&e.body);
    format!("{text}\n\n({} · {}; page {}.md)\n", e.name, e.kind, e.page)
}

fn show_formatted(
    dir: &Path,
    ix: &SearchIndex,
    query: &str,
    kind: Option<&str>,
    every: bool,
    json: bool,
) -> Result<String, String> {
    let matched = if matches!(query, "commands" | "creation") && kind.is_none() {
        ix.docs
            .iter()
            .filter(|d| d.name == query && d.kind == query)
            .collect()
    } else {
        match_docs(ix, query, kind)
    };
    if matched.is_empty() {
        let near = find(ix, query, kind);
        let mut msg = format!("og api show: no entry named `{query}`.");
        if !near.is_empty() {
            msg.push_str("\nClose matches:");
            for (d, _) in near.iter().take(8) {
                let _ = write!(msg, "\n  {}  ({}, {})", d.name, d.kind, module_of(&d.page));
            }
        }
        return Err(msg);
    }
    // Load each distinct referenced page once.
    let pages: BTreeSet<&str> = matched.iter().map(|d| d.page.as_str()).collect();
    let mut loaded: Vec<(&str, String, Vec<Entry>)> = Vec::with_capacity(pages.len());
    for p in pages {
        let (raw, parsed) =
            load_page(dir, p).map_err(|e| format!("cannot read {}/{p}.md: {e}", dir.display()))?;
        loaded.push((p, raw, parsed));
    }
    let mut text_out = String::new();
    let mut json_entries = Vec::new();
    for (i, doc) in matched.iter().enumerate() {
        let Some((_, _, page_entries)) = loaded.iter().find(|(p, _, _)| *p == doc.page) else {
            continue;
        };
        let Some(entry) = page_entries
            .iter()
            .find(|e| e.kind == doc.kind && e.name == doc.name)
        else {
            continue;
        };
        let rendered = render(entry);
        let module_members = if entry.kind == "module" {
            Some(members(ix, &entry.page, &entry.body, every))
        } else {
            None
        };
        if json {
            let mut row = serde_json::json!({
                "name": entry.name,
                "kind": entry.kind,
                "page": format!("{}.md", entry.page),
                "summary": entry.summary,
                "text": rendered,
            });
            if let Some(data) = entry
                .body
                .split_once("```json\n")
                .and_then(|(_, rest)| rest.split_once("\n```"))
                .and_then(|(data, _)| serde_json::from_str::<serde_json::Value>(data).ok())
            {
                row["metadata"] = data;
            }
            if let Some(m) = &module_members
                && !m.is_empty()
            {
                row["members"] = serde_json::json!(m);
            }
            json_entries.push(row);
        } else {
            if i > 0 {
                text_out.push_str("\n---\n\n");
            }
            text_out.push_str(&rendered);
            if let Some(m) = &module_members {
                text_out.push_str(m);
            }
        }
    }
    if json {
        Ok(format!(
            "{}\n",
            serde_json::json!({ "query": query, "entries": json_entries })
        ))
    } else {
        Ok(text_out)
    }
}

fn list_value(ix: &SearchIndex, kind: Option<&str>) -> serde_json::Value {
    let mut groups = serde_json::Map::new();
    for want in KINDS {
        let rows: Vec<_> = ix.docs.iter()
            .filter(|d| d.kind == want && kind.is_none_or(|k| k == want))
            .map(|d| serde_json::json!({"name": d.name, "kind": d.kind, "page": format!("{}.md", d.page), "summary": d.summary}))
            .collect();
        groups.insert(group(want), serde_json::json!(rows));
    }
    serde_json::Value::Object(groups)
}

fn group(kind: &str) -> String {
    match kind {
        "commands" | "creation" => kind.to_string(),
        "vfx" | "sfx" | "ui" => kind.to_string(),
        _ => format!("{kind}s"),
    }
}

/// The wiki directory: `OG_WIKI_DIR`, then the source wiki for a checkout's
/// engine package or `knowledge/wiki` of an installed package.
fn wiki_dir_for(project: Option<&Path>) -> Option<PathBuf> {
    if let Ok(d) = std::env::var("OG_WIKI_DIR") {
        return Some(PathBuf::from(d));
    }
    let cwd = project
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok());
    if let Some(pkg) = crate::project::engine_package(cwd.as_deref()) {
        let source = pkg.canonicalize().ok().and_then(|pkg| {
            let root = crate::find_root(&pkg)?;
            (pkg == root.join("packages/engine")).then(|| root.join(og_idl::WIKI_DIR))
        });
        for d in source.into_iter().chain([pkg.join("knowledge/wiki")]) {
            if d.join("index.md").is_file() {
                return Some(d);
            }
        }
    }
    let root = cwd
        .as_deref()
        .and_then(crate::find_root)
        .or_else(|| crate::find_root(&std::env::current_exe().ok()?))?;
    let d = root.join(og_idl::WIKI_DIR);
    d.join("index.md").is_file().then_some(d)
}

/// Every entry of every page under `dir`, its page named by its path
/// without `.md` (`physics`, `physics/record-CharacterController`).
pub fn load(dir: &Path) -> std::io::Result<Vec<Entry>> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for e in std::fs::read_dir(dir)? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, out)?;
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, &mut files)?;
    // In page-name order, the order `og api gen` built the index in.
    let mut pages: Vec<(String, PathBuf)> = files
        .into_iter()
        .map(|p| {
            let rel = p.strip_prefix(dir).unwrap_or(&p).with_extension("");
            (rel.to_string_lossy().replace('\\', "/"), p)
        })
        .collect();
    pages.sort();
    let mut all = Vec::new();
    for (page, p) in pages {
        all.extend(entries(&page, &std::fs::read_to_string(&p)?));
    }
    Ok(all)
}

/// The shipped index, or one built from the pages when a wiki has none.
pub fn index(dir: &Path) -> std::io::Result<SearchIndex> {
    match std::fs::read_to_string(dir.join(og_idl::search::INDEX_FILE)) {
        Ok(text) => SearchIndex::from_text(&text).ok_or_else(|| {
            std::io::Error::other(format!(
                "{} is not an og api find index; run `og api gen`",
                og_idl::search::INDEX_FILE
            ))
        }),
        Err(_) => Ok(SearchIndex::build(&load(dir)?)),
    }
}

/// The entry kinds `og api find --kind` takes.
pub const KINDS: [&str; 21] = [
    "module",
    "fn",
    "record",
    "type",
    "member",
    "const",
    "value",
    "column",
    "component",
    "behavior",
    "ui",
    "file",
    "control",
    "system",
    "genre",
    "look",
    "vfx",
    "font",
    "sfx",
    "commands",
    "creation",
];

/// `og api find <words> [--kind K] [--limit N] [--json]`,
/// `og api show <name> [--all] [--json]`, or
/// `og api list [--kind K] [--json]`.
pub fn run(cmd: &str, args: &[&str]) -> ExitCode {
    let mut kind = None;
    let mut project = None;
    let mut limit = 12usize;
    let mut json = false;
    let mut every = false;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--project" => match it.next().filter(|value| !value.starts_with("--")) {
                Some(dir) => project = Some(Path::new(dir)),
                None => {
                    eprintln!("og api {cmd}: --project takes a directory");
                    return ExitCode::from(2);
                }
            },
            "--kind" => match it.next() {
                Some(k) if KINDS.contains(k) => {
                    kind = Some(*k);
                }
                _ => {
                    eprintln!("og api {cmd}: --kind is one of {}", KINDS.join(", "));
                    return ExitCode::from(2);
                }
            },
            "--limit" => match it.next().and_then(|n| n.parse().ok()) {
                Some(n) => limit = n,
                None => {
                    eprintln!("og api {cmd}: --limit takes a number");
                    return ExitCode::from(2);
                }
            },
            "--json" => json = true,
            "--all" => every = true,
            w if w.starts_with('-') => {
                eprintln!("og api {cmd}: unknown option `{w}`");
                return ExitCode::from(2);
            }
            w => rest.push(w),
        }
    }
    let Some(dir) = wiki_dir_for(project) else {
        eprintln!(
            "og api {cmd}: no API reference found: {}; or set OG_WIKI_DIR to the knowledge package's wiki/",
            crate::project::NO_ENGINE
        );
        return ExitCode::FAILURE;
    };
    let unreadable = |e: std::io::Error| {
        eprintln!("og api {cmd}: cannot read {}: {e}", dir.display());
        ExitCode::FAILURE
    };
    let ix = match index(&dir) {
        Ok(ix) => ix,
        Err(e) => return unreadable(e),
    };
    if cmd == "list" {
        if !rest.is_empty() {
            eprintln!("og api list: unexpected arguments `{}`", rest.join(" "));
            return ExitCode::from(2);
        }
        let val = list_value(&ix, kind);
        if json {
            println!("{val}");
            return ExitCode::SUCCESS;
        }
        for want in KINDS {
            let key = group(want);
            let Some(rows) = val[&key].as_array().filter(|rows| !rows.is_empty()) else {
                continue;
            };
            println!("{key} ({}):", rows.len());
            for row in rows {
                println!(
                    "  {} — {}",
                    row["name"].as_str().unwrap_or(""),
                    row["summary"].as_str().unwrap_or("")
                );
            }
        }
        return ExitCode::SUCCESS;
    }
    let query = rest.join(" ");
    if query.trim().is_empty() {
        eprintln!(
            "og api {cmd}: expected {}",
            if cmd == "find" {
                "words to look for, e.g. `og api find character controller`"
            } else {
                "a name, e.g. `og api show og.CharacterController`, or a module, e.g. `og api show input`"
            }
        );
        return ExitCode::from(2);
    }
    if cmd == "show" {
        return match show_formatted(&dir, &ix, &query, kind, every, json) {
            Ok(out) => {
                print!("{out}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        };
    }
    let hits = find(&ix, &query, kind);
    if json {
        let rows: Vec<serde_json::Value> = hits
            .iter()
            .take(limit)
            .map(|(d, score)| {
                serde_json::json!({
                    "name": d.name, "kind": d.kind, "page": format!("{}.md", d.page),
                    "summary": d.summary,
                    "score": (score.score * 10000.0).round() / 10000.0,
                    "bm25": score.bm25.map(|b| (b * 1000.0).round() / 1000.0),
                    "cosine": (f64::from(score.cosine) * 1000.0).round() / 1000.0,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({ "query": query, "total": hits.len(), "entries": rows })
        );
        return if hits.is_empty() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }
    if hits.is_empty() {
        println!("og api find: nothing matches `{query}`; try fewer or other words.");
        return ExitCode::FAILURE;
    }
    for (d, _) in hits.iter().take(limit) {
        println!(
            "{}  ({}, {}) — {}",
            d.name,
            d.kind,
            module_of(&d.page),
            d.summary
        );
    }
    if hits.len() > limit {
        println!(
            "… {} more; narrow the words or pass --kind or --limit.",
            hits.len() - limit
        );
    }
    println!("`og api show <name>` prints one in full.");
    ExitCode::SUCCESS
}

// ── Typed Actions: api.list, api.find, api.show ──────────────────────────────

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};

fn open_wiki(ctx: &ProjectCtx) -> Result<(PathBuf, SearchIndex), OgCliError> {
    let base = ctx.root.as_deref().or(Some(ctx.caller_cwd.as_path()));
    let dir = wiki_dir_for(base).ok_or_else(|| {
        OgCliError::new(
            "CLI_NOT_FOUND",
            format!(
                "no API reference found: {}; or set OG_WIKI_DIR to the knowledge package's wiki/",
                crate::project::NO_ENGINE
            ),
        )
    })?;
    let ix = index(&dir)
        .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("cannot read {}: {e}", dir.display())))?;
    Ok((dir, ix))
}

fn validate_kind(kind: Option<&str>) -> Result<Option<&str>, OgCliError> {
    if let Some(k) = kind
        && !KINDS.contains(&k)
    {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!("--kind is one of {}", KINDS.join(", ")),
        ));
    }
    Ok(kind)
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiListReq {
    /// Optional entry kind filter.
    #[serde(default)]
    pub kind: Option<String>,
}

pub struct ApiListAction;

impl Action for ApiListAction {
    type Req = ApiListReq;
    type Resp = Value;

    const NAME: &'static str = "api.list";
    const CLI_PATH: &'static str = "api list";
    const SUMMARY: &'static str = "List API entries and built-in catalogues";
    const SCOPE: Scope = Scope::Author;

    fn run(&self, ctx: &ProjectCtx, req: ApiListReq) -> Result<ActionOutput<Value>, OgCliError> {
        let kind = validate_kind(req.kind.as_deref())?;
        let (_dir, ix) = open_wiki(ctx)?;
        let val = list_value(&ix, kind);
        let mut human = String::new();
        for want in KINDS {
            let key = group(want);
            let Some(rows) = val[&key].as_array().filter(|rows| !rows.is_empty()) else {
                continue;
            };
            let _ = writeln!(human, "{key} ({}):", rows.len());
            for row in rows {
                let _ = writeln!(
                    human,
                    "  {} — {}",
                    row["name"].as_str().unwrap_or(""),
                    row["summary"].as_str().unwrap_or("")
                );
            }
        }
        Ok(ActionOutput::new(stamp_ok(val, true)).with_human(human))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiFindReq {
    /// Search words.
    pub words: Vec<String>,
    /// Optional entry kind filter.
    #[serde(default)]
    pub kind: Option<String>,
    /// Maximum number of entries to return (default 12).
    #[serde(default)]
    pub limit: Option<usize>,
}

pub struct ApiFindAction;

impl Action for ApiFindAction {
    type Req = ApiFindReq;
    type Resp = Value;

    const NAME: &'static str = "api.find";
    const CLI_PATH: &'static str = "api find";
    const SUMMARY: &'static str = "Find API entries and built-in assets";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "words",
        required: true,
        variadic: true,
    }];

    fn run(&self, ctx: &ProjectCtx, req: ApiFindReq) -> Result<ActionOutput<Value>, OgCliError> {
        let kind = validate_kind(req.kind.as_deref())?;
        let query = req.words.join(" ");
        if query.trim().is_empty() {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "expected words to look for, e.g. `og api find character controller`",
            ));
        }
        let limit = req.limit.unwrap_or(12);
        let (_dir, ix) = open_wiki(ctx)?;
        let hits = find(&ix, &query, kind);
        let rows: Vec<Value> = hits
            .iter()
            .take(limit)
            .map(|(d, score)| {
                json!({
                    "name": d.name, "kind": d.kind, "page": format!("{}.md", d.page),
                    "summary": d.summary,
                    "score": (score.score * 10000.0).round() / 10000.0,
                    "bm25": score.bm25.map(|b| (b * 1000.0).round() / 1000.0),
                    "cosine": (f64::from(score.cosine) * 1000.0).round() / 1000.0,
                })
            })
            .collect();
        let ok = !hits.is_empty();
        let data = json!({ "ok": ok, "query": query, "total": hits.len(), "entries": rows });
        let mut human = String::new();
        if hits.is_empty() {
            let _ = writeln!(
                human,
                "og api find: nothing matches `{query}`; try fewer or other words."
            );
        } else {
            for (d, _) in hits.iter().take(limit) {
                let _ = writeln!(
                    human,
                    "{}  ({}, {}) — {}",
                    d.name,
                    d.kind,
                    module_of(&d.page),
                    d.summary
                );
            }
            if hits.len() > limit {
                let _ = writeln!(
                    human,
                    "… {} more; narrow the words or pass --kind or --limit.",
                    hits.len() - limit
                );
            }
            let _ = writeln!(human, "`og api show <name>` prints one in full.");
        }
        Ok(ActionOutput::new(data)
            .with_human(human)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiShowReq {
    /// Entry or module name to display.
    pub entry: String,
    /// Optional entry kind filter.
    #[serde(default)]
    pub kind: Option<String>,
    /// Include advanced/non-core members for modules.
    #[serde(default)]
    pub all: bool,
}

pub struct ApiShowAction;

impl Action for ApiShowAction {
    type Req = ApiShowReq;
    type Resp = Value;

    const NAME: &'static str = "api.show";
    const CLI_PATH: &'static str = "api show";
    const SUMMARY: &'static str =
        "Read an API entry, catalogue, creation matrix or command vocabulary";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "entry",
        required: true,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: ApiShowReq) -> Result<ActionOutput<Value>, OgCliError> {
        let kind = validate_kind(req.kind.as_deref())?;
        let query = req.entry.trim();
        if query.is_empty() {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "expected a name, e.g. `og api show og.CharacterController`, or a module, e.g. `og api show input`",
            ));
        }
        let (dir, ix) = open_wiki(ctx)?;
        let json_str = show_formatted(&dir, &ix, query, kind, req.all, true)
            .map_err(|e| OgCliError::new("CLI_NOT_FOUND", e))?;
        let val: Value = serde_json::from_str(&json_str)
            .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
        let human = if ctx.json {
            String::new()
        } else {
            show_formatted(&dir, &ix, query, kind, req.all, false)
                .map_err(|e| OgCliError::new("CLI_NOT_FOUND", e))?
        };
        Ok(ActionOutput::new(stamp_ok(val, true)).with_human(human))
    }
}
