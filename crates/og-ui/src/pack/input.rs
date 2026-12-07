//! Structured pack inputs. Tooling supplies canonical content references;
//! generated design data uses strings. Both enter the same native layer.
#[cfg(feature = "source")]
use og_core::reflect::source::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One style layer. Class resolution, CSS parsing,
/// slot names and referenced content are checked by the pack domain validator.
#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(bound(deserialize = "R: Deserialize<'de>"))]
pub struct PackInput<R = String> {
    /// Ignored author annotation, deliberately arbitrary JSON data.
    pub about: Option<serde_json::Value>,
    /// Whether the layer's one palette is a dark or a light one: how seeds
    /// derive it. Unset takes the layers under it (the default pack's is dark).
    pub tone: Option<Tone>,
    pub seeds: Option<Seeds>,
    /// Palette variant (`tonal`, `vibrant`, `fidelity`, `muted`) carried by a compiled recipe.
    pub color_variant: Option<String>,
    /// Neutral surface chroma cap carried by a compiled recipe.
    pub neutral_chroma: Option<f32>,
    pub theme: Option<Theme>,
    pub contrast: Option<Theme>,
    /// Component.slot[.variant] -> class string; empty declares the slot.
    #[serde(default)]
    pub variants: BTreeMap<String, String>,
    /// Ordered font faces; family, weight and style belong to each face.
    #[serde(default)]
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["font"])))]
    pub fonts: Vec<R>,
    #[serde(default)]
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["texture"])))]
    pub icons: BTreeMap<String, R>,
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["icons"])))]
    pub icon_set: Option<R>,
    /// Optional raster icon atlas layered over `icon_set`; icons named in the sheet draw
    /// from its grid while unlisted names fall through to `icon_set`.
    pub icon_sheet: Option<IconSheet<R>>,
    /// Named nine-slice art; names are kebab-case.
    #[serde(default)]
    pub images: BTreeMap<String, NineSlice<R>>,
    /// Named subtree shaders; parameters belong to each checked material.
    #[serde(default)]
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["ui-material"])))]
    pub materials: BTreeMap<String, R>,
    /// Named UI particle resources; seed, delay and restart belong to the node.
    #[serde(default)]
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["particles", "vfx"])))]
    pub effects: BTreeMap<String, R>,
    /// An event maps to a sound; a Component.slot[.variant] maps to events.
    #[serde(default)]
    pub sounds: BTreeMap<String, SoundBinding<R>>,
    #[serde(default)]
    pub haptics: BTreeMap<String, HapticBinding>,
    /// Target control and spacing density (`auto`, `compact`, `comfortable`, `touch`, `pad`).
    pub density: Option<crate::layout::LayoutDensity>,
    /// Optional inline spatial layout patch (screen rules, HUD slots, and layout variant classes).
    pub layout: Option<crate::layout::LayoutPatchInput>,
    /// Pack-authored multi-stop keyframe animations (`animate-<name>`).
    #[serde(default)]
    pub keyframes: BTreeMap<String, Vec<crate::motion::KeyframeStop>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Light,
    Dark,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(deny_unknown_fields)]
pub struct Seeds {
    pub primary: Option<String>,
    pub accent: Option<String>,
    pub neutral: Option<String>,
    pub danger: Option<String>,
    pub warn: Option<String>,
    pub success: Option<String>,
    pub info: Option<String>,
    pub team: Option<String>,
    pub hud: Option<String>,
}

type Scale<T> = Option<BTreeMap<String, T>>;

/// NSH Tailwind theme sections, as consumed by Theme::from_json. Numerical
/// scales are numbers, not arbitrary CSS/JSON values.
#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Theme {
    pub colors: Scale<Palette>,
    /// Named spacing in points (`gap-md`, `p-lg`, `pb-safe-xl`).
    pub space: Scale<DensityLength>,
    /// Named dimensions in points (`size-portrait`, `min-h-control`).
    pub size: Scale<DensityLength>,
    /// Base spacing unit in points.
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "pt")))]
    pub spacing: Option<f32>,
    /// Root em in points.
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "pt")))]
    pub rem: Option<f32>,
    pub breakpoints: Scale<f32>,
    pub container: Scale<f32>,
    pub font_size: Scale<FontSize>,
    pub font_weight: Scale<f32>,
    pub font_family: Scale<String>,
    pub tracking: Scale<f32>,
    pub leading: Scale<f32>,
    pub radius: Scale<f32>,
    /// CSS box-shadow values.
    pub shadow: Scale<String>,
    pub inset_shadow: Scale<String>,
    pub drop_shadow: Scale<String>,
    /// CSS text-shadow values.
    pub text_shadow: Scale<String>,
    pub blur: Scale<f32>,
    pub perspective: Scale<f32>,
    pub aspect: Scale<f32>,
    /// Cubic Bezier control points [x1, y1, x2, y2].
    pub ease: Scale<[f32; 4]>,
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "ms")))]
    pub duration: Scale<f32>,
    pub opacity: Scale<f32>,
    pub stroke: Scale<f32>,
    pub scale: Scale<f32>,
}

/// A fixed length or one length per layout density. Auto density follows the
/// pointer and available viewport; an explicit layout density wins.
#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum DensityLength {
    Fixed(f32),
    Density(DensityLengths),
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(deny_unknown_fields)]
pub struct DensityLengths {
    pub compact: f32,
    pub comfortable: f32,
    pub touch: f32,
    pub pad: f32,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum Palette {
    /// CSS colour string.
    Color(String),
    /// Named shades; DEFAULT is the palette's unqualified colour.
    Shades(BTreeMap<String, String>),
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum FontSize {
    Points(f32),
    /// Font size in points, unitless line height.
    WithLeading([f32; 2]),
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(transparent)]
pub struct Nonnegative(#[cfg_attr(feature = "source", schemars(range(min = 0)))] pub f32);

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum Insets {
    All(Nonnegative),
    /// Top, right, bottom, left.
    Sides([Nonnegative; 4]),
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(deny_unknown_fields)]
pub struct IconSheet<R = String> {
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["texture"])))]
    pub src: R,
    pub columns: u32,
    pub rows: u32,
    pub names: Vec<String>,
    #[serde(default)]
    pub pictures: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub enum FrameMode {
    Nine,
    ThreeCenter,
    Stretch,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "lowercase")]
pub enum FrameLayer {
    Under,
    Over,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NineSlice<R = String> {
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["texture"])))]
    pub src: R,
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "px")))]
    pub slice: Insets,
    /// Unset draws at the slice's own widths, in points.
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "pt")))]
    pub width: Option<Insets>,
    /// Unset paints the centre.
    pub fill: Option<bool>,
    pub repeat: Option<Repeat>,
    pub tint: Option<bool>,
    /// The image's size in pixels, `[width, height]`, that `slice` is
    /// measured in: an image put in its place (a generated one of the same
    /// name) is drawn at this size, so the slice stays (`og check`
    /// checks it).
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "px")))]
    pub size: Option<[u32; 2]>,
    /// The art-brief kind a replacement is drawn to (`styleFrame`,
    /// `styleButton`, `ornament`), as the shell's key art and logo name
    /// theirs.
    pub brief: Option<PartBrief>,
    /// Mapping mode (`nine`, `threeCenter`, `stretch`); defaults to `nine`.
    pub mode: Option<FrameMode>,
    /// Paint order relative to children (`under`, `over`); hollow 9-slice frames default to `over`.
    pub layer: Option<FrameLayer>,
    /// Minimum safe content inset enforced on Taffy padding (top, right, bottom, left, in points).
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "pt")))]
    pub content_inset: Option<Insets>,
    /// Visual background/clip inset inside carved outer corners (top, right, bottom, left, in points).
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "pt")))]
    pub fill_inset: Option<Insets>,
    /// Center medallion width in texture pixels for `threeCenter` mode.
    #[cfg_attr(feature = "source", schemars(extend("x-og-unit" = "px")))]
    pub center_width: Option<Nonnegative>,
}

/// The art-brief kinds a pack's drawn part is (packages/knowledge's
/// `UI_KINDS`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub enum PartBrief {
    StyleFrame,
    StyleButton,
    Ornament,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    Stretch,
    Tile,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum Range {
    Fixed(f32),
    Between([f32; 2]),
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize = "R: Deserialize<'de>"))]
pub struct Sound<R = String> {
    /// Empty clips silence an underlying layer only when volume is zero.
    #[serde(default)]
    #[cfg_attr(feature = "source", schemars(extend("x-og-ref-kinds" = ["sound"])))]
    pub clips: Vec<R>,
    /// Gain or [low, high]; unset is 1.
    pub volume: Option<Range>,
    /// Playback rate or [low, high]; unset is 1.
    pub pitch: Option<Range>,
}

/// The same interaction event vocabulary for global and slot-local values.
#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(deny_unknown_fields)]
pub struct Events<T> {
    pub press: Option<T>,
    pub hover: Option<T>,
    pub focus: Option<T>,
    pub select: Option<T>,
    pub confirm: Option<T>,
    pub cancel: Option<T>,
    pub back: Option<T>,
    pub open: Option<T>,
    pub close: Option<T>,
    pub error: Option<T>,
    pub reward: Option<T>,
    pub toggle: Option<T>,
    pub tab: Option<T>,
    pub levelup: Option<T>,
    pub purchase: Option<T>,
    pub countdown: Option<T>,
    pub tick: Option<T>,
    pub step: Option<T>,
    pub swipe: Option<T>,
    pub notify: Option<T>,
    pub unlock: Option<T>,
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum SoundBinding<R = String> {
    Global(Sound<R>),
    Scoped(Box<Events<Sound<R>>>),
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(untagged)]
pub enum HapticBinding {
    Global(Haptic),
    Scoped(Events<Haptic>),
}

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "lowercase")]
pub enum Haptic {
    Tick,
    Tap,
    Thud,
    Double,
    Buzz,
    Success,
    Warning,
    Error,
    None,
}

impl super::Layer {
    /// Build a native layer from checked fields. References are resolved by
    /// the caller, never guessed relative to a directory or a sibling file.
    pub fn from_input<R>(input: PackInput<R>, id: impl Fn(&R) -> String) -> Result<Self, String> {
        use super::Layer;
        let mut layer = Layer {
            tone: input.tone.map(|t| match t {
                Tone::Light => super::Tone::Light,
                Tone::Dark => super::Tone::Dark,
            }),
            color_variant: input.color_variant,
            neutral_chroma: input.neutral_chroma,
            fonts: input.fonts.iter().map(&id).collect(),
            icons: input
                .icons
                .iter()
                .map(|(k, r)| (k.clone(), id(r)))
                .collect(),
            icon_set: input.icon_set.as_ref().map(&id),
            icon_sheet: input
                .icon_sheet
                .as_ref()
                .map(|sheet| -> Result<super::IconSheet, String> {
                    if sheet.columns == 0 || sheet.rows == 0 {
                        return Err("iconSheet: columns and rows must be positive".into());
                    }
                    if sheet.names.is_empty() {
                        return Err("iconSheet: names must not be empty".into());
                    }
                    Ok(super::IconSheet {
                        src: id(&sheet.src),
                        columns: sheet.columns,
                        rows: sheet.rows,
                        names: sheet.names.clone(),
                        pictures: sheet.pictures,
                    })
                })
                .transpose()?,
            variants: input.variants,
            density: input.density,
            layout: input
                .layout
                .map(crate::layout::Layout::from_patch)
                .transpose()
                .map_err(|e| format!("layout.{e}"))?,
            ..Layer::default()
        };
        for (key, class) in &mut layer.variants {
            if !super::layer::variant_key(key) {
                return Err(format!("variants.{key}: expected Component.slot[.variant]"));
            }
            *class = class.trim().into();
        }
        if let Some(seeds) = input.seeds {
            for (name, value) in [
                ("primary", seeds.primary),
                ("accent", seeds.accent),
                ("neutral", seeds.neutral),
                ("danger", seeds.danger),
                ("warn", seeds.warn),
                ("success", seeds.success),
                ("info", seeds.info),
                ("team", seeds.team),
                ("hud", seeds.hud),
            ] {
                if let Some(value) = value {
                    layer.seeds.push((name.into(), value));
                }
            }
        }
        for (input, output) in [
            (input.theme, &mut layer.theme),
            (input.contrast, &mut layer.contrast),
        ] {
            if let Some(input) = input {
                // NSH consumes structured values. Omitted typed sections are
                // absent, not null overrides of an underlying theme.
                let mut value = serde_json::to_value(input).map_err(|e| e.to_string())?;
                value
                    .as_object_mut()
                    .expect("typed theme")
                    .retain(|_, v| !v.is_null());
                *output = value.as_object().expect("typed theme").clone();
            }
        }
        for (name, image) in input.images {
            if !super::layer::kebab(&name) {
                return Err(format!("images.{name}: expected a kebab-case name"));
            }
            {
                let insets = |v: &Insets| -> Result<[f32; 4], String> {
                    let values = match v {
                        Insets::All(n) => [n.0; 4],
                        Insets::Sides(a) => a.each_ref().map(|n| n.0),
                    };
                    if values.iter().any(|n| !n.is_finite() || *n < 0.0) {
                        return Err(format!("images.{name}: negative or nonfinite insets"));
                    }
                    Ok(values)
                };
                let mode = match image.mode {
                    None | Some(FrameMode::Nine) => super::FrameMode::Nine,
                    Some(FrameMode::ThreeCenter) => super::FrameMode::ThreeCenter,
                    Some(FrameMode::Stretch) => super::FrameMode::Stretch,
                };
                let fill = image.fill.is_none_or(|v| v);
                let frame_layer = match image.layer {
                    Some(FrameLayer::Under) => super::FrameLayer::Under,
                    Some(FrameLayer::Over) => super::FrameLayer::Over,
                    None => {
                        if !fill && mode == super::FrameMode::Nine {
                            super::FrameLayer::Over
                        } else {
                            super::FrameLayer::Under
                        }
                    }
                };
                let content_inset = image
                    .content_inset
                    .as_ref()
                    .map(insets)
                    .transpose()?
                    .unwrap_or([0.0; 4]);
                let fill_inset = image
                    .fill_inset
                    .as_ref()
                    .map(insets)
                    .transpose()?
                    .unwrap_or([0.0; 4]);
                let center_width = match image.center_width {
                    Some(Nonnegative(w)) if w.is_finite() && w >= 0.0 => Some(w),
                    Some(_) => {
                        return Err(format!("images.{name}: negative or nonfinite centerWidth"));
                    }
                    None => None,
                };
                layer.images.insert(
                    name.clone(),
                    super::NineSlice {
                        src: id(&image.src),
                        slice: insets(&image.slice)?,
                        width: image.width.as_ref().map(insets).transpose()?,
                        fill,
                        tile: matches!(image.repeat, Some(Repeat::Tile)),
                        tint: image.tint.is_some_and(|v| v),
                        size: image.size,
                        mode,
                        layer: frame_layer,
                        content_inset,
                        fill_inset,
                        center_width,
                    },
                );
            }
        }
        for (kind, input, output) in [
            ("materials", input.materials, &mut layer.materials),
            ("effects", input.effects, &mut layer.effects),
        ] {
            for (name, resource) in input {
                if !super::layer::kebab(&name) || name == "none" {
                    return Err(format!(
                        "{kind}.{name}: expected a kebab-case name other than none"
                    ));
                }
                output.insert(name.clone(), id(&resource));
            }
        }
        let sound = |s: Sound<R>| -> Result<super::Sound, String> {
            let range = |v| match v {
                None => [1.0; 2],
                Some(Range::Fixed(n)) => [n; 2],
                Some(Range::Between(r)) => r,
            };
            let volume = range(s.volume);
            if s.clips.is_empty() && volume != [0.0; 2] {
                return Err("clips: nonempty sound assets, or volume 0 for silence".into());
            }
            Ok(super::Sound {
                clips: s.clips.iter().map(&id).collect(),
                volume,
                pitch: range(s.pitch),
            })
        };
        for (key, value) in input.sounds {
            match value {
                SoundBinding::Global(value) if super::SOUND_EVENTS.contains(&key.as_str()) => {
                    layer
                        .sounds
                        .entry(String::new())
                        .or_default()
                        .insert(key, sound(value)?);
                }
                SoundBinding::Scoped(values) if super::layer::variant_key(&key) => {
                    let events = values
                        .into_events()
                        .into_iter()
                        .map(|(k, v)| Ok((k.into(), sound(v)?)))
                        .collect::<Result<_, String>>()?;
                    layer.sounds.insert(key, events);
                }
                _ => {
                    return Err(format!(
                        "sounds.{key}: expected an event or Component.slot[.variant]"
                    ));
                }
            }
        }
        let haptic = |v: Haptic| {
            serde_json::to_value(v)
                .expect("haptic name")
                .as_str()
                .expect("haptic name")
                .to_owned()
        };
        for (key, value) in input.haptics {
            match value {
                HapticBinding::Global(value) if super::SOUND_EVENTS.contains(&key.as_str()) => {
                    layer
                        .haptics
                        .entry(String::new())
                        .or_default()
                        .insert(key, haptic(value));
                }
                HapticBinding::Scoped(values) if super::layer::variant_key(&key) => {
                    layer.haptics.insert(
                        key,
                        values
                            .into_events()
                            .into_iter()
                            .map(|(k, v)| (k.into(), haptic(v)))
                            .collect(),
                    );
                }
                _ => {
                    return Err(format!(
                        "haptics.{key}: expected an event or Component.slot[.variant]"
                    ));
                }
            }
        }
        for (name, stops) in input.keyframes {
            if !super::layer::kebab(&name) || name == "none" || name == "alternate" {
                return Err(format!(
                    "keyframes.{name}: expected a kebab-case name other than none/alternate"
                ));
            }
            if stops.is_empty() {
                return Err(format!("keyframes.{name}: expected at least one stop"));
            }
            let mut sorted = stops;
            sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
            layer.keyframes.insert(name, sorted);
        }
        Ok(layer)
    }
}

impl<T> Events<T> {
    fn into_events(self) -> impl IntoIterator<Item = (&'static str, T)> {
        [
            ("press", self.press),
            ("hover", self.hover),
            ("focus", self.focus),
            ("select", self.select),
            ("confirm", self.confirm),
            ("cancel", self.cancel),
            ("back", self.back),
            ("open", self.open),
            ("close", self.close),
            ("error", self.error),
            ("reward", self.reward),
            ("toggle", self.toggle),
            ("tab", self.tab),
            ("levelup", self.levelup),
            ("purchase", self.purchase),
            ("countdown", self.countdown),
            ("tick", self.tick),
            ("step", self.step),
            ("swipe", self.swipe),
            ("notify", self.notify),
            ("unlock", self.unlock),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
    }
}
