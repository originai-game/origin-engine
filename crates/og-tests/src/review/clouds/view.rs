//! The camera the cloud scenes look at their sky from.

use glam::Vec3;
use og_render::RenderScene;

/// `scene`'s camera lifted `height` metres over the colonnade and pitched
/// `pitch` degrees up along the bearing it had, its far plane out past
/// the clouds.
pub(crate) fn sky_view(mut scene: RenderScene, height: f32, pitch: f32) -> RenderScene {
    let camera = &mut scene.frame.camera;
    let view = camera.target - camera.position;
    let bearing = Vec3::new(view.x, 0.0, view.z).normalize_or(Vec3::NEG_Z);
    let pitch = pitch.to_radians();
    camera.position = Vec3::new(0.0, height, 30.0);
    camera.target = camera.position + bearing * pitch.cos() + Vec3::Y * pitch.sin();
    camera.far = 100_000.0;
    scene
}
