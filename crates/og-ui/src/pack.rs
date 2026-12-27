//! A native style pack. A
//! pack is a Tailwind theme, the class strings its components' slots
//! append, and the fonts, icons and sounds it ships. Packs lay over one
//! another as layers: the engine's default pack (generated from the design
//! tokens, [`design`]), then the pack a look names, then the game's own.
//! A pack has one look: its theme is plain Tailwind theme JSON
//! ([`Pack::theme_json`]).

pub mod blob;
pub mod design;
pub use blob::{
    CompiledTheme, DEFAULT_PACK_BLOB, DensityScale, PACK_BLOB_MAGIC, PACK_BLOB_VERSION, PackBlob,
    rgba_to_hex,
};

/// The default UI faces, bundled for games with UI documents and drawn
/// first wherever no game font names a role: variable Instrument Sans for
/// crisp multi-weight UI sans, Barlow Condensed / Semi Condensed for game
/// display punch, variable Newsreader & Spectral for editorial serif,
/// variable Cinzel for ceremonial titles, variable Fredoka for rounded UI,
/// and PT Mono for telemetry.
pub const DEFAULT_FONT_ASSETS: &[&str] = &[
    "@styles/shared/InstrumentSans[wdth,wght].ttf",
    "@styles/shared/BarlowCondensed-SemiBold.ttf",
    "@styles/shared/BarlowSemiCondensed-SemiBold.ttf",
    "@styles/shared/Newsreader[opsz,wght].ttf",
    "@styles/shared/Spectral-SemiBold.ttf",
    "@styles/shared/Cinzel[wght].ttf",
    "@styles/shared/Fredoka[wdth,wght].ttf",
    "@styles/shared/PTMono-Regular.ttf",
];

/// The default face a text role (`font-<role>`) is drawn in: the first
/// family of its list, by the file named after it.
pub fn role_face(role: &str) -> Option<&'static str> {
    let list = Layer::default_pack().font_family(role)?;
    let family = list.split(',').next()?.trim().trim_matches('"');
    let file = family.replace(' ', "");
    DEFAULT_FONT_ASSETS.iter().copied().find(|asset| {
        let name = asset.rsplit('/').next().unwrap_or(asset);
        name.split(['-', '[']).next() == Some(&*file)
    })
}

use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The interaction events the engine gives default UI sounds for.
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

mod layer;
pub use layer::Layer;
use layer::merge;

/// The engine's built-in UI resource & design-token pack.
#[derive(Clone, Debug)]
pub struct Pack {
    compiled_theme: CompiledTheme,
    compiled_contrast: CompiledTheme,
    /// Lazily materialized JSON view of `compiled_theme` (populated eagerly by `Pack::new`).
    theme: OnceLock<Map<String, Value>>,
    /// Lazily materialized JSON view of `compiled_contrast` (populated eagerly by `Pack::new`).
    contrast: OnceLock<Map<String, Value>>,
    pub fonts: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// Icon sets, the last layer's first: an icon is drawn from the first that names it.
    pub icon_sets: Vec<String>,
    /// Raster icon sheets layered over `icon_sets`.
    pub icon_sheets: Vec<IconSheet>,
    images: BTreeMap<String, NineSlice>,
    pub materials: BTreeMap<String, String>,
    pub effects: BTreeMap<String, String>,
    pub sounds: BTreeMap<String, Sounds>,
    pub haptics: BTreeMap<String, Haptics>,
    pub keyframes: BTreeMap<String, Vec<crate::motion::KeyframeStop>>,
}

/// The shades of the accent that a layer's own `accent` moves: one it does
/// not name is made from it, so a skin that sets the accent alone has no
/// control left in the shades of the accent under it. They keep the default
/// theme's relations: the hover lighter, the press deeper, the ink on it dark
/// or light, and it as an ink light or dark enough to read on `layer-1`.
fn follow_accent(theme: &mut Map<String, Value>, layer: &Map<String, Value>) {
    use nsh_tailwind::color::{Hsla, black, white};
    let given = |name: &str| layer.get("colors").and_then(|c| c.get(name));
    let read = |v: &Value| v.as_str()?.parse::<Hsla>().ok();
    let Some(accent) = given("accent").and_then(read) else {
        return;
    };
    let Some(colors) = theme.get_mut("colors").and_then(Value::as_object_mut) else {
        return;
    };
    let ground = colors.get("layer-1").and_then(read).unwrap_or_else(black);
    let light = accent.mix_oklab(white(), 0.6);
    let deep = accent.mix_oklab(black(), 0.84);
    // From `most` of the accent, less of it until it reads on `under`, as it
    // is written: white or black alone always reads 4.58 or better.
    let read_on = |under: Hsla, most: f32, ratio: f32| {
        let towards = under.readable_text();
        (0..=20)
            .map(|k| accent.mix_oklab(towards, most * (1.0 - k as f32 * 0.05)))
            .find(|c| {
                c.to_hex()
                    .parse::<Hsla>()
                    .is_ok_and(|c| c.contrast_ratio(under) >= ratio)
            })
            .unwrap_or(towards)
    };
    let on = read_on(accent, 0.14, 4.5);
    let ink = read_on(ground, 1.0, 7.0);
    for (name, color) in [
        ("accent-hi", light),
        ("accent-hover", light),
        ("accent-lo", deep),
        ("accent-active", deep),
        ("accent-soft", accent.opacity(0.12)),
        ("accent-surface", accent.opacity(0.17)),
        ("accent-border", accent.opacity(0.45)),
        ("accent-fg", on),
        ("accent-ink", ink),
        ("accent-edge-hi", accent.mix_oklab(white(), 0.3)),
        ("accent-edge-lo", accent.mix_oklab(black(), 0.55)),
        ("hud-accent", accent),
        ("hud-accent-hi", light),
        ("hud-accent-lo", deep),
        ("hud-accent-surface", accent.opacity(0.18)),
        ("hud-accent-border", accent.opacity(0.45)),
        ("hud-accent-fg", on),
        ("hud-accent-ink", ink),
    ] {
        if given(name).is_none() {
            colors.insert(name.into(), Value::String(color.to_hex()));
        }
    }
}

impl Pack {
    /// Returns the engine's built-in default pack (shared design tokens, icons,
    /// glyphs, shapes, particle FX, and subtle UI SFX).
    pub fn default_pack() -> Pack {
        Pack::from_blob(PackBlob::default_cached())
    }

    /// Merges `layers` in order.
    pub fn new(layers: &[Layer]) -> Pack {
        let mut theme_map = Map::new();
        let mut contrast_map = Map::new();
        let mut fonts = Vec::new();
        let mut icons = BTreeMap::new();
        let mut icon_sets = Vec::new();
        let mut icon_sheets = Vec::new();
        let mut images = BTreeMap::new();
        let mut materials = BTreeMap::new();
        let mut effects = BTreeMap::new();
        let mut sounds: BTreeMap<String, Sounds> = BTreeMap::new();
        let mut haptics: BTreeMap<String, Haptics> = BTreeMap::new();
        let mut keyframes = BTreeMap::new();
        for layer in layers {
            merge(&mut theme_map, &layer.theme);
            follow_accent(&mut theme_map, &layer.theme);
            merge(&mut contrast_map, &layer.contrast);
            fonts.extend(layer.fonts.iter().cloned());
            icons.extend(layer.icons.clone());
            icon_sets.splice(0..0, layer.icon_set.iter().cloned());
            icon_sheets.splice(0..0, layer.icon_sheet.iter().cloned());
            images.extend(layer.images.clone());
            materials.extend(layer.materials.clone());
            effects.extend(layer.effects.clone());
            for (scope, s) in &layer.sounds {
                sounds.entry(scope.clone()).or_default().extend(s.clone());
            }
            for (scope, h) in &layer.haptics {
                haptics.entry(scope.clone()).or_default().extend(h.clone());
            }
            keyframes.extend(layer.keyframes.clone());
        }
        let compiled_theme = CompiledTheme::from_map(&theme_map);
        let compiled_contrast = CompiledTheme::from_map(&contrast_map);
        let theme = OnceLock::new();
        let _ = theme.set(theme_map);
        let contrast = OnceLock::new();
        let _ = contrast.set(contrast_map);
        Pack {
            compiled_theme,
            compiled_contrast,
            theme,
            contrast,
            fonts,
            icons,
            icon_sets,
            icon_sheets,
            images,
            materials,
            effects,
            sounds,
            haptics,
            keyframes,
        }
    }

    /// What a skin cannot give this pack's theme: `over` holds values by
    /// scale then name (`{"colors": {"accent": "#3ce6d8"}}`), and each must
    /// be a name the theme has, with a value the theme reads. Empty when the
    /// skin applies whole.
    pub fn skin_errors(&self, over: &Map<String, Value>) -> Vec<String> {
        let mut errors = Vec::new();
        for (scale, values) in over {
            let known = self.theme().get(scale).and_then(Value::as_object);
            for name in values.as_object().into_iter().flat_map(Map::keys) {
                if !known.is_some_and(|k| k.contains_key(name)) {
                    errors.push(format!("{scale}.{name}: the theme has no such name"));
                }
            }
        }
        let json = Value::Object(over.clone()).to_string();
        match nsh_tailwind::tailwind::Theme::from_json_lenient(&json) {
            Ok((_, ignored)) => errors.extend(ignored),
            Err(e) => errors.push(e.0),
        }
        errors
    }

    /// The theme as `Theme::from_json` reads it: the default Tailwind theme.
    pub fn theme_json(&self) -> String {
        Value::Object(self.theme().clone()).to_string()
    }

    /// The theme in high contrast (`prefers-contrast: more`).
    pub fn theme_json_high_contrast(&self) -> String {
        let mut theme = self.theme().clone();
        let contrast = self
            .contrast
            .get_or_init(|| self.compiled_contrast.to_map());
        merge(&mut theme, contrast);
        Value::Object(theme).to_string()
    }

    /// Typed compiled theme without JSON serialization. When `high_contrast` is
    /// true, merges `self.compiled_contrast` over `self.compiled_theme`.
    pub fn compiled_theme(&self, high_contrast: bool) -> CompiledTheme {
        let mut out = self.compiled_theme.clone();
        if high_contrast {
            out.merge(&self.compiled_contrast);
        }
        out
    }

    /// Borrowed compiled base theme without cloning or JSON round-tripping.
    pub fn compiled_theme_ref(&self) -> &CompiledTheme {
        &self.compiled_theme
    }

    /// Constructs a [`Pack`] directly from a pre-compiled binary [`PackBlob`]
    /// with zero JSON map serialization or parsing.
    pub fn from_blob(blob: &PackBlob) -> Pack {
        Pack {
            compiled_theme: blob.theme.clone(),
            compiled_contrast: blob.contrast.clone(),
            theme: OnceLock::new(),
            contrast: OnceLock::new(),
            fonts: blob.fonts.clone(),
            icons: blob.icons.clone(),
            icon_sets: blob.icon_set.iter().cloned().collect(),
            icon_sheets: blob.icon_sheet.iter().cloned().collect(),
            images: blob.images.clone(),
            materials: blob.materials.clone(),
            effects: blob.effects.clone(),
            sounds: blob.sounds.clone(),
            haptics: blob.haptics.clone(),
            keyframes: blob.keyframes.clone(),
        }
    }

    /// The theme, as a JSON object (materialized lazily when constructed from a `PackBlob`).
    pub fn theme(&self) -> &Map<String, Value> {
        self.theme.get_or_init(|| self.compiled_theme.to_map())
    }

    /// The built-in nine-slice/shape art, by the name `nine-<name>` gives.
    pub fn images(&self) -> &BTreeMap<String, NineSlice> {
        &self.images
    }

    /// Deterministic `(name -> index, stops table)` for custom `@keyframes`.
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
/// `nine-<name>` gave (`data-kind-owned:nine-none`) and its fill shows.
pub const NINE_NONE: &str = "none";
