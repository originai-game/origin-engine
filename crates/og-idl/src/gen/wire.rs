//! Generated typed OGWire readers/writers, with IDL defaults and field paths.
//! Open values use the IDL's recursive primitive union, not serde JSON.
//! `ToJson` and the open union's serde adapters serve native storage and
//! external probes only; binary readers are the sole typed decoding path.

use super::{GENERATED_BY, bindings, snake};
use crate::index::{Index, TypeDecl};
use crate::json::Json;
use crate::model::*;
use std::collections::BTreeSet;
use std::fmt::Write;

/// IDL math structs with a glam type of the same layout.
const GLAM: &[(&str, &str)] = &[
    ("Vector2", "Vec2"),
    ("Vector3", "Vec3"),
    ("Vector4", "Vec4"),
    ("Quaternion", "Quat"),
    ("Matrix4", "Mat4"),
];

/// Rust's strict and reserved keywords a field name may collide with.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "abstract", "become", "box", "do", "final", "gen", "macro", "override",
    "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// A field's Rust name: snake case, raw when it is a keyword.
pub fn field_name(name: &str) -> String {
    let s = snake(name);
    if KEYWORDS.contains(&s.as_str()) {
        format!("r#{s}")
    } else {
        s
    }
}

/// A variant's or case's Rust name: `orientedBox` is `OrientedBox`.
pub fn variant_name(name: &str) -> String {
    let mut out = String::new();
    let mut up = true;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {
            up = true;
            continue;
        }
        if up {
            out.push(c.to_ascii_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, 'V');
    }
    out
}

fn glam(name: &str) -> Option<&'static str> {
    GLAM.iter().find(|(n, _)| *n == name).map(|(_, g)| *g)
}

/// An enum with only fixed variants becomes a Rust enum; one with template
/// patterns stays a string the runtime matches.
fn is_closed(e: &Enum) -> bool {
    e.patterns.is_empty()
}

struct Gen<'a, 'i> {
    ix: &'i Index<'a>,
    /// Types to emit, by IDL name.
    wanted: BTreeSet<String>,
}

/// Existing primitive OGWire domains. Numbers share a domain; typed arrays do not.
fn primitive_tags(ty: Option<&TypeRef>) -> (&'static str, Option<&'static str>) {
    match ty.map(TypeRef::name) {
        None => ("TAG_NULL", None),
        Some("bool") => ("TAG_FALSE | TAG_TRUE", None),
        Some("i32" | "u32" | "f32" | "f64") => ("TAG_I32 | TAG_U32 | TAG_F32 | TAG_F64", None),
        Some("String") => ("TAG_STR", None),
        Some("List") => ("TAG_ARRAY", None),
        Some("Map") => ("TAG_MAP", None),
        Some("Vector2") => ("TAG_VEC2", None),
        Some("Vector3") => ("TAG_VEC3", None),
        Some("Quaternion") => ("TAG_VEC4", None),
        Some("Uint8Array") => ("TAG_TYPED_ARRAY", Some("TA_U8")),
        Some("Int32Array") => ("TAG_TYPED_ARRAY", Some("TA_I32")),
        Some("Uint32Array") => ("TAG_TYPED_ARRAY", Some("TA_U32")),
        Some("Float32Array") => ("TAG_TYPED_ARRAY", Some("TA_F32")),
        Some("Float64Array") => ("TAG_TYPED_ARRAY", Some("TA_F64")),
        _ => unreachable!("validated primitive union payload"),
    }
}

impl<'a> Gen<'a, '_> {
    /// Collect `ty` and every struct, enum and union it reaches.
    fn want(&mut self, f: Option<&Function>, ty: &TypeRef) {
        let name = ty.name();
        if matches!(
            name,
            "ComponentType"
                | "ResourceType"
                | "EventType"
                | "AnyComponent"
                | "AnyResource"
                | "AnyEvent"
                | "AnyReflected"
        ) {
            self.want(None, &TypeRef::named("ReflectedToken"));
            return;
        }
        if name == "Fields"
            || f.is_some_and(|f| {
                f.generics
                    .iter()
                    .any(|g| g.name == name && g.bound.name() == "Fields")
            })
        {
            self.want(None, &TypeRef::named("ReflectedField"));
            return;
        }
        if f.is_some_and(|f| f.generics.iter().any(|g| g.name == name)) {
            return;
        }
        for a in ty.args() {
            if matches!(name, "Value" | "Partial") {
                break;
            }
            self.want(f, a);
        }
        if glam(name).is_some() || self.wanted.contains(name) {
            return;
        }
        match self.ix.decl(name) {
            Some(TypeDecl::Struct(s)) => {
                self.wanted.insert(name.to_string());
                for field in &s.fields {
                    self.want(None, &field.ty);
                }
            }
            Some(TypeDecl::Record(r)) => {
                self.wanted.insert(name.to_string());
                for field in &r.fields {
                    self.want(None, &field.ty);
                }
            }
            Some(TypeDecl::Enum(_)) => {
                self.wanted.insert(name.to_string());
            }
            Some(TypeDecl::Union(u)) => {
                self.wanted.insert(name.to_string());
                for c in &u.cases {
                    if let Some(p) = &c.payload {
                        self.want(None, p);
                    }
                }
            }
            _ => {}
        }
    }

    /// The Rust type of `ty` (in the signature of `f`, whose generics are
    /// open values).
    fn rust(&self, f: Option<&Function>, ty: &TypeRef) -> String {
        let name = ty.name();
        if self.ix.capacity(ty).is_some() {
            return "String".into();
        }
        if name == "Fields"
            || f.is_some_and(|f| {
                f.generics
                    .iter()
                    .any(|g| g.name == name && g.bound.name() == "Fields")
            })
        {
            return "Vec<ReflectedField>".into();
        }
        if f.is_some_and(|f| f.generics.iter().any(|g| g.name == name)) {
            return "WireValue".into();
        }
        let args = ty.args();
        match name {
            "bool" | "i32" | "u32" | "f32" | "f64" | "String" => name.into(),
            "ComponentType" | "ResourceType" | "EventType" | "AnyComponent" | "AnyResource"
            | "AnyEvent" | "AnyReflected" => "ReflectedToken".into(),
            "Float32Array" => "Vec<f32>".into(),
            "Float64Array" => "Vec<f64>".into(),
            "Uint32Array" => "Vec<u32>".into(),
            "Int32Array" => "Vec<i32>".into(),
            "Uint8Array" => "Vec<u8>".into(),
            "Void" | "This" => "()".into(),
            "List" => format!("Vec<{}>", self.rust(f, &args[0])),
            "Map" => format!("BTreeMap<String, {}>", self.rust(f, &args[0])),
            "Option" => format!("Option<{}>", self.rust(f, &args[0])),
            "OneOf" => format!(
                "OneOf<{}, {}>",
                self.rust(f, &args[0]),
                self.rust(f, &args[1])
            ),
            "Array" => match &args[1] {
                TypeRef::Int(n) => format!("[{}; {n}]", self.rust(f, &args[0])),
                _ => "WireValue".into(),
            },
            _ if crate::index::is_builtin(name) => "WireValue".into(),
            _ => {
                if let Some(g) = glam(name) {
                    return g.into();
                }
                match self.ix.decl(name) {
                    Some(TypeDecl::Handle(_)) => "u64".into(),
                    Some(TypeDecl::Interface(_) | TypeDecl::Callback(_)) => "u32".into(),
                    Some(TypeDecl::Enum(e)) if !is_closed(e) => "String".into(),
                    Some(TypeDecl::Struct(_) | TypeDecl::Enum(_) | TypeDecl::Union(_)) => {
                        name.into()
                    }
                    Some(TypeDecl::Record(_)) => format!("record::{name}"),
                    _ => "WireValue".into(),
                }
            }
        }
    }

    /// A Rust expression of type `rust(ty)` for the IDL default `value`.
    fn literal(&self, ty: &TypeRef, value: &Json) -> String {
        let name = ty.name();
        if self.ix.capacity(ty).is_some() {
            return match value {
                Json::Str(s) => format!("String::from({s:?})"),
                _ => "String::new()".into(),
            };
        }
        let args = ty.args();
        let num = |v: &Json| match v {
            Json::Num(n) => n.clone(),
            _ => "0".into(),
        };
        let float = |v: &Json, t: &str| {
            let n = num(v);
            match n.as_str() {
                "Infinity" | "inf" => format!("{t}::INFINITY"),
                "-Infinity" | "-inf" => format!("{t}::NEG_INFINITY"),
                _ if n.contains(['.', 'e', 'E']) => format!("{n}_{t}"),
                _ => format!("{n}.0_{t}"),
            }
        };
        let obj_num = |v: &Json, key: &str, t: &str| match v {
            Json::Obj(pairs) => pairs
                .iter()
                .find(|(k, _)| k == key)
                .map_or(format!("0.0_{t}"), |(_, v)| float(v, t)),
            _ => format!("0.0_{t}"),
        };
        match name {
            "bool" => matches!(value, Json::Bool(true)).to_string(),
            "i32" | "u32" => num(value),
            "f32" | "f64" => float(value, name),
            "String" => match value {
                Json::Str(s) => format!("String::from({s:?})"),
                _ => "String::new()".into(),
            },
            "Option" => match value {
                Json::Null => "None".into(),
                v => format!("Some({})", self.literal(&args[0], v)),
            },
            "List" => match value {
                Json::Arr(items) if !items.is_empty() => format!(
                    "vec![{}]",
                    items
                        .iter()
                        .map(|i| self.literal(&args[0], i))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => "Vec::new()".into(),
            },
            "Array" => match value {
                Json::Arr(items) => format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|i| self.literal(&args[0], i))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => "Default::default()".into(),
            },
            "OneOf" => {
                let first_number = crate::index::is_number(args[0].name());
                let a = match value {
                    Json::Num(_) => first_number,
                    Json::Str(_) => args[0].name() == "String",
                    _ => true,
                };
                if a {
                    format!("OneOf::A({})", self.literal(&args[0], value))
                } else {
                    format!("OneOf::B({})", self.literal(&args[1], value))
                }
            }
            "Vector2" => format!(
                "Vec2::new({}, {})",
                obj_num(value, "x", "f32"),
                obj_num(value, "y", "f32")
            ),
            "Vector3" => format!(
                "Vec3::new({}, {}, {})",
                obj_num(value, "x", "f32"),
                obj_num(value, "y", "f32"),
                obj_num(value, "z", "f32")
            ),
            "Vector4" => format!(
                "Vec4::new({}, {}, {}, {})",
                obj_num(value, "x", "f32"),
                obj_num(value, "y", "f32"),
                obj_num(value, "z", "f32"),
                obj_num(value, "w", "f32")
            ),
            "Quaternion" => format!(
                "Quat::from_xyzw({}, {}, {}, {})",
                obj_num(value, "x", "f32"),
                obj_num(value, "y", "f32"),
                obj_num(value, "z", "f32"),
                obj_num(value, "w", "f32")
            ),
            "Matrix4" => match value {
                Json::Obj(pairs) => match pairs.iter().find(|(k, _)| k == "elements") {
                    Some((_, Json::Arr(e))) => format!(
                        "Mat4::from_cols_array(&[{}])",
                        e.iter()
                            .map(|v| float(v, "f32"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    _ => "Mat4::IDENTITY".into(),
                },
                _ => "Mat4::IDENTITY".into(),
            },
            "ComponentType" | "ResourceType" | "EventType" => "ReflectedToken::default()".into(),
            _ if name == "WireValue" || crate::index::is_builtin(name) => match value {
                Json::Null => "WireValue::Null".into(),
                v => format!("WireValue::from(serde_json::json!({}))", v.compact()),
            },
            _ => match self.ix.decl(name) {
                Some(TypeDecl::Handle(_)) => num(value),
                Some(TypeDecl::Enum(e)) => match value {
                    Json::Str(s) if is_closed(e) => format!("{name}::{}", variant_name(s)),
                    Json::Str(s) => format!("String::from({s:?})"),
                    _ => "Default::default()".into(),
                },
                Some(TypeDecl::Struct(s)) => match value {
                    Json::Obj(pairs) if !pairs.is_empty() => {
                        let mut parts = Vec::new();
                        for (k, v) in pairs {
                            if let Some(f) = s.fields.iter().find(|f| &f.name == k) {
                                let lit = if f.optional && !matches!(v, Json::Null) {
                                    format!("Some({})", self.literal(&f.ty, v))
                                } else if f.optional {
                                    "None".into()
                                } else {
                                    self.literal(&f.ty, v)
                                };
                                parts.push(format!("{}: {lit}", field_name(&f.name)));
                            }
                        }
                        let rest = if parts.len() < s.fields.len() {
                            ", ..Default::default()"
                        } else {
                            ""
                        };
                        format!("{name} {{ {}{rest} }}", parts.join(", "))
                    }
                    _ => "Default::default()".into(),
                },
                _ => "Default::default()".into(),
            },
        }
    }

    fn field_default(&self, f: &Field) -> String {
        match &f.default {
            Some(values) => {
                let json = super::default_json(self.ix, &f.ty, Some(values)).unwrap_or(Json::Null);
                if f.optional && !matches!(json, Json::Null) {
                    format!("Some({})", self.literal(&f.ty, &json))
                } else if f.optional {
                    "None".into()
                } else {
                    self.literal(&f.ty, &json)
                }
            }
            None => "Default::default()".into(),
        }
    }

    fn field_ty(&self, f: &Field) -> String {
        let t = self.rust(None, &f.ty);
        if f.optional {
            format!("Option<{t}>")
        } else {
            t
        }
    }

    fn structure(&self, out: &mut String, module: &str, s: &Struct) {
        self.fields_type(out, module, &s.name, &s.fields, true);
    }

    /// A struct of `fields` named `name`: its type, its IDL defaults, its
    /// reader and, with `writer`, its writer.
    fn fields_type(
        &self,
        out: &mut String,
        module: &str,
        name: &str,
        fields: &[Field],
        writer: bool,
    ) {
        let strict = matches!(self.ix.decl(name), Some(TypeDecl::Struct(s)) if s.strict);
        let _ = writeln!(out, "/// `{}`: packages/knowledge/wiki/{module}.md.", name);
        let _ = writeln!(out, "#[derive(Clone, Debug, PartialEq)]");
        let _ = writeln!(out, "pub struct {} {{", name);
        for f in fields {
            let _ = writeln!(
                out,
                "    pub {}: {},",
                field_name(&f.name),
                self.field_ty(f)
            );
        }
        let _ = writeln!(out, "}}\n");
        let _ = writeln!(out, "impl Default for {} {{", name);
        let _ = writeln!(out, "    fn default() -> Self {{");
        if fields.is_empty() {
            let _ = writeln!(out, "        Self {{}}");
        } else {
            let _ = writeln!(out, "        Self {{");
            for f in fields {
                let _ = writeln!(
                    out,
                    "            {}: {},",
                    field_name(&f.name),
                    self.field_default(f)
                );
            }
            let _ = writeln!(out, "        }}");
        }
        let _ = writeln!(out, "    }}\n}}\n");
        let _ = writeln!(out, "impl FromWire for {} {{", name);
        let _ = writeln!(
            out,
            "    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {{"
        );
        if fields.is_empty() && strict {
            let _ = writeln!(
                out,
                "        let count = r.read_map_len()?;\n        if count != 0 {{\n            return Err(at(r.read_key()?, \"unknown field\".into()));\n        }}\n        Ok(Self {{}})"
            );
        } else if fields.is_empty() {
            let _ = writeln!(
                out,
                "        let count = r.read_map_len()?;\n        for _ in 0..count {{\n            let _ = r.read_key()?;\n            r.skip_value()?;\n        }}\n        Ok(Self {{}})"
            );
        } else {
            let _ = writeln!(out, "        Self::from_wire_over(r, Self::default())");
        }
        let _ = writeln!(out, "    }}");
        if !fields.is_empty() {
            let _ = writeln!(
                out,
                "    fn from_wire_over(r: &mut WireReader<'_>, mut out: Self) -> Result<Self, String> {{"
            );
            let _ = writeln!(out, "        let count = r.read_map_len()?;");
            let _ = writeln!(out, "        for _ in 0..count {{");
            let _ = writeln!(out, "            match r.read_key()? {{");
            for f in fields {
                let n = field_name(&f.name);
                if f.optional && (strict || f.ty.name() == "Option") {
                    // Presence belongs to the outer Option; only a declared
                    // inner Option accepts a supplied null.
                    let t = self.rust(None, &f.ty);
                    let _ = writeln!(
                        out,
                        "                {:?} => out.{n} = Some(<{t}>::from_wire_over(r, out.{n}.unwrap_or_default()).map_err(|e| at({:?}, e))?),",
                        f.name, f.name
                    );
                } else if strict {
                    let _ = writeln!(
                        out,
                        "                {:?} => out.{n} = FromWire::from_wire_over(r, out.{n}).map_err(|e| at({:?}, e))?,",
                        f.name, f.name
                    );
                } else {
                    let _ = writeln!(
                        out,
                        "                {:?} => out.{n} = wire_field_over(r, {:?}, out.{n})?,",
                        f.name, f.name
                    );
                }
            }
            if strict {
                let _ = writeln!(
                    out,
                    "                key => return Err(at(key, \"unknown field\".into())),"
                );
            } else {
                let _ = writeln!(out, "                _ => r.skip_value()?,");
            }
            let _ = writeln!(out, "            }}");
            let _ = writeln!(out, "        }}");
            let _ = writeln!(out, "        Ok(out)\n    }}");
        }
        let _ = writeln!(out, "}}\n");
        if !writer {
            return;
        }
        let _ = writeln!(out, "impl {} {{", name);
        let _ = writeln!(out, "    #[doc(hidden)]");
        let _ = writeln!(
            out,
            "    pub fn write_wire_fields(&self, w: &mut WireWriter) -> u32 {{"
        );
        if fields.is_empty() {
            let _ = writeln!(out, "        let _ = w;\n        0\n    }}\n}}\n");
        } else {
            let _ = writeln!(out, "        let mut n = 0u32;");
            for f in fields {
                let n = field_name(&f.name);
                if f.optional {
                    let stmt = Self::to_wire_stmt(&f.ty, "x");
                    let _ = writeln!(
                        out,
                        "        if let Some(x) = &self.{n} {{\n            w.write_key({:?});\n            {stmt};\n            n += 1;\n        }}",
                        f.name
                    );
                } else {
                    let stmt = Self::to_wire_stmt(&f.ty, &format!("&self.{n}"));
                    let _ = writeln!(
                        out,
                        "        w.write_key({:?});\n        {stmt};\n        n += 1;",
                        f.name
                    );
                }
            }
            let _ = writeln!(out, "        n\n    }}\n}}\n");
        }
        let _ = writeln!(out, "impl ToWire for {} {{", name);
        let _ = writeln!(out, "    fn to_wire(&self, w: &mut WireWriter) {{");
        if fields.is_empty() {
            let _ = writeln!(out, "        w.begin_map(0);\n    }}\n}}\n");
        } else {
            let _ = writeln!(
                out,
                "        let pos = w.begin_map_patch();\n        let n = self.write_wire_fields(w);\n        w.end_map_patch(pos, n);\n    }}\n}}\n"
            );
        }
        let _ = writeln!(out, "impl ToJson for {} {{", name);
        let _ = writeln!(out, "    fn to_json(&self) -> Value {{");
        if fields.is_empty() {
            let _ = writeln!(out, "        Value::Object(Map::new())\n    }}\n}}\n");
            return;
        }
        let _ = writeln!(out, "        let mut o = Map::new();");
        for f in fields {
            let n = field_name(&f.name);
            if f.optional {
                let _ = writeln!(
                    out,
                    "        if let Some(x) = &self.{n} {{\n            o.insert({:?}.into(), x.to_json());\n        }}",
                    f.name
                );
            } else {
                let _ = writeln!(
                    out,
                    "        o.insert({:?}.into(), self.{n}.to_json());",
                    f.name
                );
            }
        }
        let _ = writeln!(out, "        Value::Object(o)\n    }}\n}}\n");
    }

    fn typed_writer(name: &str) -> Option<&'static str> {
        match name {
            "Float32Array" => Some("write_typed_f32"),
            "Float64Array" => Some("write_typed_f64"),
            "Uint32Array" => Some("write_typed_u32"),
            "Int32Array" => Some("write_typed_i32"),
            "Uint8Array" => Some("write_typed_u8"),
            _ => None,
        }
    }

    fn needs_typed_writer(ty: &TypeRef) -> bool {
        let name = ty.name();
        if Self::typed_writer(name).is_some() {
            return true;
        }
        matches!(name, "Option" | "List" | "OneOf")
            && ty.args().iter().any(Self::needs_typed_writer)
    }

    fn to_wire_stmt(ty: &TypeRef, expr: &str) -> String {
        let name = ty.name();
        if let Some(helper) = Self::typed_writer(name) {
            return format!("{helper}(w, {expr})");
        }
        if name == "Option"
            && let Some(inner) = ty.args().first()
            && Self::needs_typed_writer(inner)
        {
            let inner_stmt = Self::to_wire_stmt(inner, "v");
            return format!("match {expr} {{ Some(v) => {inner_stmt}, None => w.write_null() }}");
        }
        if name == "List"
            && let Some(inner) = ty.args().first()
            && Self::needs_typed_writer(inner)
        {
            let recv = expr.strip_prefix('&').unwrap_or(expr);
            let inner_stmt = Self::to_wire_stmt(inner, "item");
            return format!(
                "{{ w.begin_array({recv}.len()); for item in {expr} {{ {inner_stmt}; }} }}"
            );
        }
        if name == "OneOf"
            && let [a, b] = ty.args()
            && (Self::needs_typed_writer(a) || Self::needs_typed_writer(b))
        {
            let ea = Self::to_wire_stmt(a, "a");
            let eb = Self::to_wire_stmt(b, "b");
            return format!("match {expr} {{ OneOf::A(a) => {ea}, OneOf::B(b) => {eb} }}");
        }
        let recv = expr.strip_prefix('&').unwrap_or(expr);
        format!("{recv}.to_wire(w)")
    }

    fn enumeration(&self, out: &mut String, module: &str, e: &Enum) {
        let _ = writeln!(
            out,
            "/// `{}`: packages/knowledge/wiki/{module}.md.",
            e.name
        );
        let _ = writeln!(
            out,
            "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]"
        );
        let _ = writeln!(out, "pub enum {} {{", e.name);
        for (i, v) in e.variants.iter().enumerate() {
            if i == 0 {
                let _ = writeln!(out, "    #[default]");
            }
            let _ = writeln!(out, "    {},", variant_name(&v.name));
        }
        let _ = writeln!(out, "}}\n");
        let names: Vec<String> = e.variants.iter().map(|v| format!("{:?}", v.name)).collect();
        let _ = writeln!(out, "impl {} {{", e.name);
        let _ = writeln!(out, "    /// The variants' IDL names, in index order.");
        let _ = writeln!(
            out,
            "    pub const NAMES: &'static [&'static str] = &[{}];",
            names.join(", ")
        );
        let _ = writeln!(out, "    /// Every variant, in index order.");
        let _ = writeln!(
            out,
            "    pub const ALL: &'static [Self] = &[{}];",
            e.variants
                .iter()
                .map(|v| format!("Self::{}", variant_name(&v.name)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let _ = writeln!(out, "    /// The IDL name.");
        let _ = writeln!(
            out,
            "    pub fn as_str(self) -> &'static str {{\n        Self::NAMES[self as usize]\n    }}"
        );
        let _ = writeln!(
            out,
            "    /// The variant named `s`, or a refusal naming them all."
        );
        let _ = writeln!(
            out,
            "    pub fn parse(s: &str) -> Result<Self, String> {{\n        match Self::NAMES.iter().position(|n| *n == s) {{\n            Some(i) => Ok(Self::ALL[i]),\n            None => Err(unknown_variant({:?}, s, Self::NAMES)),\n        }}\n    }}",
            e.name
        );
        let _ = writeln!(out, "}}\n");
        let _ = writeln!(out, "impl FromWire for {} {{", e.name);
        let _ = writeln!(
            out,
            "    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {{\n        Self::parse(wire_variant(r, {:?}, Self::NAMES)?)\n    }}\n}}\n",
            e.name
        );
        let _ = writeln!(
            out,
            "impl ToWire for {} {{\n    fn to_wire(&self, w: &mut WireWriter) {{\n        w.write_str(self.as_str());\n    }}\n}}\n",
            e.name
        );
        let _ = writeln!(
            out,
            "impl FromPackedValue for {} {{\n    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {{\n        let i = f.u32_at(0)? as usize;\n        if let Some(name) = f.variants.get(i) {{\n            Self::parse(name)\n        }} else {{\n            Self::ALL.get(i).copied().ok_or_else(|| format!(\"{} index {{i}} out of range\"))\n        }}\n    }}\n}}\n",
            e.name, e.name
        );
        let _ = writeln!(
            out,
            "impl ToJson for {} {{\n    fn to_json(&self) -> Value {{\n        Value::String(self.as_str().into())\n    }}\n}}\n",
            e.name
        );
    }

    fn primitive_union(&self, out: &mut String, u: &Union) {
        let name = &u.name;
        let _ = writeln!(
            out,
            "#[derive(Clone, Debug, PartialEq)]\npub enum {name} {{"
        );
        for c in &u.cases {
            let variant = variant_name(&c.name);
            if let Some(p) = &c.payload {
                let _ = writeln!(out, "    {variant}({}),", self.rust(None, p));
            } else {
                let _ = writeln!(out, "    {variant},");
            }
        }
        let null = u
            .cases
            .iter()
            .find(|c| c.payload.is_none())
            .expect("validated null case");
        let _ = writeln!(
            out,
            "}}\nimpl Default for {name} {{ fn default() -> Self {{ Self::{} }} }}",
            variant_name(&null.name)
        );
        let _ = writeln!(
            out,
            "impl FromWire for {name} {{\n    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {{\n        r.nested(|r| {{\n            Ok(match r.peek_tag()? {{"
        );
        for c in &u.cases {
            let variant = variant_name(&c.name);
            let (tags, subtag) = primitive_tags(c.payload.as_ref());
            let guard = subtag.map_or(String::new(), |s| {
                format!(" if r.peek_typed_array_subtag() == Some({s})")
            });
            let read = match &c.payload {
                None => format!("{{ r.read_tag()?; Self::{variant} }}"),
                Some(p) => format!("Self::{variant}(<{}>::from_wire(r)?)", self.rust(None, p)),
            };
            let _ = writeln!(out, "                {tags}{guard} => {read},");
        }
        let _ = writeln!(
            out,
            "                _ => return Err(format!(\"expected {name}, got {{}}\", r.describe_peek())),\n            }})\n        }})\n    }}\n}}"
        );
        let _ = writeln!(
            out,
            "impl ToWire for {name} {{\n    fn to_wire(&self, w: &mut WireWriter) {{\n        w.nested(|w| match self {{"
        );
        for c in &u.cases {
            let variant = variant_name(&c.name);
            match &c.payload {
                None => {
                    let _ = writeln!(out, "            Self::{variant} => w.write_null(),");
                }
                Some(p) => {
                    let _ = writeln!(
                        out,
                        "            Self::{variant}(v) => {},",
                        Self::to_wire_stmt(p, "v")
                    );
                }
            }
        }
        let _ = writeln!(out, "        }});\n    }}\n}}\n");
        let _ = writeln!(
            out,
            "impl ToJson for {name} {{\n    fn to_json(&self) -> Value {{\n        match self {{"
        );
        for c in &u.cases {
            let variant = variant_name(&c.name);
            if c.payload.is_some() {
                let _ = writeln!(out, "            Self::{variant}(v) => v.to_json(),");
            } else {
                let _ = writeln!(out, "            Self::{variant} => Value::Null,");
            }
        }
        let _ = writeln!(
            out,
            "        }}\n    }}\n}}\nimpl serde::Serialize for {name} {{\n    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {{\n        serde::Serialize::serialize(&self.to_json(), serializer)\n    }}\n}}\n"
        );
        // This is a one-way native storage adapter, not another typed ABI reader.
        // JSON has neither nonfinite numbers nor typed arrays; its six domains
        // map only to their natural primitive alternatives.
        let json_cases = [
            (None, "Value::Null", String::new()),
            (Some("bool"), "Value::Bool(v)", "v".into()),
            (
                Some("f64"),
                "Value::Number(v)",
                "v.as_f64().expect(\"JSON number fits f64\")".into(),
            ),
            (Some("String"), "Value::String(v)", "v".into()),
            (
                Some("List"),
                "Value::Array(v)",
                "v.into_iter().map(Self::from).collect()".into(),
            ),
            (
                Some("Map"),
                "Value::Object(v)",
                "v.into_iter().map(|(k, v)| (k, Self::from(v))).collect()".into(),
            ),
        ];
        if name == "WireValue"
            && json_cases.iter().all(|(ty, _, _)| {
                u.cases
                    .iter()
                    .any(|c| c.payload.as_ref().map(TypeRef::name) == *ty)
            })
        {
            let _ = writeln!(
                out,
                "impl From<Value> for {name} {{\n    fn from(value: Value) -> Self {{\n        match value {{"
            );
            for (ty, pattern, value) in json_cases {
                let case = u
                    .cases
                    .iter()
                    .find(|c| c.payload.as_ref().map(TypeRef::name) == ty)
                    .unwrap();
                let variant = variant_name(&case.name);
                let value = if ty.is_some() {
                    format!("({value})")
                } else {
                    String::new()
                };
                let _ = writeln!(out, "            {pattern} => Self::{variant}{value},");
            }
            let _ = writeln!(out, "        }}\n    }}\n}}\n");
        }
    }

    fn union(&self, out: &mut String, module: &str, u: &Union) {
        if u.repr == UnionRepr::Primitive {
            self.primitive_union(out, u);
            return;
        }
        let UnionRepr::Tagged(tag) = &u.repr else {
            unreachable!()
        };
        let _ = writeln!(
            out,
            "/// `{}`: packages/knowledge/wiki/{module}.md.",
            u.name
        );
        let _ = writeln!(out, "#[derive(Clone, Debug, PartialEq)]");
        let _ = writeln!(out, "pub enum {} {{", u.name);
        for c in &u.cases {
            match &c.payload {
                Some(p) => {
                    let _ = writeln!(out, "    {}({p}),", variant_name(&c.name));
                }
                None => {
                    let _ = writeln!(out, "    {},", variant_name(&c.name));
                }
            }
        }
        let _ = writeln!(out, "}}\n");
        let first = &u.cases[0];
        let _ = writeln!(out, "impl Default for {} {{", u.name);
        let _ = writeln!(
            out,
            "    fn default() -> Self {{\n        Self::{}{}\n    }}\n}}\n",
            variant_name(&first.name),
            if first.payload.is_some() {
                "(Default::default())"
            } else {
                ""
            }
        );
        let tags: Vec<String> = u.cases.iter().map(|c| format!("{:?}", c.name)).collect();
        let _ = writeln!(out, "impl {} {{", u.name);
        let _ = writeln!(out, "    /// The tag key and the cases' tags, in order.");
        let _ = writeln!(out, "    pub const TAG: &'static str = {:?};", tag);
        let _ = writeln!(
            out,
            "    pub const TAGS: &'static [&'static str] = &[{}];",
            tags.join(", ")
        );
        let _ = writeln!(out, "    /// This case's tag.");
        let _ = writeln!(out, "    pub fn tag(&self) -> &'static str {{");
        let _ = writeln!(out, "        match self {{");
        for c in &u.cases {
            let pat = if c.payload.is_some() { "(_)" } else { "" };
            let _ = writeln!(
                out,
                "            Self::{}{pat} => {:?},",
                variant_name(&c.name),
                c.name
            );
        }
        let _ = writeln!(out, "        }}\n    }}\n}}\n");
        let _ = writeln!(out, "impl FromWire for {} {{", u.name);
        let _ = writeln!(
            out,
            "    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {{"
        );
        let _ = writeln!(
            out,
            "        let tag = wire_union_tag(r, Self::TAG, Self::TAGS)?;"
        );
        let _ = writeln!(out, "        Ok(match tag {{");
        for c in &u.cases {
            match &c.payload {
                Some(p) => {
                    let _ = writeln!(
                        out,
                        "            {:?} => Self::{}({p}::from_wire(r)?),",
                        c.name,
                        variant_name(&c.name)
                    );
                }
                None => {
                    let _ = writeln!(
                        out,
                        "            {:?} => {{\n                r.skip_value()?;\n                Self::{}\n            }}",
                        c.name,
                        variant_name(&c.name)
                    );
                }
            }
        }
        let _ = writeln!(
            out,
            "            t => return Err(at(Self::TAG, wire_unknown_variant({:?}, t, Self::TAGS))),",
            u.name
        );
        let _ = writeln!(out, "        }})\n    }}\n}}\n");
        let _ = writeln!(out, "impl ToWire for {} {{", u.name);
        let _ = writeln!(out, "    fn to_wire(&self, w: &mut WireWriter) {{");
        let _ = writeln!(out, "        let pos = w.begin_map_patch();");
        let _ = writeln!(out, "        let extra = match self {{");
        for c in &u.cases {
            let name = variant_name(&c.name);
            if c.payload.is_some() {
                let _ = writeln!(
                    out,
                    "            Self::{name}(p) => p.write_wire_fields(w),"
                );
            } else {
                let _ = writeln!(out, "            Self::{name} => 0,");
            }
        }
        let _ = writeln!(out, "        }};");
        let _ = writeln!(
            out,
            "        w.write_key(Self::TAG);\n        w.write_str(self.tag());\n        w.end_map_patch(pos, extra + 1);\n    }}\n}}\n"
        );
        let _ = writeln!(out, "impl ToJson for {} {{", u.name);
        let _ = writeln!(out, "    fn to_json(&self) -> Value {{");
        let _ = writeln!(out, "        let mut v = match self {{");
        for c in &u.cases {
            let name = variant_name(&c.name);
            if c.payload.is_some() {
                let _ = writeln!(out, "            Self::{name}(p) => p.to_json(),");
            } else {
                let _ = writeln!(
                    out,
                    "            Self::{name} => Value::Object(Map::new()),"
                );
            }
        }
        let _ = writeln!(out, "        }};");
        let _ = writeln!(
            out,
            "        if let Value::Object(o) = &mut v {{\n            o.insert(Self::TAG.into(), Value::String(self.tag().into()));\n        }}\n        v\n    }}\n}}\n"
        );
    }
}

/// `crates/og-api/src/generated/wire.rs`.
pub fn wire_rs(ix: &Index<'_>) -> String {
    let mut g = Gen {
        ix,
        wanted: BTreeSet::new(),
    };
    for name in UI_WIRE_ROOTS {
        g.want(None, &TypeRef::named(name));
    }
    for module in &ix.api.modules {
        for item in &module.items {
            if let Item::Union(u) = item
                && u.repr == UnionRepr::Primitive
            {
                g.want(None, &TypeRef::named(&u.name));
            }
        }
    }
    // Lifecycle-only contracts have no game binding to seed their readers.
    for name in [
        "DispatchReply",
        "EngineCreateOptions",
        "EngineAdvanceAnswer",
        "EngineFrameAnswer",
        "EngineCommandOutput",
        "EngineLogLine",
        "InspectorPanelEvent",
        "InspectorPanelUpdate",
        "EngineTraceBatch",
        "EnginePerfReport",
        "EnginePerfFrames",
        "PlatformHostInfo",
        "PlatformHostCall",
        "PlatformHostAnswer",
        "PlatformHostNotice",
        "ServerHostInfo",
        "ServerHostCall",
        "ServerHostAnswer",
        "ServerHostNotice",
        "WebGpuReport",
        "HostDevRefresh",
        "WebPipelineStats",
        "WebPipelineCompile",
        "WebLanesReport",
        "WebPanicReport",
        "HostAudioStats",
        "WebPreparedTextures",
        "NativeReplayHash",
        "NativeReplayDiff",
        "NativeRestartDiff",
        "NativeJsxOutput",
        "NativeUiFrame",
        "NativeWindowAudio",
        "NativeProviderCall",
        "NativeRenderFrame",
        "WebAudioDecodeJob",
        "WebVideoStreamIndex",
        "RoomHostInfo",
        "RoomHostOp",
        "RoomHostEvent",
        "SharedHostOp",
        "SharedHostEvent",
        "ResourceLayout",
        "ResourceCopy",
        "ComponentLayout",
        "SystemTimeScale",
        "MemoryQueryPage",
        "MemoryRange",
        "MemoryColumn",
    ] {
        g.want(None, &TypeRef::named(name));
    }
    for b in bindings(ix) {
        if let Some(f) = b.function {
            for p in &f.params {
                g.want(Some(f), &p.ty);
            }
            g.want(Some(f), &f.returns);
        }
        if let Some(p) = b.prop {
            g.want(None, &p.ty);
        }
    }
    let mut out = String::new();
    let _ = writeln!(out, "// {GENERATED_BY}");
    let _ = writeln!(
        out,
        "//! Typed IDL values with defaults and binary OGWire readers/writers.\n//! ToJson is for native storage and external probes, never ABI decoding.\n//! Each type names its wiki page.\n"
    );
    let _ = writeln!(
        out,
        "#![allow(clippy::derivable_impls, clippy::approx_constant, clippy::excessive_precision, clippy::large_enum_variant, clippy::unreadable_literal, clippy::type_complexity)]\n// Which imports are used depends on what the IDL declares.\n#![allow(unused_imports)]\n"
    );
    let _ = writeln!(
        out,
        "use super::{{FromPacked, FromPackedValue, FromWire, OneOf, PackedField, ToJson, ToWire, WireReader, WireWriter, at, unknown_variant, wire_field_over, wire_union_tag, wire_unknown_variant, wire_variant, write_typed_f32, write_typed_f64, write_typed_i32, write_typed_u8, write_typed_u32}};"
    );
    let _ = writeln!(out, "use glam::{{Mat4, Quat, Vec2, Vec3, Vec4}};");
    let _ = writeln!(
        out,
        "use super::{{TAG_NULL, TAG_FALSE, TAG_TRUE, TAG_I32, TAG_U32, TAG_F32, TAG_F64, TAG_STR, TAG_ARRAY, TAG_MAP, TAG_VEC2, TAG_VEC3, TAG_VEC4, TAG_TYPED_ARRAY, TA_U8, TA_I32, TA_U32, TA_F32, TA_F64}};"
    );
    let _ = writeln!(out, "use serde_json::{{Map, Value}};");
    let _ = writeln!(out, "use std::collections::BTreeMap;\n");
    // The engine's records, whose rows the runtime reads decoded
    // (`codec::Layout::read`): their field types are wanted too.
    for module in &ix.api.modules {
        for item in &module.items {
            if let Item::Record(r) = item {
                for f in &r.fields {
                    g.want(None, &f.ty);
                }
            }
        }
    }
    for module in &ix.api.modules {
        let mut body = String::new();
        for item in &module.items {
            if !g.wanted.contains(item.name()) {
                continue;
            }
            match item {
                Item::Struct(s) => g.structure(&mut body, &module.name, s),
                Item::Enum(e) if is_closed(e) => g.enumeration(&mut body, &module.name, e),
                Item::Union(u) => g.union(&mut body, &module.name, u),
                _ => {}
            }
        }
        if body.is_empty() {
            continue;
        }
        let mod_name = field_name(&module.name);
        let _ = writeln!(out, "pub mod {mod_name} {{");
        let _ = writeln!(out, "    use super::*;\n");
        for line in body.lines() {
            if line.is_empty() {
                out.push('\n');
            } else {
                let _ = writeln!(out, "    {line}");
            }
        }
        let _ = writeln!(out, "}}\npub use self::{mod_name}::*;\n");
    }
    let _ = writeln!(
        out,
        "/// The rows of the engine's records (IDL `component`, `resource` and\n/// `event`), as their layouts decode them: every field, with its IDL\n/// default, read through the same rules as the wire types.\npub mod record {{\n    use super::*;\n"
    );
    for module in &ix.api.modules {
        let mut rows = String::new();
        for item in &module.items {
            if let Item::Record(r) = item {
                g.fields_type(
                    &mut rows,
                    &module.name,
                    &r.name,
                    &r.fields,
                    g.wanted.contains(&r.name),
                );
                let _ = writeln!(rows, "impl FromPacked for {} {{", r.name);
                let _ = writeln!(
                    rows,
                    "    fn read_packed_field(&mut self, name: &str, f: PackedField<'_>) -> Result<(), String> {{"
                );
                if r.fields.is_empty() {
                    let _ = writeln!(
                        rows,
                        "        let _ = (name, f);\n        Ok(())\n    }}\n}}\n"
                    );
                } else if r.fields.len() == 1 {
                    let f = &r.fields[0];
                    let n = field_name(&f.name);
                    let _ = writeln!(
                        rows,
                        "        if name == {:?} {{\n            self.{n} = FromPackedValue::from_packed(f).map_err(|e| at({:?}, e))?;\n        }}\n        Ok(())\n    }}\n}}\n",
                        f.name, f.name
                    );
                } else {
                    let _ = writeln!(rows, "        match name {{");
                    for f in &r.fields {
                        let n = field_name(&f.name);
                        let _ = writeln!(
                            rows,
                            "            {:?} => self.{n} = FromPackedValue::from_packed(f).map_err(|e| at({:?}, e))?,",
                            f.name, f.name
                        );
                    }
                    let _ = writeln!(rows, "            _ => {{}}");
                    let _ = writeln!(rows, "        }}\n        Ok(())\n    }}\n}}\n");
                }
            }
        }
        if rows.is_empty() {
            continue;
        }
        let mod_name = field_name(&module.name);
        let _ = writeln!(out, "    pub mod {mod_name} {{");
        let _ = writeln!(out, "        use super::*;\n");
        for line in rows.lines() {
            if line.is_empty() {
                out.push('\n');
            } else {
                let _ = writeln!(out, "        {line}");
            }
        }
        let _ = writeln!(out, "    }}\n    pub use self::{mod_name}::*;\n");
    }
    let _ = writeln!(out, "}}");
    out
}

/// Lifecycle batches not reached through a public game binding.
const UI_WIRE_ROOTS: &[&str] = &["UiPatch", "UiPatchReply", "UiStoreCheckpoint"];

/// Typed TS entry points use the same OGWire codec as generated game calls.
pub fn wire_ts(_: &Index<'_>) -> String {
    let mut out = format!(
        "// {GENERATED_BY}\nimport type * as Internal from \"../../types/internal.d.ts\";\nimport {{ encodeWire, decodeWire }} from \"../runtime/wire.ts\";\n"
    );
    for name in UI_WIRE_ROOTS {
        let _ = writeln!(
            out,
            "export const encode{name} = (value: Internal.{name}): Uint8Array => encodeWire(value);"
        );
        let _ = writeln!(
            out,
            "export const decode{name} = (bytes: Uint8Array): Internal.{name} => decodeWire<Internal.{name}>(bytes);"
        );
    }
    out
}

/// Actual natural-value dispatch, derived from WireValue's primitive alternatives.
/// Byte IO stays in runtime/wire.ts; no recursive value codec lives there.
pub fn primitive_ts(ix: &Index<'_>) -> String {
    let mut out = format!("// {GENERATED_BY}\nimport * as IO from \"../runtime/wire.ts\";\n");
    let Some(TypeDecl::Union(u)) = ix.decl("WireValue") else {
        return out;
    };
    assert_eq!(u.repr, UnionRepr::Primitive);
    out.push_str("export function writeWireValue(w: IO.WireWriter, value: unknown, depth = 0, ancestors = new Set<object>()): void {\n  if (depth >= IO.MAX_WIRE_DEPTH) throw new Error(\"OGWire: nesting exceeds limit\");\n");
    for c in &u.cases {
        let statement = match c.payload.as_ref().map(TypeRef::name) {
            None => "if (value === null || value === undefined) { w.u8(IO.TAG_NULL); return; }".into(),
            Some("bool") => "if (typeof value === \"boolean\") { w.u8(value ? IO.TAG_TRUE : IO.TAG_FALSE); return; }".into(),
            Some("i32" | "u32" | "f32" | "f64") => "if (typeof value === \"number\") { if ((value | 0) === value && !Object.is(value, -0)) { w.u8(IO.TAG_I32); w.i32(value); } else { w.u8(IO.TAG_F64); w.f64(value); } return; }".into(),
            Some("String") => "if (typeof value === \"string\") { w.u8(IO.TAG_STR); w.string(value); return; }".into(),
            Some(ty @ ("Uint8Array" | "Int32Array" | "Uint32Array" | "Float32Array" | "Float64Array")) => {
                let (_, subtag) = primitive_tags(c.payload.as_ref());
                let (stride, method) = typed_ts(ty);
                let endian = if stride == 1 { "" } else { ", true" };
                format!("if (value instanceof {ty}) {{ w.typed(value, IO.{}, {stride}, (dv, at, n) => dv.set{method}(at, n{endian})); return; }}", subtag.unwrap())
            }
            _ => continue,
        };
        let _ = writeln!(out, "  {statement}");
    }
    out.push_str("  if (typeof value !== \"object\" || value === null || ArrayBuffer.isView(value) || value instanceof ArrayBuffer) throw new Error(\"OGWire: unsupported value\");\n  if (ancestors.has(value)) throw new Error(\"OGWire: cyclic value\");\n  ancestors.add(value);\n  try {\n");
    for c in &u.cases {
        match c.payload.as_ref().map(TypeRef::name) {
            Some("List") => out.push_str("    if (Array.isArray(value)) {\n      w.u8(IO.TAG_ARRAY); w.u32(value.length);\n      for (const item of value) writeWireValue(w, item, depth + 1, ancestors);\n      return;\n    }\n"),
            Some("Map") => out.push_str("    if (!Array.isArray(value)) {\n      const object = value as Record<string, unknown>;\n      const keys = Object.keys(object), values = new Array<unknown>(keys.length);\n      let count = 0;\n      for (let i = 0; i < keys.length; i++) {\n        const v = object[keys[i]!];\n        values[i] = v;\n        if (v !== undefined) count++;\n      }\n      w.u8(IO.TAG_MAP); w.u32(count);\n      for (let i = 0; i < keys.length; i++) {\n        const v = values[i];\n        if (v !== undefined) { w.string(keys[i]!); writeWireValue(w, v, depth + 1, ancestors); }\n      }\n      return;\n    }\n"),
            _ => {}
        }
    }
    out.push_str("    throw new Error(\"OGWire: unsupported value\");\n  } finally { ancestors.delete(value); }\n}\n");
    out.push_str("\nexport function readWireValue(r: IO.WireReader, depth = 0): unknown {\n  if (depth >= IO.MAX_WIRE_DEPTH) throw new Error(\"OGWire: nesting exceeds limit\");\n  switch (r.u8()) {\n");
    let mut typed = String::new();
    for c in &u.cases {
        match c.payload.as_ref().map(TypeRef::name) {
            None => out.push_str("    case IO.TAG_NULL: return null;\n"),
            Some("bool") => out.push_str("    case IO.TAG_FALSE: return false;\n    case IO.TAG_TRUE: return true;\n"),
            Some("i32" | "u32" | "f32" | "f64") => out.push_str("    case IO.TAG_I32: return r.i32();\n    case IO.TAG_U32: return r.u32();\n    case IO.TAG_F32: return r.f32();\n    case IO.TAG_F64: return r.f64();\n"),
            Some("String") => out.push_str("    case IO.TAG_STR: return r.string();\n"),
            Some("List") => out.push_str("    case IO.TAG_ARRAY: {\n      const n = r.count(1); const out: unknown[] = [];\n      for (let i = 0; i < n; i++) out.push(readWire(r, depth + 1));\n      return out;\n    }\n"),
            Some("Map") => out.push_str("    case IO.TAG_MAP: {\n      const n = r.count(5); const out: Record<string, unknown> = {};\n      for (let i = 0; i < n; i++) { const key = r.string(); const value = readWire(r, depth + 1); if (key === \"__proto__\") Object.defineProperty(out, key, { value, enumerable: true, writable: true, configurable: true }); else out[key] = value; }\n      return out;\n    }\n"),
            Some(ty @ ("Vector2" | "Vector3" | "Quaternion")) => {
                let (tag, _) = primitive_tags(c.payload.as_ref());
                let fields: &[&str] = match ty {
                    "Vector2" => &["x", "y"],
                    "Vector3" => &["x", "y", "z"],
                    "Quaternion" => &["x", "y", "z", "w"],
                    _ => unreachable!(),
                };
                let fields = fields
                    .iter()
                    .map(|f| format!("{f}: r.f32()"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = writeln!(out, "    case IO.{tag}: return {{ {fields} }};");
            }
            Some(ty @ ("Uint8Array" | "Int32Array" | "Uint32Array" | "Float32Array" | "Float64Array")) => {
                let (_, subtag) = primitive_tags(c.payload.as_ref());
                let (stride, method) = typed_ts(ty);
                let endian = if stride == 1 { "" } else { ", true" };
                let _ = writeln!(typed, "        case IO.{}: return r.typed({ty}, {stride}, (dv, at) => dv.get{method}(at{endian}));", subtag.unwrap());
            }
            _ => unreachable!("validated primitive payload"),
        }
    }
    if !typed.is_empty() {
        let _ = writeln!(
            out,
            "    case IO.TAG_TYPED_ARRAY:\n      switch (r.u8()) {{\n{typed}        default: throw new Error(\"OGWire: unknown TypedArray subtag\");\n      }}"
        );
    }
    out.push_str("    default: throw new Error(\"OGWire: unknown primitive tag\");\n  }\n}\n");
    // Protocol envelopes share OGWire with the IDL's primitive data.
    out.push_str("\nexport function readWire(r: IO.WireReader, depth = 0): unknown {\n  if (depth >= IO.MAX_WIRE_DEPTH) throw new Error(\"OGWire: nesting exceeds limit\");\n  switch (r.peek()) {\n    case IO.TAG_OK_VOID: r.u8(); return { ok: true };\n    case IO.TAG_OK_VALUE: r.u8(); return { ok: true, value: readWire(r, depth + 1) };\n    case IO.TAG_ERR: r.u8(); return { ok: false, reason: r.string() };\n");
    out.push_str("    default: return readWireValue(r, depth);\n  }\n}\n");
    out
}

fn typed_ts(name: &str) -> (usize, &'static str) {
    match name {
        "Uint8Array" => (1, "Uint8"),
        "Int32Array" => (4, "Int32"),
        "Uint32Array" => (4, "Uint32"),
        "Float32Array" => (4, "Float32"),
        "Float64Array" => (8, "Float64"),
        _ => unreachable!("typed array"),
    }
}
