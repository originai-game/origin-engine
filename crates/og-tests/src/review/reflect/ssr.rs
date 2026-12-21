//! Screen-space reflections on a wet street at night.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::night;
use crate::stage::square::{car_with_headlights, high_street, light_lanterns, wares};
use glam::{Vec2, Vec3};
use og_render::{Camera, RenderScene};

/// Screen-space reflections (the default `PostEffects::ssr`): the old
/// town's high street at night after rain, its setts and pavements wet
/// (darker, their roughness map at a quarter). The lanterns, the car's
/// headlights driving away down the street and the lit house fronts stand
/// in the setts below them; the sky is a dark night's, so what the setts
/// show of the lamps and the houses is the screen's reflection, not the
/// environment's. Drawn for [`crate::SSR_FRAMES`]: the rays read the frame
/// before.
pub(super) fn reflect_ssr(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let lanterns = high_street(&mut scene, 80.0);
    let wet_setts = kit::surface_finish(&mut scene, "cobbles", [0.55, 0.53, 0.5], 0.22);
    let wet_flags = kit::surface_finish(&mut scene, "cobbles", [0.62, 0.6, 0.56], 0.3);
    // high_street adds the road and the square, four fields of grass and
    // the hills, then the left pavement: the setts' material is the first
    // instance's, the flags' the eighth's.
    let (setts, flags) = (
        scene.objects.instances[0].material,
        scene.objects.instances[7].material,
    );
    for instance in &mut scene.objects.instances {
        if instance.material == setts {
            instance.material = wet_setts;
        } else if instance.material == flags {
            instance.material = wet_flags;
        }
    }
    night(&mut scene);
    light_lanterns(&mut scene, &lanterns[..6], 24.0, 2, 4.0);
    wares(&mut scene, Vec3::new(-2.4, 0.0, -6.0), 1.5);
    car_with_headlights(
        &mut scene,
        Vec3::new(1.6, 0.0, -24.0),
        Vec2::new(0.08, -1.0),
        120.0,
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 1.7, 7.5),
        target: Vec3::new(-0.2, 1.2, -14.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = crate::SSR_FRAMES;
    Ok(())
}

/// Cross the road and return: reflections leave the screen at both edges.
pub(super) fn moving(g: &mut GfxScene) -> Result<(), String> {
    g.update = Some(|scene, frame| {
        let x = 2.5 * (frame as f32 * std::f32::consts::TAU / 180.0).sin();
        scene.frame.camera.position.x = 0.4 + x;
        scene.frame.camera.target.x = -0.2 + x;
    });
    Ok(())
}
