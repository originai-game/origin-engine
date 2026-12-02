//! Moonlight under the physical sky: grass out to the kit's hills at night,
//! the moon in view, its light on the land and scattered in the air as the
//! sun's is; and a fair day's clouds lit by it.

use crate::registry::GfxScene;
use crate::sky_scenes::{clouded, physical_look};
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, Clouds, PhysicalAtmosphere, RenderScene};

/// `sky-moon`: a first-quarter moon (its right half lit) 28° up, a little
/// right of the view: the moonlight by its phase (`moon_phase_light`) the
/// land's key light, a dim blue sky brightest round the moon (Jensen et
/// al. 2001) against the hills' line, the stars over it. The disc is drawn
/// 1.6° across so its phase reads.
pub(super) fn moon(g: &mut GfxScene) -> Result<(), String> {
    g.scene = moon_sky_scene(1.6, 0.25);
    Ok(())
}

/// `sky-moon@full`: the full moon: all of the disc lit, the land and the
/// sky round it at the moonlight's full strength.
pub(super) fn full(g: &mut GfxScene) -> Result<(), String> {
    g.scene = moon_sky_scene(1.6, 0.5);
    Ok(())
}

/// `sky-moon@new`: no moon: the night's own airglow and the stars, no key
/// light.
pub(super) fn new_moon(g: &mut GfxScene) -> Result<(), String> {
    g.scene = moon_sky_scene(0.0, 0.0);
    Ok(())
}

/// `sky-moon@clouds`: og.Clouds' defaults under the full moon, the camera
/// tilted up to them: the moon is the clouds' key light
/// (`Clouds::key_direction` takes the brighter of the sun and the moon
/// under a physical sky), their sides towards it lit, their shadows baked
/// along its light.
pub(super) fn clouds(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = clouded(moon_sky_scene(1.6, 0.5), Clouds::default());
    scene.frame.camera.far = 100_000.0;
    g.scene = scene;
    Ok(())
}

/// Grass out to the kit's hills on a clear night under Earth's physical
/// sky, the sun 28° below the horizon and a moon of `size` degrees (0:
/// none) at `phase` 28° up opposite it, 12° right of the camera's view
/// along -z, the camera 1.7 m up tilted 14° so the hills lie low in the
/// frame.
fn moon_sky_scene(size: f32, phase: f32) -> RenderScene {
    let mut scene = RenderScene::new();
    let grass = kit::surface_tinted(&mut scene, "grass", [0.86, 1.0, 0.72]);
    let ground = scene.add_mesh(kit::slab(Vec2::splat(-260.0), Vec2::splat(260.0), 0.0, 7.0));
    scene.add_instance(ground, grass, Mat4::IDENTITY);
    kit::hills(&mut scene, None);
    let (elevation, bearing) = (28f32.to_radians(), 12f32.to_radians());
    let moon = Vec3::new(
        bearing.sin() * elevation.cos(),
        elevation.sin(),
        -bearing.cos() * elevation.cos(),
    );
    let look = og_render::day_night_under(-moon)
        .with_moon(size, phase)
        .with_atmosphere(&PhysicalAtmosphere::EARTH);
    physical_look(&mut scene, look);
    let eye = Vec3::new(0.0, 1.7, 0.0);
    scene.frame.camera = Camera {
        position: eye,
        target: eye + Vec3::new(0.0, 40.0 * 14f32.to_radians().tan(), -40.0),
        far: 3000.0,
        ..Default::default()
    };
    scene
}
