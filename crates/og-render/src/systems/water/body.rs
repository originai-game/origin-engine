//! A body of water as the scene hands it to the renderer ([`WaterBody`]):
//! what every body shares (its medium, its foam, its caustics, how it
//! reflects, its view from below, how strongly what moves in it disturbs
//! it) and its form ([`WaterForm`]): an open sea, a lake or a river. The
//! form decides the geometry and the sources of waves and foam; the
//! shading, the wave composer and the foam field are the same for all.

use super::medium::WaterOptics;
use super::{WaterHeights, WaterShore, WaterWakes};
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

/// One body of water. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterBody {
    /// World from the body's frame: its surface at rest lies on local
    /// y = 0. A sea and a lake are level (their frame's rotation turns
    /// only about y); a river's course and a lake's outline mesh are in
    /// this frame.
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
            form: WaterForm::Lake(LakeForm::default()),
            heights: None,
            wakes: None,
        }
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
}

/// Still water within an outline: a lake, a pond, a pool. Its waves are
/// the wind's (`RenderScene::world::wind`) as far as it is open to it.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeForm {
    pub outline: LakeOutline,
    /// How open it lies to the wind (0: a sheltered pond, a mirror; 1: an
    /// open lake).
    pub exposure: f32,
}

impl Default for LakeForm {
    fn default() -> Self {
        LakeForm {
            outline: LakeOutline::Rect(Vec2::splat(16.0)),
            exposure: 0.6,
        }
    }
}

/// A lake's outline.
#[derive(Clone, Debug, PartialEq)]
pub enum LakeOutline {
    /// A rectangle of this extent along the frame's x and z, about its
    /// origin, drawn as the clipmap the sea is (clamped to it).
    Rect(Vec2),
    /// A mesh in the body's frame (its vertices and the same triangles as
    /// physics' `WaterShape::Mesh`, so the eye's depth under it, the
    /// caustics and the vegetation's avoidance follow the real outline).
    Mesh {
        mesh: crate::scene::MeshHandle,
        field: Arc<og_env::WaterMesh>,
    },
}

/// A river along a course (`og_env::river`: its centreline in the body's
/// frame, its width, speed and whiteness along it). Where the course
/// drops steeper than 45 degrees the water falls: the renderer draws the
/// curtain, the pool, the mist and the spray.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverForm {
    pub course: Arc<og_env::river::River>,
    /// How much mist and spray its falls throw (0: none).
    pub mist: f32,
}
