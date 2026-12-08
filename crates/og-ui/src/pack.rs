//! A native style pack (docs/ui.md §3.2). A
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
    parse_hex_rgba, rgba_to_hex,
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

use serde_json::{Map, Value};
use std::collections::BTreeMap;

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
    theme: Map<String, Value>,
    /// The high-contrast entries over the theme, merged.
    contrast: Map<String, Value>,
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

impl Pack {
    /// Returns the engine's built-in default pack (shared design tokens, icons,
    /// glyphs, shapes, particle FX, and subtle UI SFX).
    pub fn default_pack() -> Pack {
        Pack::from_blob(PackBlob::default_cached())
    }

    /// Merges `layers` in order.
    pub fn new(layers: &[Layer]) -> Pack {
        let mut pack = Pack {
            theme: Map::new(),
            contrast: Default::default(),
            fonts: Vec::new(),
            icons: BTreeMap::new(),
            icon_sets: Vec::new(),
            icon_sheets: Vec::new(),
            images: Default::default(),
            materials: Default::default(),
            effects: Default::default(),
            sounds: BTreeMap::new(),
            haptics: BTreeMap::new(),
            keyframes: BTreeMap::new(),
        };
        for layer in layers {
            merge(&mut pack.theme, &layer.theme);
            merge(&mut pack.contrast, &layer.contrast);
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

    /// The theme as `Theme::from_json` reads it: the default Tailwind theme.
    pub fn theme_json(&self) -> String {
        Value::Object(self.theme.clone()).to_string()
    }

    /// The theme in high contrast (`prefers-contrast: more`).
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
