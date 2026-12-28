//! Input names follow the domain declarations, not resolved runtime handles.
use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Video {
    /// Canonical .mp4, .webm or .mov path under the owning module's assets/
    /// or sources/, without declaration-relative or sibling fallback.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub source: String,
    #[schemars(range(min = 1, max = 120), extend("x-og-unit" = "Hz"))]
    pub fps: Option<u32>,
    /// Seconds retained from the beginning; omitted: 8 for a clip, whole source for a stream.
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "s"))]
    pub max_seconds: Option<f64>,
    /// Width, height in pixels.
    #[schemars(inner(range(min = 2, max = 4096)), extend("x-og-unit" = "px"))]
    pub size: Option<[u32; 2]>,
    /// Frame processing; omitted color, pixel keeps nearest/lossless encoding.
    pub kind: Option<FrameKind>,
    /// Keep the source audio when present; omitted true.
    pub audio: Option<bool>,
    /// Alternate audio paths under this module's assets/ or sources/.
    /// Locale tags are unique ignoring case; ASCII letters, digits, '-' and '_'.
    #[serde(default)]
    #[schemars(extend("x-og-input" = "bytes"))]
    pub audio_locale: BTreeMap<String, String>,
    #[schemars(range(min = -30, max = 0), extend("x-og-unit" = "LUFS"))]
    pub loudness: Option<f64>,
    pub ai_generated: Option<bool>,
    pub placeholder: Option<bool>,
    pub alpha: Option<bool>,
    pub stream: Option<bool>,
    #[schemars(range(min = 0.1, max = 10), extend("x-og-unit" = "s"))]
    pub keyframe: Option<f64>,
    #[schemars(range(min = 0.5, max = 60), extend("x-og-unit" = "s"))]
    pub chunk: Option<f64>,
    #[schemars(range(max = 63))]
    pub crf: Option<u8>,
    #[schemars(range(max = 63))]
    pub crf720: Option<u8>,
    /// Zero keeps the full resolution; otherwise 64..4096 pixels.
    #[schemars(extend("anyOf" = [{"const": 0}, {"type": "integer", "minimum": 64, "maximum": 4096}, {"type": "null"}]))]
    pub poster_size: Option<u32>,
    /// Browser codecs beside AV1; omitted HEVC when available, [] disables them.
    /// All rendition controls require stream: true.
    pub renditions: Option<Vec<Rendition>>,
    pub low_rendition: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum FrameKind {
    Color,
    Pixel,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Rendition {
    Hevc,
    H264,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionAction {
    #[schemars(extend("x-og-ref-kinds" = ["model"]))]
    pub source: ContentRef,
    #[schemars(length(min = 1))]
    pub clip: String,
    #[schemars(extend("x-og-ref-kinds" = ["rig"]))]
    pub rig: Option<ContentRef>,
    #[serde(default)]
    #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
    pub hold_start: f32,
    /// Must be greater than holdStart (domain validation).
    #[schemars(range(min = 0), extend("x-og-unit" = "s"))]
    pub hold_end: f32,
    pub hand: Option<Hand>,
    /// In the head's local frame.
    pub hand_target: Option<[f32; 3]>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    Left,
    Right,
}

/// A move authored from hand or weapon paths. A model names it in its
/// import settings (`animation.moves`); the cook solves it on that model's
/// skeleton and adds the clip `name` to the model. Ticks are 60 Hz, as the
/// simulation's and `og inspect move`'s are; positions are metres in model
/// space, the origin on the ground between the feet.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Move {
    /// The clip this adds to a model that names the move.
    #[schemars(length(min = 1))]
    pub name: String,
    /// The last tick: the clip lasts ticks / 60 s.
    #[schemars(range(min = 1, max = 3600))]
    pub ticks: u32,
    /// A clip of the model whose first pose every tick starts from, so its
    /// elbows and knees say which way the limbs bend. Omitted: the rest pose.
    #[schemars(length(min = 1))]
    pub stance: Option<String>,
    /// Use weapon and offHand for a rigid grip, or hands for free reaches.
    pub weapon: Option<MoveWeapon>,
    pub off_hand: Option<MoveOffHand>,
    /// Left and right wrist positions, in model space.
    pub hands: Option<MoveTargets>,
    /// Ankle targets. Balance holds omitted feet at their stance positions.
    pub feet: Option<MoveTargets>,
    /// Desired pelvis position in model space.
    pub center: Option<MoveTrack>,
    pub assist: Option<MoveAssist>,
    /// Set false to bake without the anatomical limits.
    pub limits: Option<bool>,
    /// Local keys under the solve: the root's travel, the hips, the spine,
    /// fingers. Keys on a solved arm or leg are replaced by the solve. A
    /// solved limb's twist bones follow it; rotation keys on one hold it.
    #[serde(default)]
    pub body: Vec<MoveChannel>,
    /// Markers of the clip, raised as og.AnimationEvent on their tick.
    #[serde(default)]
    pub cues: Vec<MoveCue>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveWeapon {
    /// The node the weapon hangs from: a hand, or a node a hand carries.
    #[schemars(length(min = 1))]
    pub node: String,
    /// Where that node is: x, y, z.
    pub position: MoveTrack,
    /// How it is turned: an xyzw quaternion.
    pub rotation: MoveTrack,
    /// A point the arm's elbow bends towards. Omitted: the bend plane the
    /// stance poses the arm in.
    pub pole: Option<MoveTrack>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveOffHand {
    /// The other hand, or a node it carries.
    #[schemars(length(min = 1))]
    pub node: String,
    /// The point of the weapon's frame it holds.
    #[schemars(extend("x-og-unit" = "m"))]
    pub at: [f32; 3],
    /// How it is turned in the weapon's frame, xyzw. Omitted: as the weapon.
    pub rotation: Option<[f32; 4]>,
    pub pole: Option<MoveTrack>,
}

/// Strengths default to one; zero disables an individual contribution.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveAssist {
    /// Pelvis shift, lowering and stance-foot planting.
    #[schemars(range(min = 0, max = 1))]
    pub balance: Option<f32>,
    /// Forward bend and opposing pelvis/chest yaw.
    #[schemars(range(min = 0, max = 1))]
    pub torso: Option<f32>,
    /// Keep the head facing its stance direction.
    #[schemars(range(min = 0, max = 1))]
    pub stabilize: Option<f32>,
    /// Shoulder anticipation and free-wrist follow-through.
    #[schemars(range(min = 0, max = 1))]
    pub timing: Option<f32>,
    /// Face two free palms towards one another for carrying. Set false for independent gestures.
    pub oppose: Option<bool>,
    /// Curl unkeyed fingers around a grip or relax them for a free reach.
    #[schemars(range(min = 0, max = 1))]
    pub fingers: Option<f32>,
}

/// Model-space positions, one optional track per side.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveTargets {
    pub left: Option<MoveTrack>,
    pub right: Option<MoveTrack>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveTrack {
    /// Omitted: smooth.
    pub interpolation: Option<MoveInterpolation>,
    /// Strictly increasing ticks. The first key holds before it, the last after.
    #[schemars(length(min = 1))]
    pub keys: Vec<MoveKey>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveKey {
    pub tick: u32,
    /// Three or four numbers. Cubic spline keys contain in-tangent, value,
    /// out-tangent (per second).
    #[schemars(length(min = 3))]
    pub values: Vec<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveChannel {
    #[schemars(length(min = 1))]
    pub node: String,
    pub path: MovePath,
    /// Omitted: smooth.
    pub interpolation: Option<MoveInterpolation>,
    #[schemars(length(min = 1))]
    pub keys: Vec<MoveKey>,
}

/// How a track runs between its keys. Rotations take the shorter way.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase")]
pub enum MoveInterpolation {
    /// A curve through the keys with no tangents to write. It never passes
    /// a key's value between two keys, so equal keys hold still.
    Smooth,
    /// Each key's value until the next.
    Step,
    /// Straight from key to key, a corner at each.
    Linear,
    /// As a glTF sampler's: each key gives its in-tangent and out-tangent.
    CubicSpline,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum MovePath {
    Translation,
    Rotation,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoveCue {
    pub tick: u32,
    /// At most 64 bytes of UTF-8.
    #[schemars(length(min = 1, max = 64))]
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rig {
    /// Naming scheme understood by the humanoid mapper.
    #[schemars(transform = rig_scheme)]
    pub scheme: Option<String>,
    /// Left and right sole heights.
    #[schemars(inner(range(min = -10, max = 10)), extend("x-og-unit" = "m"))]
    pub foot_height: Option<[f32; 2]>,
    /// Humanoid bone name to skeleton node name; null explicitly unmaps it.
    #[serde(default)]
    #[schemars(transform = rig_bones)]
    pub bones: BTreeMap<String, Option<String>>,
}

fn rig_scheme(schema: &mut og_core::reflect::source::schemars::Schema) {
    schema.insert(
        "enum".into(),
        serde_json::json!(
            og_anim::SCHEMES
                .iter()
                .copied()
                .chain(["auto"])
                .map(serde_json::Value::from)
                .chain([serde_json::Value::Null])
                .collect::<Vec<_>>()
        ),
    );
}

fn rig_bones(schema: &mut og_core::reflect::source::schemars::Schema) {
    let value = schema.get("additionalProperties").unwrap().clone();
    schema.insert(
        "properties".into(),
        og_anim::HUMAN_BONES
            .iter()
            .map(|name| ((*name).into(), value.clone()))
            .collect::<serde_json::Map<_, _>>()
            .into(),
    );
    schema.insert("additionalProperties".into(), false.into());
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum Flipbook {
    Texture(TextureSheet),
    Animated(AnimatedSheet),
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextureSheet {
    #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
    pub texture: ContentRef,
    pub conform: Option<super::tiles::TilesetConform>,
    pub filter: Option<Filter>,
    #[serde(default)]
    pub array: bool,
    /// Explicit Aseprite or TexturePacker exchange text from input.text.
    pub atlas: Option<String>,
    /// Grid and explicit/imported frames are composed by the domain validator.
    pub grid: Option<Grid>,
    /// Bottom-left fractions; a pivot may lie outside the frame.
    pub pivot: Option<[f32; 2]>,
    #[serde(default)]
    pub margin: u32,
    #[serde(default)]
    pub spacing: u32,
    #[serde(default)]
    pub frames: Vec<Frame>,
    #[serde(default)]
    pub clips: Vec<Clip>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimatedSheet {
    /// Explicit animated GIF, WebP, APNG or still paths under this module's
    /// assets/ or sources/. No declaration-relative or sibling lookup.
    #[schemars(length(min = 1))]
    pub sources: Vec<AnimatedSource>,
    pub conform: Option<super::tiles::TilesetConform>,
    pub filter: Option<Filter>,
    #[serde(default)]
    pub array: bool,
    pub pivot: Option<[f32; 2]>,
    /// Omitted: no background keying.
    pub key: Option<ChromaKey>,
    /// Omitted: no alignment.
    pub align: Option<Alignment>,
    /// Transparent texels around the common crop; omitted 1.
    #[schemars(range(max = 64))]
    pub padding: Option<u32>,
    /// Omitted 1; resample before measuring.
    #[schemars(extend("exclusiveMinimum" = 0), range(max = 8))]
    pub scale: Option<f32>,
    /// Omitted true: identical frames share a cell.
    pub dedupe: Option<bool>,
    /// Omitted all: common frame size; each packs sources in separate sizes.
    pub crop: Option<Crop>,
    /// Explicit clips override an imported clip of the same name.
    #[serde(default)]
    pub clips: Vec<Clip>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimatedSource {
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub source: String,
    /// Omitted: the source's file stem.
    pub clip: Option<String>,
    pub mode: Option<FlipMode>,
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub fps: Option<f32>,
    #[serde(default)]
    pub events: Vec<(u32, String)>,
    pub align: Option<Alignment>,
    #[schemars(extend("exclusiveMinimum" = 0), range(max = 8))]
    pub scale: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChromaKey {
    /// Omitted: auto-detect the flat border colour; explicit RGB8 otherwise.
    pub color: Option<[u8; 3]>,
    /// Omitted 0.1.
    #[schemars(range(min = 0, max = 0.5))]
    pub tolerance: Option<f32>,
    /// Also key enclosed pockets of background; omitted false.
    #[serde(default)]
    pub holes: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    Feet,
    Bbox,
    Centroid,
    None,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Crop {
    All,
    Each,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Grid {
    #[schemars(inner(range(min = 1)), extend("x-og-unit" = "px"))]
    pub size: [u32; 2],
    #[schemars(range(min = 1))]
    pub columns: Option<u32>,
    #[schemars(range(min = 1))]
    pub rows: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    Nearest,
    Linear,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub name: String,
    /// Top-left x, y, width, height. Extents checked against the texture.
    #[schemars(extend("x-og-unit" = "px"))]
    pub rect: [u32; 4],
    /// Bottom-left fractions; a pivot may lie outside the frame.
    pub pivot: Option<[f32; 2]>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub name: String,
    /// Frame names, resolved only by the domain validator.
    #[schemars(length(min = 1))]
    pub frames: Vec<String>,
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "Hz"))]
    pub fps: Option<f32>,
    /// One strictly positive duration per frame; otherwise use fps.
    #[schemars(extend("items" = {"type": "number", "format": "float", "exclusiveMinimum": 0}, "x-og-unit" = "s"))]
    pub durations: Option<Vec<f32>>,
    pub mode: Option<FlipMode>,
    #[serde(default)]
    pub events: Vec<(u32, String)>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase")]
pub enum FlipMode {
    Loop,
    Once,
    PingPong,
}

schema!(Video, MotionAction, Move, Rig, Flipbook);
