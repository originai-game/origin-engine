//! A style's tokens: its custom properties, resolved once when the style
//! loads. A sheet's declarations refer to them by id, so swapping a pack is
//! swapping this table and re-resolving the sheet's records, never a cascade
//! per element.

use rustc_hash::FxHashMap;

/// The token table: each name's value with every `var()` substituted.
/// The high-contrast blocks (`:root[data-contrast=more]`) are kept apart as
/// each layer's overlay; [`Tokens::table`] builds the table with them, so
/// high contrast is a second table, never a cascade.
#[derive(Clone, Debug, Default)]
pub struct Tokens {
    ids: FxHashMap<Box<str>, u32>,
    raw: Vec<Box<str>>,
    resolved: Vec<Option<Box<str>>>,
    layers: Vec<Layer>,
}

/// One sheet's tokens as read (the defaults, then each pack over them):
/// its base declarations and its high-contrast ones, raw and in order.
#[derive(Clone, Debug, Default)]
struct Layer {
    base: Decls,
    contrast: Decls,
}

type Decls = Vec<(Box<str>, Box<str>)>;

/// Whether a block's prelude is the high-contrast overlay
/// (`:root[data-contrast=more]`) rather than a plain block.
fn is_contrast(prelude: &str) -> bool {
    let Some(rest) = prelude.trim().strip_prefix(":root") else {
        return false;
    };
    let Some(inner) = rest
        .trim()
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
    else {
        return false;
    };
    inner.split_once('=').is_some_and(|(k, v)| {
        k.trim() == "data-contrast" && v.trim_matches(|c| c == '"' || c == '\'') == CONTRAST
    })
}

/// The value of `data-contrast` that selects the high-contrast overlay.
pub const CONTRAST: &str = "more";

impl Tokens {
    /// The custom properties declared in `css` (every block's, the last
    /// declaration of a name winning), resolved; its high-contrast blocks
    /// become its overlay.
    pub fn parse(css: &str) -> Tokens {
        let mut t = Tokens::default();
        t.over(css);
        t
    }

    /// Lays `over`'s tokens over these (a pack's over the defaults) as a
    /// layer of its own, its high-contrast blocks with it.
    pub fn over(&mut self, over: &str) {
        let mut layer = Layer::default();
        for (prelude, body) in crate::sheet::blocks(over) {
            let decls = crate::sheet::declarations(body)
                .filter(|(n, _)| n.starts_with("--"))
                .map(|(n, v)| (n.into(), v.into()));
            if is_contrast(prelude) {
                layer.contrast.extend(decls);
            } else {
                layer.base.extend(decls);
            }
        }
        for (name, value) in &layer.base {
            self.set_raw(name, value);
        }
        self.layers.push(layer);
        self.resolve();
    }

    fn set_raw(&mut self, name: &str, value: &str) {
        match self.ids.get(name) {
            Some(&i) => self.raw[i as usize] = value.into(),
            None => {
                self.ids.insert(name.into(), self.raw.len() as u32);
                self.raw.push(value.into());
            }
        }
    }

    /// The table, in high contrast when `more`: layer by layer, its base
    /// and then its high-contrast overlay. A later layer outranks an
    /// earlier one whatever their blocks; a table [`Tokens::from_bytes`]
    /// read is the same either way.
    pub fn table(&self, more: bool) -> Tokens {
        if self.layers.is_empty() || !more {
            return self.clone();
        }
        let mut t = Tokens::default();
        for layer in &self.layers {
            for (name, value) in layer.base.iter().chain(&layer.contrast) {
                t.set_raw(name, value);
            }
        }
        t.layers = self.layers.clone();
        t.resolve();
        t
    }

    fn resolve(&mut self) {
        self.resolved = vec![None; self.raw.len()];
        for i in 0..self.raw.len() {
            self.resolve_one(i, 0);
        }
    }

    fn resolve_one(&mut self, i: usize, depth: u32) -> Option<Box<str>> {
        if let Some(v) = &self.resolved[i] {
            return Some(v.clone());
        }
        if depth > 64 {
            return None;
        }
        let raw = self.raw[i].clone();
        let v = self.substitute(&raw, depth + 1)?;
        self.resolved[i] = Some(v.clone().into());
        Some(v.into())
    }

    /// `text` with each `var(--name, fallback)` replaced by the token's value.
    pub fn substitute_str(&self, text: &str) -> Option<String> {
        substitute(text, &mut |name| self.get(name).map(String::from))
    }

    /// `text` substituted with `local`'s values (an element's own custom
    /// properties, innermost last) over these.
    pub fn substitute_with(&self, text: &str, local: &[(Box<str>, Box<str>)]) -> Option<String> {
        substitute(text, &mut |name| {
            local
                .iter()
                .rev()
                .find(|(n, _)| &**n == name)
                .map(|(_, v)| v.to_string())
                .or_else(|| self.get(name).map(String::from))
        })
    }

    fn substitute(&mut self, text: &str, depth: u32) -> Option<String> {
        substitute(text, &mut |name| {
            let id = self.ids.get(name).copied()?;
            self.resolve_one(id as usize, depth).map(String::from)
        })
    }
}

fn substitute(text: &str, lookup: &mut dyn FnMut(&str) -> Option<String>) -> Option<String> {
    let Some(at) = text.find("var(") else {
        return Some(text.to_owned());
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut at = Some(at);
    while let Some(a) = at {
        out.push_str(&rest[..a]);
        let inner_start = a + 4;
        let close = matching(rest, inner_start)?;
        let inner = &rest[inner_start..close];
        let (name, fallback) = match top_comma(inner) {
            Some(c) => (inner[..c].trim(), Some(inner[c + 1..].trim())),
            None => (inner.trim(), None),
        };
        let value = match (lookup(name), fallback) {
            (Some(v), _) => v,
            (None, Some(f)) => substitute(f, lookup)?,
            (None, None) => return None,
        };
        out.push_str(&value);
        rest = &rest[close + 1..];
        at = rest.find("var(");
    }
    out.push_str(rest);
    Some(out)
}

impl Tokens {
    pub fn get(&self, name: &str) -> Option<&str> {
        let i = *self.ids.get(name)?;
        self.resolved[i as usize].as_deref()
    }

    pub fn len(&self) -> usize {
        self.raw.len()
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// The resolved table as the blob keeps it: `name value` lines (a
    /// value holds no newline once read). Raw values are the cook's only.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut names: Vec<(&str, u32)> = self.ids.iter().map(|(n, &i)| (&**n, i)).collect();
        names.sort_unstable_by_key(|&(_, i)| i);
        let mut out = String::new();
        for (name, i) in names {
            if let Some(v) = &self.resolved[i as usize] {
                out.push_str(name);
                out.push(' ');
                out.push_str(&v.replace('\n', " "));
                out.push('\n');
            }
        }
        out.into_bytes()
    }

    /// A table [`Tokens::to_bytes`] wrote.
    pub fn from_bytes(bytes: &[u8]) -> Option<Tokens> {
        let mut t = Tokens::default();
        for line in std::str::from_utf8(bytes).ok()?.lines() {
            let (name, value) = line.split_once(' ')?;
            t.ids.insert(name.into(), t.raw.len() as u32);
            t.raw.push(value.into());
            t.resolved.push(Some(value.into()));
        }
        Some(t)
    }
}

/// The index of the `)` closing the parenthesis opened before `from`.
pub(crate) fn matching(text: &str, from: usize) -> Option<usize> {
    let mut depth = 1;
    for (i, b) in text.as_bytes()[from..].iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(from + i);
                }
            }
            _ => {}
        }
    }
    None
}

fn top_comma(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// The index of the `}` closing the brace opened before `from`.
pub(crate) fn matching_brace(text: &str, from: usize) -> Option<usize> {
    let mut depth = 1;
    for (i, b) in text.as_bytes()[from..].iter().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(from + i);
                }
            }
            _ => {}
        }
    }
    None
}
