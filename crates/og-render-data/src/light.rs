//! The lights the renderer draws and `og bake lightmaps` traces, as data:
//! the directional light and the local lights (point, spot, rect), each
//! with its [`LightMobility`], and the falloff both evaluate (frame.wgsl's
//! `range_window`, `local_falloff` and `spot_cone` on the CPU).
//!
//! One description serves both: the frame draws what is not baked, and the
//! bake traces what the frame leaves to it (Unreal's light mobility). A
//! movable light is the frame's alone; a stationary one's bounce is
//! baked; a static one's direct light is baked too, and the frame leaves
//! it out while its scene's bake is drawn.

use glam::Vec3;

/// What the directional light's cascaded shadow maps must cover.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ShadowBounds {
    /// The world bounds of every submitted instance: cascades reach from the
    /// camera's near plane to the far side of those bounds, and every instance
    /// in them can cast.
    #[default]
    Auto,
    /// A sphere around `center` with `radius`: cascades reach to its far side
    /// and casters inside it are kept.
    Sphere { center: Vec3, radius: f32 },
}

/// How a light may change while the game runs, as Unreal's light
/// mobility: which of its light `og bake lightmaps` bakes and which the
/// frame draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightMobility {
    /// Moves or changes in any way: drawn whole every frame, never baked.
    Movable,
    /// Stays where it is (its colour and intensity may change): drawn every
    /// frame, the light it bounces baked.
    #[default]
    Stationary,
    /// Never moves or changes: its direct light is baked with its bounce,
    /// and while its scene's bake is drawn the frame leaves it out
    /// (unbaked, it draws as a stationary light).
    Static,
}

impl LightMobility {
    /// Whether `og bake lightmaps` bakes any of its light.
    pub fn baked(self) -> bool {
        self != LightMobility::Movable
    }
}

/// The sun: one directional light with three cascaded shadow maps. A scene
/// with several (a sun and a moon) draws the one `og_render::key_light` picks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectionalLight {
    /// Points from the scene towards the light (need not be normalized).
    pub direction_to_light: Vec3,
    /// Linear colour; the radiance is `color * intensity`.
    pub color: Vec3,
    pub intensity: f32,
    pub mobility: LightMobility,
    pub cast_shadows: bool,
    pub shadow_bounds: ShadowBounds,
    /// How far from the camera shadows reach (they fade out over the last
    /// tenth). The cascades cover the nearer of this and the far side of
    /// `shadow_bounds`, so a smaller distance means sharper shadows.
    pub max_shadow_distance: f32,
    /// The light's angular radius in degrees (0.27, the default, is the
    /// real sun's; 0 a point): its shadows' penumbra widens by its tangent
    /// per metre between caster and receiver (sharp where they touch),
    /// under the layered filter (`og_render::ShadowFilter::Layered`).
    pub angular_radius: f32,
    /// How much of the sun's light a cloud cover or the weather has
    /// scattered across the sky, 0 (a clear sky, the default) to 1 (an
    /// overcast): what is left of the beam then comes from a wide patch of
    /// cloud round the sun, so its shadow softens (up to a quarter metre of
    /// penumbra per metre behind the caster) and fades to 0.35 of
    /// its depth where the sky round the sun is open, as the rest of the
    /// scattered light reaches the shadow too (under a roof, however low,
    /// it stays shade). [`DirectionalLight::cover`] sets it.
    pub diffusion: f32,
    /// The share of the light its covers let through, 1 (the default)
    /// without one: `intensity` is already dimmed by it.
    /// [`DirectionalLight::cover`] sets it.
    pub beam: f32,
}

impl DirectionalLight {
    /// Dims the light under a cover that passes `beam` (0..1) of it, as
    /// clouds and the weather's air do (`og_render::Clouds::light_scene`,
    /// `og_render::WeatherLook::beam`): its intensity times `beam`, and the
    /// rest counted as scattered ([`DirectionalLight::diffusion`]), from
    /// none while the cover takes less than 15 % to all of it past 85 %
    /// (smoothly between). Two covers keep the greater diffusion.
    pub fn cover(&mut self, beam: f32) {
        let beam = beam.clamp(0.0, 1.0);
        self.intensity *= beam;
        self.beam *= beam;
        let t = ((1.0 - beam - 0.15) / 0.7).clamp(0.0, 1.0);
        self.diffusion = self.diffusion.max(t * t * (3.0 - 2.0 * t));
    }

    /// What the frame's shadows read of the light: its penumbra's width
    /// per metre between caster and receiver (the tangent of its angular
    /// radius, or the scattered light's wider, 0.25 at full
    /// [`DirectionalLight::diffusion`]), how much of the shadow's depth
    /// the scattered light fills in (0.65 at full diffusion), and the cone
    /// round the sun it comes from: the tangent of its half angle, 1 at
    /// full diffusion (within 45° lies half of what an even sky sheds on a
    /// surface facing it, sin² 45°), narrowing to none with it. Under a
    /// closed deck, where a thousandth of the beam is left, the sun and
    /// its shadow are too faint to see beside the sky, and none is filled.
    pub fn shadow_penumbra_and_fill(&self) -> (f32, f32, f32) {
        let d = self.diffusion.clamp(0.0, 1.0);
        let tan = self.angular_radius.clamp(0.0, 80.0).to_radians().tan();
        let seen = ((self.beam - 1e-3) / 3e-3).clamp(0.0, 1.0);
        (tan.max(0.25 * d), 0.65 * d * seen, d)
    }
}

impl Default for DirectionalLight {
    fn default() -> Self {
        DirectionalLight {
            // 40° elevation, side-lit: the L4 no-look cottage review's
            // cast shadows and vertical relief stay readable, unlike the
            // former high, near-camera key (Stream U round 3).
            direction_to_light: Vec3::new(0.8, 0.84, -0.6),
            color: Vec3::ONE,
            intensity: 3.0,
            mobility: LightMobility::Stationary,
            cast_shadows: true,
            shadow_bounds: ShadowBounds::Auto,
            max_shadow_distance: 200.0,
            angular_radius: 0.27,
            diffusion: 0.0,
            beam: 1.0,
        }
    }
}

/// The shape of a local light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    /// Shines in every direction (three.js `PointLight`).
    Point,
    /// A cone along `direction` (three.js `SpotLight`): `angle_degrees` is the
    /// half-angle of the outer cone, `penumbra` (0..1) the fraction of it over
    /// which the light fades out.
    Spot {
        direction: Vec3,
        angle_degrees: f32,
        penumbra: f32,
    },
    /// A rectangle of light (three.js `RectAreaLight`, `area.rs`): centred
    /// on `position`, spanning `±half_width` and `±half_height` (world
    /// vectors along its sides), emitting `color * intensity` as radiance
    /// along `-(half_width × half_height)`, and from its back as well when
    /// `two_sided`. Shaded with linearly transformed cosines; with
    /// `cast_shadows` it takes one tile of the shadow atlas (two when
    /// two-sided): a `og_render::RECT_SHADOW_FOV` view from its centre along
    /// its normal, its penumbra widening with the rectangle's size (area.rs).
    /// It fades to zero at `range` as the other lights do.
    Rect {
        half_width: Vec3,
        half_height: Vec3,
        two_sided: bool,
    },
}

/// A point, spot or rect light. A point or spot light's radiance at
/// distance `d` is `color * intensity / (d² + radius²)` ([`Self::falloff`])
/// within its cone ([`Self::cone`]); every kind fades smoothly to zero at
/// `range` ([`range_window`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightDesc {
    pub kind: LightKind,
    pub position: Vec3,
    /// Linear colour.
    pub color: Vec3,
    /// Luminous intensity (candela-like: the radiance at 1 m for radius zero).
    pub intensity: f32,
    /// The distance at which the light reaches zero.
    pub range: f32,
    /// Spherical source radius in metres. Zero preserves a punctual source.
    /// Falloff is softened by radius²; specular uses a representative point.
    pub radius: f32,
    /// Shadows from this light (tiles of the shadow atlas: six cube faces
    /// for a point light, one view for a spot, one a side for a rect). Of the
    /// shadowed lights in view, the `og_render::RenderInfo::shadowed_lights`
    /// (8) with the most radiance at the camera get them; the rest are
    /// counted in
    /// `og_render::FrameStats::shadowed_lights_dropped`.
    pub cast_shadows: bool,
    /// Whether what keeps the rain off a place keeps this light off it too
    /// (shadow_local.wgsl `sheltered`): for a light of the sky's too wide
    /// for shadows of its own. Without the weather's shelter map, or past
    /// it, the light goes through roofs.
    pub sheltered: bool,
    /// 1: a lamp, whose light is the scene's, and auto exposure brightens
    /// or darkens it with the rest. 0: an effect's, which auto exposure
    /// brightens only so far (frame.wgsl `metered_light`), so that in the
    /// dark it lights what is round it and does not burn it white.
    pub exposure_weight: f32,
    pub mobility: LightMobility,
}

impl Default for LightDesc {
    fn default() -> Self {
        LightDesc {
            kind: LightKind::Point,
            position: Vec3::new(0.0, 2.0, 0.0),
            color: Vec3::ONE,
            intensity: 10.0,
            range: 10.0,
            radius: 0.0,
            cast_shadows: false,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: LightMobility::Stationary,
        }
    }
}

impl LightDesc {
    /// A rect light (og.RectLight) centred on `position`, spanning
    /// `±half_width` and `±half_height`: its range is where it would light
    /// a white surface facing it at one hundredth of one (at least twice
    /// its diagonal, and 0.1 m).
    #[allow(clippy::too_many_arguments)]
    pub fn rect(
        position: Vec3,
        half_width: Vec3,
        half_height: Vec3,
        two_sided: bool,
        color: Vec3,
        intensity: f32,
        cast_shadows: bool,
        mobility: LightMobility,
    ) -> LightDesc {
        let intensity = intensity.max(0.0);
        let area = 4.0 * half_width.cross(half_height).length();
        let reach = (color.max_element().max(0.0) * intensity * area / 0.01).sqrt();
        LightDesc {
            kind: LightKind::Rect {
                half_width,
                half_height,
                two_sided,
            },
            position,
            color,
            intensity,
            range: reach
                .max((half_width + half_height).length() * 2.0)
                .max(0.1),
            radius: 0.0,
            cast_shadows,
            sheltered: false,
            exposure_weight: 1.0,
            mobility,
        }
    }

    /// Its radiance: colour times intensity.
    pub fn radiance(&self) -> Vec3 {
        self.color * self.intensity
    }

    /// A point or spot light's falloff at squared distance `d2` (frame.wgsl
    /// `local_falloff`): [`range_window`] over `d2 + radius²`.
    pub fn falloff(&self, d2: f32) -> f32 {
        range_window(d2, self.range) / (d2 + self.radius * self.radius)
    }

    /// The share of a spot light's cone along `l`, the unit direction
    /// towards the light (frame.wgsl `spot_cone`): 1 inside the inner cone,
    /// falling to 0 at the outer; 1 for the other kinds.
    pub fn cone(&self, l: Vec3) -> f32 {
        let LightKind::Spot {
            direction,
            angle_degrees,
            penumbra,
        } = self.kind
        else {
            return 1.0;
        };
        let (cos_outer, cos_inner) = spot_cone(angle_degrees, penumbra);
        let axis = direction.normalize_or(Vec3::NEG_Y);
        let t = (((-l).dot(axis) - cos_outer) / (cos_inner - cos_outer).max(1e-4)).clamp(0.0, 1.0);
        t * t
    }
}

/// How much of a local light reaches squared distance `d2` from it before
/// the inverse square (frame.wgsl `range_window`): Karis's window (UE4,
/// 2013), falling smoothly to 0 at `range`.
pub fn range_window(d2: f32, range: f32) -> f32 {
    let ratio = d2 / (range * range).max(1e-8);
    let w = (1.0 - ratio * ratio).clamp(0.0, 1.0);
    w * w
}

/// A spot light's cone (`angle_degrees` its outer half-angle, `penumbra`
/// the fraction it fades over): the cosines of its outer and inner
/// half-angles.
pub fn spot_cone(angle_degrees: f32, penumbra: f32) -> (f32, f32) {
    let outer = angle_degrees.clamp(0.1, 89.0).to_radians();
    let inner = outer * (1.0 - penumbra.clamp(0.0, 1.0));
    (outer.cos(), inner.cos())
}
