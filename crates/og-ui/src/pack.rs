//! A native style pack (docs/ui.md §3.2). A
//! pack is a Tailwind theme, the class strings its components' slots
//! append, and the fonts, icons and sounds it ships. Packs lay over one
//! another as layers: the engine's default pack (generated from the design
//! tokens, [`design`]), then the pack a look names, then the game's own.
//! A pack has one look: its theme is plain Tailwind theme JSON
//! ([`Pack::theme_json`]).

pub mod blob;
pub mod design;
pub mod input;
pub use blob::{
    CompiledTheme, DEFAULT_PACK_BLOB, DensityScale, PACK_BLOB_MAGIC, PACK_BLOB_VERSION, PackBlob,
    parse_hex_rgba, rgba_to_hex,
};

/// The default UI faces, bundled for games with UI documents and drawn
/// first wherever no game font or style names a role: the condensed game
/// faces the default pack's families name (Latin-1), then Instrument Sans
/// for the characters they lack.
pub const DEFAULT_FONT_ASSETS: &[&str] = &[
    "@styles/shared/BarlowSemiCondensed-SemiBold.ttf",
    "@styles/shared/BarlowCondensed-SemiBold.ttf",
    "@styles/shared/InstrumentSans[wdth,wght].ttf",
];

use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Whether a pack's one palette is a dark or a light one: how the palette
/// engine derives it from seeds. It is the look's, never a switch.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Tone {
    Light,
    #[default]
    Dark,
}

/// The seeds the design palette is derived from (`packages/design/tokens/seed.css`).
pub const SEEDS: [&str; 9] = [
    "primary", "accent", "neutral", "danger", "warn", "success", "info", "team", "hud",
];

/// The interaction events a pack gives sounds for.
pub const SOUND_EVENTS: [&str; 21] = [
    "press",
    "hover",
    "focus",
    "select",
    "confirm",
    "cancel",
    "back",
    "open",
    "close",
    "error",
    "reward",
    "toggle",
    "tab",
    "levelup",
    "purchase",
    "countdown",
    "tick",
    "step",
    "swipe",
    "notify",
    "unlock",
];

/// The event an event's sound falls back to when no scope has a clip for
/// it: the nearest one a pack without its own clips already has.
pub fn sound_fallback(event: &str) -> Option<&'static str> {
    Some(match event {
        "focus" => "hover",
        "confirm" | "back" | "countdown" => "press",
        "toggle" | "tab" => "select",
        "purchase" => "confirm",
        "levelup" | "unlock" => "reward",
        "tick" | "step" | "swipe" => "select",
        "notify" => "open",
        _ => return None,
    })
}

/// A sound an event plays: one of `clips` at random, at a volume and
/// pitch drawn from their ranges.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sound {
    pub clips: Vec<String>,
    pub volume: [f32; 2],
    pub pitch: [f32; 2],
}

/// A raster icon atlas sheet layered over a pack's `icon_set`: a texture grid
/// of equal cells (`columns × rows`) with icon names in reading order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IconSheet {
    pub src: String,
    pub columns: u32,
    pub rows: u32,
    pub names: Vec<String>,
    pub pictures: bool,
}

/// How a pack frame image maps onto its element's box.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum FrameMode {
    /// Standard 9-slice: fixed corners, stretched or tiled edges, optional center.
    #[default]
    Nine,
    /// 5-quad symmetric horizontal ornament: left cap, left repeat/stretch, fixed-aspect
    /// center medallion, right repeat/stretch, right cap (never squashes center emblem).
    ThreeCenter,
    /// Whole texture stretched uniformly across the element rect (circular rings, shields).
    Stretch,
}

/// When a pack frame image paints relative to the element's children.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum FrameLayer {
    /// Painted before children (underneath child fills and text).
    #[default]
    Under,
    /// Painted after children (bezel wraps cleanly over child fills, portraits, bars).
    Over,
}

/// Nine-slice or decorative frame art: an image mapped onto an element box
/// with explicit layout safe area (`content_inset`), background containment
/// (`fill_inset`), render mode, and paint layer. A class `nine-<name>` gives an element it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NineSlice {
    /// The image, relative to the pack or an asset id (`@styles/…`).
    pub src: String,
    /// The insets into the image, in its pixels: top, right, bottom, left.
    pub slice: [f32; 4],
    /// The insets as drawn on the element, in points; the slice's when
    /// unset.
    pub width: Option<[f32; 4]>,
    /// Whether the centre is drawn.
    pub fill: bool,
    /// Whether the edges tile (`true`) or stretch along their side.
    pub tile: bool,
    /// Whether the image is a shape the element's fill colours (its alpha
    /// kept, its colour the fill's), rather than a picture drawn as it is.
    pub tint: bool,
    /// The image's size in pixels the slice is measured in, when the pack
    /// declares it: a replacement image keeps it (`og check`).
    pub size: Option<[u32; 2]>,
    /// Frame mapping mode (`Nine`, `ThreeCenter`, or `Stretch`).
    #[serde(default)]
    pub mode: FrameMode,
    /// Paint order relative to children (`Under` or `Over`).
    #[serde(default)]
    pub layer: FrameLayer,
    /// Minimum safe content inset enforced on Taffy padding (`top, right, bottom, left`, CSS px).
    #[serde(default)]
    pub content_inset: [f32; 4],
    /// Visual background/clip inset inside carved outer corners (`top, right, bottom, left`, CSS px).
    #[serde(default)]
    pub fill_inset: [f32; 4],
    /// Center medallion width in texture pixels for [`FrameMode::ThreeCenter`].
    #[serde(default)]
    pub center_width: Option<f32>,
}

/// The haptic preset names a pack or element prop accepts.
pub const HAPTIC_PRESETS: [&str; 9] = [
    "tick", "tap", "thud", "double", "buzz", "success", "warning", "error", "none",
];

/// Parses a haptic preset name (`"none"` yields [`og_ui_model::Haptic::NONE`]).
pub fn parse_haptic(name: &str) -> Option<og_ui_model::Haptic> {
    use og_ui_model::{Haptic, HapticPreset as P};
    Some(match name {
        "tick" => Haptic::preset(P::Tick),
        "tap" => Haptic::preset(P::Tap),
        "thud" => Haptic::preset(P::Thud),
        "double" => Haptic::preset(P::Double),
        "buzz" => Haptic::preset(P::Buzz),
        "success" => Haptic::preset(P::Success),
        "warning" => Haptic::preset(P::Warning),
        "error" => Haptic::preset(P::Error),
        "none" => Haptic::NONE,
        _ => return None,
    })
}

/// The sounds of one scope, by event.
pub type Sounds = BTreeMap<String, Sound>;

/// The haptic preset names of one scope, by event.
pub type Haptics = BTreeMap<String, String>;

mod cooked;
mod layer;
use layer::merge;
pub use layer::{FallbackFont, Layer};

/// The layers merged: what the cook compiles and the runtime loads.
#[derive(Clone, Debug)]
pub struct Pack {
    pub tone: Tone,
    theme: Map<String, Value>,
    /// The high-contrast entries over the theme, merged.
    contrast: Map<String, Value>,
    variants: BTreeMap<String, String>,
    pub fonts: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// The layers' icon sets, the last layer's first: an icon is drawn
    /// from the first that names it.
    pub icon_sets: Vec<String>,
    /// The layers' raster icon sheets, the last layer's first: layered over
    /// `icon_sets` so named raster cells draw ahead of the fallback vector/SDF set.
    pub icon_sheets: Vec<IconSheet>,
    images: BTreeMap<String, NineSlice>,
    pub materials: BTreeMap<String, String>,
    pub effects: BTreeMap<String, String>,
    pub sounds: BTreeMap<String, Sounds>,
    pub haptics: BTreeMap<String, Haptics>,
    pub density: Option<crate::layout::LayoutDensity>,
    pub layout: Option<crate::layout::Layout>,
    pub keyframes: BTreeMap<String, Vec<crate::motion::KeyframeStop>>,
}

impl Pack {
    /// `layers` merged in order, the default pack first: a later layer
    /// replaces an earlier one's entry of the same name (a theme entry, a
    /// variant, an icon, an event's sound), and its fonts add faces. When
    /// a layer sets seeds, the design palette is derived again from every
    /// layer's seeds and stands in for the default's colours; colours a
    /// layer writes out lie over the derived ones.
    pub fn new(layers: &[Layer]) -> Pack {
        let mut pack = Pack {
            tone: layers.iter().rev().find_map(|l| l.tone).unwrap_or_default(),
            theme: Map::new(),
            contrast: Default::default(),
            variants: BTreeMap::new(),
            fonts: Vec::new(),
            icons: BTreeMap::new(),
            icon_sets: Vec::new(),
            icon_sheets: Vec::new(),
            images: Default::default(),
            materials: Default::default(),
            effects: Default::default(),
            sounds: BTreeMap::new(),
            haptics: BTreeMap::new(),
            density: None,
            layout: None,
            keyframes: BTreeMap::new(),
        };
        let dark = pack.tone == Tone::Dark;
        let variant = layers
            .iter()
            .rev()
            .find_map(|l| l.color_variant.as_deref())
            .map(crate::theme::ColorVariant::parse)
            .unwrap_or_default();
        let neutral_chroma = layers.iter().rev().find_map(|l| l.neutral_chroma);
        let all_seeds: Vec<(String, String)> = layers
            .iter()
            .flat_map(|l| l.seeds.iter().cloned())
            .collect();
        let derived_base = (!all_seeds.is_empty())
            .then(|| crate::theme::palette_from_seeds(&all_seeds, variant, neutral_chroma, dark));
        let mut seen_seeds: Vec<(String, String)> = Vec::new();
        for (n, layer) in layers.iter().enumerate() {
            seen_seeds.extend(layer.seeds.iter().cloned());
            pack.density = layer.density.or(pack.density);
            if let Some(layout) = &layer.layout {
                pack.layout = Some(match &pack.layout {
                    Some(have) => have.overlay(layout),
                    None => layout.clone(),
                });
            }
            for (section, v) in &layer.theme {
                let v = match (n, section.as_str(), &derived_base) {
                    (0, "colors", Some((d, _))) => Value::Object(d.clone()),
                    _ => v.clone(),
                };
                match (pack.theme.get_mut(section), v) {
                    (Some(Value::Object(have)), Value::Object(over)) => have.extend(over),
                    (_, v) => {
                        pack.theme.insert(section.clone(), v);
                    }
                }
            }
            if n == 0
                && let Some((_, more)) = &derived_base
                && !more.is_empty()
            {
                let mut c = Map::new();
                c.insert("colors".into(), Value::Object(more.clone()));
                merge(&mut pack.contrast, &c);
            }
            // A pure seed-override layer (e.g. `og.ui.configure({ seeds })` or `project.ts`
            // `ui.seeds`) re-derives the active palette over any earlier theme layer's
            // cook-time palette while preserving its tone, variant, neutral chroma, and
            // non-palette colour tokens (such as icon colours).
            if n > 0 && !layer.seeds.is_empty() && !layer.theme.contains_key("colors") {
                let (derived, more) =
                    crate::theme::palette_from_seeds(&seen_seeds, variant, neutral_chroma, dark);
                match pack.theme.get_mut("colors") {
                    Some(Value::Object(have)) => have.extend(derived),
                    _ => {
                        pack.theme.insert("colors".into(), Value::Object(derived));
                    }
                }
                if !more.is_empty() {
                    let mut c = Map::new();
                    c.insert("colors".into(), Value::Object(more));
                    merge(&mut pack.contrast, &c);
                }
            }
            merge(&mut pack.contrast, &layer.contrast);
            pack.variants.extend(layer.variants.clone());
            pack.fonts.extend(layer.fonts.iter().cloned());
            pack.icons.extend(layer.icons.clone());
            pack.icon_sets.splice(0..0, layer.icon_set.iter().cloned());
            pack.icon_sheets
                .splice(0..0, layer.icon_sheet.iter().cloned());
            pack.images.extend(layer.images.clone());
            pack.materials.extend(layer.materials.clone());
            pack.effects.extend(layer.effects.clone());
            for (scope, sounds) in &layer.sounds {
                pack.sounds
                    .entry(scope.clone())
                    .or_default()
                    .extend(sounds.clone());
            }
            for (scope, haptics) in &layer.haptics {
                pack.haptics
                    .entry(scope.clone())
                    .or_default()
                    .extend(haptics.clone());
            }
            pack.keyframes.extend(layer.keyframes.clone());
        }
        pack
    }

    /// The theme as `Theme::from_json` reads it: the default Tailwind theme
    /// extended by every layer.
    pub fn theme_json(&self) -> String {
        Value::Object(self.theme.clone()).to_string()
    }

    /// The theme in high contrast (`prefers-contrast: more`), as
    /// [`Pack::theme_json`] gives it: every layer's `contrast` entries over
    /// the theme (the default pack's from the design's
    /// `:root[data-contrast=more]` tokens).
    pub fn theme_json_high_contrast(&self) -> String {
        let mut theme = self.theme.clone();
        merge(&mut theme, &self.contrast);
        Value::Object(theme).to_string()
    }

    /// Typed compiled theme without JSON serialization. When `high_contrast` is
    /// true, merges `self.contrast` over `self.theme`.
    pub fn compiled_theme(&self, high_contrast: bool) -> CompiledTheme {
        let mut out = CompiledTheme::from_map(&self.theme);
        if high_contrast && !self.contrast.is_empty() {
            out.merge(&CompiledTheme::from_map(&self.contrast));
        }
        out
    }

    /// Constructs a [`Pack`] directly from a pre-compiled binary [`PackBlob`]
    /// with zero JSON parsing.
    pub fn from_blob(blob: &PackBlob) -> Pack {
        Pack::new(&[blob.to_layer()])
    }

    /// The theme, as a JSON object.
    pub fn theme(&self) -> &Map<String, Value> {
        &self.theme
    }

    /// The nine-slice art, by the name `nine-<name>` gives.
    pub fn images(&self) -> &BTreeMap<String, NineSlice> {
        &self.images
    }

    /// The class strings each `Component.slot[.variant]` appends.
    pub fn variants(&self) -> &BTreeMap<String, String> {
        &self.variants
    }

    /// Deterministic `(name -> index, stops table)` for pack-authored custom `@keyframes`.
    pub fn keyframe_tables(
        &self,
    ) -> (BTreeMap<String, u32>, Vec<Vec<crate::motion::KeyframeStop>>) {
        let mut indices = BTreeMap::new();
        let mut table = Vec::with_capacity(self.keyframes.len());
        for (name, stops) in &self.keyframes {
            indices.insert(name.clone(), table.len() as u32);
            table.push(stops.clone());
        }
        (indices, table)
    }
}

/// `nine-none`: no nine-slice art, so a state can drop the art an earlier
/// `nine-<name>` gave (`data-kind-owned:nine-none`) and its fill shows. No
/// pack image takes this name.
pub const NINE_NONE: &str = "none";

/// The names of the nine-slice art `classes` gives (`nine-<name>`, under
/// any variant: `hover:nine-plate-lit`), [`NINE_NONE`] left out, and the
/// classes without any `nine-` class.
pub fn split_nine(classes: &str) -> (Vec<&str>, String) {
    let mut names = Vec::new();
    let mut rest = Vec::new();
    for class in classes.split_whitespace() {
        let utility = class.rsplit(':').next().unwrap_or(class);
        match utility.strip_prefix("nine-") {
            Some(NINE_NONE) => {}
            Some(name) => names.push(name),
            None => rest.push(class),
        }
    }
    (names, rest.join(" "))
}

/// The variants of `layer`, laid over `base` (the packs under it), that
/// paint the ground under the text, a fill or art with a centre drawn in
/// its own colours (`fill` and no `tint`), but set no ink for it in their
/// base, hover, pressed or disabled state: one message per variant. A component's ink was chosen for the component's own ground, so
/// a variant that replaces the ground names the ink too.
pub fn grounds_without_ink(base: &[Layer], layer: &Layer) -> Vec<String> {
    use crate::classes::{Classes, Env, state};
    let mut layers = base.to_vec();
    layers.push(layer.clone());
    let pack = Pack::new(&layers);
    let mut out = Vec::new();
    if let Ok((mut classes, _)) = Classes::new(Some(&pack.theme_json())) {
        for (key, class) in &layer.variants {
            let (images, class) = split_nine(class);
            let art = images
                .iter()
                .any(|n| pack.images().get(*n).is_some_and(|i| i.fill && !i.tint));
            for states in [0, state::HOVERED, state::PRESSED, state::DISABLED] {
                let env = Env {
                    window: [1280.0, 720.0],
                    rtl: false,
                    touch: false,
                    reduce_motion: false,
                    states,
                };
                let r = classes.record(&class, &env);
                let fill = r.skin.fill[3] > 0.0 || r.skin.gradient.is_some();
                if (art || fill) && !r.inked {
                    // The ink to write: a fill role's own `-fg` pair, else
                    // the theme's text ink.
                    let theme = pack.theme();
                    let has = |c: &str| theme.get("colors").and_then(|m| m.get(c)).is_some();
                    let ink = match (art, images.first()) {
                        (true, Some(image)) => {
                            format!("`text-{image}-fg`, with `colors.{image}-fg` the art's ink")
                        }
                        _ => {
                            let role = class.split_ascii_whitespace().find_map(|c| {
                                let c = c.rsplit(':').next()?.strip_prefix("bg-")?;
                                Some(c.split('/').next()?.to_owned())
                            });
                            match role.map(|r| format!("{r}-fg")).filter(|r| has(r)) {
                                Some(pair) => format!("`text-{pair}`"),
                                None => "`text-fg`".to_owned(),
                            }
                        }
                    };
                    out.push(format!(
                        "variants.{key}: paints {} but sets no ink for that ground: use {ink}",
                        if art {
                            "art in its own colours"
                        } else {
                            "a fill"
                        }
                    ));
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_layers_roundtrip_and_merge() {
        let layer = |s| -> Result<Layer, String> {
            Layer::from_input(
                serde_json::from_str::<input::PackInput>(s).map_err(|e| e.to_string())?,
                Clone::clone,
            )
        };
        let a = layer(
            r#"{ "haptics": { "press": "tick", "Button.plate.danger": { "confirm": "thud", "hover": "none" } } }"#,
        )
        .unwrap();
        let bytes = a.to_bytes().unwrap();
        let again = Layer::from_bytes(&bytes).unwrap();
        assert_eq!(again.haptics, a.haptics);
        assert!(Layer::from_bytes(&bytes[..bytes.len() - 1]).is_err());
        assert!(Layer::from_bytes(&[bytes, vec![0]].concat()).is_err());
        let b = layer(r#"{ "haptics": { "press": "tap" } }"#).unwrap();
        let p = Pack::new(&[Layer::default_pack(), a, b]);
        assert_eq!(p.haptics[""]["press"], "tap");
        assert_eq!(p.haptics["Button.plate.danger"]["confirm"], "thud");
        assert_eq!(p.haptics["Button.plate.danger"]["hover"], "none");
        assert!(layer(r#"{ "haptics": { "press": "bogus" } }"#).is_err());
        assert!(layer(r#"{ "haptics": { "not_a_slot": { "press": "tap" } } }"#).is_err());
    }

    #[test]
    fn runtime_seed_layer_re_derives_over_compiled_theme_palette() {
        let recipe = serde_json::json!({
            "color": { "source": "#e0185f", "neutral": "#5b3fb0", "variant": "vibrant", "tone": "light", "neutralChroma": 0.068 }
        });
        let compiled = crate::theme::compile(recipe.as_object().unwrap(), &mut |_| {
            Err("unexpected dimension read".into())
        })
        .unwrap()
        .layer()
        .unwrap();
        let base_pack = Pack::new(&[Layer::default_pack(), compiled.clone()]);
        let pink_accent = base_pack.theme()["colors"]["accent"]
            .as_str()
            .unwrap()
            .to_owned();

        let seed_layer = Layer::from_input(
            serde_json::from_str::<input::PackInput>(r##"{ "seeds": { "primary": "#2f9c8a" } }"##)
                .unwrap(),
            Clone::clone,
        )
        .unwrap();
        let reseeded = Pack::new(&[Layer::default_pack(), compiled, seed_layer]);
        let teal_accent = reseeded.theme()["colors"]["accent"]
            .as_str()
            .unwrap()
            .to_owned();

        assert_eq!(reseeded.tone, Tone::Light);
        assert_ne!(
            pink_accent, teal_accent,
            "runtime seeds must override the compiled theme's cook-time primary accent"
        );
        // Teal hue (~170-200 deg) instead of pink (~340-15 deg).
        let teal_lch = crate::theme::lch(&teal_accent).unwrap();
        assert!(
            (140.0..=220.0).contains(&teal_lch.h),
            "expected teal accent hue, got {teal_accent} (h={})",
            teal_lch.h
        );
    }
}
