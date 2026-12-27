//! Compact runtime binding table (`packages/engine/src/generated/bindings.ts`)
//! and minimal JSON Schema subset (`og-author`'s build-time `$defs`).

use super::{GENERATED_BY, bindings as all_bindings, default_json, joined};
use crate::index::{Index, TypeDecl};
use crate::json::Json;
use crate::model::*;
use std::collections::{BTreeMap, VecDeque};

fn strings<'s>(items: impl IntoIterator<Item = &'s str>) -> Json {
    Json::Arr(items.into_iter().map(Json::str).collect())
}

/// Compact TypeScript runtime binding tables: only the slices the runtime and
/// web host actually read (no 700 KB JSON file or bundler slimming hook).
pub fn bindings_ts(ix: &Index<'_>) -> String {
    let api = ix.api;
    let mut columns = Vec::new();
    let mut components = Vec::new();
    let mut resources = Vec::new();
    let mut events = Vec::new();
    for m in &api.modules {
        for item in &m.items {
            match item {
                Item::Column(c) if c.list => columns.push(
                    Json::obj()
                        .with("name", Json::str(c.name.clone()))
                        .with("list", Json::Bool(true)),
                ),
                Item::Column(c) => {
                    let mut o = Json::obj()
                        .with("name", Json::str(c.name.clone()))
                        .with("array", Json::str(c.array.clone()))
                        .with("stride", Json::num(c.stride))
                        .with("value", Json::str(c.value.to_string()));
                    if c.capacity {
                        o.set("capacity", Json::Bool(true));
                    }
                    columns.push(o);
                }
                Item::Record(r) => {
                    if r.kind == RecordKind::Event {
                        events.push(
                            Json::obj()
                                .with("name", Json::str(r.name.clone()))
                                .with("schema", Json::str(super::schema_name(&r.name))),
                        );
                        continue;
                    }
                    let fields = r
                        .fields
                        .iter()
                        .map(|f| {
                            let mut o = Json::obj().with("name", Json::str(f.name.clone()));
                            match (ix.capacity(&f.ty), ix.list(&f.ty)) {
                                (Some(_), _) => o.set("column", Json::str(f.ty.name())),
                                (None, Some((element, n))) => {
                                    o.set("column", Json::str(element.to_string()));
                                    o.set("list", Json::num(n));
                                }
                                (None, None) => o.set("column", Json::str(f.ty.to_string())),
                            }
                            if let Some(d) = default_json(ix, &f.ty, f.default.as_deref()) {
                                o.set("default", d);
                            }
                            o
                        })
                        .collect();
                    let o = Json::obj()
                        .with("name", Json::str(r.name.clone()))
                        .with("schema", Json::str(super::schema_name(&r.name)))
                        .with("fields", Json::Arr(fields));
                    if r.kind == RecordKind::Component {
                        components.push(o);
                    } else {
                        resources.push(o);
                    }
                }
                _ => {}
            }
        }
    }

    let mut result_symbols = Vec::new();
    let mut probe_params = Vec::new();
    let mut dev_calls = Vec::new();
    for b in all_bindings(ix) {
        let returns = b
            .function
            .map(|f| f.returns.to_string())
            .or_else(|| b.prop.map(|p| p.ty.to_string()))
            .unwrap_or_default();
        if returns.starts_with("Result<") {
            result_symbols.push(Json::str(b.symbol.clone()));
        }
        if !b.publish {
            dev_calls.push(
                Json::obj()
                    .with("symbol", Json::str(b.symbol.clone()))
                    .with("module", Json::str(b.module.name.clone()))
                    .with("returns", Json::str(returns)),
            );
        }
        if b.module.name == "probe"
            && b.kind == "method"
            && let Some(f) = b.function
        {
            let omit = crate::model::omittable(&f.params, ix);
            let checked: Vec<Json> = f
                .params
                .iter()
                .zip(omit)
                .enumerate()
                .filter_map(|(at, (p, optional))| {
                    let ty = p.ty.to_string();
                    let want = if ty == "String" {
                        "string"
                    } else if matches!(ty.as_str(), "u32" | "i32" | "f32" | "f64") {
                        "number"
                    } else {
                        return None;
                    };
                    Some(
                        Json::obj()
                            .with("name", Json::str(p.name.clone()))
                            .with("at", Json::num(at))
                            .with("optional", Json::Bool(optional))
                            .with("want", Json::str(want)),
                    )
                })
                .collect();
            if !checked.is_empty() {
                probe_params.push(Json::Arr(vec![
                    Json::str(b.name.to_string()),
                    Json::Arr(checked),
                ]));
            }
        }
    }

    format!(
        "// {GENERATED_BY}\n\
         // Compact runtime binding tables derived from crates/og-api/api/.\n\n\
         export interface BindingColumnSpec {{\n\
         \x20 readonly name: string;\n\
         \x20 readonly array?: \"Float32Array\" | \"Float64Array\" | \"Uint32Array\" | \"Int32Array\" | \"Uint8Array\";\n\
         \x20 readonly stride?: number;\n\
         \x20 readonly value?: string;\n\
         \x20 readonly capacity?: boolean;\n\
         \x20 readonly list?: boolean;\n\
         }}\n\n\
         export interface BindingFieldSpec {{\n\
         \x20 readonly name: string;\n\
         \x20 readonly column?: string;\n\
         \x20 readonly default?: unknown;\n\
         \x20 readonly list?: number;\n\
         }}\n\n\
         export interface BindingRecordSpec {{\n\
         \x20 readonly name: string;\n\
         \x20 readonly schema: string;\n\
         \x20 readonly fields: readonly BindingFieldSpec[];\n\
         }}\n\n\
         export interface BindingEventSpec {{\n\
         \x20 readonly name: string;\n\
         \x20 readonly schema: string;\n\
         }}\n\n\
         export interface BindingProbeParam {{\n\
         \x20 readonly name: string;\n\
         \x20 readonly at: number;\n\
         \x20 readonly optional: boolean;\n\
         \x20 readonly want: \"string\" | \"number\";\n\
         }}\n\n\
         export interface BindingDevCall {{\n\
         \x20 readonly symbol: string;\n\
         \x20 readonly module: string;\n\
         \x20 readonly returns: string;\n\
         }}\n\n\
         export const COLUMNS: readonly BindingColumnSpec[] = {};\n\
         export const COMPONENTS: readonly BindingRecordSpec[] = {};\n\
         export const RESOURCES: readonly BindingRecordSpec[] = {};\n\
         export const EVENTS: readonly BindingEventSpec[] = {};\n\
         export const RESULT_SYMBOLS: ReadonlySet<string> = new Set({});\n\
         export const PROBE_PARAMS: ReadonlyMap<string, readonly BindingProbeParam[]> = new Map({});\n\
         export const DEV_CALLS: readonly BindingDevCall[] = {};\n\
         /** The og.<module> functions whose callers declare records: `[module, function, reads, writes]`. */\n\
         export const CALL_ACCESS: readonly (readonly [string, string, readonly string[], readonly string[]])[] = {};\n",
        Json::Arr(columns).compact(),
        Json::Arr(components).compact(),
        Json::Arr(resources).compact(),
        Json::Arr(events).compact(),
        Json::Arr(result_symbols).compact(),
        Json::Arr(probe_params).compact(),
        Json::Arr(dev_calls).compact(),
        Json::Arr(
            super::call_access(ix)
                .into_iter()
                .map(|call| {
                    let mut parts = call.path.splitn(3, '.').skip(1);
                    Json::Arr(vec![
                        Json::str(parts.next().unwrap_or_default().to_string()),
                        Json::str(parts.next().unwrap_or_default().to_string()),
                        strings(call.reads.iter().map(String::as_str)),
                        strings(call.writes.iter().map(String::as_str)),
                    ])
                })
                .collect(),
        )
        .compact(),
    )
}

fn collect_refs(v: &Json, out: &mut Vec<String>) {
    match v {
        Json::Obj(pairs) => {
            for (k, val) in pairs {
                if k == "$ref"
                    && let Json::Str(s) = val
                    && let Some(name) = s.strip_prefix("#/$defs/")
                {
                    out.push(name.to_string());
                } else {
                    collect_refs(val, out);
                }
            }
        }
        Json::Arr(items) => {
            for item in items {
                collect_refs(item, out);
            }
        }
        _ => {}
    }
}

/// Minimal JSON Schema `$defs` containing only the transitive closure of `roots`.
pub fn author_schema(ix: &Index<'_>, roots: &[&str]) -> String {
    let mut by_name: BTreeMap<&str, (&Module, &Item)> = BTreeMap::new();
    for m in &ix.api.modules {
        for item in &m.items {
            match item {
                Item::Fn(_)
                | Item::Interface(_)
                | Item::Callback(_)
                | Item::Const(_)
                | Item::Column(_)
                | Item::Value(_) => {}
                other => {
                    by_name.insert(other.name(), (m, other));
                }
            }
        }
    }
    let mut defs_map: BTreeMap<String, Json> = BTreeMap::new();
    let mut queue: VecDeque<String> = roots.iter().map(|s| (*s).to_string()).collect();
    while let Some(name) = queue.pop_front() {
        if defs_map.contains_key(&name) {
            continue;
        }
        let Some(&(m, item)) = by_name.get(name.as_str()) else {
            panic!("og_idl::author_schema: unknown IDL type `{name}`");
        };
        let Some(def) = def_json(ix, m, item) else {
            continue;
        };
        let mut refs = Vec::new();
        collect_refs(&def, &mut refs);
        for r in refs {
            if !defs_map.contains_key(&r) {
                queue.push_back(r);
            }
        }
        defs_map.insert(name, def);
    }
    let mut defs = Json::obj();
    for (k, v) in defs_map {
        defs.set(&k, v);
    }
    Json::obj().with("$defs", defs).compact()
}

fn def_json(ix: &Index<'_>, m: &Module, item: &Item) -> Option<Json> {
    let base = |kind: &str, doc: &[String]| {
        Json::obj()
            .with("x-og-kind", Json::str(kind))
            .with("x-og-module", Json::str(m.name.clone()))
            .with("description", Json::str(joined(doc)))
    };
    Some(match item {
        Item::Handle(h) => base("handle", &h.doc)
            .with("type", Json::str("integer"))
            .with("minimum", Json::num(0)),
        Item::Struct(s) => {
            let mut o = base(if s.desc { "desc" } else { "struct" }, &s.doc);
            object_body(ix, &mut o, &s.fields, !s.desc, None);
            o
        }
        Item::Record(r) => {
            let mut o = base(r.kind.as_str(), &r.doc);
            object_body(ix, &mut o, &r.fields, r.kind == RecordKind::Event, None);
            o
        }
        Item::Enum(e) => {
            let mut variants = Json::obj();
            for v in &e.variants {
                variants.set(&v.name, Json::str(joined(&v.doc)));
            }
            let mut schema = base("enum", &e.doc).with("type", Json::str("string"));
            let values = strings(e.variants.iter().map(|v| v.name.as_str()));
            if e.patterns.is_empty() {
                schema.set("enum", values);
            } else {
                let mut alternatives = vec![Json::obj().with("enum", values)];
                for p in &e.patterns {
                    let parts: Vec<String> = p
                        .name
                        .split("${string}")
                        .map(|s| {
                            s.chars()
                                .map(|c| {
                                    if ".*+?^$()[]{}|\\".contains(c) {
                                        format!("\\{c}")
                                    } else {
                                        c.to_string()
                                    }
                                })
                                .collect()
                        })
                        .collect();
                    alternatives.push(Json::obj().with(
                        "pattern",
                        Json::str(format!("^{}$", parts.join("[\\s\\S]*"))),
                    ));
                }
                schema.set("anyOf", Json::Arr(alternatives));
            }
            schema.set("x-og-variants", variants);
            schema
        }
        Item::Union(u) => {
            if u.repr == UnionRepr::Primitive {
                return Some(
                    base("union", &u.doc).with(
                        "anyOf",
                        Json::Arr(
                            u.cases
                                .iter()
                                .map(|c| {
                                    c.payload.as_ref().map_or_else(
                                        || Json::obj().with("type", Json::str("null")),
                                        |p| type_schema(ix, p),
                                    )
                                })
                                .collect(),
                        ),
                    ),
                );
            }
            let UnionRepr::Tagged(tag) = &u.repr else {
                unreachable!()
            };
            let cases = u
                .cases
                .iter()
                .map(|c| {
                    let payload = c.payload.as_ref().and_then(|p| ix.structure(p.name()));
                    let fields = payload.map(|s| s.fields.as_slice()).unwrap_or(&[]);
                    // A desc payload's fields default, as when it stands alone.
                    let required = !payload.is_some_and(|s| s.desc);
                    let mut o = Json::obj().with("description", Json::str(joined(&c.doc)));
                    object_body(ix, &mut o, fields, required, Some((tag, &c.name)));
                    if let Some(p) = &c.payload {
                        o.set("x-og-payload", Json::str(p.to_string()));
                    }
                    o
                })
                .collect();
            base("union", &u.doc)
                .with("x-og-tag", Json::str(tag.clone()))
                .with("oneOf", Json::Arr(cases))
        }
        _ => return None,
    })
}

fn object_body(
    ix: &Index<'_>,
    o: &mut Json,
    fields: &[Field],
    required: bool,
    tag: Option<(&str, &str)>,
) {
    o.set("type", Json::str("object"));
    let mut props = Json::obj();
    let mut req = Vec::new();
    if let Some((t, v)) = tag {
        props.set(t, Json::obj().with("const", Json::str(v)));
        req.push(t.to_string());
    }
    for f in fields {
        let mut p = type_schema(ix, &f.ty);
        p.set("description", Json::str(joined(&f.doc)));
        if let Some(d) = default_json(ix, &f.ty, f.default.as_deref())
            && (f.default.is_some() || !required)
        {
            p.set("default", d);
        }
        if let Some(n) = f.min {
            p.set("minimum", Json::num(n));
        }
        if let Some(n) = f.max {
            p.set("maximum", Json::num(n));
        }
        if let Some(n) = f.step {
            p.set("x-og-step", Json::num(n));
        }
        if let Some(u) = &f.unit {
            p.set("x-og-unit", Json::str(u.clone()));
        }
        if let Some(l) = &f.label {
            p.set("x-og-label", Json::str(l.clone()));
        }
        if let Some(w) = &f.worldspace {
            p.set("x-og-worldspace", Json::str(w.clone()));
        }
        if f.tunable {
            p.set("x-og-tunable", Json::Bool(true));
        }
        if f.readonly {
            p.set("readOnly", Json::Bool(true));
        }
        props.set(&f.name, p);
        if required && !f.optional {
            req.push(f.name.clone());
        }
    }
    o.set("properties", props);
    // An object's keys are read back sorted: the order they are declared in.
    o.set(
        "x-og-order",
        strings(fields.iter().map(|f| f.name.as_str())),
    );
    if !req.is_empty() {
        o.set("required", strings(req.iter().map(String::as_str)));
    }
    o.set("additionalProperties", Json::Bool(false));
}

fn type_schema(ix: &Index<'_>, ty: &TypeRef) -> Json {
    let name = ty.name();
    let args = ty.args();
    let t = |s: &str| Json::obj().with("type", Json::str(s));
    if let Some(n) = ix.capacity(ty) {
        // JSON Schema counts characters; the capacity is bytes of UTF-8.
        return t("string").with("x-og-capacity", Json::num(n));
    }
    match name {
        "Void" => t("null"),
        "bool" => t("boolean"),
        "u32" => t("integer")
            .with("minimum", Json::num(0))
            .with("maximum", Json::num(u32::MAX)),
        "i32" => t("integer")
            .with("minimum", Json::num(i32::MIN))
            .with("maximum", Json::num(i32::MAX)),
        "f32" | "f64" => t("number"),
        "String" => t("string"),
        "Bytes" => t("string").with("contentEncoding", Json::str("base64")),
        "Float32Array" | "Float64Array" | "Uint32Array" | "Int32Array" | "Uint8Array" => {
            t("array").with("items", t("number"))
        }
        "List" => {
            let list = t("array").with("items", type_schema(ix, &args[0]));
            match ix.list(ty) {
                Some((_, n)) => list.with("maxItems", Json::num(n)),
                None => list,
            }
        }
        "Map" => t("object").with("additionalProperties", type_schema(ix, &args[0])),
        "Option" => Json::obj().with(
            "anyOf",
            Json::Arr(vec![type_schema(ix, &args[0]), t("null")]),
        ),
        "OneOf" => Json::obj().with(
            "anyOf",
            Json::Arr(vec![type_schema(ix, &args[0]), type_schema(ix, &args[1])]),
        ),
        "Array" => {
            let n = match args.get(1) {
                Some(TypeRef::Int(n)) => *n,
                _ => 0,
            };
            t("array")
                .with("items", type_schema(ix, &args[0]))
                .with("minItems", Json::num(n))
                .with("maxItems", Json::num(n))
        }
        _ => match ix.decl(name) {
            Some(TypeDecl::Interface(_) | TypeDecl::Callback(_)) | None => {
                Json::obj().with("x-og-type", Json::str(ty.to_string()))
            }
            Some(_) => Json::obj().with("$ref", Json::str(format!("#/$defs/{name}"))),
        },
    }
}
