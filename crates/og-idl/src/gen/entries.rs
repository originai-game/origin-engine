//! Direct API reference entry generator for `packages/knowledge/api.tsv`.
//!
//! Emits structured [`Entry`] records directly from the validated IDL in
//! declaration order (no intermediate Markdown page tree, HTML anchors, or
//! cross-file relative links).

use super::{Binding, bindings, default_json, schema_name, ts};
use crate::index::Index;
use crate::model::*;
use crate::search::{ALSO_KNOWN_AS, Entry, first_sentence};
use std::fmt::Write;

/// The prefix of a module overview's line naming its core items, which
/// `og api show <module>` reads to filter default vs `--all` members.
pub const CORE_PREFIX: &str = "- **Core** (what most games use): ";

/// Every public API reference entry from the IDL, in declaration order.
pub fn entries(ix: &Index<'_>) -> Vec<Entry> {
    let binds = bindings(ix);
    let mut out = Vec::new();
    for m in &ix.api.modules {
        if m.visibility == Visibility::Internal {
            continue;
        }
        emit_module(&mut out, ix, m, &binds);
    }
    out
}

// ── text helpers ────────────────────────────────────────────────────────────

fn cell(s: &str) -> String {
    let s = s.replace('\n', " ").replace('|', "\\|");
    if s.is_empty() { "—".into() } else { s }
}

fn code(s: &str) -> String {
    if s.is_empty() {
        "—".into()
    } else {
        format!("`{}`", s.replace('|', "\\|"))
    }
}

fn also_known_as(out: &mut String, aliases: &[String]) {
    if !aliases.is_empty() {
        out.push_str(ALSO_KNOWN_AS);
        out.push_str(&aliases.join(", "));
        out.push_str("\n\n");
    }
}

fn paragraphs(out: &mut String, doc: &[String]) {
    for (i, d) in doc.iter().enumerate() {
        out.push_str(d);
        let row = |l: Option<&String>| l.is_some_and(|l| l.starts_with('|'));
        out.push_str(if row(Some(d)) && row(doc.get(i + 1)) {
            "\n"
        } else {
            "\n\n"
        });
    }
}

fn first(doc: &[String]) -> &str {
    doc.first().map_or("", String::as_str)
}

fn number(n: f64) -> String {
    format!("{n}")
}

fn has_fns(m: &Module) -> bool {
    m.items.iter().any(|i| matches!(i, Item::Fn(_)))
}

fn place_text(m: &Module) -> String {
    if !has_fns(m) {
        return "none at module level (its members live on the types below)".to_string();
    }
    match m.place {
        Place::Top => {
            "named exports of the package: `import { … } from \"@origingame/engine\"`".to_string()
        }
        Place::Root => "members of the root object `og` (`og.<fn>`)".to_string(),
        Place::Namespace => format!("the namespace `og.{}`", m.name),
    }
}

fn publish_text(publish: bool) -> &'static str {
    if publish { "kept" } else { "dropped" }
}

fn value_path(m: &Module, name: &str) -> String {
    match m.place {
        Place::Top => name.to_string(),
        Place::Root => format!("og.{name}"),
        Place::Namespace => format!("og.{}.{name}", m.name),
    }
}

fn item_core_label(m: &Module, item: &Item) -> String {
    match item {
        Item::Fn(f) => value_path(m, &f.name),
        Item::Const(c) => c.name.clone(),
        Item::Column(c) => c.name.clone(),
        Item::Record(r) => format!("og.{}", r.name),
        Item::Struct(s) => s.name.clone(),
        Item::Enum(e) => e.name.clone(),
        Item::Union(u) => u.name.clone(),
        Item::Handle(h) => h.name.clone(),
        Item::Interface(i) => i.name.clone(),
        Item::Callback(c) => c.name.clone(),
        Item::Value(v) => value_path(m, &v.name),
    }
}

fn find<'b, 'a>(
    binds: &'b [Binding<'a>],
    module: &str,
    owner: Option<&str>,
    name: &str,
) -> Option<&'b Binding<'a>> {
    binds
        .iter()
        .find(|b| b.module.name == module && b.owner == owner && b.name == name)
}

// ── tables ──────────────────────────────────────────────────────────────────

fn field_notes(f: &Field) -> String {
    let mut n = Vec::new();
    // `number` in TypeScript, refused with a fraction when it is written.
    if matches!(f.ty.name(), "u32" | "i32") {
        n.push("a whole number".to_string());
    }
    if f.tunable {
        n.push("tunable".to_string());
    }
    if f.readonly {
        n.push("read only".to_string());
    }
    if f.weak {
        n.push("may name a despawned entity".to_string());
    }
    if f.optional {
        n.push("optional".to_string());
    }
    if let Some(l) = &f.label {
        n.push(format!("label “{l}”"));
    }
    if let Some(w) = &f.worldspace {
        n.push(format!("worldspace `{w}`"));
    }
    n.join(", ")
}

fn range(f: &Field) -> String {
    let mut r = match (f.min, f.max) {
        (Some(a), Some(b)) => format!("{} … {}", number(a), number(b)),
        (Some(a), None) => format!("≥ {}", number(a)),
        (None, Some(b)) => format!("≤ {}", number(b)),
        (None, None) => String::new(),
    };
    if let Some(s) = f.step {
        if !r.is_empty() {
            r.push_str(", ");
        }
        let _ = write!(r, "step {}", number(s));
    }
    r
}

fn fields_table(out: &mut String, ix: &Index<'_>, fields: &[Field], groups: &[FieldGroup]) {
    let mut start = 0;
    while start < fields.len() {
        let group = fields[start].group.as_deref();
        let end = fields[start..]
            .iter()
            .position(|f| f.group.as_deref() != group)
            .map_or(fields.len(), |n| start + n);
        if let Some(g) = group.and_then(|n| groups.iter().find(|g| g.name == n)) {
            let _ = writeln!(out, "#### {}\n", g.name);
            paragraphs(out, &g.doc);
        }
        field_rows(out, ix, &fields[start..end]);
        start = end;
    }
}

fn field_rows(out: &mut String, ix: &Index<'_>, fields: &[Field]) {
    out.push_str("| Field | Type | Default | Range | Unit | Notes | Doc |\n");
    out.push_str("|---|---|---|---|---|---|---|\n");
    for f in fields {
        let default = default_json(ix, &f.ty, f.default.as_deref())
            .map(|j| ts::compact_json(&j))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} | {} | {} | {} |",
            f.name,
            code(&ts::type_text(ix, &f.ty, &[])),
            code(&default),
            cell(&range(f)),
            f.unit.as_deref().map_or_else(|| "—".to_string(), code),
            cell(&match ix.capacity(&f.ty) {
                None if ix.list(&f.ty).is_some() => {
                    let (element, n) = ix.list(&f.ty).expect("a list");
                    let notes = field_notes(f);
                    let text = format!(
                        "a list of at most {n} `{element}` (`List.{element}.{n}`): reads a frozen copy, writes a whole array"
                    );
                    if notes.is_empty() {
                        text
                    } else {
                        format!("{text}, {notes}")
                    }
                }
                Some(n) => {
                    let notes = field_notes(f);
                    let text = format!("`{}({n})`: at most {n} bytes of UTF-8", f.ty.name());
                    if notes.is_empty() {
                        text
                    } else {
                        format!("{text}, {notes}")
                    }
                }
                None => field_notes(f),
            }),
            cell(&f.doc.join(" ")),
        );
    }
    out.push('\n');
}

fn params_table(out: &mut String, ix: &Index<'_>, params: &[Param], generics: &[Generic]) {
    if params.is_empty() {
        return;
    }
    let omit = omittable(params, ix);
    out.push_str("| Parameter | Type | Optional | Doc |\n|---|---|---|---|\n");
    for (p, o) in params.iter().zip(omit) {
        let mut doc = p.doc.join(" ");
        if let Some(d) = &p.default
            && let Some(j) = default_json(ix, &p.ty, Some(d))
        {
            let _ = write!(doc, " Default `{}`.", ts::compact_json(&j));
        }
        if p.flatten {
            doc.push_str(" Its fields travel as the call's own parameters on the wire.");
        }
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} |",
            p.name,
            code(&ts::type_text(ix, &p.ty, generics)),
            if o { "yes" } else { "no" },
            cell(&doc),
        );
    }
    out.push('\n');
}

// ── entry builders ──────────────────────────────────────────────────────────

fn callable_body(ix: &Index<'_>, f: &Function, path: &str, level: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{level} `{path}`\n");
    paragraphs(&mut out, &f.doc);
    if let Some(sentence) = super::access_sentence(f) {
        let _ = writeln!(out, "{sentence}\n");
    }
    also_known_as(&mut out, &f.aliases);
    let _ = writeln!(out, "```ts\n{path}{}\n```\n", ts::signature(ix, f));
    params_table(&mut out, ix, &f.params, &f.generics);
    let ret = ts::type_text(ix, &f.returns, &f.generics);
    if f.returns_doc.is_empty() {
        let _ = writeln!(out, "**Returns** `{ret}`.");
    } else {
        let _ = writeln!(out, "**Returns** `{ret}`: {}", f.returns_doc.join(" "));
    }
    out.trim_end().to_string()
}

fn emit_module(out: &mut Vec<Entry>, ix: &Index<'_>, m: &Module, binds: &[Binding<'_>]) {
    // Module overview entry.
    let mut overview = String::new();
    let _ = writeln!(overview, "# The `{}` module\n", m.name);
    paragraphs(&mut overview, &m.doc);
    let _ = writeln!(
        overview,
        "- **TypeScript**: functions are {}; components, resources and events are tokens on `og`.",
        place_text(m)
    );
    let _ = writeln!(
        overview,
        "- **Publish builds**: {} (members may override).",
        publish_text(m.publish)
    );
    if !m.core.is_empty() {
        let names: Vec<String> = m
            .items
            .iter()
            .filter(|i| m.core.iter().any(|c| c == i.name()))
            .map(|i| format!("`{}`", item_core_label(m, i)))
            .collect();
        let _ = writeln!(
            overview,
            "{CORE_PREFIX}{}; {} more are advanced (`og api show {} --all`).",
            names.join(", "),
            m.items.len() - names.len(),
            m.name
        );
    }
    out.push(Entry {
        name: m.name.clone(),
        kind: "module".to_string(),
        module: m.name.clone(),
        summary: first_sentence(first(&m.doc)),
        body: overview.trim_end().to_string(),
    });

    for item in &m.items {
        match item {
            Item::Fn(f) => {
                let bind = find(binds, &m.name, None, &f.name);
                let path = bind.map_or_else(|| value_path(m, &f.name), |b| b.path.clone());
                let body = callable_body(ix, f, &path, "###");
                out.push(Entry {
                    name: path,
                    kind: "fn".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&f.doc)),
                    body,
                });
            }
            Item::Record(r) => {
                let mut body = String::new();
                let _ = writeln!(body, "### `og.{}` ({})\n", r.name, r.kind.as_str());
                paragraphs(&mut body, &r.doc);
                also_known_as(&mut body, &r.aliases);
                let _ = writeln!(
                    body,
                    "Token `og.{}`, registered under the schema name `{}`; its value type is `{}`.\n",
                    r.name,
                    schema_name(&r.name),
                    r.name
                );
                fields_table(&mut body, ix, &r.fields, &r.groups);
                out.push(Entry {
                    name: format!("og.{}", r.name),
                    kind: "record".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&r.doc)),
                    body: body.trim_end().to_string(),
                });
                for f in &r.methods {
                    let path = format!("{}.{}", r.name, f.name);
                    let mbody = callable_body(ix, f, &path, "####");
                    out.push(Entry {
                        name: path,
                        kind: "member".to_string(),
                        module: m.name.clone(),
                        summary: first_sentence(first(&f.doc)),
                        body: mbody,
                    });
                }
            }
            Item::Interface(i) => {
                let mut body = String::new();
                let _ = writeln!(body, "### `{}` (interface)\n", i.name);
                paragraphs(&mut body, &i.doc);
                also_known_as(&mut body, &i.aliases);
                if let Some(base) = &i.extends {
                    let _ = writeln!(
                        body,
                        "Extends `{base}`: every member of it is a member here.\n"
                    );
                }
                out.push(Entry {
                    name: i.name.clone(),
                    kind: "type".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&i.doc)),
                    body: body.trim_end().to_string(),
                });
                for mem in &i.members {
                    match mem {
                        Member::Fn(f) => {
                            let path = format!("{}.{}", i.name, f.name);
                            let mbody = callable_body(ix, f, &path, "####");
                            out.push(Entry {
                                name: path,
                                kind: "member".to_string(),
                                module: m.name.clone(),
                                summary: first_sentence(first(&f.doc)),
                                body: mbody,
                            });
                        }
                        Member::Prop(p) => {
                            let path = format!("{}.{}", i.name, p.name);
                            let mut pbody = String::new();
                            let _ = writeln!(pbody, "#### `{path}` (property)\n");
                            paragraphs(&mut pbody, &p.doc);
                            let _ = writeln!(
                                pbody,
                                "```ts\nreadonly {}: {}\n```",
                                p.name,
                                ts::type_text(ix, &p.ty, &[])
                            );
                            out.push(Entry {
                                name: path,
                                kind: "member".to_string(),
                                module: m.name.clone(),
                                summary: first_sentence(first(&p.doc)),
                                body: pbody.trim_end().to_string(),
                            });
                        }
                    }
                }
            }
            Item::Struct(s) => {
                let kind_label = if s.desc { "desc struct" } else { "struct" };
                let mut body = String::new();
                let _ = writeln!(body, "### `{}` ({kind_label})\n", s.name);
                paragraphs(&mut body, &s.doc);
                also_known_as(&mut body, &s.aliases);
                if s.desc {
                    body.push_str(
                        "A desc: every field may be omitted and takes its default; `{}` is valid.\n\n",
                    );
                }
                fields_table(&mut body, ix, &s.fields, &s.groups);
                out.push(Entry {
                    name: s.name.clone(),
                    kind: "type".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&s.doc)),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Enum(e) => {
                let mut body = String::new();
                let _ = writeln!(body, "### `{}` (enum)\n", e.name);
                paragraphs(&mut body, &e.doc);
                also_known_as(&mut body, &e.aliases);
                let _ = writeln!(
                    body,
                    "A string: one of the variants below. The zero value is `\"{}\"`.\n",
                    e.variants.first().map_or("", |v| v.name.as_str())
                );
                body.push_str("| Variant | Doc |\n|---|---|\n");
                for v in &e.variants {
                    let _ = writeln!(body, "| `\"{}\"` | {} |", v.name, cell(&v.doc.join(" ")));
                }
                for p in &e.patterns {
                    let _ = writeln!(body, "| `{}` | {} |", p.name, cell(&p.doc.join(" ")));
                }
                out.push(Entry {
                    name: e.name.clone(),
                    kind: "type".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&e.doc)),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Union(u) => {
                let mut body = String::new();
                let _ = writeln!(body, "### `{}` (union)\n", u.name);
                paragraphs(&mut body, &u.doc);
                also_known_as(&mut body, &u.aliases);
                let tag = match &u.repr {
                    UnionRepr::Tagged(tag) => {
                        let _ = writeln!(body, "Tagged by `{tag}`.\n");
                        Some(tag)
                    }
                    UnionRepr::Primitive => {
                        let _ = writeln!(
                            body,
                            "Selected by the OGWire primitive tag; no wrapper object.\n"
                        );
                        None
                    }
                };
                body.push_str("| Case | Payload | Doc |\n|---|---|---|\n");
                for c in &u.cases {
                    let _ = writeln!(
                        body,
                        "| `{}` | {} | {} |",
                        tag.map_or_else(|| c.name.clone(), |tag| format!("{tag}: {:?}", c.name)),
                        c.payload
                            .as_ref()
                            .map_or_else(|| "—".to_string(), |p| format!("`{p}`")),
                        cell(&c.doc.join(" "))
                    );
                }
                out.push(Entry {
                    name: u.name.clone(),
                    kind: "type".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&u.doc)),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Handle(h) => {
                let mut body = String::new();
                let _ = writeln!(body, "### `{}` (handle)\n", h.name);
                paragraphs(&mut body, &h.doc);
                body.push_str("A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.");
                out.push(Entry {
                    name: h.name.clone(),
                    kind: "type".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&h.doc)),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Callback(c) => {
                let mut body = String::new();
                let _ = writeln!(body, "### `{}` (callback)\n", c.name);
                paragraphs(&mut body, &c.doc);
                let _ = writeln!(
                    body,
                    "Game code supplies this function.\n\n```ts\ntype {} = {}\n```\n",
                    c.name,
                    ts::callback_signature(ix, c)
                );
                params_table(&mut body, ix, &c.params, &[]);
                out.push(Entry {
                    name: c.name.clone(),
                    kind: "type".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&c.doc)),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Value(v) => {
                let path = value_path(m, &v.name);
                let mut body = String::new();
                let _ = writeln!(body, "### `{path}`\n");
                paragraphs(&mut body, &v.doc);
                let _ = writeln!(
                    body,
                    "```ts\nconst {}: {}\n```",
                    v.name,
                    ts::type_text(ix, &v.ty, &[])
                );
                out.push(Entry {
                    name: path,
                    kind: "value".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(first(&v.doc)),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Column(c) => {
                let stride = if c.capacity {
                    "the capacity".to_string()
                } else if c.list {
                    "the element's × (capacity + 1)".to_string()
                } else {
                    c.stride.to_string()
                };
                let (value, array) = if c.list {
                    (
                        "an array of the element's".to_string(),
                        "the element's".to_string(),
                    )
                } else {
                    (
                        code(&ts::type_text(ix, &c.value, &[])),
                        format!("`{}`", c.array),
                    )
                };
                let doc = c.doc.join(" ");
                let body = format!(
                    "### `{}` (column)\n\nValue: {value} · Typed array: {array} · Stride: {stride}.\n\n{doc}",
                    c.name
                );
                out.push(Entry {
                    name: c.name.clone(),
                    kind: "column".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(&doc),
                    body: body.trim_end().to_string(),
                });
            }
            Item::Const(c) => {
                let doc = c.doc.join(" ");
                let body = format!(
                    "### `{}` (const)\n\n```ts\nconst {}: {} = {}\n```\n\n{doc}",
                    c.name,
                    c.name,
                    ts::type_text(ix, &c.ty, &[]),
                    crate::values::show(&c.value)
                );
                out.push(Entry {
                    name: c.name.clone(),
                    kind: "const".to_string(),
                    module: m.name.clone(),
                    summary: first_sentence(&doc),
                    body: body.trim_end().to_string(),
                });
            }
        }
    }
}
