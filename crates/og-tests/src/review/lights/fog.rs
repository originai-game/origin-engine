//! Fog lit as a medium: a pine wood at sunrise in morning mist.

use crate::registry::GfxScene;
use crate::stage::ground::meadow;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::mesh::{glow, put};
use crate::stage::textures::hash2;
use glam::{Mat4, Quat, Vec3};
use og_render::{Camera, LightDesc, LightKind, RenderScene, VolumetricFog, shapes};

/// `lights-volumetric-fog`: fog lit as a medium in the default froxel
/// grid: a pine wood at sunrise, the sun low behind the trees ahead
/// throwing shafts between their trunks and crowns towards the camera
/// (forward scattering) and bright bars on the forest floor; a lantern
/// over the watchtower's door in the clearing draws its warm cone in the
/// fog (a shadowed spot, its light in the clusters the froxels read).
pub(super) fn volumetric_fog(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    meadow(&mut scene, None, 0.0, None);
    let pine = kit::prop(&mut scene, "pine");
    // Pines all round, thickest ahead where the sun comes through; none in
    // the clearing before the camera.
    for k in 0..150 {
        let h = |n: i32| hash2(k, n, 0xf06);
        let (x, z) = (-60.0 + h(0) * 120.0, 18.0 - h(1) * 110.0);
        let clearing = (x - 1.0).powi(2) / 64.0 + (z + 4.0).powi(2) / 100.0 < 1.0;
        if clearing {
            continue;
        }
        pine.place(
            &mut scene,
            Vec3::new(x, 0.0, z),
            h(2) * 6.0,
            14.0 + h(3) * 10.0,
        );
    }
    let boulder = kit::boulder(&mut scene);
    boulder.place(&mut scene, Vec3::new(-4.5, -0.3, -3.0), 1.2, 1.6);
    boulder.place(&mut scene, Vec3::new(5.5, -0.4, 1.0), 4.0, 1.2);
    kit::prop(&mut scene, "watchtower").place(&mut scene, Vec3::new(11.0, 0.0, -17.0), 2.4, 16.0);
    let sun = Vec3::new(-0.12, 0.22, -1.0).normalize();
    physical_light_under(&mut scene, sun);
    scene.lighting.light.max_shadow_distance = 80.0;
    scene.lighting.lights = vec![LightDesc {
        kind: LightKind::Spot {
            direction: Vec3::new(-0.35, -1.0, 0.25).normalize(),
            angle_degrees: 26.0,
            penumbra: 0.3,
        },
        position: Vec3::new(8.6, 4.0, -13.6),
        color: Vec3::new(1.0, 0.6, 0.3),
        intensity: 60.0,
        range: 10.0,
        radius: 0.0,
        cast_shadows: true,
        mobility: og_render::LightMobility::Movable,
    }];
    put(
        &mut scene,
        shapes::sphere(12, 8),
        glow(Vec3::new(1.0, 0.65, 0.3), 2.5),
        Mat4::from_scale_rotation_translation(
            Vec3::splat(0.14),
            Quat::IDENTITY,
            Vec3::new(8.6, 4.1, -13.6),
        ),
    );
    scene.atmosphere.volumetric_fog = Some(VolumetricFog {
        color: Vec3::new(0.9, 0.92, 0.96),
        // Morning mist in the wood: the fog shows the sun's and the
        // lantern's light, with ambient scatter from the scene's sky.
        density: 0.035,
        height: 0.0,
        height_density: 0.03,
        falloff: 0.15,
        scattering: 0.9,
        anisotropy: 0.6,
        distance: 60.0,
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(-2.5, 1.7, 8.0),
        target: Vec3::new(1.5, 3.6, -20.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
