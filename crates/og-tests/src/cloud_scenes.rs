//! The cloudscapes: the views a cloud renderer is judged on, each a frame
//! of mostly sky, by theme: fair days from the ground (cloud_scenes/fair.rs:
//! og.Clouds' defaults at noon looking up, straight up and into the sun,
//! along the horizon, scattered, into a sunset, a cirrostratus halo, a
//! sunset of every layer, by moonlight), weather (cloud_scenes/weather.rs:
//! overcast, stratocumulus, storm towers, nimbostratus and its rain) and
//! from up in the air (cloud_scenes/aloft.rs). Each sets only what its
//! intent names; the rest is og.Clouds' defaults. They are shot for review (`og-gfx cloudscape-noon --out`),
//! never compared with a reference: none is in `SCENES`. The two over an
//! authored sky cook their environment (og-tests-cooked `cloud_scenes`).

mod aloft;
mod fair;
mod weather;

use glam::Vec3;
use og_render::RenderScene;

/// The scenes of this module.
pub const CLOUDSCAPE_SCENES: &[&str] = &[
    "cloudscape-noon",
    "cloudscape-overhead",
    "cloudscape-backlit",
    "cloudscape-horizon",
    "cloudscape-scattered",
    "cloudscape-sunset",
    "cloudscape-overcast",
    "cloudscape-aloft",
    "cloudscape-inside",
    "cloudscape-stratocumulus",
    "cloudscape-stratus",
    "cloudscape-cumulonimbus",
    "cloudscape-nimbostratus",
    "cloudscape-halo",
    "cloudscape-layers-sunset",
    "cloudscape-night",
];

/// `scene`'s camera lifted over the colonnade's capitals and pitched
/// `pitch` degrees up along the bearing it had, so the sky fills the frame
/// over the hills.
pub fn sky_view(mut scene: RenderScene, height: f32, pitch: f32) -> RenderScene {
    let camera = &mut scene.frame.camera;
    let view = camera.target - camera.position;
    let bearing = Vec3::new(view.x, 0.0, view.z).normalize_or(Vec3::NEG_Z);
    let pitch = pitch.to_radians();
    camera.position = Vec3::new(0.0, height, 30.0);
    camera.target = camera.position + bearing * pitch.cos() + Vec3::Y * pitch.sin();
    camera.far = 100_000.0;
    scene
}

/// The scene called `name` of [`CLOUDSCAPE_SCENES`].
pub fn cloudscape_scene(name: &str) -> RenderScene {
    fair::scene(name)
        .or_else(|| weather::scene(name))
        .or_else(|| aloft::scene(name))
        .unwrap_or_else(|| panic!("{name} is no cloudscape"))
}
