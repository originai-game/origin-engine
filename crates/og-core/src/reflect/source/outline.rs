//! An input schema as a person reads it: each field's name, type, unit, range
//! and meaning, a line each. The types `og check` holds a file to are
//! [`super::typescript`]'s.

use serde_json::Value;
use std::fmt::Write;

/// A tagged union of this many or more is a page a variant, and so is one with
/// a variant asked for by words of its own (`x-og-aliases`).
const PAGED: usize = 8;
/// A type this short is written where it is used, not named.
const SHORT: usize = 90;

/// One part of an outline: the input itself, or one variant of a union in it.
pub struct Page {
    /// The variant's tag; `None` is the input.
    pub variant: Option<String>,
    /// What it is, and the words it is asked for by (`x-og-aliases`).
    pub doc: String,
    pub aliases: String,
    pub text: String,
}

/// `document` in pages, the input's first. `name` is what `og api show` calls it.
pub fn outline(document: &Value, name: &str) -> Vec<Page> {
    let mut outline = Outline {
        root: document,
        name,
        waiting: Vec::new(),
        paged: Vec::new(),
    };
    let mut text = String::new();
    outline.section(&mut text, "Input", document);
    outline.rest(&mut text, vec!["Input".to_owned()]);
    let told = |schema: &Value, key: &str| {
        let text = schema.get(key).and_then(Value::as_str);
        text.unwrap_or_default().to_owned()
    };
    let mut pages = vec![Page {
        variant: None,
        doc: told(document, "description"),
        aliases: told(document, "x-og-aliases"),
        text,
    }];
    let mut turned = 0;
    while let Some((union, tag, variant)) = outline.paged.get(turned).cloned() {
        turned += 1;
        let same = (pages.iter()).position(|p| p.variant.as_deref() == Some(word(&tag)));
        let mut text = String::new();
        match same {
            Some(_) => outline.variant(&mut text, &tag, variant),
            // The page's `doc` says what it is.
            None => outline.tagged(&mut text, &tag, variant, ""),
        }
        // A page holds all it names, but for the unions with pages of their own.
        outline.rest(&mut text, vec!["Input".to_owned(), union]);
        match same {
            Some(page) => pages[page].text += &format!("\n{text}"),
            None => pages.push(Page {
                variant: Some(word(&tag).to_owned()),
                doc: told(variant, "description"),
                aliases: told(variant, "x-og-aliases"),
                text,
            }),
        }
    }
    pages
}

/// What the lines of a page declare: fields and the words of tagged variants.
pub fn declared(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|line| {
        if line.starts_with("{ ") {
            return Some(word(line));
        }
        let line = line.strip_prefix("  ")?;
        let name = line.split([':', ' ']).next()?.trim_end_matches('?');
        (!name.is_empty()).then_some(name)
    })
}

struct Outline<'a> {
    root: &'a Value,
    name: &'a str,
    /// Definitions named and not yet written.
    waiting: Vec<String>,
    /// The variants that get a page: their union, tag and shape.
    paged: Vec<(String, String, &'a Value)>,
}

impl<'a> Outline<'a> {
    /// Writes the definitions named so far and those they name.
    fn rest(&mut self, out: &mut String, mut written: Vec<String>) {
        let mut next = 0;
        while next < self.waiting.len() {
            let name = self.waiting[next].clone();
            next += 1;
            if written.contains(&name) {
                continue;
            }
            if let Some(schema) = self.root["$defs"].get(&name) {
                out.push('\n');
                self.section(out, called(&name), schema);
            }
            written.push(name);
        }
        self.waiting.clear();
    }

    fn section(&mut self, out: &mut String, name: &str, schema: &'a Value) {
        let doc = said(schema);
        if let Some(variants) = variants(schema) {
            let tag = variants[0].0.split(':').next().unwrap_or_default();
            let paged = variants.len() >= PAGED
                || variants
                    .iter()
                    .any(|(_, v)| v.get("x-og-aliases").is_some());
            let _ = writeln!(out, "{name}: one of these, by its `{tag}`.{doc}");
            for (tag, variant) in variants.iter().cloned() {
                if !paged {
                    self.variant(out, &tag, variant);
                    continue;
                }
                let first = said(variant);
                let first = first.lines().next().unwrap_or_default();
                let first = first.split_inclusive(". ").next().unwrap_or_default();
                let _ = writeln!(out, "  {}{}", word(&tag), first.trim_end());
                if !self.paged.iter().any(|(u, t, _)| u == name && *t == tag) {
                    self.paged.push((name.to_owned(), tag, variant));
                }
            }
            if paged {
                let _ = writeln!(
                    out,
                    "The fields of one: `og api show {}/{}`.",
                    self.name,
                    word(&variants[0].0)
                );
            }
        } else if schema.get("properties").is_some() {
            let _ = writeln!(out, "{name}{doc}");
            self.fields(out, schema, "");
        } else {
            let _ = writeln!(out, "{name} = {}{}{doc}", self.kind(schema), limits(schema));
        }
    }

    fn variant(&mut self, out: &mut String, tag: &str, schema: &'a Value) {
        self.tagged(out, tag, schema, &said(schema));
    }

    fn tagged(&mut self, out: &mut String, tag: &str, schema: &'a Value, doc: &str) {
        let _ = writeln!(out, "{{ {tag} }}{doc}");
        self.fields(out, schema, tag.split(':').next().unwrap_or_default());
    }

    fn fields(&mut self, out: &mut String, schema: &'a Value, tag: &str) {
        let needed = |name: &str| {
            let needed = schema.get("required").and_then(Value::as_array);
            needed.is_some_and(|r| r.iter().any(|v| v == name))
        };
        let fields = schema.get("properties").and_then(Value::as_object);
        let mut fields: Vec<_> = (fields.into_iter().flatten())
            .filter(|(name, _)| *name != tag)
            .collect();
        // Then in the order they are declared in, which says the main ones first:
        // Rust's names or the author's.
        let order = schema.get("x-og-order").and_then(Value::as_array);
        let plain = |name: &str| {
            name.trim_start_matches("r#")
                .replace('_', "")
                .to_lowercase()
        };
        let place = |name: &str| {
            let same = |v: &Value| v.as_str().is_some_and(|v| plain(v) == plain(name));
            order.and_then(|o| o.iter().position(same))
        };
        fields.sort_by_key(|(name, _)| (!needed(name), place(name).unwrap_or(usize::MAX)));
        for (name, field) in fields {
            let sign = if needed(name) { "" } else { "?" };
            let _ = writeln!(
                out,
                "  {name}{sign}: {}{}{}",
                self.kind(field),
                limits(field),
                said(field)
            );
        }
    }

    /// A type in a few words; what is longer goes by its name and is written after.
    fn kind(&mut self, schema: &'a Value) -> String {
        if let Some(kinds) = schema.get("x-og-ref-kinds").and_then(Value::as_array) {
            let kinds: Vec<_> = kinds.iter().filter_map(Value::as_str).collect();
            return format!("ref({})", kinds.join(" | "));
        }
        if let Some(to) = schema.get("$ref").and_then(Value::as_str) {
            let name = to.rsplit('/').next().unwrap_or_default();
            if name == "ContentRef" {
                return "ref(\"base/…\")".to_owned();
            }
            let Some(target) = self.root["$defs"].get(name) else {
                return called(name).to_owned();
            };
            if variants(target).is_none() && target.get("properties").is_none() {
                let before = self.waiting.len();
                let short = self.kind(target) + &limits(target);
                if short.len() <= SHORT && self.waiting.len() == before && said(target).is_empty() {
                    return short;
                }
                self.waiting.truncate(before);
            }
            if !self.waiting.iter().any(|w| w == name) {
                self.waiting.push(name.to_owned());
            }
            return called(name).to_owned();
        }
        if let Some(word) = schema.get("const") {
            return word.to_string();
        }
        if let Some(words) = schema.get("enum").and_then(Value::as_array) {
            let words: Vec<_> = words.iter().filter(|w| !w.is_null()).collect();
            return joined(words.iter().map(ToString::to_string));
        }
        for union in ["anyOf", "oneOf"] {
            if let Some(of) = schema.get(union).and_then(Value::as_array) {
                let of = of.iter().filter(|s| s["type"] != "null");
                return joined(of.map(|s| self.kind(s) + &limits(s)).collect::<Vec<_>>());
            }
        }
        let kind = match schema.get("type") {
            Some(Value::Array(kinds)) => kinds.iter().find(|k| *k != "null"),
            kind => kind,
        };
        match kind.and_then(Value::as_str) {
            Some("array") => self.list(schema),
            Some("object") => self.object(schema),
            Some(kind) => kind.to_owned(),
            None => "any".to_owned(),
        }
    }

    fn list(&mut self, schema: &'a Value) -> String {
        if let Some(of) = schema.get("prefixItems").and_then(Value::as_array) {
            let of: Vec<_> = of.iter().map(|s| self.kind(s)).collect();
            return format!("[{}]", of.join(", "));
        }
        let of = (schema.get("items")).map_or("any".to_owned(), |s| self.kind(s));
        let count = |key: &str| schema.get(key).and_then(Value::as_u64);
        match (count("minItems"), count("maxItems")) {
            (Some(n), Some(m)) if n == m && n <= 4 => {
                format!("[{}]", vec![of; n as usize].join(", "))
            }
            (Some(n), Some(m)) if n == m => format!("({of})[{n}]"),
            _ if of.contains(' ') && !of.starts_with('[') => format!("({of})[]"),
            _ => format!("{of}[]"),
        }
    }

    fn object(&mut self, schema: &'a Value) -> String {
        let Some(fields) = schema.get("properties").and_then(Value::as_object) else {
            let of = schema.get("additionalProperties").filter(|s| s.is_object());
            return match of {
                Some(of) => format!("{{ [name]: {} }}", self.kind(of)),
                None => "{}".to_owned(),
            };
        };
        let needed = schema.get("required").and_then(Value::as_array);
        let fields: Vec<_> = (fields.iter())
            .map(|(name, field)| {
                let must = needed.is_some_and(|r| r.iter().any(|v| v == name));
                let sign = if must { "" } else { "?" };
                format!("{name}{sign}: {}{}", self.kind(field), limits(field))
            })
            .collect();
        format!("{{ {} }}", fields.join(", "))
    }
}

/// The variants of a union told apart by one field's word: `kind: "ring"`, and
/// the variant's shape.
fn variants(schema: &Value) -> Option<Vec<(String, &Value)>> {
    let of = (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array)?;
    let tag = |variant: &Value| {
        let fields = variant.get("properties")?.as_object()?;
        let (name, word) = (fields.iter()).find_map(|(n, f)| Some((n, f.get("const")?)))?;
        Some(format!("{name}: {word}"))
    };
    (of.len() > 1).then_some(())?;
    of.iter().map(|v| Some((tag(v)?, v))).collect()
}

/// A definition's name without the path a reflected one carries.
fn called(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

/// The word of a tag as `variants` writes it.
fn word(tag: &str) -> &str {
    tag.split('"').nth(1).unwrap_or(tag)
}

fn joined(words: impl IntoIterator<Item = String>) -> String {
    let mut said: Vec<String> = Vec::new();
    for word in words {
        if !said.contains(&word) {
            said.push(word);
        }
    }
    said.join(" | ")
}

/// Its unit, range and count in brackets, if it has any a writer can cross.
fn limits(schema: &Value) -> String {
    let mut said = Vec::new();
    if let Some(unit) = schema.get("x-og-unit").and_then(Value::as_str) {
        said.push(unit.to_owned());
    }
    let bound = |keys: [&str; 2]| {
        let of = |key: &str| schema.get(key).and_then(Value::as_f64);
        let v = of(keys[0]).or_else(|| of(keys[1]))?;
        // The ends of the Rust types are no limits of the format.
        (v.abs() < 4_000_000_000.0).then_some(v)
    };
    let low = bound(["minimum", "exclusiveMinimum"]);
    let high = bound(["maximum", "exclusiveMaximum"]);
    match (low, high) {
        (Some(a), Some(b)) => said.push(format!("{a} to {b}")),
        (Some(a), None) => said.push(format!("{a} or more")),
        (None, Some(b)) => said.push(format!("at most {b}")),
        (None, None) => {}
    }
    let count = |key: &str| schema.get(key).and_then(Value::as_u64);
    if let Some(most) = count("maxItems").filter(|m| count("minItems") != Some(*m)) {
        said.push(format!("at most {most} of them"));
    }
    match said.is_empty() {
        true => String::new(),
        false => format!(" ({})", said.join(", ")),
    }
}

/// Its description after a dash: the first paragraph on the line, and what
/// follows it, paragraphs, lists and code, set in under it.
fn said(schema: &Value) -> String {
    let text = schema.get("description").and_then(Value::as_str);
    let (mut out, mut code, mut open) = (String::new(), false, false);
    for line in text.unwrap_or_default().trim().lines() {
        let bare = line.trim();
        let fence = bare.starts_with("```");
        let number = bare.trim_start_matches(|c: char| c.is_ascii_digit());
        let item = bare.starts_with("- ") || number.len() < bare.len() && number.starts_with(". ");
        if bare.is_empty() {
            open = false;
            out.push('\n');
        } else if open && !code && !fence && !item {
            // A paragraph's own line breaks are only its source's.
            let _ = write!(out, " {bare}");
        } else if out.is_empty() {
            let _ = write!(out, " — {bare}");
            open = true;
        } else {
            let _ = write!(out, "\n    {}", if code { line.trim_end() } else { bare });
            open = !fence;
        }
        code ^= fence;
    }
    out
}
