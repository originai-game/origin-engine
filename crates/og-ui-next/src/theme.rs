//! Theme recipes (docs/ui.md §3.2): checked `file.theme` picks one
//! value per dimension (`templates/themes/dimensions/<dimension>/<value>.json`)
//! and may extend another theme, mix in partial recipes and lay a pack over
//! the result. [`resolve`] reads a recipe and everything it inherits into
//! one recipe; [`compile`] compiles that through the Rust OKLCH perceptual
//! palette engine and typed Surface Recipe compiler into a native pack layer
//! with full light and dark mode support.

use crate::pack::Layer;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The pieces of art an ornament may be drawn on.
pub const ORNAMENT_SLOTS: [&str; 5] = ["button", "panel", "plate", "slot", "chip"];

/// Where a recipe, a mix-in or a dimension value is read from, relative to
/// `templates/` (the engine's themes) or a game's styles.
pub enum Source<'a> {
    /// A theme's canonical identity, project-owned or explicitly `@themes/…`.
    Theme(&'a str),
    /// A mix-in by name (`templates/themes/mixins/<name>.ts`).
    Mixin(&'a str),
    /// One dimension's value (`templates/themes/dimensions/<dim>/<value>.json`).
    Dimension(&'a str, &'a str),
}

impl Source<'_> {
    /// The file it names, relative to `templates/`.
    pub fn path(&self) -> String {
        match self {
            Source::Theme(n) => format!("{n}.ts"),
            Source::Mixin(n) => format!("themes/mixins/{n}.ts"),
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

/// Normalizes a single ornament string (`"ornament": "studs"`) into per-slot entries.
fn ornaments(mut r: Map<String, Value>) -> Map<String, Value> {
    if let Some(Value::String(o)) = r.get("ornament") {
        let all: Map<String, Value> = ORNAMENT_SLOTS
            .iter()
            .map(|s| (s.to_string(), json!(o)))
            .collect();
        r.insert("ornament".into(), Value::Object(all));
    }
    r
}

/// Resolves a checked recipe `top`, identified by `at`, with everything it
/// inherits merged in (`extends` -> `with` mix-ins -> own keys).
pub fn resolve(
    top: Map<String, Value>,
    at: &str,
    read: &mut Read,
) -> Result<Map<String, Value>, String> {
    resolve_with(top, at, read, &mut vec![at.to_owned()])
}

fn resolve_with(
    own: Map<String, Value>,
    at: &str,
    read: &mut Read,
    chain: &mut Vec<String>,
) -> Result<Map<String, Value>, String> {
    let mut own = ornaments(own);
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
    if let Some(Value::Array(with)) = own.remove("with") {
        for m in with {
            let src = Source::Mixin(m.as_str().unwrap_or_default());
            let path = src.path();
            let mix = ornaments(load(read, &src)?);
            if mix.contains_key("extends") || mix.contains_key("with") {
                return Err(format!("{path}: a mix-in neither extends nor mixes in"));
            }
            deep(&mut out, &Value::Object(mix));
        }
    }
    deep(&mut out, &Value::Object(own));
    let Value::Object(out) = out else {
        unreachable!()
    };
    Ok(out)
}

/// A compiled theme: the pack layer its dimensions & Surface Recipe compile to,
/// optional procedural art spec (null for GPU-native themes), and the recipe's
/// own `pack` patch laid last.
#[derive(Clone, Debug)]
pub struct Theme {
    /// The structured fields the dimensions & Surface Recipe compile to.
    pub pack: Map<String, Value>,
    /// Optional legacy art spec (`Value::Null` for GPU-native themes so zero
    /// unused PNGs are cooked into `.ogb`).
    pub art: Value,
    /// The recipe's own pack patch, laid last.
    pub over: Map<String, Value>,
    /// The `effects` value (its textures, text glow and shadow).
    pub effects: Option<Map<String, Value>>,
    /// The `density` value (`compact`, `comfortable` or `touch`).
    pub density: Option<String>,
}

impl Theme {
    /// Ground registration hook for any custom drawn nine-slice art pieces.
    pub fn register(&mut self, faces: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let mut missed = Vec::new();
        let Some(colors) = self
            .pack
            .get_mut("theme")
            .and_then(|t| t.get_mut("colors"))
            .and_then(Value::as_object_mut)
        else {
            return missed;
        };
        for (image, drawn) in faces {
            if drawn.is_empty() {
                continue;
            }
            let name = format!("art-{image}-fg");
            if let Some(ink) = colors.get(&name).and_then(Value::as_str).map(str::to_owned) {
                let worst = drawn
                    .iter()
                    .map(|g| contrast(&ink, g))
                    .fold(f32::MAX, f32::min);
                if worst < 4.5 {
                    let hue = lch(&ink).unwrap_or(Lch {
                        l: 0.5,
                        c: 0.0,
                        h: 0.0,
                    });
                    let (fixed, r) = solve(hue, drawn, 4.5);
                    if r < 4.5 {
                        missed.push(format!("{name} {fixed}: {r:.2}:1 on the drawn {image}"));
                    }
                    colors.insert(name, json!(fixed));
                }
            }
        }
        missed
    }

    /// The layer, with optional `images` under the recipe's own `pack` patch.
    pub fn layer(&self, images: Map<String, Value>) -> Result<Layer, String> {
        let mut pack = Value::Object(self.pack.clone());
        if !images.is_empty() {
            deep(&mut pack, &json!({ "images": images }));
        }
        deep(&mut pack, &Value::Object(self.over.clone()));
        let input: crate::pack::input::PackInput =
            serde_json::from_value(pack).map_err(|e| format!("the compiled theme: {e}"))?;
        Layer::from_input(input, Clone::clone)
    }
}

pub(crate) mod color;
mod compile;
pub use color::{
    ColorVariant, INKS, Lch, PaletteSpec, composite_over, contrast, generate_palette, hex, lch,
    palettes_from_seed_css, solve, solve_ink, solve_on_fill,
};
pub use compile::{SLOT_DIMENSIONS, compile};
