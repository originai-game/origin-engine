//! Scene instances, camera, lights and post effects.

use super::*;
use glam::Vec2;
pub use og_render_data::camera::{
    COC_SOURCE_CAPACITY, CocMix, CocSource, GateFit, PhysicalLens, WeightedCoc,
};

/// One object to draw: a mesh with a material at a world transform. Callers
/// submit instances one by one; the renderer batches all instances that share
/// a (mesh, material) pair and caster flag into one instanced draw per pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub mesh: MeshHandle,
    pub material: MaterialHandle,
    /// Local to world. Normals use the upper 3x3 directly, so keep scale
    /// uniform. Affine: the GPU reads the first three rows, the last is
    /// taken as (0, 0, 0, 1).
    pub transform: Mat4,
    /// The texture-array layer this instance's material samples
    /// ([`crate::StandardMaterial::mapArray`] and `normalMapArray`), in
    /// place of the material's `mapLayer` and `normalMapLayer`: variants of
    /// one material (tiles, skins) stay one batch, one draw. `None`: the
    /// material's layers. A material without array maps ignores it.
    pub material_layer: Option<u32>,
    /// Its own hit flash and tint on top of its material's look, carried in
    /// the instance record (one material, one draw, whatever each instance
    /// shows): a glTF model's instances share their materials.
    pub fx: InstanceFx,
    /// Drawn into the shadow maps (the sun's cascades and the shadowed
    /// local lights'). `false` keeps it out of every shadow pass while it
    /// still receives shadows: a lamp's own glass around its light, a glow
    /// card, a decal-like slab. [`RenderScene::add_instance`] casts.
    pub cast_shadows: bool,
    /// Darkened by the shadow maps. `false` lights it as if nothing stood
    /// between it and any light (the sun's cascades and every shadowed
    /// local light are not read for it), while it still casts as
    /// `cast_shadows` says: a glowing sign, a hero kept readable in a dark
    /// alley. Carried in the instance record (`instances.rs`), so it never
    /// splits a batch. [`RenderScene::add_instance`] receives.
    pub receive_shadows: bool,
    /// How far a foliage mesh ([`RenderScene::set_mesh_foliage`]) sways in
    /// [`RenderScene::wind`]: its wind strength times this (0: still, 1:
    /// the scene's wind). Carried in the instance record's layer word for
    /// runs without array maps (`instances.rs`); a mesh without foliage
    /// ignores it. [`RenderScene::add_instance`] keeps still.
    pub sway: f32,
}

/// An instance's own look, beside its transform in the instance record and
/// read by the lit shaders on every backend (pbr_fs.wgsl, physical.wgsl):
/// the hit flash mixes the lit colour towards `flash_color`, the tint
/// multiplies the material's base colour. Colours travel as 8 bits a
/// channel. `reveal` fades the instance in: the share of its pixels drawn,
/// picked by a screen-space dither in every pass that draws it (lit,
/// prepass and shadow), in 255 steps. [`InstanceFx::NONE`] (the default)
/// shades exactly as the material does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstanceFx {
    /// The hit flash, 0 to 1: the lit colour mixed towards `flash_color` by
    /// this much (0: none).
    pub flash: f32,
    /// The flash's linear colour.
    pub flash_color: Vec3,
    /// A linear colour, 0 to 1, multiplied with the material's base colour
    /// (white: none).
    pub tint: Vec3,
    /// Which object the outline pass takes it for: 0, its own (told
    /// from its transform); otherwise every instance with the same group
    /// is one object, lined round together and never along the seams
    /// between them (a fractured prop's chunks still bonded into one
    /// island). Folded to 255 ids, as transforms are.
    pub outline: u32,
    /// How much of it is drawn, 0 to 1 (1: whole, the default): a model
    /// fading in draws this share of its pixels, dithered in screen space
    /// (common.wgsl `dither_cut`), and casts its whole shadow from the
    /// half on (instance.wgsl `look_casts`). At 0 nothing of it is drawn, and the renderer makes the
    /// pipelines it will draw with on its compile workers meanwhile
    /// ([`crate::FrameStats::compiling_ahead`]): a producer that keeps it
    /// at 0 until that is false never stops a frame for them.
    /// Presentation only: the simulation never reads it.
    pub reveal: f32,
    /// Whether it fades out against another fading in (a cross-fade): its
    /// dither keeps exactly the pixels an instance with `reveal`
    /// `1 - reveal` and no `fade_out` cuts, so the pair draws each pixel
    /// once, the one or the other, and one of them casts (og-runtime's HLOD draws a
    /// proxy and the models it stands in for so). Read only while
    /// `reveal` is under 1.
    pub fade_out: bool,
    /// Cut by `reveal` in holes of about this size over its own surface (m),
    /// which stay where they opened as it moves, instead of by the screen's
    /// dither: a body burning away. 0: the dither. Read only while `reveal`
    /// is under 1; its shadow has the same holes.
    pub grain: f32,
    /// Main camera only: bits 0/1 select sightlines, bit 2 hides the subject.
    pub sightlines: u8,
    /// How much of its material's seam width it blends into the ground over,
    /// in fifteenths: 0 (the default) keeps its hard edge, 15 the whole width.
    pub seam: u8,
    /// How much of its material's seam width (of its first
    /// [`Self::JOIN_MOST`] metres) it runs into others over, in sevenths:
    /// where two that have it meet, each takes some of the other's look. 0
    /// (the default) keeps its hard edges.
    pub join: u8,
    /// What the weather and the water left on it, wherever it stands: one
    /// more than its record's place in [`crate::SceneObjects::worn`]. 0 (the
    /// default): as wet, snowed on and dusty as the ground there.
    pub worn: u16,
    /// Which rooms behind its window panes have a light on, a bit each of the
    /// low 24. They go dark while it flashes, whose colour takes their place.
    pub lit: u32,
}

/// What lies on a thing that moves ([`InstanceFx::worn`]), each 0 to 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Worn {
    /// How wet the rain left all of it.
    pub rain: f32,
    /// How wet the water it stood in left what is under `line`.
    pub dipped: f32,
    /// The line's height along the world's y, in the frame's coordinates.
    pub line: f32,
    /// The mud's line's height, as `line`'s.
    pub mud_line: f32,
    /// The snow on what faces up.
    pub snow: f32,
    pub dust: f32,
    /// The mud under its line, and how wet it is.
    pub mud: f32,
    pub mud_wet: f32,
    pub wheels: Wheels,
}

/// The wheels under a thing that throw what lies on it over it, in the frame's
/// coordinates: behind each and over its tail most of all (pbr.wgsl
/// `wheels_reach`). The default has none: all of it is as dirty.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Wheels {
    /// The middle of the rearmost axle.
    pub rear: [f32; 3],
    /// How far before it the first one is.
    pub base: f32,
    /// The way it drives, a unit vector.
    pub ahead: [f32; 3],
    /// How far to either side of the middle they are.
    pub half_track: f32,
    /// Its own up, a unit vector.
    pub up: [f32; 3],
    /// Their radius; 0: it has none.
    pub radius: f32,
}

impl InstanceFx {
    /// The most of an object's height the ground climbs ([`Self::seam`]): a
    /// pebble or a kerb is not buried in it, whatever its material's
    /// `seamWidth`.
    pub const SEAM_OF_HEIGHT: f32 = 0.25;
    /// A seam lower than this (m) is none: what rises so little (gravel, a
    /// fallen leaf) lies on the ground and would only vanish in it.
    pub const SEAM_LEAST: f32 = 0.01;
    /// The farthest (m) from their line two objects blend
    /// ([`Self::join`]; common.wgsl `join_bits`).
    pub const JOIN_MOST: f32 = 0.32;

    /// No flash, a white tint: the material's own look.
    pub const NONE: InstanceFx = InstanceFx {
        flash: 0.0,
        flash_color: Vec3::ONE,
        tint: Vec3::ONE,
        outline: 0,
        reveal: 1.0,
        fade_out: false,
        grain: 0.0,
        sightlines: 0,
        seam: 0,
        join: 0,
        worn: 0,
        lit: 0,
    };

    /// [`Self::reveal`] as the GPU reads it: how much is hidden, in 255
    /// steps (0: whole). A model that is not whole is drawn apart from
    /// those that are (`instances.rs`: its run keeps the discard).
    pub(crate) fn hidden_steps(&self) -> u32 {
        if self.reveal.is_finite() {
            ((1.0 - self.reveal.clamp(0.0, 1.0)) * 255.0 + 0.5) as u32
        } else {
            0
        }
    }

    /// Whether it is cut by its own surface now ([`Self::grain`]).
    pub(crate) fn dissolving(&self) -> bool {
        self.grain > 0.0 && self.hidden_steps() != 0
    }

    /// Whether what it draws goes by the place on its own mesh at rest: it
    /// carries its own weather, or it is dissolving. Such a run draws from the
    /// mesh's own vertices (`instances::Run::worn`).
    pub(crate) fn own_place(&self) -> bool {
        self.worn != 0 || self.dissolving()
    }

    /// [`Self::hidden_steps`] with [`Self::fade_out`] in bit 8 (set only
    /// while some of it is hidden): what the instance record carries
    /// (instance.wgsl `look_hidden_steps`).
    pub(crate) fn hidden_bits(&self) -> u32 {
        match self.hidden_steps() {
            0 => 0,
            steps => steps | (u32::from(self.fade_out) << 8),
        }
    }
}

impl Default for InstanceFx {
    fn default() -> Self {
        InstanceFx::NONE
    }
}

/// How a [`Camera`] projects the world onto the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Perspective with a vertical field of view in degrees.
    Perspective { fov_y_degrees: f32 },
    /// Physical or blended perspective, with a shifted sensor window.
    /// Positive shift moves the viewed window right/up, not the pose.
    PerspectiveShifted { fov_y_degrees: f32, shift: Vec2 },
    /// Orthographic: `height` world units fill the target vertically; the
    /// width follows the target's aspect ratio. The 2D camera mode.
    Orthographic { height: f32 },
}

impl Projection {
    /// The projection on a target `aspect` wide per unit tall, depth `near`
    /// to `far` onto 0..1 (og-core's [`og_core::math::perspective`] and
    /// [`og_core::math::orthographic`]): what the frame, the shadow
    /// cascades and the debug labels project with.
    pub fn matrix(&self, aspect: f32, near: f32, far: f32) -> glam::Mat4 {
        match *self {
            Projection::Perspective { fov_y_degrees } => {
                og_core::math::perspective(fov_y_degrees.to_radians(), aspect, near, far)
            }
            Projection::PerspectiveShifted {
                fov_y_degrees,
                shift,
            } => {
                let (s, c) = og_core::math::sin_cos(fov_y_degrees.to_radians() * 0.5);
                og_core::math::perspective_shifted(c / s, aspect, near, far, shift)
            }
            Projection::Orthographic { height } => {
                let h = height.abs().max(1e-6) * 0.5;
                og_core::math::orthographic(h * aspect, h, near, far)
            }
        }
    }
}

impl Default for Projection {
    fn default() -> Self {
        Projection::Perspective {
            fov_y_degrees: 50.0,
        }
    }
}

/// How bright the HDR image is made before tonemapping. One EV is one stop:
/// +1 doubles the image, -1 halves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exposure {
    /// A fixed exposure: the image is multiplied by `2^ev` (0 leaves it as lit).
    Manual { ev: f32 },
    /// Metered from the frame and the light on its visible surfaces: the
    /// mean luminance ([`PostEffects::exposure_meter`], mostly what a
    /// middle-grey surface would reflect there) is brought to the key
    /// that suits the light the eye adapts to (fullscreen.wgsl
    /// `metered_key`: 0.15 in a lit interior, rising to 0.33 in a clear noon
    /// and falling under 30 cd/m² to 0.045 by a candle's light and darker, so
    /// a noon is brighter than a room and a night darker), then
    /// `compensation` is added and the
    /// result is clamped to `min_ev..=max_ev`.
    ///
    /// With both speeds 0 that is the exposure: it reads only the current
    /// frame, so the same frame always gets the same exposure. Otherwise
    /// the exposure adapts over time like an eye: it moves towards the
    /// metered one at `adapt_speed_up` EV per second while rising (the
    /// view got darker) and `adapt_speed_down` while falling (it got
    /// brighter), easing into it over its last 1.5 stops (an
    /// exponential approach, so it settles without a visible stop and a
    /// meter that wavers by a fraction of a stop is followed only in part);
    /// a speed of 0 is instant in its direction. Time is
    /// the scene's ticks ([`crate::RenderScene::tick`] over
    /// [`crate::RenderScene::tick_rate`]) since the previous adapted frame,
    /// never the wall clock, so the same ticks give the same frames; the
    /// first adapted frame (or one whose tick went back) starts at the
    /// metered exposure. The adapted exposure is renderer state that
    /// [`crate::Renderer::save_state`] and [`crate::Renderer::restore_state`]
    /// carry across a world snapshot.
    Auto {
        compensation: f32,
        min_ev: f32,
        max_ev: f32,
        adapt_speed_up: f32,
        adapt_speed_down: f32,
    },
}

impl Exposure {
    /// A manual exposure from a linear multiplier (`linear(0.8)` scales the
    /// image by 0.8).
    pub fn linear(multiplier: f32) -> Exposure {
        Exposure::Manual {
            ev: multiplier.max(1e-12).log2(),
        }
    }

    /// The adaptation speeds (EV per second up, down) when this exposure
    /// adapts over time: auto with either speed above 0.
    pub fn adaptation(self) -> Option<(f32, f32)> {
        match self {
            Exposure::Auto {
                adapt_speed_up: up,
                adapt_speed_down: down,
                ..
            } if up > 0.0 || down > 0.0 => Some((up.max(0.0), down.max(0.0))),
            _ => None,
        }
    }
}

/// The stops over which an adapting exposure ([`Exposure::Auto`]) eases
/// into the metered one: farther it moves at its speed, nearer at its speed
/// times the share of these stops left (exposure.wgsl `fs_adapt`).
pub(crate) const ADAPT_EASE_EV: f32 = 1.5;

impl Default for Exposure {
    /// Auto exposure as a game gets it (the API's RenderSettings defaults):
    /// no compensation, metered within -10..=24 EV (a stop short of what
    /// a clear moonless night's light asks: starlight stays darker than
    /// moonlight), rising at 1 EV a second
    /// when the view darkens and falling at 3 when it brightens (an eye
    /// adapts to the light faster than to the dark).
    fn default() -> Self {
        Exposure::Auto {
            compensation: 0.0,
            min_ev: -10.0,
            max_ev: 24.0,
            adapt_speed_up: 1.0,
            adapt_speed_down: 3.0,
        }
    }
}

/// A camera looking from `position` at `target` (right-handed, y up by
/// default, depth 0..1). The aspect ratio is the render target's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub projection: Projection,
    pub near: f32,
    pub far: f32,
    pub exposure: Exposure,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            position: Vec3::new(0.0, 2.0, 6.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            projection: Projection::default(),
            near: 0.1,
            far: 1000.0,
            exposure: Exposure::default(),
        }
    }
}

impl Camera {
    /// The 2D camera: orthographic, looking down -z at `center` on the z = 0
    /// plane, `height` world units tall, y up. Sprites and text at z = 0 face it.
    pub fn orthographic_2d(center: glam::Vec2, height: f32) -> Camera {
        Camera {
            position: center.extend(100.0),
            target: center.extend(0.0),
            up: Vec3::Y,
            projection: Projection::Orthographic { height },
            near: 0.0,
            far: 200.0,
            exposure: Exposure::default(),
        }
    }
}

pub use og_render_data::light::{
    DirectionalLight, LightDesc, LightKind, LightMobility, ShadowBounds,
};

/// The directional light a frame draws from several ([`key_light`]).
#[derive(Clone, Debug, PartialEq)]
pub struct KeyLight {
    pub light: DirectionalLight,
    /// The candidate (an index into the slice) it is, the brighter of two
    /// handing over: its shadow settings are the drawn light's.
    pub source: usize,
    /// The candidate blended in with it while the two hand over.
    pub blended: Option<usize>,
    /// `source`'s share of the drawn light: 1 out of a handover, down to
    /// 0.5 where the two are equal (`blended` has the rest).
    pub weight: f32,
    /// The lights (indices into the slice) left out of the drawn one while
    /// they shine with at least a quarter of its radiance.
    pub left_out: Vec<usize>,
}

impl KeyLight {
    /// Candidate `i`'s share of the drawn light: 0 for one left out.
    pub fn share(&self, i: usize) -> f32 {
        if i == self.source {
            self.weight
        } else if Some(i) == self.blended {
            1.0 - self.weight
        } else {
            0.0
        }
    }
}

/// The one directional light a frame draws (its cascades, the sky's sun,
/// the clouds' and the weather's cover all follow it) from the scene's
/// several, as Unity's main light: the brightest by radiance (intensity
/// times the colour's luminance), ties to the earlier. Two within 1.5× of
/// each other hand over: from where the brighter has 60 % of their
/// radiance to where they are equal, the drawn light's direction, colour
/// and intensity blend towards the other's, dimmed by how far apart the two
/// point (opposite ones dim to nothing at the crossing, as og.DayNight's
/// sun and moon do), so a sun rising as the moon fades turns the light and
/// its shadows round without a jump. The shadow settings are the
/// brighter's. A pure function of the lights; `None` without one.
pub fn key_light(lights: &[DirectionalLight]) -> Option<KeyLight> {
    // The relative difference of the two brightest below which they blend.
    const HANDOVER: f32 = 0.2;
    let radiance = |l: &DirectionalLight| {
        (l.intensity * l.color.dot(Vec3::new(0.2126, 0.7152, 0.0722))).max(0.0)
    };
    let mut order: Vec<usize> = (0..lights.len()).collect();
    // Stable: equal lights keep their order.
    order.sort_by(|&a, &b| radiance(&lights[b]).total_cmp(&radiance(&lights[a])));
    let (&first, rest) = order.split_first()?;
    let (a, ra) = (lights[first], radiance(&lights[first]));
    let mut light = a;
    let (mut blended, mut weight) = (None, 1.0);
    if let Some(&second) = rest.first() {
        let (b, rb) = (lights[second], radiance(&lights[second]));
        let q = if ra + rb > 0.0 {
            (ra - rb) / (ra + rb)
        } else {
            1.0
        };
        let t = (q / HANDOVER).clamp(0.0, 1.0);
        // The brighter's weight: a half where they are equal.
        let w = 0.5 + 0.5 * t * t * (3.0 - 2.0 * t);
        if w < 1.0 {
            (blended, weight) = (Some(second), w);
            let towards =
                |l: &DirectionalLight| l.direction_to_light.try_normalize().unwrap_or(Vec3::Y);
            let v = towards(&a) * w + towards(&b) * (1.0 - w);
            let reach = v.length();
            light.direction_to_light = if reach > 1e-6 { v / reach } else { towards(&a) };
            let intensity = a.intensity * w + b.intensity * (1.0 - w);
            if intensity > 0.0 {
                light.color =
                    (a.color * a.intensity * w + b.color * b.intensity * (1.0 - w)) / intensity;
            }
            light.intensity = intensity * reach;
        }
    }
    let left_out = rest[usize::from(blended.is_some())..]
        .iter()
        .copied()
        .filter(|&i| radiance(&lights[i]) > 0.0 && radiance(&lights[i]) >= 0.25 * ra)
        .collect();
    Some(KeyLight {
        light,
        source: first,
        blended,
        weight,
        left_out,
    })
}

pub use crate::shadows::MAX_SHADOWED_LIGHTS;
pub use og_render_data::clusters::MAX_LIGHTS;

/// What fills the pixels no geometry covers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Background {
    /// The environment's sky, the default: its map where one is set
    /// ([`SceneLighting::environment_map`]); without one, the procedural
    /// sky ([`Environment::sky`]) drawn per pixel, as
    /// [`Background::Procedural`] draws it ([`SceneLighting::background`]).
    #[default]
    Sky,
    /// A flat linear HDR colour (exposed and tonemapped like the scene).
    Color(Vec3),
    /// The procedural sky ([`Environment::sky`]) drawn per pixel: its air,
    /// sun, moon and stars, the clouds and the aurora in it, and its air
    /// between the eye and the scene. Without an environment map the
    /// image-based light and the reflections' fallback follow this sky
    /// live, clouds included (`sky_capture.rs`). Stars are drawn here only.
    Procedural,
}

impl SceneLighting {
    /// The background as the frame draws it: [`Background::Sky`] without
    /// an environment map is [`Background::Procedural`]; any other is
    /// itself.
    pub fn background(&self) -> Background {
        match self.environment.background {
            Background::Sky if self.environment_map.is_none() => Background::Procedural,
            background => background,
        }
    }
}

/// The sky cube drawn on a dome with a flat ground under it instead of at
/// infinity, as three.js `GroundedSkybox`: an environment photographed
/// `height` above the ground shows that ground where it lies, so objects
/// stand on it rather than float over a horizon. The dome's radius is
/// `radius`; its ground disc is where the dome would pass under the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundProjection {
    /// How far above the ground the map was taken (metres, above 0).
    pub height: f32,
    /// The dome's radius (metres, larger than `height`).
    pub radius: f32,
    /// The ground point under where the map was taken (the dome's centre
    /// is `height` above it).
    pub center: Vec3,
    /// How dark the ground takes the shadows of what stands on it, 0 to 1:
    /// the sun's (the cascades) and the share of the map's light they hide
    /// (the ground's height map, `ground_heights.rs`), the ground drawn times the
    /// light it gets with them over the light it would get without them
    /// (Debevec's differential rendering, as Blender's shadow catcher).
    /// 0 draws the ground as photographed.
    pub shadows: f32,
}

impl Default for GroundProjection {
    fn default() -> Self {
        GroundProjection {
            height: 15.0,
            radius: 100.0,
            center: Vec3::ZERO,
            shadows: 1.0,
        }
    }
}

impl GroundProjection {
    /// The frame's `env_dome` (frame.wgsl `dome_lookup`, read by the sky
    /// pass and by every reflection of the environment): xyz the dome's
    /// centre (the frame's coordinates), w its height above the ground, then
    /// (radius, 0, 0, 0); all zero (no dome) without a positive height and
    /// a finite radius past it.
    pub(crate) fn gpu(this: Option<GroundProjection>) -> [[f32; 4]; 2] {
        match this.filter(|g| g.height > 0.0 && g.radius > g.height && g.radius.is_finite()) {
            Some(g) => [
                (g.center + Vec3::Y * g.height).extend(g.height).to_array(),
                [g.radius, 0.0, 0.0, 0.0],
            ],
            None => [[0.0; 4]; 2],
        }
    }
}

/// The sky pass's uniform (sky.wgsl `SkyParams`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SkyParams {
    /// x: -1 for a solid colour, 1 when the background is an environment map drawn from its own
    /// cube at its full size (`map_cube`), y: the blurriness's prefiltered
    /// level (0: sharp), z: the map's background intensity, w: the blended
    /// map's weight.
    pub look: [f32; 4],
    /// (cos, sin) of the map's turn about +y, tone-mapped share, unused;
    /// or RGB for a solid-colour background.
    pub turn: [f32; 4],
    /// xy: box-mip blur biases for the two authored backgrounds;
    /// zw: whether each map has authored box mips instead of GGX levels.
    pub authored: [f32; 4],
    /// x: baked Sky-View LUT altitude (km, negative: unavailable),
    /// y: the frame tick it is valid for. A sliced capture's older
    /// snapshot marches its own sky rather than reading today's LUT.
    pub lut: [f32; 4],
}

/// The map the sky pass draws as the background: its turn, its
/// background intensity and the drawn weight of the map it blends towards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SkyMap {
    pub rotation: f32,
    pub scale: f32,
    pub blend: f32,
    /// Tone-mapped share of the background (0 for an authored LDR sky).
    pub tone_mapped: f32,
    /// Each map's authored box-mip count, or 0 for an HDR/lighting cube.
    pub background_levels: [u32; 2],
}

impl SkyParams {
    /// `env`'s background as the sky pass draws it: `map` the environment
    /// map drawn (none: the sky cube).
    pub(crate) fn new(env: &Environment, map: Option<SkyMap>) -> SkyParams {
        let blur = if env.background_blurriness.is_finite() {
            env.background_blurriness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // The blurriness is the roughness of the prefiltered level read:
        // the level of a map's cube.
        let level = crate::ibl::prefilter_lod(blur);
        if let Background::Color(color) = env.background {
            return SkyParams {
                look: [-1.0, 0.0, 1.0, 0.0],
                turn: color.extend(0.0).to_array(),
                authored: [0.0; 4],
                lut: [-1.0, 0.0, 0.0, 0.0],
            };
        }
        match map {
            Some(m) => SkyParams {
                look: [1.0, level, m.scale, m.blend],
                turn: [m.rotation.cos(), m.rotation.sin(), m.tone_mapped, 0.0],
                authored: [
                    blur * m.background_levels[0].saturating_sub(1) as f32,
                    blur * m.background_levels[1].saturating_sub(1) as f32,
                    u32::from(m.background_levels[0] > 0) as f32,
                    u32::from(m.background_levels[1] > 0) as f32,
                ],
                lut: [-1.0, 0.0, 0.0, 0.0],
            },
            // The procedural sky reads the reflection atlas at the
            // blurriness's roughness (sky.wgsl).
            None => SkyParams {
                look: [0.0, blur, 1.0, 0.0],
                turn: [1.0, 0.0, 0.0, 0.0],
                authored: [0.0; 4],
                lut: [-1.0, 0.0, 0.0, 0.0],
            },
        }
    }
}

/// Environment lighting and background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    /// The procedural sky: what the background draws without a map, and
    /// what the image-based light is made from without one.
    pub sky: crate::ProceduralSky,
    /// Strength of the image-based (ambient) light.
    pub intensity: f32,
    pub background: Background,
    /// How blurred the sky cube is where it is drawn behind the scene, as
    /// three.js `scene.backgroundBlurriness`: the roughness of the
    /// prefiltered (GGX) level the light already reads that is drawn, 0
    /// sharp to 1 the roughest; the light is unchanged. For
    /// [`Background::Sky`].
    pub background_blurriness: f32,
    /// The sky cube drawn on a grounded dome ([`GroundProjection`]); `None`
    /// at infinity. For [`Background::Sky`].
    pub ground: Option<GroundProjection>,
}

impl Default for Environment {
    fn default() -> Self {
        Environment {
            sky: crate::ProceduralSky::default(),
            intensity: 1.0,
            background: Background::Sky,
            background_blurriness: 0.0,
            ground: None,
        }
    }
}

/// The tonemapping curve from linear HDR to the display range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tonemap {
    /// ACES (the fitted curve).
    Aces,
    /// None: the exposed linear colour is clamped to 0..1. With exposure 0 EV,
    /// sprite and text colours come out exactly as authored (the 2D choice).
    None,
    /// AgX (Troy Sobotka's; the polynomial fit and Rec.2020 inset and outset
    /// that Blender 4, Filament and three.js `AgXToneMapping` use) with the
    /// look of [`PostEffects::agx`]: highlights that desaturate towards
    /// white instead of skewing hue, and saturated lights that keep their
    /// hue further up than under ACES. The default.
    #[default]
    Agx,
    /// Khronos PBR Neutral (three.js `NeutralToneMapping`): colours whose
    /// brightest channel stays under 0.76 pass through, less the 0.04 of a
    /// dielectric's reflection (so a white-lit base colour shows as
    /// authored), and only brighter ones roll off towards 1, desaturating
    /// to white. For product shots and saturated stylised colour, where
    /// ACES's contrast and hue shifts are unwanted.
    Neutral,
}

/// The look on the AgX curve (tonemap.wgsl `agx_look`), applied in its log
/// space, so highlights still go to white. Middle grey stays where it is at
/// any contrast. 1 and 1 are AgX alone, as flat and grey as a log image;
/// 1.35 and 1.4 are Blender's Punchy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgxLook {
    /// The power on the curve's output, 0.5 to 2.
    pub contrast: f32,
    /// The chroma's scale around the luminance, 0 (grey) to 2.
    pub saturation: f32,
}

impl Default for AgxLook {
    /// Mid-tones as saturated as the light they show: a skin or a leaf
    /// keeps the chroma it has in the scene.
    fn default() -> Self {
        AgxLook {
            contrast: 1.15,
            saturation: 1.15,
        }
    }
}

/// How a night looks under auto exposure (post.wgsl `night_vision`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NightLook {
    /// The colour everything fades into, whatever its brightness.
    pub color: Vec3,
    /// How far shade sinks below what the moon lights, 0..1.
    pub depth: f32,
}

impl Default for NightLook {
    fn default() -> Self {
        NightLook {
            color: Vec3::new(0.78, 0.9, 1.15),
            depth: 0.0,
        }
    }
}

impl NightLook {
    /// The colour at luminance 1, then the depth.
    pub(crate) fn uniform(self) -> [f32; 4] {
        let light = self.color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        (self.color / light.max(1e-4)).extend(self.depth).to_array()
    }
}

/// Bloom: light above a threshold bleeds into its surroundings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloom {
    /// Brightness (after exposure) where bloom starts; 1.0 is display white.
    pub threshold: f32,
    /// Softens the threshold over `threshold ± knee` (0 = a hard cut).
    pub knee: f32,
    /// How much of the blurred light is added back.
    pub intensity: f32,
}

impl Default for Bloom {
    fn default() -> Self {
        Bloom {
            threshold: 1.0,
            knee: 0.5,
            intensity: 0.3,
        }
    }
}

/// Post-processing around the lit image. `None` turns an effect off (no
/// pass recorded). The default is the frame a game gets when it sets
/// nothing (the API's RenderSettings, PostEffects and GlobalIllumination at
/// their defaults in a 3D project; og-runtime's `default_look` test holds
/// the two equal): bloom, ambient occlusion, screen-space reflections and
/// screen-space and probe global illumination on, at their own defaults,
/// under AgX; every other effect off. [`crate::RenderScene::flat`] is a 2D
/// project's. Exposure belongs to the [`Camera`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostEffects {
    /// `None` turns bloom off (no passes run).
    pub bloom: Option<Bloom>,
    pub tonemap: Tonemap,
    /// The look under [`Tonemap::Agx`].
    pub agx: AgxLook,
    pub night: NightLook,
    /// Screen-space ambient occlusion (GTAO / SSAO).
    pub ao: Option<AmbientOcclusion>,
    /// Outlines for every opaque surface (materials can set their own).
    pub outline: Option<Outline>,
    pub depth_of_field: Option<DepthOfField>,
    pub motion_blur: Option<MotionBlur>,
    /// Lens flare after bloom (`None`: off, no pass recorded).
    pub lens_flare: Option<crate::LensFlare>,
    /// The 2D glow buffer (sprites with [`SpriteFx::glow`]).
    pub glow: Option<Glow>,
    pub color_grading: Option<ColorGrading>,
    /// Colour adjustments after the grading (baked with its table).
    pub color_adjust: Option<crate::ColorAdjust>,
    pub vignette: Option<Vignette>,
    pub chromatic_aberration: Option<ChromaticAberration>,
    /// Barrel or pincushion distortion (a pass after the stylisation
    /// passes that read the depth).
    pub lens_distortion: Option<crate::LensDistortion>,
    /// A zoom, spin or directional blur of the lit frame (an HDR pass
    /// after motion blur).
    pub screen_blur: Option<crate::ScreenBlur>,
    /// Rain on the lens (`None`: a dry lens, no pass recorded).
    pub lens_rain: Option<crate::LensRain>,
    pub film_grain: Option<FilmGrain>,
    /// Contrast-adaptive sharpening of the display image (three.js-style CAS
    /// over the graded, sRGB-encoded colour), its strength 0 to 1.
    pub sharpen: Option<f32>,
    /// A full-screen hit flash.
    pub flash: Option<ScreenFlash>,
    /// Screen-space reflections (`None`: off).
    pub ssr: Option<crate::ScreenSpaceReflections>,
    /// Global illumination: light bounced through the whole scene and the
    /// sky occluded by it, from the irradiance field's probes traced round
    /// the camera in software (`gi_probes.rs`), with the screen's
    /// near-field bounce over it where the quality draws it (`ssgi.rs`;
    /// `None`: off).
    pub gi: Option<crate::GlobalIllumination>,
    /// What auto exposure ([`Exposure::Auto`]) meters.
    pub exposure_meter: ExposureMeter,
}

impl Default for PostEffects {
    fn default() -> Self {
        PostEffects {
            bloom: Some(Bloom::default()),
            tonemap: Tonemap::default(),
            agx: AgxLook::default(),
            night: NightLook::default(),
            ao: Some(AmbientOcclusion::default()),
            outline: None,
            depth_of_field: None,
            motion_blur: None,
            lens_flare: None,
            glow: None,
            color_grading: None,
            color_adjust: None,
            vignette: None,
            chromatic_aberration: None,
            lens_distortion: None,
            screen_blur: None,
            lens_rain: Some(crate::LensRain { amount: 1.0 }),
            film_grain: None,
            sharpen: None,
            flash: None,
            ssr: Some(crate::ScreenSpaceReflections::default()),
            gi: Some(crate::GlobalIllumination::default()),
            exposure_meter: ExposureMeter::default(),
        }
    }
}

/// What auto exposure meters ([`PostEffects::exposure_meter`]): the mean
/// luminance of the frame's pixels, each weighted by its place, over
/// the part of their weight between `low` and `high`, darkest first. A
/// window of 0.1 to 0.95 leaves the darkest tenth and the brightest
/// twentieth out, so a muzzle flash or the sun's disc does not darken the
/// frame; a centre weight meters the middle of the frame more than its
/// edges, where a game's subject is, so a wide sky along the top counts
/// for less. The default leaves the darkest tenth and the brightest
/// twentieth out and halves the edges' weight. The compute meter and the fragment one (shaders/exposure_meter.wgsl)
/// take the same mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExposureMeter {
    /// The darkest share of the weight left out, 0 to 1.
    pub low: f32,
    /// Where the brightest share left out starts, `low` to 1.
    pub high: f32,
    /// How much less the edges count than the middle, 0 (alike) to 1 (the
    /// edges' midpoints and the corners not at all), falling with the
    /// square of the distance from the middle.
    pub centre: f32,
    /// The share (0 to 1) of log luminance metered on visible middle-grey
    /// surfaces under their local illumination, or at the eye when no
    /// surfaces are sampled. The frame meter takes over where emitters
    /// outshine a white scene and its background. Default 0.7.
    pub incident: f32,
    /// How far the day seen from under a roof is brought down to the room
    /// (0 to 1: glare.wgsl). Default 1.
    pub outside: f32,
}

impl Default for ExposureMeter {
    fn default() -> Self {
        ExposureMeter {
            low: 0.1,
            high: 0.95,
            centre: 0.5,
            incident: 0.7,
            outside: 1.0,
        }
    }
}

impl ExposureMeter {
    /// The window as the meters take it: `low` and `high` within 0 and 1;
    /// one that holds nothing (`high` not past `low`) takes the whole
    /// frame.
    pub fn window(self) -> (f32, f32) {
        let fraction = |f: f32, or: f32| if f.is_finite() { f.clamp(0.0, 1.0) } else { or };
        let (low, high) = (fraction(self.low, 0.0), fraction(self.high, 1.0));
        if high > low { (low, high) } else { (0.0, 1.0) }
    }
}

impl PostEffects {
    /// The colour adjustments that change something: the tonemap then
    /// samples their baked table instead of the grading's.
    pub(crate) fn adjust(&self) -> Option<crate::ColorAdjust> {
        self.color_adjust.filter(|a| !a.is_identity())
    }
}

pub use og_render_data::DebugView;
