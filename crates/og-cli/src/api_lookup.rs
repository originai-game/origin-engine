//! `og api find <words>`, `og api show <name>` and `og api list`: the API
//! reference read directly from the single-file index (`packages/knowledge/api.tsv`,
//! shipped in `@origingame/engine` as `knowledge/api.tsv`). `find` ranks entries
//! with BM25F + quantized static embeddings fused by reciprocal rank; `show`
//! reads the matched entry's inline body directly from memory with zero extra
//! filesystem reads.

use og_core::reflect::source::declared;
use og_idl::search::{Doc, Hit, SearchIndex, bare, tokens};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub mod brief;
pub mod catalogue;
pub mod genres;

/// The ranked entries for `query`, best first, with their scores.
pub fn find<'a>(ix: &'a SearchIndex, query: &str, kind: Option<&str>) -> Vec<(&'a Doc, Hit)> {
    ix.search(query, kind)
        .into_iter()
        .map(|h| (&ix.docs[h.doc], h))
        .collect()
}

/// How many fields a phrase leads its results with.
const FIELDS: usize = 6;

/// The fields whose whole name `query` says in words, whatever is around them
/// ("motion blur" for og.PostEffects.motionBlur, "clear coat" for clearcoat):
/// each as `og api show` takes it, with its entry's place in `hits` and what
/// it says, the best entries' first and each name once before any comes again.
/// One word names too many of them.
fn said_fields(hits: &[(&Doc, Hit)], query: &str) -> Vec<(String, usize, String)> {
    let words = tokens(query);
    let said: Vec<&[String]> = (2..=words.len()).flat_map(|n| words.windows(n)).collect();
    let mut first: Vec<(String, usize, String)> = Vec::new();
    let mut again = Vec::new();
    let mut names = BTreeSet::new();
    for (at, (doc, _)) in hits.iter().enumerate() {
        let body = doc.body.to_lowercase();
        // Reading an entry's fields takes longer than looking for their words.
        let holds = |name: &&[String]| name.iter().all(|word| body.contains(word));
        let said: BTreeSet<String> = said
            .iter()
            .filter(|n| holds(n))
            .map(|n| n.concat())
            .collect();
        if said.is_empty() {
            continue;
        }
        for (name, says) in brief::fields_named(&doc.body, |n| said.contains(&tokens(n).concat())) {
            let found = (format!("{}/{name}", doc.name), at, says);
            if names.insert(name) {
                first.push(found);
            } else if first
                .iter()
                .chain(&again)
                .all(|(seen, ..)| *seen != found.0)
            {
                again.push(found);
            }
        }
    }
    first.extend(again);
    first.truncate(FIELDS);
    first
}

/// The content files a word is written in, as a field, a kind of something or
/// a shader's function (`edge_at`, of which a search keeps `edge`): their
/// entries' names. Words of the engine's API lead the ranking of most
/// of them ("seed", "fill"), and none of those is what a file calls so.
fn written_in<'a>(ix: &'a SearchIndex, word: &str) -> Vec<&'a str> {
    (ix.docs.iter())
        .filter(|d| {
            let page = d.body.rsplit_once("```text\n").map_or("", |(_, page)| page);
            let called = |page: &str| {
                page.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .any(|w| w == word)
            };
            d.kind == "file"
                && (declared(page).any(|name| name.eq_ignore_ascii_case(word))
                    || word.contains('_') && called(page))
        })
        .map(|d| d.name.as_str())
        .collect()
}

/// `names` in one line, the parts of one file together:
/// `file:sfx, file:vfx/{emitter, rays}`.
fn in_a_line(names: &[&str]) -> String {
    let mut files: Vec<(&str, Vec<&str>)> = Vec::new();
    for name in names {
        let (file, part) = match name.split_once('/') {
            Some((file, part)) => (file, Some(part)),
            None => (*name, None),
        };
        match files.iter_mut().find(|(f, _)| *f == file) {
            Some((_, parts)) => parts.extend(part),
            None => files.push((file, part.into_iter().collect())),
        }
    }
    let said = files.iter().map(|(file, parts)| match parts[..] {
        [] => (*file).to_owned(),
        [part] => format!("{file}/{part}"),
        _ if parts.len() > 8 => format!("{file} ({} of its parts)", parts.len()),
        _ => format!("{file}/{{{}}}", parts.join(", ")),
    });
    said.collect::<Vec<_>>().join(", ")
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

/// A module's members by kind, one line each: what `og api show <module>`
/// lists after the overview. With a core tier, only the core ones unless `all`.
fn members(ix: &SearchIndex, module: &str, overview: &str, all: bool) -> String {
    let core = core(overview).filter(|_| !all);
    let mut out = String::new();
    let mut hidden = 0;
    for kind in ["fn", "record", "type", "value", "const", "column"] {
        let mut names: Vec<&str> = ix
            .docs
            .iter()
            .filter(|d| d.kind == kind && d.module == module)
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
    // A file kind goes by how it is called, too: `file.vfx`.
    let called = trimmed.strip_prefix("file.").map(|n| format!("file:{n}"));
    let want = bare(called.as_deref().unwrap_or(name));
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
    let last: Vec<&Doc> = items
        .iter()
        .copied()
        .filter(|d| bare(&d.name).rsplit('.').next() == Some(want.as_str()))
        .collect();
    if !last.is_empty() {
        return last;
    }
    // A type with no entry of its own is tabled in the entry that takes it
    // (`ScreenRule` in `defineScreenStack`, `ScatterField` in `file:scatter`);
    // a component's props are its entry.
    let tables = [
        format!("\n`{trimmed}`:\n"),
        format!("\nEach `{trimmed}`:\n"),
        format!("\n{trimmed} — "),
        format!("\n{trimmed} = "),
        format!("\n{trimmed}: one of these"),
    ];
    let props = trimmed.strip_suffix("Props");
    items
        .into_iter()
        .filter(|d| {
            tables.iter().any(|t| d.body.contains(t))
                || (d.kind == "control" || d.kind == "component") && props == Some(d.name.as_str())
        })
        .collect()
}

/// An entry as `show` prints it: what is read first, or all of it.
pub fn render(doc: &Doc, all: bool) -> String {
    let body = if all {
        doc.body.trim_end().to_owned()
    } else {
        brief::brief(&doc.body, &doc.name)
    };
    signed(&body, doc)
}

/// `text` with the entry it is of under it.
fn signed(text: &str, doc: &Doc) -> String {
    format!(
        "{text}\n\n({} · {}; module {})\n",
        doc.name, doc.kind, doc.module
    )
}

/// The part or field of an entry `name` asks for: `file:terrain/TerrainLod`,
/// `file:model/Plant/variants`, `og.Weather/kind`.
fn named_part(ix: &SearchIndex, name: &str, kind: Option<&str>) -> Option<(usize, String)> {
    name.rmatch_indices('/').find_map(|(slash, _)| {
        let doc = match_docs(ix, &name[..slash], kind).into_iter().next()?;
        let text = brief::part(&doc.body, &doc.name, &name[slash + 1..])?;
        let at = ix.docs.iter().position(|d| std::ptr::eq(d, doc))?;
        Some((at, signed(&text, doc)))
    })
}

fn show_data(
    ix: &SearchIndex,
    query: &str,
    kind: Option<&str>,
    every: bool,
    need_human: bool,
) -> Result<(Value, String), String> {
    let matched = if kind.is_none() && matches!(query, "commands" | "creation") {
        ix.docs
            .iter()
            .filter(|d| d.name == query && d.kind == query)
            .collect()
    } else {
        match_docs(ix, query, kind)
    };
    if matched.is_empty()
        && let Some((at, text)) = named_part(ix, query, kind)
    {
        let doc = &ix.docs[at];
        let row = json!({
            "name": doc.name,
            "kind": doc.kind,
            "module": doc.module,
            "summary": doc.summary,
            "text": text,
        });
        return Ok((json!({ "query": query, "entries": [row] }), text));
    }
    if matched.is_empty() {
        let near = find(ix, query, kind);
        let mut msg = format!("og api show: no entry named `{query}`.");
        if !near.is_empty() {
            msg.push_str("\nClose matches:");
            for (d, _) in near.iter().take(8) {
                let _ = write!(msg, "\n  {}  ({}, {})", d.name, d.kind, d.module);
            }
        }
        return Err(msg);
    }
    let mut text_out = String::new();
    let mut json_entries = Vec::with_capacity(matched.len());
    for (i, doc) in matched.iter().enumerate() {
        // A type with no entry of its own is the part of the entry that holds it.
        let part = (bare(&doc.name) != bare(query) && !every)
            .then(|| brief::part(&doc.body, &doc.name, query))
            .flatten();
        let rendered = match part {
            Some(part) => signed(&part, doc),
            None => render(doc, every),
        };
        let module_members = if doc.kind == "module" {
            Some(members(ix, &doc.module, &doc.body, every))
        } else {
            None
        };
        let mut row = json!({
            "name": doc.name,
            "kind": doc.kind,
            "module": doc.module,
            "summary": doc.summary,
            "text": rendered,
        });
        if let Some(data) = doc
            .body
            .split_once("```json\n")
            .and_then(|(_, rest)| rest.split_once("\n```"))
            .and_then(|(data, _)| serde_json::from_str::<Value>(data).ok())
        {
            row["metadata"] = data;
        }
        if let Some(m) = &module_members
            && !m.is_empty()
        {
            row["members"] = json!(m);
        }
        json_entries.push(row);
        if need_human {
            if i > 0 {
                text_out.push_str("\n---\n\n");
            }
            text_out.push_str(&rendered);
            if let Some(m) = &module_members {
                text_out.push_str(m);
            }
        }
    }
    Ok((json!({ "query": query, "entries": json_entries }), text_out))
}

fn list_value(ix: &SearchIndex, kind: Option<&str>) -> Value {
    let mut groups = serde_json::Map::new();
    for want in KINDS {
        let rows: Vec<_> = ix
            .docs
            .iter()
            .filter(|d| d.kind == want && kind.is_none_or(|k| k == want))
            .map(|d| json!({"name": d.name, "kind": d.kind, "module": d.module, "summary": d.summary}))
            .collect();
        groups.insert(group(want), Value::Array(rows));
    }
    Value::Object(groups)
}

fn group(kind: &str) -> String {
    match kind {
        "commands" | "creation" | "vfx" | "ui" => kind.to_string(),
        "class" => "classes".to_string(),
        _ => format!("{kind}s"),
    }
}

/// The single-file API index path: `OG_API_INDEX`, then checkout
/// `packages/knowledge/api.tsv`, or `knowledge/api.tsv` of an installed package.
fn api_index_for(project: Option<&Path>) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("OG_API_INDEX") {
        let path = PathBuf::from(p);
        if path.is_dir() {
            return Some(path.join(og_idl::search::API_INDEX_FILE));
        }
        return Some(path);
    }
    let cwd = project
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok());
    if let Some(pkg) = crate::project::engine_package(cwd.as_deref()) {
        let source = pkg.canonicalize().ok().and_then(|pkg| {
            let root = crate::find_root(&pkg)?;
            (pkg == root.join("packages/engine")).then(|| root.join(og_idl::API_INDEX_PATH))
        });
        for p in source
            .into_iter()
            .chain([pkg.join(og_idl::PACKAGE_API_INDEX_PATH)])
        {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let root = cwd
        .as_deref()
        .and_then(crate::find_root)
        .or_else(|| crate::find_root(&std::env::current_exe().ok()?))?;
    let p = root.join(og_idl::API_INDEX_PATH);
    p.is_file().then_some(p)
}

pub fn load_index(path: &Path) -> std::io::Result<SearchIndex> {
    let text = std::fs::read_to_string(path)?;
    SearchIndex::from_text(&text).ok_or_else(|| {
        std::io::Error::other(format!(
            "{} is not an og api index; run `og api gen`",
            path.display()
        ))
    })
}

/// The entry kinds `og api find --kind` takes.
pub const KINDS: [&str; 24] = [
    "diagnostic",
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
    "example",
    "control",
    "class",
    "system",
    "genre",
    "look",
    "vfx",
    "animation",
    "font",
    "commands",
    "creation",
];

// ── Typed Actions: api.list, api.find, api.show ──────────────────────────────
use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};

fn open_index(ctx: &ProjectCtx) -> Result<SearchIndex, OgCliError> {
    let base = ctx.root.as_deref().or(Some(ctx.caller_cwd.as_path()));
    let path = api_index_for(base).ok_or_else(|| {
        OgCliError::new(
            "CLI_NOT_FOUND",
            match crate::project::engine_package(base) {
                Some(package) => format!(
                    "the engine at {} has no API reference index; in an origin-engine checkout `og api gen` writes it",
                    package.display()
                ),
                None => format!("no API reference index found: {}", crate::project::NO_ENGINE),
            },
        )
    })?;
    load_index(&path).map_err(|e| {
        OgCliError::new(
            "CLI_IO_ERROR",
            format!("cannot read {}: {e}", path.display()),
        )
    })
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
        let ix = open_index(ctx)?;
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
        let ix = open_index(ctx)?;
        let hits = find(&ix, &query, kind);
        // An entry of that very name leads, then the fields the words name.
        let fields = match kind {
            None => said_fields(&hits, &og_idl::search::in_english(&query)),
            _ => Vec::new(),
        };
        let exact = hits.iter().take_while(|(_, h)| h.score >= 1.0).count();
        let entry = |(d, h): &'_ (&Doc, Hit)| {
            (
                d.name.clone(),
                d.kind.clone(),
                d.summary.clone(),
                h.clone(),
                d.module.clone(),
            )
        };
        let mut found: Vec<_> = hits.iter().take(limit).map(entry).collect();
        found.splice(
            exact.min(found.len())..exact.min(found.len()),
            fields.into_iter().map(|(name, at, says)| {
                let (_, _, _, hit, module) = entry(&hits[at]);
                (name, "field".to_owned(), says, hit, module)
            }),
        );
        let total = hits.len() + found.len() - hits.len().min(limit);
        found.truncate(limit);
        let rows: Vec<Value> = found
            .iter()
            .map(|(name, kind, summary, score, module)| {
                json!({
                    "name": name, "kind": kind, "module": module,
                    "summary": summary,
                    "score": (score.score * 10000.0).round() / 10000.0,
                    "bm25": score.bm25.map(|b| (b * 1000.0).round() / 1000.0),
                    "cosine": (f64::from(score.cosine) * 1000.0).round() / 1000.0,
                })
            })
            .collect();
        let ok = !hits.is_empty();
        let written = match kind {
            None | Some("file") => written_in(&ix, query.trim()),
            _ => Vec::new(),
        };
        let data = json!({ "ok": ok, "query": query, "total": total, "entries": rows, "writtenIn": written });
        let mut human = String::new();
        if !written.is_empty() {
            let _ = writeln!(
                human,
                "`{}` is written in: {}",
                query.trim(),
                in_a_line(&written)
            );
        }
        if hits.is_empty() {
            let _ = writeln!(
                human,
                "og api find: nothing matches `{query}`; try fewer or other words."
            );
        } else {
            for (name, kind, summary, _, module) in &found {
                let _ = writeln!(human, "{name}  ({kind}, {module}) — {summary}");
            }
            if total > limit {
                let _ = writeln!(
                    human,
                    "… {} more; narrow the words or pass --kind or --limit.",
                    total - limit
                );
            }
            let _ = writeln!(human, "`og api show <name>` prints one.");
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
    /// Print a long entry whole, and a module's advanced members too.
    #[serde(default)]
    pub all: bool,
}

pub struct ApiShowAction;

impl Action for ApiShowAction {
    type Req = ApiShowReq;
    type Resp = Value;

    const NAME: &'static str = "api.show";
    const CLI_PATH: &'static str = "api show";
    const SUMMARY: &'static str = "Read an API entry, a catalogue, `creation` (the options and their matrix) or `commands` (the vocabulary)";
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
        let ix = open_index(ctx)?;
        let (val, human) = show_data(&ix, query, kind, req.all, !ctx.json)
            .map_err(|e| OgCliError::new("CLI_NOT_FOUND", e))?;
        Ok(ActionOutput::new(stamp_ok(val, true)).with_human(human))
    }
}
