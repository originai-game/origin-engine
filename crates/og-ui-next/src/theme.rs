//! Theme recipes (docs/ui.md §3.2): checked `file.theme` states its colours,
//! picks one value per token dimension
//! (`templates/themes/dimensions/<dimension>/<value>.json`) and may extend
//! another recipe of its project and lay a pack over the result. [`resolve`]
//! reads a recipe and everything it inherits into one recipe; [`compile`]
//! compiles that through the Rust OKLCH perceptual palette engine into a
//! native pack layer, dark or light.

use crate::pack::Layer;
use serde_json::{Map, Value};

/// Where a recipe or a dimension value is read from, relative to
/// `templates/` (the engine's themes) or a game's styles.
pub enum Source<'a> {
    /// A project recipe's canonical identity.
    Theme(&'a str),
    /// One dimension's value (`templates/themes/dimensions/<dim>/<value>.json`).
    Dimension(&'a str, &'a str),
}

impl Source<'_> {
    /// The file it names, relative to `templates/`.
    pub fn path(&self) -> String {
        match self {
            Source::Theme(n) => format!("{n}.ts"),
            Source::Dimension(d, v) => format!("themes/dimensions/{d}/{v}.json"),
        }
    }
}

/// Reads checked recipe fields or engine-owned dimension data, never author text.
pub type Read<'a> = dyn FnMut(&Source) -> Result<Map<String, Value>, String> + 'a;

fn load(read: &mut Read, src: &Source) -> Result<Map<String, Value>, String> {
    read(src)
}

/// `over` merged into `have`: objects key by key, anything else replaced.
fn deep(have: &mut Value, over: &Value) {
    match (have, over) {
        (Value::Object(h), Value::Object(o)) => {
            for (k, v) in o {
                match h.get_mut(k) {
                    Some(slot) => deep(slot, v),
                    None => {
                        h.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (h, o) => *h = o.clone(),
    }
}

/// Resolves a checked recipe `top`, identified by `at`, with everything it
/// inherits merged in (`extends`, then its own keys).
pub fn resolve(
    top: Map<String, Value>,
    at: &str,
    read: &mut Read,
) -> Result<Map<String, Value>, String> {
    resolve_with(top, at, read, &mut vec![at.to_owned()])
}

fn resolve_with(
    mut own: Map<String, Value>,
    at: &str,
    read: &mut Read,
    chain: &mut Vec<String>,
) -> Result<Map<String, Value>, String> {
    let mut out = Value::Object(Map::new());
    if let Some(parent) = own.remove("extends") {
        let name = parent
            .as_str()
            .or_else(|| parent.get("$ogRef")?.as_str())
            .ok_or("invalid checked theme base")?
            .to_owned();
        if chain.contains(&name) {
            chain.push(name);
            return Err(format!("{at}: `extends` loops: {}", chain.join(" → ")));
        }
        chain.push(name.clone());
        let src = Source::Theme(&name);
        let path = src.path();
        let p = load(read, &src)?;
        out = Value::Object(resolve_with(p, &path, read, chain)?);
        chain.pop();
    }
    deep(&mut out, &Value::Object(own));
    let Value::Object(out) = out else {
        unreachable!()
    };
    Ok(out)
}

/// A compiled theme: the pack layer its colours and dimensions compile to
/// and the recipe's own `pack` patch laid last.
#[derive(Clone, Debug)]
pub struct Theme {
    /// The structured fields the colours and dimensions compile to.
    pub pack: Map<String, Value>,
    /// The recipe's own pack patch, laid last.
    pub over: Map<String, Value>,
    /// The `effects` value (its textures, text glow and shadow).
    pub effects: Option<Map<String, Value>>,
    /// The `density` value (`compact`, `comfortable` or `touch`).
    pub density: Option<String>,
}

impl Theme {
    /// Constructs a [`Theme`] directly from a pre-compiled [`crate::pack::CompiledTheme`]
    /// with zero JSON text parsing.
    pub fn from_compiled(compiled: &crate::pack::CompiledTheme) -> Theme {
        let mut pack = Map::new();
        pack.insert("theme".into(), Value::Object(compiled.to_map()));
        Theme {
            pack,
            over: Map::new(),
            effects: None,
            density: None,
        }
    }

    /// The layer: the compiled fields under the recipe's own `pack` patch.
    pub fn layer(&self) -> Result<Layer, String> {
        let mut pack = Value::Object(self.pack.clone());
        deep(&mut pack, &Value::Object(self.over.clone()));
        // When `pack.theme.colors` overrides palette roles, re-verify paired
        // `-fg` contrast and `prefers-contrast: more` ink overrides.
        if self
            .over
            .get("theme")
            .and_then(|t| t.get("colors"))
            .and_then(Value::as_object)
            .is_some_and(|c| !c.is_empty())
            && let Value::Object(ref mut obj) = pack
        {
            let dark = obj.get("tone").and_then(Value::as_str) != Some("light");
            let solved = obj
                .get_mut("theme")
                .and_then(|t| t.get_mut("colors"))
                .and_then(Value::as_object_mut)
                .map(|colors| {
                    let snapshot = colors.clone();
                    color::solve_pairs(&snapshot, dark, colors);
                    let mut more = Map::new();
                    color::solve_inks(colors, &[], dark, &mut more, true);
                    more
                });
            if let Some(more) = solved {
                color::set_more(obj, more);
            }
        }
        let input: crate::pack::input::PackInput =
            serde_json::from_value(pack).map_err(|e| format!("the compiled theme: {e}"))?;
        Layer::from_input(input, Clone::clone)
    }
}

pub(crate) mod color;
mod compile;
pub use color::{
    ColorVariant, INKS, Lch, PaletteSpec, composite_over, contrast, generate_palette, hex, lch,
    palette_from_seed_css, palette_from_seeds, solve_ink, solve_on_fill,
};
pub use compile::compile;
