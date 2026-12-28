//! Reflection probes picked per instance: two shops sharing one ball.

use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, LightDesc, LightKind, ProbeMode, ReflectionProbe, RenderScene, StandardMaterial, shapes,
};

/// The two shops' centres along x (each 6 × 4 × 6 m, open towards +z).
const ROOMS: [f32; 2] = [-3.6, 3.6];
/// The gazing balls' radius and height.
const SPHERE: (f32, f32) = (1.2, 1.3);

/// Baked box-projected reflection probes, picked per instance
/// (`og_render`'s `probe_select.rs` splits a batch by probe): two
/// open-fronted shops side by side on the old town's street at noon, a
/// dyer's hung in red cloth on the left and an apothecary washed blue on
/// the right, each with its reflection probe filling it and a silvered
/// gazing ball on a plinth in its middle; both balls are one mesh and one
/// material. Each ball reflects its own shop, its walls' colour and its
/// wares (picked per batch, by the centre of both balls' bounds between
/// the shops, both would reflect the sky). A lamp hangs in each shop, a
/// barrow stands in the street before them.
pub(super) fn reflect_probes(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let setts = kit::surface_tinted(&mut scene, "cobbles", [0.88, 0.86, 0.82]);
    let street = scene.add_mesh(kit::slab(
        Vec2::new(-30.0, 3.0),
        Vec2::new(30.0, 30.0),
        0.0,
        2.0,
    ));
    scene.add_instance(street, setts, Mat4::IDENTITY);
    let planks = kit::surface_tinted(&mut scene, "planks", [0.85, 0.75, 0.65]);
    let lime = kit::surface_tinted(&mut scene, "stone", [1.1, 1.04, 0.92]);
    let dyed = [
        kit::surface_tinted(&mut scene, "stone", [1.3, 0.25, 0.18]),
        kit::surface_tinted(&mut scene, "stone", [0.3, 0.5, 1.25]),
    ];
    let block = |s: &mut RenderScene, m, min: Vec3, max: Vec3| {
        let mesh = s.add_mesh(kit::block(min, max, 1.6));
        s.add_instance(mesh, m, Mat4::IDENTITY);
    };
    // The house front the shops open from: its storeys above them and
    // the piers between, to either side the neighbours' walls.
    block(
        &mut scene,
        lime,
        Vec3::new(-14.0, 4.2, 2.8),
        Vec3::new(14.0, 9.0, 3.2),
    );
    for x in [-7.0f32, 0.0, 7.0] {
        block(
            &mut scene,
            lime,
            Vec3::new(x - 0.6, 0.0, 2.8),
            Vec3::new(x + 0.6, 4.2, 3.4),
        );
    }
    block(
        &mut scene,
        lime,
        Vec3::new(-14.0, 0.0, 2.8),
        Vec3::new(-7.6, 4.2, 3.2),
    );
    block(
        &mut scene,
        lime,
        Vec3::new(7.6, 0.0, 2.8),
        Vec3::new(14.0, 4.2, 3.2),
    );
    let sphere = scene.add_mesh(shapes::sphere(48, 24));
    let chrome = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.95),
        metalness: 1.0,
        roughness: 0.02,
        ..Default::default()
    });
    let crate_ = kit::prop(&mut scene, "crate");
    let barrel = kit::prop(&mut scene, "winebarrel");
    for (k, &x) in ROOMS.iter().enumerate() {
        let at = |dx: f32, y: f32, z: f32| Vec3::new(x + dx, y, z);
        let wall = dyed[k];
        block(&mut scene, planks, at(-3.0, -0.2, -3.0), at(3.0, 0.0, 3.0));
        block(&mut scene, planks, at(-3.1, 4.0, -3.1), at(3.1, 4.2, 3.0));
        block(&mut scene, wall, at(-3.0, 0.0, -3.1), at(3.0, 4.0, -2.9));
        block(&mut scene, wall, at(-3.1, 0.0, -3.0), at(-2.9, 4.0, 2.8));
        block(&mut scene, wall, at(2.9, 0.0, -3.0), at(3.1, 4.0, 2.8));
        // Shelves on the back wall, the wares under them.
        for y in [1.6f32, 2.5] {
            block(
                &mut scene,
                planks,
                at(-2.6, y, -2.9),
                at(2.6, y + 0.06, -2.5),
            );
        }
        crate_.place(&mut scene, at(-2.2, 0.0, -2.3), 0.15, 0.6);
        crate_.place(&mut scene, at(-2.15, 0.6, -2.35), -0.1, 0.55);
        barrel.place(&mut scene, at(2.2, 0.0, -2.2), 0.6 + k as f32, 1.0);
        barrel.place(&mut scene, at(2.3, 0.0, -1.1), 1.4, 1.0);
        // The plinth and the ball on it.
        block(
            &mut scene,
            lime,
            at(-0.45, 0.0, -0.45),
            at(0.45, SPHERE.1 - 0.5 * SPHERE.0, 0.45),
        );
        scene.add_instance(
            sphere,
            chrome,
            Mat4::from_scale_rotation_translation(
                Vec3::splat(SPHERE.0),
                Quat::IDENTITY,
                at(0.0, SPHERE.1, 0.0),
            ),
        );
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: at(0.0, 3.3, 1.0),
            color: Vec3::new(1.0, 0.85, 0.65),
            intensity: 25.0,
            range: 9.0,
            radius: 0.0,
            cast_shadows: false,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Movable,
        });
        let mut p = ReflectionProbe::new(1 + k as u64, at(0.0, 1.6, 0.0), Vec3::new(6.0, 4.2, 6.0));
        p.mode = ProbeMode::Baked;
        p.fade = 0.3;
        scene.lighting.reflection_probes.push(p);
    }
    // A market barrow in the street.
    crate::stage::square::wares(&mut scene, Vec3::new(-1.0, 0.0, 6.4), 0.1);
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.3, 0.8, 0.5));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.9, 10.5),
        target: Vec3::new(0.0, 1.6, 0.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
