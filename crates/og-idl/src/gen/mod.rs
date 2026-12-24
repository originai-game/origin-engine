//! Generators from the validated model. Shared helpers live here.

pub mod calls;
pub mod entries;
pub mod generation;
pub mod host;
pub mod tables;
pub mod ts;
pub mod wire;

use crate::index::{Index, TypeDecl};
use crate::json::Json;
use crate::model::*;

pub const GENERATED_BY: &str =
    "Generated from crates/og-api/api/. Do not edit; change the IDL and regenerate.";

/// The schema name an engine-owned record registers under: dotted, so it
/// is the TypeScript token's path (`og.Transform`) and never collides with a
/// game's own PascalCase names.
pub fn schema_name(record: &str) -> String {
    format!("og.{record}")
}

/// `defineComponent` → `define_component`, `RuntimeProbe` → `runtime_probe`.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let prev_lower =
                i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
            if i > 0 && (prev_lower || (next_lower && chars[i - 1].is_ascii_uppercase())) {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

/// The records an og.<module> function's callers declare: its TypeScript
/// path (`og.combat.damage`), then what they list in their reads and in
/// their writes, by the names games and the runtime use (`og.Health`).
pub struct CallAccess {
    pub path: String,
    pub reads: Vec<String>,
    pub writes: Vec<String>,
}

/// Every og.<module> function that lists reads or writes, in declaration
/// order: the one table behind its documentation, `og check` and the
/// runtime's refusal at the call.
pub fn call_access(ix: &Index<'_>) -> Vec<CallAccess> {
    let mut out: Vec<CallAccess> = Vec::new();
    for module in &ix.api.modules {
        for item in &module.items {
            let Item::Fn(f) = item else { continue };
            if f.reads.is_empty() && f.writes.is_empty() {
                continue;
            }
            let path = format!("og.{}.{}", module.name, f.name);
            // Overloads share one runtime function and so one pair of lists.
            let at = match out.iter().position(|c| c.path == path) {
                Some(at) => at,
                None => {
                    out.push(CallAccess {
                        path,
                        reads: Vec::new(),
                        writes: Vec::new(),
                    });
                    out.len() - 1
                }
            };
            for name in f.writes.iter().map(|name| schema_name(name)) {
                out[at].reads.retain(|read| *read != name);
                if !out[at].writes.contains(&name) {
                    out[at].writes.push(name);
                }
            }
            for name in f.reads.iter().map(|name| schema_name(name)) {
                if !out[at].writes.contains(&name) && !out[at].reads.contains(&name) {
                    out[at].reads.push(name);
                }
            }
        }
    }
    out
}

/// What a function's documentation says of the reads and writes it lists.
pub fn access_sentence(f: &Function) -> Option<String> {
    let list = |names: &[String]| -> Option<String> {
        let names: Vec<String> = names.iter().map(|name| schema_name(name)).collect();
        let (last, rest) = names.split_last()?;
        Some(if rest.is_empty() {
            last.clone()
        } else {
            format!("{} and {last}", rest.join(", "))
        })
    };
    let lists = match (list(&f.reads), list(&f.writes)) {
        (None, None) => return None,
        (Some(reads), None) => format!("{reads} in its reads"),
        (None, Some(writes)) => format!("{writes} in its writes"),
        (Some(reads), Some(writes)) => format!("{reads} in its reads and {writes} in its writes"),
    };
    Some(format!(
        "A system that calls it lists {lists}; from a system that does not, the call is refused."
    ))
}

/// A callable the runtime binds: a module function, an interface member or a
/// resource method.
pub struct Binding<'a> {
    pub kind: &'static str,
    pub module: &'a Module,
    /// The interface or resource, for members.
    pub owner: Option<&'a str>,
    pub name: &'a str,
    /// The TypeScript path: `og.load.gltf`, `defineComponent`, `World.spawn`.
    pub path: String,
    /// The host-side symbol: `og_load_gltf`, `og_world_spawn`.
    pub symbol: String,
    pub function: Option<&'a Function>,
    pub prop: Option<&'a Prop>,
    pub publish: bool,
}

pub fn bindings<'a>(ix: &Index<'a>) -> Vec<Binding<'a>> {
    let mut out = Vec::new();
    for module in &ix.api.modules {
        for item in &module.items {
            match item {
                Item::Fn(f) if !f.host => {}
                Item::Fn(f) => out.push(Binding {
                    kind: "fn",
                    module,
                    owner: None,
                    name: &f.name,
                    path: match module.place {
                        Place::Top => f.name.clone(),
                        Place::Root => format!("og.{}", f.name),
                        Place::Namespace => format!("og.{}.{}", module.name, f.name),
                    },
                    symbol: format!("og_{}_{}", module.name, snake(&f.name)),
                    function: Some(f),
                    prop: None,
                    publish: f.publish.unwrap_or(module.publish),
                }),
                Item::Interface(i) => {
                    for m in &i.members {
                        // A `host false` method is TypeScript the runtime implements
                        // (the math module's `vec3.add`): no symbol, no trait method.
                        if matches!(m, Member::Fn(f) if !f.host)
                            || matches!(m, Member::Prop(p) if !p.host)
                        {
                            continue;
                        }
                        let publish = m.publish().or(i.publish).unwrap_or(module.publish);
                        out.push(match m {
                            Member::Fn(f) => Binding {
                                kind: "method",
                                module,
                                owner: Some(&i.name),
                                name: &f.name,
                                path: format!("{}.{}", i.name, f.name),
                                symbol: format!("og_{}_{}", snake(&i.name), snake(&f.name)),
                                function: Some(f),
                                prop: None,
                                publish,
                            },
                            Member::Prop(p) => Binding {
                                kind: "prop",
                                module,
                                owner: Some(&i.name),
                                name: &p.name,
                                path: format!("{}.{}", i.name, p.name),
                                symbol: format!("og_{}_get_{}", snake(&i.name), snake(&p.name)),
                                function: None,
                                prop: Some(p),
                                publish,
                            },
                        });
                    }
                }
                Item::Record(r) => {
                    for f in &r.methods {
                        out.push(Binding {
                            kind: "method",
                            module,
                            owner: Some(&r.name),
                            name: &f.name,
                            path: format!("{}.{}", r.name, f.name),
                            symbol: format!("og_{}_{}", snake(&r.name), snake(&f.name)),
                            function: Some(f),
                            prop: None,
                            publish: f.publish.unwrap_or(module.publish),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The default of a value of `ty` as JSON: the explicit literal when given,
/// else the type's zero value. `None` when the type has no zero value.
pub fn default_json(ix: &Index<'_>, ty: &TypeRef, explicit: Option<&[Literal]>) -> Option<Json> {
    if let Some(values) = explicit {
        return Some(literal_json(ix, ty, values));
    }
    if ix.capacity(ty).is_some() {
        return Some(Json::str(""));
    }
    let name = ty.name();
    Some(match name {
        "bool" => Json::Bool(false),
        "i32" | "u32" | "f32" | "f64" => Json::num(0),
        "String" => Json::str(""),
        "Option" => Json::Null,
        "List" => Json::Arr(Vec::new()),
        "Map" | "Partial" => Json::obj(),
        "Array" => {
            let [inner, TypeRef::Int(n)] = ty.args() else {
                return None;
            };
            let one = default_json(ix, inner, None)?;
            Json::Arr(vec![one; *n as usize])
        }
        _ => match ix.decl(name)? {
            TypeDecl::Enum(e) => Json::str(e.variants.first()?.name.clone()),
            TypeDecl::Handle(_) => Json::num(0),
            TypeDecl::Union(u) if u.repr == UnionRepr::Primitive => Json::Null,
            TypeDecl::Struct(s) if s.desc => Json::obj(),
            TypeDecl::Struct(s) => {
                let mut obj = Json::obj();
                for f in &s.fields {
                    if f.optional {
                        continue;
                    }
                    obj.set(&f.name, default_json(ix, &f.ty, f.default.as_deref())?);
                }
                obj
            }
            _ => return None,
        },
    })
}

fn literal_json(ix: &Index<'_>, ty: &TypeRef, values: &[Literal]) -> Json {
    // A List<String> const's (or default's) value is its members,
    // whitespace-separated in one string.
    if ty.is_string_list()
        && let [Literal::String(s)] = values
    {
        return Json::Arr(
            s.split_whitespace()
                .map(|w| Json::str(w.to_string()))
                .collect(),
        );
    }
    if let [single] = values {
        if let Some(b) = single.as_bool() {
            return Json::Bool(b);
        }
        match single {
            Literal::Word(w) if w == "null" => {
                return if matches!(ix.decl(ty.name()), Some(TypeDecl::Handle(_))) {
                    Json::num(0)
                } else {
                    Json::Null
                };
            }
            Literal::Word(w) => return Json::str(w.clone()),
            Literal::String(s) => return Json::str(s.clone()),
            Literal::Number { text, .. }
                if ix.flat(ty).is_some_and(|f| f.len() == 1) || ty.name() == "Option" =>
            {
                return Json::Num(text.clone());
            }
            _ => {}
        }
    }
    // A desc: the fields that differ from its own defaults.
    if let Some(TypeDecl::Struct(s)) = ix.decl(ty.name())
        && s.desc
    {
        let mut obj = Json::obj();
        for v in values {
            if let Literal::Field { name, value } = v
                && let Some(f) = s.fields.iter().find(|f| &f.name == name)
            {
                obj.set(name, literal_json(ix, &f.ty, std::slice::from_ref(value)));
            }
        }
        return obj;
    }
    // A flat numeric struct: rebuild it field by field.
    let mut cursor = values.iter();
    build_flat(ix, ty, &mut cursor)
}

fn build_flat<'v>(
    ix: &Index<'_>,
    ty: &TypeRef,
    values: &mut impl Iterator<Item = &'v Literal>,
) -> Json {
    let name = ty.name();
    if name == "Option" {
        return build_flat(ix, &ty.args()[0], values);
    }
    if let Some(TypeDecl::Struct(s)) = ix.decl(name) {
        let mut obj = Json::obj();
        for f in &s.fields {
            obj.set(&f.name, build_flat(ix, &f.ty, values));
        }
        return obj;
    }
    if name == "Array"
        && let [inner, TypeRef::Int(n)] = ty.args()
    {
        return Json::Arr((0..*n).map(|_| build_flat(ix, inner, values)).collect());
    }
    match values.next() {
        Some(v) if v.as_bool().is_some() => Json::Bool(v.as_bool() == Some(true)),
        Some(Literal::Number { text, .. }) => Json::Num(text.clone()),
        Some(Literal::String(s)) => Json::str(s.clone()),
        _ => Json::Null,
    }
}

/// Doc lines joined for single-string sinks (JSON descriptions).
pub fn joined(doc: &[String]) -> String {
    doc.join("\n")
}
