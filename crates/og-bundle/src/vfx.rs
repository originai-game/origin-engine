//! Native composed effects and deterministic timeline playback.

pub mod compact;
mod cooked;
mod play;

pub use compact::{
    compact_f32, from_compact_json, to_compact_json, to_compact_json_minified, to_compact_value,
};
pub use play::{
    VfxContactNow, VfxCue, VfxDraw, VfxDrawKind, VfxFieldNow, VfxInstance, VfxValues, element_id,
    element_id_pass, hue_rotated, random,
};

use og_render_data::{ColorSource, EffectValue, FxLook, LookColorContext};

/// The event an `impact` line sends.
pub const IMPACT: &str = "impact";
/// Elements in one effect at most.
pub const MAX_ELEMENTS: usize = 64;
/// Named events in one effect at most.
pub const MAX_EVENTS: usize = 16;
/// An event name's bytes at most (og.VfxEvent.name).
pub const MAX_EVENT_NAME: usize = 63;
/// The slowest a slow-motion element runs the game's time: a hit stop stops it.
pub const MIN_PACE: f32 = 0.05;
/// Named parameters in one effect at most (og.Vfx.params).
pub const MAX_PARAMS: usize = 4;

/// A composed effect: its length, events and elements.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vfx {
    pub duration: f32,
    pub looping: bool,
    /// Optional `[start, end]` sustain loop window in seconds (`0 <= start < end <= duration`).
    /// Intro plays `[0, start)`, sustain loops `[start, end)` until stopped, then outro plays
    /// `[end, duration]` (an early stop before `start` stops immediately without playing outro).
    /// Mutually exclusive with `looping`.
    pub sustain: Option<[f32; 2]>,
    /// By time, then as written.
    pub events: Vec<VfxEventKey>,
    pub elements: Vec<VfxElement>,
    /// Its `param` lines, in file order: og.Vfx.params' order.
    pub params: Vec<VfxParam>,
}

/// A number the game sets per instance (`param <name> <default>`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxParam {
    pub name: String,
    pub default: f32,
}

/// A named event at a time (`event`, `impact`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxEventKey {
    pub time: f32,
    pub name: String,
}

/// One element: when it runs, where it sits, what it is.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxElement {
    /// Excluded by og.vfx.select at runtime. Keep the slot for indices and seeds.
    #[serde(skip)]
    pub muted: bool,
    /// Seconds from the effect's start.
    pub at: f32,
    /// Seconds it lasts (`life`, or `until` − `at`); 0 for an instant
    /// (a shake, a sound) and for an emitter left to its own cycle.
    pub life: f32,
    /// From the effect's origin, in its space (metres before its scale).
    pub offset: glam::Vec3,
    /// Degrees about x, y, z (applied z, y, x: as three.js's Euler XYZ).
    pub rotate: glam::Vec3,
    /// Metres per second it moves from its offset (`move`), in the
    /// effect's space, from its start.
    pub velocity: glam::Vec3,
    /// Metres per second squared (`accelerate`).
    pub acceleration: glam::Vec3,
    /// The param it plays only above 0 (`when`), by index.
    pub when: Option<usize>,
    /// The param that multiplies how much of it there is (`amount`).
    pub amount: Option<usize>,
    /// The param that multiplies its length (`stretch`): a mesh's or a
    /// glow's along its y, a beam's `to`.
    pub stretch: Option<usize>,
    /// Optional semantic Look / Mood colour binding resolved into the element's colour.
    pub color_source: Option<ColorSource>,
    pub kind: VfxKind,
}

impl VfxElement {
    /// Its local transform in the effect's space where it starts.
    pub fn local(&self) -> glam::Mat4 {
        self.local_at(0.0)
    }

    /// Its local transform `t` seconds after its start: its offset moved
    /// by its velocity and acceleration (an Effekseer ancestor's motion,
    /// which its descendants follow).
    pub fn local_at(&self, t: f32) -> glam::Mat4 {
        let t = t.max(0.0);
        glam::Mat4::from_rotation_translation(
            play::euler(self.rotate),
            self.offset + self.velocity * t + self.acceleration * (0.5 * t * t),
        )
    }
}

/// The shape an effect mesh draws.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VfxShape {
    Sphere,
    Quad,
    /// The built-in ring (inner radius 0.5, its uv laid flat over it), or,
    /// with any of `inner`, `band`, `height`, `arc`, `segments` and `colors`, a ring
    /// of that shape (og_render_data::EffectRing: u along its arc, v across).
    Ring(Option<og_render_data::EffectRing>),
    Box,
    Cylinder,
    /// A model asset id (its first mesh).
    Model(String),
    /// Made from its numbers (`spikes`, `cracks`, `spiral`, `rays`).
    Generated(og_render_data::EffectShape),
}

/// What a `solid` element is made of: a lit, opaque surface.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxSurface {
    /// Linear, times `map`.
    pub color: [f32; 3],
    /// Texture ids; `arm` is occlusion, roughness and metalness (glTF).
    pub map: Option<String>,
    pub normal: Option<String>,
    pub arm: Option<String>,
    /// Times `arm`'s.
    pub roughness: f32,
    pub metalness: f32,
    /// How often the textures repeat along u and v.
    pub tile: [f32; 2],
}

impl VfxSurface {
    pub fn textures(&mut self) -> impl Iterator<Item = &mut String> {
        [&mut self.map, &mut self.normal, &mut self.arm]
            .into_iter()
            .flatten()
    }
}

/// The most pieces a `debris` element throws.
pub const MAX_DEBRIS: u32 = 256;

/// The pieces a `debris` element throws, each number drawn by the effect's
/// seed.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxDebris {
    /// `None`: broken stone, in the shapes a fractured prop sheds.
    pub shape: Option<VfxShape>,
    pub surface: VfxSurface,
    /// The shape's scale along its own axes.
    pub proportions: [f32; 3],
    pub count: u32,
    /// Metres.
    pub size: [f32; 2],
    /// Metres a second.
    pub speed: [f32; 2],
    /// Degrees from the element's up.
    pub spread: f32,
    /// Of the disc they start in (m).
    pub radius: f32,
    /// Degrees a second at most.
    pub spin: f32,
    pub bounce: f32,
    /// Seconds they dissolve over at the element's end.
    pub fade: f32,
}

/// The space round a `wind`, `force`, `fog` or `water` element, over its life: the
/// engine's own og.WindMotor, og.ForceField, og.FogVolume or og.WaterStir there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxField {
    pub what: VfxFieldKind,
    /// Metres a second, metres a second squared, the fog's density or metres of
    /// water.
    pub strength: EffectValue,
    /// Metres.
    pub radius: EffectValue,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VfxFieldKind {
    /// Moves the air.
    Wind {
        push: VfxPush,
        /// Only the outer shell this thick pushes (0: the whole ball).
        band: f32,
    },
    /// Accelerates what the physics moves.
    Force {
        push: VfxPush,
        /// Metres past the radius it fades out over.
        fade: f32,
    },
    Fog {
        color: [f32; 3],
        /// The share of the light it takes that it sends on.
        scattering: f32,
        fade: f32,
        /// A box of this size about the element instead of the ball.
        size: Option<[f32; 3]>,
    },
    /// Presses or raises the water under it.
    Water {
        footprint: VfxFootprint,
        /// In the element's frame.
        direction: [f32; 3],
        /// How much it throws up as drops and foam, 0 to 1.
        splash: f32,
    },
}

/// What a `water` element covers of the surface.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VfxFootprint {
    Disc,
    /// The circle's outer edge, this thick (m).
    Ring(f32),
    /// This long (m) along the element's -Z, the element in the middle.
    Strip(f32),
}

/// What a `contact` element, or a beam with a `contact`, looks for on its way
/// in the fixed step, and what it leaves there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxContact {
    /// The effect played where it lands.
    pub vfx: Option<String>,
    /// Of the ball it sweeps (m); 0 is a ray.
    pub radius: f32,
    /// Seconds between landings on what it keeps touching; 0 lands once.
    pub every: f32,
    /// The og.Collider layers it meets; 0 is every one.
    pub layers: u32,
}

/// Which way a `wind` or a `force` element pushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VfxPush {
    /// Away from the element; inwards below 0.
    Outward,
    /// Along the element's up.
    Up,
    /// Around its up.
    Around,
}

/// How a `body` element changes the model the effect is on
/// (`og.Vfx.body`), over its life; the model is as it was once it ends.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxBody {
    /// An effect material laid over its surface.
    pub effect: Option<String>,
    pub color: [f32; 4],
    /// The layer's look where its effect material names none.
    pub look: FxLook,
    /// How far off the surface the layer stands (m).
    pub lift: EffectValue,
    /// The layer covers the holes of a dissolve too.
    pub whole: bool,
    pub outline: Option<VfxOutline>,
    pub dissolve: Option<VfxDissolve>,
}

/// A line round a `body` element's model.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxOutline {
    /// Pixels at 720p.
    pub width: EffectValue,
    pub color: [f32; 4],
}

/// Holes that open in a `body` element's model.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxDissolve {
    /// The share of the model gone, 0 to 1.
    pub amount: EffectValue,
    /// About how large the holes start (m).
    pub grain: f32,
    /// The light along their edges, and how far it reaches into what is left
    /// (0 to 1 of the way to the last of it; 0: none).
    pub edge: [f32; 4],
    pub edge_width: f32,
}

/// What a `screen` element does to the whole picture, over its life. Of
/// several at once the strongest of each shows; the colours are added to the
/// game's own grade, the rest shows where it is stronger than the game's.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VfxScreen {
    /// The share of `color` laid over the picture, 0 to 1.
    pub flash: EffectValue,
    pub color: [f32; 3],
    /// Zoom blur about the element's place on the screen.
    pub blur: EffectValue,
    /// Red and blue split at the corners, pixels at 720p.
    pub aberration: EffectValue,
    /// Barrel (above 0) or pincushion about the element's place.
    pub lens: EffectValue,
    /// As og.PostEffects'.
    pub brightness: EffectValue,
    pub contrast: EffectValue,
    pub saturation: EffectValue,
    /// 0 to 1.
    pub invert: EffectValue,
    /// How dark the corners go, 0 to 1.
    pub vignette: EffectValue,
    /// Metres from the camera at which it has faded to nothing (0: none,
    /// it is whole however far).
    pub reach: f32,
}

impl VfxScreen {
    /// Its curves, each with its name.
    pub fn values(&self) -> [(&'static str, &EffectValue); 9] {
        [
            ("flash", &self.flash),
            ("blur", &self.blur),
            ("aberration", &self.aberration),
            ("lens", &self.lens),
            ("brightness", &self.brightness),
            ("contrast", &self.contrast),
            ("saturation", &self.saturation),
            ("invert", &self.invert),
            ("vignette", &self.vignette),
        ]
    }
}

/// How a mesh element turns to the camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VfxFacing {
    #[default]
    Fixed,
    /// Its spin and scale in the camera's frame, no rotation of its own.
    Camera,
    /// Its x along this direction of the element's, turned about that.
    Along(glam::Vec3),
}

impl VfxFacing {
    /// The turn of its own it has in the element.
    fn turn(self) -> glam::Mat4 {
        match self {
            VfxFacing::Along(d) => glam::Mat4::from_quat(og_core::math::quat_from_rotation_arc(
                glam::Vec3::X,
                d.normalize(),
            )),
            _ => glam::Mat4::IDENTITY,
        }
    }

    fn drawn(self) -> og_render_data::EffectFacing {
        match self {
            VfxFacing::Fixed => og_render_data::EffectFacing::Fixed,
            VfxFacing::Camera => og_render_data::EffectFacing::Camera,
            VfxFacing::Along(_) => og_render_data::EffectFacing::AboutX,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VfxKind {
    Emitter {
        id: String,
        seed: u32,
        /// Times its particles' brightness, over the effect's cycle.
        brightness: EffectValue,
    },
    Mesh {
        shape: VfxShape,
        effect: String,
        /// Along x, y and z, before `scale`.
        size: glam::Vec3,
        scale: EffectValue,
        /// Degrees per second about x, y, z.
        spin: glam::Vec3,
        color: [f32; 4],
        /// Its look where its effect material names none.
        look: FxLook,
        facing: VfxFacing,
    },
    Trail {
        effect: Option<String>,
        width: [f32; 2],
        lifetime: f32,
        color: [f32; 4],
        /// Optional colour at the trail's tail (fades linearly from `color` to `tail_color`).
        tail_color: Option<[f32; 4]>,
        /// How the trail draws when its effect material names no look.
        look: FxLook,
        /// Radius and turns per second about the element's y.
        orbit: [f32; 2],
        /// Metres per second up the element's y.
        rise: f32,
        /// How far under itself it looks for the ground it lies on (m); 0
        /// hangs in the air.
        ground: f32,
    },
    Beam {
        effect: Option<String>,
        to: glam::Vec3,
        width: f32,
        color: [f32; 4],
        /// How the beam draws when its effect material names no look.
        look: FxLook,
        /// Straight, or the way of lightning.
        path: og_render_data::BeamPath,
        /// Ends it at what it meets.
        contact: Option<VfxContact>,
    },
    Light {
        color: [f32; 3],
        intensity: EffectValue,
        distance: f32,
        /// How far auto exposure scales it (`FxLook::Emissive`).
        exposure_weight: f32,
        cast_shadow: bool,
    },
    Decal {
        /// Its image and its normal map (texture ids).
        texture: Option<String>,
        normal: Option<String>,
        normal_scale: f32,
        /// `[u0, v0, u1, v1]` of both.
        uv: [f32; 4],
        size: glam::Vec3,
        /// Seconds it fades out over at its end.
        fade: f32,
        color: [f32; 4],
        emissive: [f32; 3],
        /// How far auto exposure scales `emissive` (`FxLook::Emissive`).
        exposure_weight: f32,
        /// The surface's under it; negative keeps the surface's own.
        roughness: f32,
        metallic: f32,
        wet: bool,
        /// Degrees from the projection past which a surface is not covered.
        angle_fade: f32,
        /// Degrees about the projection, an instance's picked between them.
        turn: [f32; 2],
    },
    Glow {
        size: EffectValue,
        color: [f32; 4],
    },
    /// A lit, opaque object of the scene (it casts and takes shadows), which
    /// lasts as long as the element.
    Solid {
        shape: VfxShape,
        surface: VfxSurface,
        /// Along x, y and z, before `scale`.
        size: glam::Vec3,
        scale: EffectValue,
        /// Degrees per second about x, y, z.
        spin: glam::Vec3,
        /// Seconds it dissolves over at its end.
        fade: f32,
    },
    /// Pieces that fly, fall and come to rest.
    Debris(VfxDebris),
    /// Changes how the model the effect is on looks.
    Body(VfxBody),
    Shake {
        trauma: f32,
    },
    /// Stops the game's time (og.time.hitStop) for the element's life.
    HitStop,
    /// Runs the game's time at `pace` for the element's life, along a curve or
    /// at one pace.
    SlowMotion {
        pace: EffectValue,
    },
    Screen(VfxScreen),
    /// Moves the air, pushes bodies or fills the place with fog.
    Field(VfxField),
    /// Lands on what is between it and `to`, or on what it moves into.
    Contact {
        contact: VfxContact,
        to: Option<glam::Vec3>,
    },
    Sound {
        id: String,
        volume: f32,
        pitch: [f32; 2],
    },
    /// A flipbook sheet's first clip on a camera-facing sprite.
    Flipbook {
        id: String,
        /// Metres tall; the width follows the frame.
        size: f32,
        /// Covers the screen instead, under the HUD.
        fill: bool,
        /// Its width runs along this direction of the element's, and it turns
        /// about that to the camera; `None`, it faces the camera.
        along: Option<glam::Vec3>,
        color: [f32; 4],
        /// A glow adds (an additive sprite, exposed and tone mapped with
        /// the scene as light is); every other look is alpha blended and
        /// keeps the colours it was drawn in.
        look: FxLook,
    },
}

impl VfxKind {
    pub fn name(&self) -> &'static str {
        match self {
            VfxKind::Emitter { .. } => "emitter",
            VfxKind::Mesh { .. } => "mesh",
            VfxKind::Trail { .. } => "trail",
            VfxKind::Beam { .. } => "beam",
            VfxKind::Light { .. } => "light",
            VfxKind::Decal { .. } => "decal",
            VfxKind::Glow { .. } => "glow",
            VfxKind::Solid { .. } => "solid",
            VfxKind::Debris(_) => "debris",
            VfxKind::Body(_) => "body",
            VfxKind::Shake { .. } => "shake",
            VfxKind::HitStop => "hit-stop",
            VfxKind::SlowMotion { .. } => "slow-motion",
            VfxKind::Screen(_) => "screen",
            VfxKind::Field(f) => match f.what {
                VfxFieldKind::Wind { .. } => "wind",
                VfxFieldKind::Force { .. } => "force",
                VfxFieldKind::Fog { .. } => "fog",
                VfxFieldKind::Water { .. } => "water",
            },
            VfxKind::Contact { .. } => "contact",
            VfxKind::Sound { .. } => "sound",
            VfxKind::Flipbook { .. } => "flipbook",
        }
    }

    /// What it looks for on its way: a `contact`'s, or a beam's.
    pub fn contact(&self) -> Option<&VfxContact> {
        match self {
            VfxKind::Contact { contact, .. } => Some(contact),
            VfxKind::Beam { contact, .. } => contact.as_ref(),
            _ => None,
        }
    }

    /// The shape of a lit object, `None` for debris of its own stone.
    fn solid_shape(&self) -> Option<&VfxShape> {
        match self {
            VfxKind::Solid { shape, .. } => Some(shape),
            VfxKind::Debris(d) => d.shape.as_ref(),
            _ => None,
        }
    }
}

/// What an effect names, by kind of asset, for the cook to check and the
/// runtime to load.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VfxReferences {
    pub emitters: Vec<String>,
    pub effects: Vec<String>,
    pub models: Vec<String>,
    pub sounds: Vec<String>,
    pub flipbooks: Vec<String>,
    /// Decals' images and normal maps, solids' textures.
    pub textures: Vec<String>,
    /// The effects its contacts play.
    pub vfx: Vec<String>,
}

impl Vfx {
    pub fn references(&self) -> VfxReferences {
        let mut r = VfxReferences::default();
        let push = |v: &mut Vec<String>, id: &str| {
            if !v.iter().any(|x| x == id) {
                v.push(id.to_string());
            }
        };
        for e in &self.elements {
            if let Some(id) = e.kind.contact().and_then(|c| c.vfx.as_ref()) {
                push(&mut r.vfx, id);
            }
            match &e.kind {
                VfxKind::Emitter { id, .. } => push(&mut r.emitters, id),
                VfxKind::Mesh { shape, effect, .. } => {
                    push(&mut r.effects, effect);
                    if let VfxShape::Model(m) = shape {
                        push(&mut r.models, m);
                    }
                }
                VfxKind::Trail { effect, .. } | VfxKind::Beam { effect, .. } => {
                    if let Some(f) = effect {
                        push(&mut r.effects, f);
                    }
                }
                VfxKind::Body(b) => {
                    if let Some(f) = &b.effect {
                        push(&mut r.effects, f);
                    }
                }
                VfxKind::Sound { id, .. } => push(&mut r.sounds, id),
                VfxKind::Flipbook { id, .. } => push(&mut r.flipbooks, id),
                VfxKind::Decal {
                    texture, normal, ..
                } => {
                    for t in [texture, normal].into_iter().flatten() {
                        push(&mut r.textures, t);
                    }
                }
                VfxKind::Solid { surface, .. } | VfxKind::Debris(VfxDebris { surface, .. }) => {
                    if let Some(VfxShape::Model(m)) = e.kind.solid_shape() {
                        push(&mut r.models, m);
                    }
                    for t in [&surface.map, &surface.normal, &surface.arm]
                        .into_iter()
                        .flatten()
                    {
                        push(&mut r.textures, t);
                    }
                }
                VfxKind::Light { .. }
                | VfxKind::Glow { .. }
                | VfxKind::Shake { .. }
                | VfxKind::HitStop
                | VfxKind::SlowMotion { .. }
                | VfxKind::Field(_)
                | VfxKind::Contact { .. }
                | VfxKind::Screen(_) => {}
            }
        }
        r
    }

    /// Resolves any element `color_source` bindings against the active Look / Mood context.
    pub fn resolve_colors(&mut self, ctx: &LookColorContext) {
        for el in &mut self.elements {
            let Some(src) = el.color_source else {
                continue;
            };
            let rgba = src.resolve(ctx);
            let rgb = [rgba[0], rgba[1], rgba[2]];
            match &mut el.kind {
                VfxKind::Mesh { color, .. }
                | VfxKind::Trail { color, .. }
                | VfxKind::Beam { color, .. }
                | VfxKind::Decal { color, .. }
                | VfxKind::Glow { color, .. }
                | VfxKind::Flipbook { color, .. } => *color = rgba,
                VfxKind::Body(b) => b.color = rgba,
                VfxKind::Light { color, .. } => *color = rgb,
                VfxKind::Field(f) => {
                    if let VfxFieldKind::Fog { color, .. } = &mut f.what {
                        *color = rgb;
                    }
                }
                VfxKind::Emitter { .. }
                | VfxKind::Solid { .. }
                | VfxKind::Debris(_)
                | VfxKind::Shake { .. }
                | VfxKind::HitStop
                | VfxKind::SlowMotion { .. }
                | VfxKind::Screen(_)
                | VfxKind::Contact { .. }
                | VfxKind::Sound { .. } => {}
            }
        }
    }

    /// Serializes this effect as compact pretty JSON omitting default fields and float noise.
    pub fn to_compact_json(&self) -> Result<String, serde_json::Error> {
        compact::to_compact_json(self)
    }

    /// Parses compact JSON produced by [`Vfx::to_compact_json`].
    pub fn from_compact_json(text: &str) -> Result<Self, String> {
        compact::from_compact_json(text)
    }
}
