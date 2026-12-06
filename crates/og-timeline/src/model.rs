//! Native timeline model and binary blob codec, written by the cook and
//! decoded by the runtime. Authors declare `file.timeline` in TS.

mod codec;

pub use codec::{paths_from_bytes, paths_to_bytes};

use crate::captions;
use crate::path::{PathDesc, PathKind};
use og_core::ease::Ease;
use og_core::glam::{Quat, Vec3};

/// How long a caption shows when it gives no `end` and no caption follows.
pub const CAPTION_SECONDS: f32 = 3.0;
/// Word timestamps are grouped into lines of at most this many characters.
pub const CAPTION_CHARS: usize = 42;
/// A pause of this many seconds between words starts a new caption.
pub const CAPTION_GAP: f32 = 0.6;

/// A timeline: a duration, the paths it names and its tracks.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub name: String,
    /// Seconds.
    pub duration: f32,
    /// Paths declared in the file, by name (a camera track's `rail`).
    pub paths: Vec<(String, PathDesc)>,
    pub tracks: Vec<Track>,
}

/// How a camera track places the camera.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CameraMode {
    /// Keys give `position` and `target` in world space.
    #[default]
    Keys,
    /// The camera rides a path: keys give `at` (its arc-length parameter,
    /// 0..1) and `target` in world space; without a target it looks along
    /// the path.
    Rail(String),
    /// The camera follows an entity: keys give `position` and `target` as
    /// offsets from the entity's position, in world axes.
    Follow(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraKey {
    pub time: f32,
    pub ease: Ease,
    pub position: Option<Vec3>,
    pub target: Option<Vec3>,
    pub at: Option<f32>,
    pub fov: Option<f32>,
    /// Degrees about the view direction (a dutch angle), counter-clockwise.
    pub roll: Option<f32>,
    /// The distance from the camera that is sharp (og.PostEffects' depth of
    /// field).
    pub focus: Option<f32>,
    /// Keep the entity of this name sharp: the focus is its distance from
    /// the camera (held from this key to the next that names one or a
    /// `focus`).
    pub focus_on: Option<String>,
    /// The half-width of the sharp band around the focus.
    pub focus_range: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraTrack {
    pub mode: CameraMode,
    pub keys: Vec<CameraKey>,
    /// Seconds from the timeline's start over which it blends from the
    /// camera it took to its own (0: a cut), cubic in and out.
    pub blend_in: f32,
    /// Seconds before the timeline's end over which it blends back to the
    /// camera it hands back (0: a cut).
    pub blend_out: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransformKey {
    pub time: f32,
    pub ease: Ease,
    pub position: Option<Vec3>,
    pub quaternion: Option<Quat>,
    pub scale: Option<Vec3>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransformTrack {
    pub entity: String,
    pub keys: Vec<TransformKey>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnimationKey {
    pub time: f32,
    pub clip: String,
    pub speed: f32,
    /// Seconds the clip cross-fades in over (og.AnimationPlayer.fade).
    pub blend_in: f32,
    pub looping: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimationTrack {
    pub entity: String,
    /// The glTF whose clips the keys name; empty: the entity's og.Model.
    pub model: String,
    pub keys: Vec<AnimationKey>,
}

/// An og.AudioBus by name (`master`, `music`, `sfx`, `ui`), as its code.
pub fn bus_code(name: &str) -> Option<u32> {
    ["master", "music", "sfx", "ui"]
        .iter()
        .position(|b| *b == name)
        .map(|i| i as u32)
}

pub fn bus_name(code: u32) -> &'static str {
    ["master", "music", "sfx", "ui"]
        .get(code as usize)
        .copied()
        .unwrap_or("sfx")
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundKey {
    pub time: f32,
    pub sound: String,
    pub volume: f32,
    pub pitch: f32,
    pub bus: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MusicKey {
    pub time: f32,
    pub sound: String,
    pub volume: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    /// When it stops (faded out by then); `None`: the timeline's end.
    pub end: Option<f32>,
    pub looping: bool,
    pub bus: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptionKey {
    pub time: f32,
    /// When it goes (resolved at parse: the next caption's time, or
    /// [`CAPTION_SECONDS`] later).
    pub end: f32,
    pub text: String,
    /// Optional speaker name (WebVTT `<v Speaker>` or explicit `speaker`).
    pub speaker: String,
    /// Inline style spans (`emphasis`, `strong`, `color`) in Unicode scalars.
    pub spans: Vec<captions::CaptionSpan>,
    /// Optional placement hint: `bottom` (default/empty) or `top`.
    pub position: String,
}

/// What is said over time. A caption is text only: where and how it is
/// drawn belongs to the UI that shows it (`$captions`, docs/ui.md §2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaptionTrack {
    pub keys: Vec<CaptionKey>,
    /// Its translations by locale tag (`locale "zh" { … }`; the cook adds
    /// one for each `<name>.<locale>.srt` beside a `captions` file), each
    /// with keys of its own.
    pub locales: Vec<(String, Vec<CaptionKey>)>,
}

impl CaptionTrack {
    /// The keys said in `locale`: its translation, else its language's
    /// (`zh` for `zh-Hans`), else the track's own.
    pub fn keys_in(&self, locale: &str) -> &[CaptionKey] {
        let find = |tag: &str| {
            self.locales
                .iter()
                .find(|(l, _)| l.eq_ignore_ascii_case(tag))
                .map(|(_, k)| k.as_slice())
        };
        let language = locale.split(['-', '_']).next().unwrap_or("");
        (!locale.is_empty())
            .then(|| find(locale).or_else(|| find(language)))
            .flatten()
            .unwrap_or(&self.keys)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventKey {
    pub time: f32,
    /// A command-channel action and its arguments, as a script step writes
    /// them without the time: `teleport:crate:0,4,0`.
    pub action: String,
    /// A seek forward over it runs it too.
    pub retroactive: bool,
}

/// How a transition covers the screen (og.ui's screen transition).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransitionKind {
    /// A hard cut: covered for its duration (a beat of black), nothing at 0.
    Cut,
    #[default]
    Fade,
    Wipe,
    Dissolve,
    Iris,
    Slide,
}

impl TransitionKind {
    pub const NAMES: [&'static str; 6] = ["cut", "fade", "wipe", "dissolve", "iris", "slide"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_name(name: &str) -> Option<TransitionKind> {
        use TransitionKind::*;
        Self::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| [Cut, Fade, Wipe, Dissolve, Iris, Slide][i])
    }
}

/// Which way a transition goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransitionMode {
    /// Covers over the first half of its duration, reveals over the second.
    #[default]
    Through,
    /// Reveals: covered at its time, clear after its duration.
    In,
    /// Covers: clear at its time, covered after its duration until the next.
    Out,
}

impl TransitionMode {
    pub fn name(self) -> &'static str {
        match self {
            TransitionMode::Through => "through",
            TransitionMode::In => "in",
            TransitionMode::Out => "out",
        }
    }

    pub fn from_name(name: &str) -> Option<TransitionMode> {
        Some(match name {
            "through" => TransitionMode::Through,
            "in" => TransitionMode::In,
            "out" => TransitionMode::Out,
            _ => return None,
        })
    }
}

/// The side a wipe or slide comes from.
pub const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

#[derive(Clone, Debug, PartialEq)]
pub struct TransitionKey {
    pub time: f32,
    pub kind: TransitionKind,
    pub mode: TransitionMode,
    pub duration: f32,
    /// The cover's colour, sRGB 0..1.
    pub color: Vec3,
    /// An index into [`SIDES`].
    pub from: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerKey {
    pub time: f32,
    pub name: String,
}

/// What a key sets on a field: numbers (one for a scalar, two to four for
/// a vector, a colour or a quaternion; 0 or 1 for a bool) or a word (an
/// enum variant, `true` or `false`).
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Numbers(Vec<f32>),
    Word(String),
}

/// One key of a field track: the fields it sets at its time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldKey {
    pub time: f32,
    pub ease: Ease,
    /// `(field, value)`, in file order. A property track's field is its
    /// whole path (`og.PointLight.intensity`), the others' the field of the
    /// record the track implies (`intensity`).
    pub values: Vec<(String, FieldValue)>,
}

/// Which records a field track writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldsKind {
    /// Any reflected field: `og.PointLight.intensity` on the track's entity,
    /// a resource's field without one, a game component's by its name.
    Property,
    /// The entity's light: og.DirectionalLight, og.PointLight,
    /// og.SpotLight, og.RectLight or og.Light2D, whichever it has.
    Light,
    /// `visible` of whatever the entity draws (og.Mesh, og.Model,
    /// og.Sprite, og.ParticleSystem, ...), stepped.
    Visibility,
    /// og.PostEffects (no entity).
    Post,
    /// The entity's og.Blendshapes weights (`source` set to component).
    Blendshape,
    /// Presentation: the material the entity draws (its og.Mesh's, or its
    /// og.Model's material `index`), reapplied from the time every frame.
    Material,
}

impl FieldsKind {
    pub const ALL: [FieldsKind; 6] = [
        FieldsKind::Property,
        FieldsKind::Light,
        FieldsKind::Visibility,
        FieldsKind::Post,
        FieldsKind::Blendshape,
        FieldsKind::Material,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FieldsKind::Property => "property",
            FieldsKind::Light => "light",
            FieldsKind::Visibility => "visibility",
            FieldsKind::Post => "post",
            FieldsKind::Blendshape => "blendshape",
            FieldsKind::Material => "material",
        }
    }

    pub fn from_name(name: &str) -> Option<FieldsKind> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// A track that eases the fields of records (or a material) between keys.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldsTrack {
    pub kind: FieldsKind,
    /// The entity it drives (empty: a resource, for `property` and `post`).
    pub entity: String,
    /// A model's material index (`material` on an og.Model).
    pub index: u32,
    pub keys: Vec<FieldKey>,
}

impl FieldsTrack {
    /// The fields its keys set, in first-seen order.
    pub fn fields(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for k in &self.keys {
            for (n, _) in &k.values {
                if !out.contains(&n.as_str()) {
                    out.push(n);
                }
            }
        }
        out
    }
}

/// A key of a `timeline` track: from its time (until the next key), the
/// track plays another timeline nested, at `speed`, looping or holding its
/// last frame.
#[derive(Clone, Debug, PartialEq)]
pub struct NestedKey {
    pub time: f32,
    /// The timeline's asset id (`base/timelines/door`).
    pub play: String,
    pub speed: f32,
    pub looping: bool,
}

/// A key of a `shot` track: from its time (until the next key), the
/// virtual camera named `camera` (an entity's name; empty: none) is
/// og.CameraBrain's solo shot, blended to over `blend` seconds by `ease`
/// (linear unless given; `blend` below 0: the camera's own blendTime and
/// blendEase).
#[derive(Clone, Debug, PartialEq)]
pub struct ShotKey {
    pub time: f32,
    pub camera: String,
    pub blend: f32,
    pub ease: Ease,
}

/// A key of a `vfx` track: from its time a composed effect (og.Vfx)
/// plays, at `at`'s place as its child (empty: in the world), offset by
/// `position` and turned by `quaternion`. A non-looping one plays its length; a looping one until the
/// timeline stops or ends.
#[derive(Clone, Debug, PartialEq)]
pub struct VfxKey {
    pub time: f32,
    /// The effect's asset id (`base/fx/hit`, a `file.vfx` declaration).
    pub effect: String,
    /// The entity it plays on (its name); empty: the world.
    pub at: String,
    pub position: Vec3,
    pub quaternion: Quat,
    pub scale: f32,
    /// Its og.Vfx.seed; 0: one from the track and key.
    pub seed: u32,
}

/// A key of a `video` track: from its time (until the next key), the
/// entity's og.VideoPlayer plays `video` (a canonical video asset id), its
/// time `from + (t − time) · speed` at the timeline's time `t`.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoKey {
    pub time: f32,
    pub video: String,
    /// Seconds into the video at the key's time.
    pub from: f32,
    pub speed: f32,
}

/// Where the footage of a timeline's own video track is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoLayer {
    /// Over the scene in the main render pipeline before Tonemap and Stylise (the default).
    #[default]
    Over,
    /// Behind the scene, as og.Camera.backgroundTexture while it plays: a
    /// plate the live scene is drawn over (`layer under`).
    Under,
}

/// A track that plays footage on an entity's og.VideoPlayer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoTrack {
    /// The entity by name; empty: the og.Timeline's own.
    pub entity: String,
    /// Where it is shown (the og.Timeline's own track only).
    pub layer: VideoLayer,
    pub keys: Vec<VideoKey>,
}

/// A key of a `scene` track: from its time until the track's next key,
/// `scene` (a `type scene` asset id) is in the world, its entities under
/// the og.Timeline's entity. An empty `scene` (`scene none`) is a key
/// with no scene: the one before it goes.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneKey {
    pub time: f32,
    pub scene: String,
}

/// Shape of a hotspot hit region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HotspotShape {
    #[default]
    Rect,
    Circle,
}

impl HotspotShape {
    pub fn name(self) -> &'static str {
        match self {
            HotspotShape::Rect => "rect",
            HotspotShape::Circle => "circle",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "rect" => Some(HotspotShape::Rect),
            "circle" => Some(HotspotShape::Circle),
            _ => None,
        }
    }
}

/// Role of a hotspot: a story choice or an in-scene non-cutting inspectable clue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HotspotKind {
    #[default]
    Choice,
    Inspect,
}

impl HotspotKind {
    pub fn name(self) -> &'static str {
        match self {
            HotspotKind::Choice => "choice",
            HotspotKind::Inspect => "inspect",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "choice" => Some(HotspotKind::Choice),
            "inspect" => Some(HotspotKind::Inspect),
            _ => None,
        }
    }
}

/// A key of a `hotspot` track: from its time, hotspot `id` covers `rect`
/// (x, y, width, height in fractions of the video frame, from its top
/// left), eased to the same id's next key and held after its last, until
/// a key `off`. A hotspot is a place to click: `choice` hotspots match
/// `#hotspot:<id>` choices, `inspect` hotspots emit `og.FlowInspected`
/// without cutting the segment.
#[derive(Clone, Debug, PartialEq)]
pub struct HotspotKey {
    pub time: f32,
    pub id: String,
    pub rect: [f32; 4],
    pub shape: HotspotShape,
    pub kind: HotspotKind,
    pub label: String,
    pub ease: Ease,
    /// The hotspot is gone from this key on (its rect unused).
    pub off: bool,
}

/// How deep timelines nest (a timeline's own tracks are depth 0).
pub const NEST_DEPTH: usize = 4;

/// One track.
#[derive(Clone, Debug, PartialEq)]
pub enum Track {
    Camera(CameraTrack),
    Transform(TransformTrack),
    Animation(AnimationTrack),
    Audio(Vec<SoundKey>),
    Music(Vec<MusicKey>),
    Caption(CaptionTrack),
    Event(Vec<EventKey>),
    Transition(Vec<TransitionKey>),
    Marker(Vec<MarkerKey>),
    /// property, light, visibility, post, blendshape and material.
    Fields(FieldsTrack),
    /// Nested timelines.
    Timeline(Vec<NestedKey>),
    /// Virtual camera shots.
    Shot(Vec<ShotKey>),
    /// Composed effects.
    Vfx(Vec<VfxKey>),
    /// Footage on an entity's og.VideoPlayer.
    Video(VideoTrack),
    /// Places on the picture to click.
    Hotspot(Vec<HotspotKey>),
    /// Scenes in the world under the og.Timeline's entity.
    Scene(Vec<SceneKey>),
}

impl Track {
    /// The track's kind as the file names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Track::Camera(_) => "camera",
            Track::Transform(_) => "transform",
            Track::Animation(_) => "animation",
            Track::Audio(_) => "audio",
            Track::Music(_) => "music",
            Track::Caption(_) => "caption",
            Track::Event(_) => "event",
            Track::Transition(_) => "transition",
            Track::Marker(_) => "marker",
            Track::Fields(f) => f.kind.name(),
            Track::Timeline(_) => "timeline",
            Track::Shot(_) => "shot",
            Track::Vfx(_) => "vfx",
            Track::Video(_) => "video",
            Track::Hotspot(_) => "hotspot",
            Track::Scene(_) => "scene",
        }
    }

    /// Every key's time, in order.
    pub fn times(&self) -> Vec<f32> {
        match self {
            Track::Camera(c) => c.keys.iter().map(|k| k.time).collect(),
            Track::Transform(c) => c.keys.iter().map(|k| k.time).collect(),
            Track::Animation(c) => c.keys.iter().map(|k| k.time).collect(),
            Track::Audio(c) => c.iter().map(|k| k.time).collect(),
            Track::Music(c) => c.iter().map(|k| k.time).collect(),
            Track::Caption(c) => c.keys.iter().map(|k| k.time).collect(),
            Track::Event(c) => c.iter().map(|k| k.time).collect(),
            Track::Transition(c) => c.iter().map(|k| k.time).collect(),
            Track::Marker(c) => c.iter().map(|k| k.time).collect(),
            Track::Fields(f) => f.keys.iter().map(|k| k.time).collect(),
            Track::Timeline(c) => c.iter().map(|k| k.time).collect(),
            Track::Shot(c) => c.iter().map(|k| k.time).collect(),
            Track::Vfx(c) => c.iter().map(|k| k.time).collect(),
            Track::Video(c) => c.keys.iter().map(|k| k.time).collect(),
            Track::Hotspot(c) => c.iter().map(|k| k.time).collect(),
            Track::Scene(c) => c.iter().map(|k| k.time).collect(),
        }
    }

    /// The entity it drives, for `transform` and `animation` (and a
    /// following camera); the path for a camera on a rail.
    pub fn target(&self) -> &str {
        match self {
            Track::Camera(c) => match &c.mode {
                CameraMode::Keys => "",
                CameraMode::Rail(p) | CameraMode::Follow(p) => p,
            },
            Track::Transform(t) => &t.entity,
            Track::Animation(a) => &a.entity,
            Track::Fields(f) => &f.entity,
            Track::Video(v) => &v.entity,
            _ => "",
        }
    }

    pub fn key_count(&self) -> usize {
        match self {
            Track::Camera(c) => c.keys.len(),
            Track::Transform(t) => t.keys.len(),
            Track::Animation(a) => a.keys.len(),
            Track::Audio(k) => k.len(),
            Track::Music(k) => k.len(),
            Track::Caption(c) => c.keys.len(),
            Track::Event(k) => k.len(),
            Track::Transition(k) => k.len(),
            Track::Marker(k) => k.len(),
            Track::Fields(f) => f.keys.len(),
            Track::Timeline(k) => k.len(),
            Track::Shot(k) => k.len(),
            Track::Vfx(k) => k.len(),
            Track::Video(v) => v.keys.len(),
            Track::Hotspot(k) => k.len(),
            Track::Scene(k) => k.len(),
        }
    }
}

/// Euler angles in degrees, XYZ order (three.js's `Euler` order "XYZ"), as
/// a quaternion: og-core's deterministic sine and cosine.
pub fn euler_degrees(v: Vec3) -> Quat {
    let half = v * (std::f32::consts::PI / 360.0);
    let (s1, c1) = og_core::math::sin_cos(half.x);
    let (s2, c2) = og_core::math::sin_cos(half.y);
    let (s3, c3) = og_core::math::sin_cos(half.z);
    Quat::from_xyzw(
        s1 * c2 * c3 + c1 * s2 * s3,
        c1 * s2 * c3 - s1 * c2 * s3,
        c1 * c2 * s3 + s1 * s2 * c3,
        c1 * c2 * c3 - s1 * s2 * s3,
    )
    .normalize()
}

/// Programmatic runtime builder for constructing sorted [`Timeline`] assets
/// without authoring `.timeline` files.
#[derive(Clone, Debug, Default)]
pub struct TimelineBuilder {
    name: String,
    duration: f32,
    paths: Vec<(String, PathDesc)>,
    tracks: Vec<Track>,
}

impl TimelineBuilder {
    pub fn new(name: impl Into<String>, duration: f32) -> Self {
        Self {
            name: name.into(),
            duration: duration.max(0.0),
            paths: Vec::new(),
            tracks: Vec::new(),
        }
    }

    pub fn path(mut self, name: impl Into<String>, desc: PathDesc) -> Self {
        self.paths.push((name.into(), desc));
        self
    }

    pub fn track(mut self, track: Track) -> Self {
        self.tracks.push(track);
        self
    }

    pub fn camera(self, track: CameraTrack) -> Self {
        self.track(Track::Camera(track))
    }

    pub fn transform(self, entity: impl Into<String>, keys: Vec<TransformKey>) -> Self {
        self.track(Track::Transform(TransformTrack {
            entity: entity.into(),
            keys,
        }))
    }

    pub fn animation(
        self,
        entity: impl Into<String>,
        model: impl Into<String>,
        keys: Vec<AnimationKey>,
    ) -> Self {
        self.track(Track::Animation(AnimationTrack {
            entity: entity.into(),
            model: model.into(),
            keys,
        }))
    }

    pub fn audio(self, keys: Vec<SoundKey>) -> Self {
        self.track(Track::Audio(keys))
    }

    pub fn music(self, keys: Vec<MusicKey>) -> Self {
        self.track(Track::Music(keys))
    }

    pub fn captions(self, track: CaptionTrack) -> Self {
        self.track(Track::Caption(track))
    }

    pub fn events(self, keys: Vec<EventKey>) -> Self {
        self.track(Track::Event(keys))
    }

    pub fn transitions(self, keys: Vec<TransitionKey>) -> Self {
        self.track(Track::Transition(keys))
    }

    pub fn markers(self, keys: Vec<MarkerKey>) -> Self {
        self.track(Track::Marker(keys))
    }

    pub fn fields(self, track: FieldsTrack) -> Self {
        self.track(Track::Fields(track))
    }

    /// Finalizes the [`Timeline`], sorting every track's keys by ascending `time`
    /// so binary search evaluation (`partition_point`) is always valid.
    pub fn build(mut self) -> Timeline {
        let mut max_t = self.duration;
        for track in &mut self.tracks {
            match track {
                Track::Camera(c) => {
                    c.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.keys.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Transform(c) => {
                    c.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.keys.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Animation(c) => {
                    c.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.keys.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Audio(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Music(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.end.unwrap_or(k.time));
                    }
                }
                Track::Caption(c) => {
                    c.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    for (_, lk) in &mut c.locales {
                        lk.sort_by(|a, b| a.time.total_cmp(&b.time));
                    }
                    if let Some(k) = c.keys.last() {
                        max_t = max_t.max(k.end);
                    }
                }
                Track::Event(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Transition(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time + k.duration);
                    }
                }
                Track::Marker(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Fields(f) => {
                    f.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = f.keys.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Timeline(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Shot(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Vfx(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Video(v) => {
                    v.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = v.keys.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Hotspot(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
                Track::Scene(c) => {
                    c.sort_by(|a, b| a.time.total_cmp(&b.time));
                    if let Some(k) = c.last() {
                        max_t = max_t.max(k.time);
                    }
                }
            }
        }
        Timeline {
            name: self.name,
            duration: max_t,
            paths: self.paths,
            tracks: self.tracks,
        }
    }
}
