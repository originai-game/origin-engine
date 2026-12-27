//! A body of water as the scene hands it to the renderer ([`WaterBody`]):
//! what every body shares (its medium, its foam, its caustics, how it
//! reflects, its view from below, how strongly what moves in it disturbs
//! it) and its form ([`WaterForm`]): an open sea, a lake or a river. The
//! form decides the geometry and the sources of waves and foam; the
//! shading, the wave composer and the foam field are the same for all.

use super::medium::WaterOptics;
use crate::particles::InternalSystem;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

/// One body of water. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterBody {
    /// World from the body's frame: a sea's and a rectangular lake's
    /// surface at rest lies on local y = 0 (level: the frame's rotation
    /// turns only about y), a lake's outline mesh is drawn in it. A river's
    /// course and a lake outline's field are the tick's records, in the
    /// scene's frame (`RenderScene::rebase` moves them).
    pub transform: Mat4,
    /// What the water absorbs and scatters of each colour per metre
    /// ([`super::medium::WaterMedium::optics`] or the scene's own).
    pub optics: WaterOptics,
    /// Linear colour of its foam.
    pub foam_color: Vec3,
    /// How much foam every source lays down (0: none, 1: as nature does).
    pub foam: f32,
    /// How deep the body reaches under its surface where nothing below
    /// says (m): where the eye counts as under it.
    pub depth: f32,
    /// How strongly its waves focus the sun on what lies under it
    /// (0: none). The frame's caustics follow the nearest body with them.
    pub caustics: f32,
    /// How it mirrors the scene.
    pub reflection: WaterReflection,
    /// With the eye under its surface the frame shows the view from below
    /// (its fog, the sun's shafts, Snell's window); false: the eye sees the
    /// surface's underside as from above.
    pub underwater: bool,
    /// How strongly the bodies cutting it raise waves and foam that are
    /// drawn (bow waves, wakes, splashes; 0: none).
    pub disturbance: f32,
    /// How high what falls in throws it up (1: as nature does; 0: not at all).
    pub splash: f32,
    /// How high over its level its shore is still wet from when it stood
    /// higher (m); a river's course has its own.
    pub soaked: f32,
    /// Its form: the geometry and the sources of its waves and foam.
    pub form: WaterForm,
    /// og.WaterSurface's height field over the body (a [`LakeForm`] with a
    /// rectangular outline draws it as the displacement of its surface).
    pub heights: Option<WaterHeights>,
    /// The bodies that cut it in its last ticks: what stirs the
    /// disturbance the renderer draws.
    pub wakes: Option<Arc<WaterWakes>>,
}

impl Default for WaterBody {
    /// A pond of the default lake: 16 m square, fresh water.
    fn default() -> Self {
        WaterBody {
            transform: Mat4::IDENTITY,
            optics: super::medium::WaterMedium::Lake.optics(),
            foam_color: Vec3::new(0.95, 0.97, 1.0),
            foam: 1.0,
            depth: 10.0,
            caustics: 1.0,
            reflection: WaterReflection::Auto,
            underwater: true,
            disturbance: 1.0,
            splash: 1.0,
            soaked: 0.0,
            form: WaterForm::Lake(LakeForm::default()),
            heights: None,
            wakes: None,
        }
    }
}

impl WaterBody {
    /// Drops thrown up from it, white as they are made, in its foam's colour.
    pub(super) fn throws(&self, mut drops: InternalSystem) -> InternalSystem {
        let [r, g, b, a] = drops.emitter.color;
        let color = Vec3::new(r, g, b) * self.foam_color;
        drops.emitter.color = color.extend(a).to_array();
        drops
    }
}

/// How a body mirrors the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaterReflection {
    /// The renderer picks by its quality (`RenderQuality::water`): the
    /// screen's reflections over the reflection probes and the sky, and on
    /// the high preset the scene drawn again mirrored in the largest calm
    /// body in view.
    #[default]
    Auto,
    /// Always the scene drawn again mirrored in its surface (within
    /// `RenderDesc::planar_reflections`).
    Planar,
}

/// A body's form.
#[derive(Clone, Debug, PartialEq)]
pub enum WaterForm {
    Sea(SeaForm),
    Lake(LakeForm),
    River(RiverForm),
}

/// An open sea: a clipmap about the camera, displaced by
/// `og_env::ocean`'s waves for its [`og_env::ocean::SeaState`] (the ones
/// the tick floats bodies on) and the renderer's finer waves of the same
/// spectrum.
#[derive(Clone, Debug, PartialEq)]
pub struct SeaForm {
    /// The wind sea and the swell, resolved by the scene (the tick's own).
    pub state: og_env::ocean::SeaState,
    /// It reaches the horizon all round the camera; else it fills `size`
    /// (along the frame's x and z) about the frame's origin.
    pub endless: bool,
    pub size: Vec2,
    /// Its seabed: the waves shoal and break over it and run up the shore.
    pub shore: Option<WaterShore>,
    /// How much spray and spindrift its breaking crests throw (0: none).
    pub mist: f32,
}

/// Still water within an outline: a lake, a pond, a pool. Its waves are
/// the wind's (`RenderScene::world::wind`) as far as it is open to it.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeForm {
    pub outline: LakeOutline,
    /// How open it lies to the wind (0: a sheltered pond, a mirror; 1: an
    /// open lake).
    pub exposure: f32,
    /// How far over its level the ground round it is wet with it (m).
    pub seep: f32,
}

impl Default for LakeForm {
    fn default() -> Self {
        LakeForm {
            outline: LakeOutline::Rect(Vec2::splat(16.0)),
            exposure: 0.6,
            seep: 0.0,
        }
    }
}

/// A lake's outline.
#[derive(Clone, Debug, PartialEq)]
pub enum LakeOutline {
    /// A rectangle of this extent along the frame's x and z, about its
    /// origin, drawn as the clipmap the sea is (clamped to it).
    Rect(Vec2),
    /// A mesh drawn in the body's frame, and its triangles in the scene's
    /// frame as physics' `WaterShape::Mesh` holds them (so the eye's depth
    /// under it, the caustics and the vegetation's avoidance follow the
    /// real outline).
    Mesh {
        mesh: crate::scene::MeshHandle,
        field: Arc<og_env::WaterMesh>,
    },
}

/// A river along a course (`og_env::river`: its centreline in the scene's
/// frame, its width, speed and whiteness along it; the record the tick
/// drifts floaters with). Where the course
/// drops steeper than 45 degrees, and farther than the water over the lip
/// is deep, the water falls: the renderer draws the curtain, the pool, the
/// mist and the spray.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverForm {
    pub course: Arc<og_env::river::River>,
    /// How much mist and spray its falls throw (0: none).
    pub mist: f32,
    /// Its falls whose water in the air is a fluid of the scene's
    /// ([`crate::FallFluids`]). The rest are the renderer's meshes.
    pub fluids: Vec<FallFluid>,
    /// The air over each of its falls, told with them (none: still).
    pub air: Vec<FallAir>,
}

/// The air where a fall of a river lands: what its drops, its mist and a
/// lens beside it are all blown by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallAir {
    /// Its [`og_env::river::Fall::point`].
    pub point: usize,
    /// Which fall it is across frames, wherever the scene's zero goes.
    pub key: u64,
    /// How it blows (m/s).
    pub wind: Vec3,
}

/// A fall of a river that is a fluid, or becoming one or ceasing to be: the
/// water that left its lip while it was a mesh falls as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallFluid {
    /// Its [`og_env::river::Fall::point`].
    pub point: usize,
    /// Its fluid's [`crate::VisualFluid::key`].
    pub key: u64,
    /// The mesh's part of it: the water that left the lip between so many
    /// and so many seconds ago. From 0, the lip is the mesh's.
    pub mesh: [f32; 2],
}

/// A height field over a square of `size` metres centred on the body's
/// origin: `resolution` x `resolution` heights, row-major from -z to +z
/// and -x to +x (og-physics' `waterHeights`).
#[derive(Clone, Debug, PartialEq)]
pub struct WaterHeights {
    pub resolution: u32,
    pub size: f32,
    pub heights: Arc<[f32]>,
}

/// The bodies in a water in its last ticks (og-physics' `Wakes`, not world
/// state): what cut its surface after each of the last ticks (at most
/// [`WAKE_TICKS`]), the disturbance's source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterWakes {
    /// A new world (made, restored or gone back) has a new epoch: the
    /// disturbance starts calm again.
    pub epoch: u64,
    /// The water's place (scene xz), which all below lies by.
    pub place: Vec2,
    /// og.WaterSurface's wave speed (m/s), the fraction of a wave it keeps
    /// each tick, its splash factor and the tick's length (s).
    pub wave_speed: f32,
    pub keep: f32,
    pub splash: f32,
    pub dt: f32,
    /// (tick, the bodies cutting the surface after it), oldest first.
    pub ticks: Vec<(u64, Vec<WaterCut>)>,
    /// The waves the tick raises on it, by tile.
    pub waves: Vec<og_env::stir::WaveTile>,
    /// What was in the water and drips.
    pub drips: Vec<og_env::stir::Drip>,
    /// What came down into it lately, oldest first.
    pub plunges: Vec<og_env::stir::Plunge>,
}

/// A body cutting a water (og-physics' `WaterCut`): its entity; its
/// footprint over the surface's xz relative to its centre, as a box (`min`,
/// `max`) and as the rectangle it turns with (`centre`, `half` its half
/// extents along its own axes, `axis` its own x, unit); the water it pushes
/// aside under that rectangle and its vertical speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterCut {
    pub entity: u64,
    pub min: Vec2,
    pub max: Vec2,
    pub centre: Vec2,
    pub half: Vec2,
    pub axis: Vec2,
    pub draft: og_env::draft::Draft,
    pub speed: f32,
    /// 0 the entity's body, from 1 its wheels.
    pub part: u8,
    /// How it moves through the water (m/s, xz), how fast a wheel's rim runs
    /// and the surface it cuts (frame y).
    pub through: Vec2,
    pub rim: f32,
    pub level: f32,
    /// An og.WaterStir's, which is no body: what it does over its footprint.
    pub stir: Option<og_env::stir::StirPush>,
}

/// The most ticks [`WaterWakes`] carries (og-physics keeps as many).
pub const WAKE_TICKS: usize = 8;

/// A sea's seabed ([`SeaForm::shore`]): the field (`og_env::shore`), the
/// trains rolling in on it, and where the field's sample (0, 0) lies in
/// the scene's frame (moved with it by `RenderScene::rebase`; the field's
/// own origin is the tick's frame).
#[derive(Clone, Debug, PartialEq)]
pub struct WaterShore {
    pub field: Arc<og_env::ocean::Shore>,
    pub trains: og_env::ocean::ShoreTrains,
    pub origin: Vec2,
}
