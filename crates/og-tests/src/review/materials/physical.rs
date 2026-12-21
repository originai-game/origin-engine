//! The physical material (three.js MeshPhysicalMaterial): its lobes,
//! transmission and cloth in a sculpture court.

use crate::registry::GfxScene;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, ColorSpace, RenderScene, StandardMaterial, TextureData, shapes};

/// An anisotropy map (`KHR_materials_anisotropy`): the direction turning
/// round the centre of the image (red and green, -1..1 in the tangent
/// frame), full strength in blue.
fn swirl(size: u32) -> TextureData {
    crate::stage::textures::texture(size, ColorSpace::Linear, |u, v| {
        let d = Vec2::new(u - 0.5, 0.5 - v);
        let t = Vec2::new(-d.y, d.x).normalize_or(Vec2::X);
        [t.x * 0.5 + 0.5, t.y * 0.5 + 0.5, 1.0, 1.0]
    })
}

/// A sheen colour and roughness map: pink and pale gold diamonds (sRGB),
/// roughness rising down the image in alpha.
fn sheen_map(size: u32) -> TextureData {
    crate::stage::textures::texture(size, ColorSpace::Srgb, |u, v| {
        let diamond = ((u * 6.0).fract() - 0.5).abs() + ((v * 3.0).fract() - 0.5).abs() < 0.5;
        let c = if diamond {
            [1.0, 0.55, 0.75]
        } else {
            [0.95, 0.85, 0.45]
        };
        [c[0], c[1], c[2], 0.3 + 0.7 * v]
    })
}

/// Crimson velvet: a dark, saturated base under a bright, soft sheen that
/// glows where the folds turn away from the eye.
fn velvet() -> StandardMaterial {
    StandardMaterial {
        color: Vec3::new(0.07, 0.004, 0.012),
        roughness: 1.0,
        sheen: 1.0,
        sheenColor: Vec3::new(0.9, 0.5, 0.55),
        sheenRoughness: 0.5,
        side: 2,
        ..Default::default()
    }
}

/// Blue cotton: matte, a faint pale fuzz at its silhouette.
fn cotton() -> StandardMaterial {
    StandardMaterial {
        color: Vec3::new(0.09, 0.15, 0.34),
        roughness: 1.0,
        sheen: 1.0,
        sheenColor: Vec3::new(0.08, 0.1, 0.14),
        sheenRoughness: 0.9,
        side: 2,
        ..Default::default()
    }
}

/// Every physical lobe og-render draws (`og-render/src/shading/physical.rs`),
/// with and without its maps, transmission in front of textured geometry,
/// and cloth: a museum's sculpture court open to the sky (the showroom)
/// under the physical sky.
/// - Back, seven spheres on a walnut plinth, left to right: clearcoat with
///   its three maps (banded coat, its roughness, bumps in the coat only)
///   over a rough red base; pink sheen on dark blue velvet; mapped sheen
///   (diamonds, roughness down the sphere) on dark green; iridescence on
///   black with the film's thickness rising down the sphere; iridescence
///   on polished metal; anisotropic brushed metal; anisotropy swirled by
///   its map on gold.
/// - Front, on the polished floor: clear glass, frosted glass, amber glass
///   absorbing through `attenuationColor`, a striped `transmissionMap`
///   cube, and a high-`ior` sphere.
/// - Behind the plinth, two drapes hung in folds: crimson velvet, whose
///   tight sheen lights the folds' turned-away faces in a bright rim over
///   a dark face, and blue cotton, whose rough sheen is a faint fuzz at its
///   silhouette over a matte cloth.
pub(super) fn materials_physical(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::showroom::showroom(&mut scene);
    let sphere = scene.add_mesh(shapes::sphere(64, 48));
    let cube = scene.add_mesh(shapes::cuboid(Vec3::splat(0.85)));
    let plinth = scene.add_mesh(shapes::cuboid(Vec3::new(9.0, 0.7, 0.8)));
    let stripes_u = scene.add_texture(crate::stage::textures::stripes(256, 6.0, false));
    let bands = scene.add_texture(crate::stage::textures::stripes(256, 5.0, true));
    let bumps = scene.add_texture(super::standard::bump_normal_map(256, 8.0));
    let ramp = scene.add_texture(crate::stage::textures::ramp(64));
    let swirl = scene.add_texture(swirl(256));
    let sheen = scene.add_texture(sheen_map(256));
    let walnut = crate::stage::kit::surface_textures(&mut scene, "planks")[0];
    let put = |scene: &mut RenderScene, mesh, m: StandardMaterial, t: Mat4| {
        let h = scene.add_standard_material(m);
        scene.add_instance(mesh, h, t);
    };
    put(
        &mut scene,
        plinth,
        StandardMaterial {
            color: Vec3::new(0.55, 0.4, 0.3),
            map: walnut.slot(),
            roughness: 0.55,
            ..Default::default()
        },
        Mat4::from_translation(Vec3::new(0.0, 0.35, -1.8)),
    );
    let back = |i: f32| Mat4::from_translation(Vec3::new(i * 1.2 - 3.6, 1.2, -1.8));
    let back_row = [
        StandardMaterial {
            color: Vec3::new(0.7, 0.06, 0.05),
            roughness: 0.8,
            clearcoat: 1.0,
            clearcoatRoughness: 0.08,
            clearcoatMap: bands.slot(),
            clearcoatRoughnessMap: ramp.slot(),
            clearcoatNormalMap: bumps.slot(),
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::new(0.03, 0.04, 0.18),
            roughness: 0.9,
            sheen: 1.0,
            sheenColor: Vec3::new(1.0, 0.45, 0.7),
            sheenRoughness: 0.35,
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::new(0.02, 0.12, 0.05),
            roughness: 0.9,
            sheen: 1.0,
            sheenColor: Vec3::ONE,
            sheenRoughness: 0.6,
            sheenColorMap: sheen.slot(),
            sheenRoughnessMap: sheen.slot(),
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::splat(0.02),
            roughness: 0.15,
            iridescence: 1.0,
            iridescenceIOR: 1.3,
            iridescenceThicknessRange: Vec2::new(200.0, 1200.0),
            iridescenceThicknessMap: ramp.slot(),
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::new(0.8, 0.8, 0.85),
            metalness: 1.0,
            roughness: 0.25,
            iridescence: 1.0,
            iridescenceIOR: 1.8,
            iridescenceThicknessRange: Vec2::new(250.0, 450.0),
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::new(0.9, 0.9, 0.92),
            metalness: 1.0,
            roughness: 0.35,
            anisotropy: 0.9,
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::new(1.0, 0.78, 0.34),
            metalness: 1.0,
            roughness: 0.4,
            anisotropy: 1.0,
            anisotropyRotation: 0.3,
            anisotropyMap: swirl.slot(),
            ..Default::default()
        },
    ];
    for (i, m) in back_row.into_iter().enumerate() {
        put(&mut scene, sphere, m, back(i as f32));
    }
    let glass = StandardMaterial {
        color: Vec3::ONE,
        roughness: 0.02,
        transmission: 1.0,
        thickness: 1.0,
        ..Default::default()
    };
    let front = |i: f32| Vec3::new(i * 1.55 - 3.1, 0.5, 0.9);
    put(
        &mut scene,
        sphere,
        glass,
        Mat4::from_translation(front(0.0)),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            roughness: 0.35,
            ..glass
        },
        Mat4::from_translation(front(1.0)),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            roughness: 0.05,
            attenuationColor: Vec3::new(0.95, 0.45, 0.08),
            attenuationDistance: 0.35,
            ..glass
        },
        Mat4::from_translation(front(2.0)),
    );
    put(
        &mut scene,
        cube,
        StandardMaterial {
            color: Vec3::new(0.85, 0.9, 1.0),
            roughness: 0.1,
            transmissionMap: stripes_u.slot(),
            thickness: 0.85,
            ..glass
        },
        Mat4::from_translation(front(3.0) - Vec3::Y * 0.075) * Mat4::from_rotation_y(0.5),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::new(0.95, 0.97, 1.0),
            roughness: 0.02,
            ior: 2.33,
            ..glass
        },
        Mat4::from_translation(front(4.0)),
    );
    // Velvet and cotton hung behind the plinth, 3.4 m to the floor.
    let drape = scene.add_mesh(crate::stage::square::drape_grid(2.4, 3.4, 96, 64));
    for (x, m) in [(-1.6f32, velvet()), (1.6, cotton())] {
        put(
            &mut scene,
            drape,
            m,
            Mat4::from_translation(Vec3::new(x, 0.02, -4.0)),
        );
    }
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.5, 0.75, 0.45));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.3, 6.8),
        target: Vec3::new(0.0, 0.8, -0.6),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// Character-scale samples in front of the court. From left: folded
/// velvet, a 6 mm layer of chestnut hair, skin on a solid form and a
/// thin skin sample. The low rear key exposes the two transmission paths;
/// the sky lights the faces. Orbit through grazing angles in a sequence.
pub(super) fn character(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let mut ball = shapes::sphere(128, 96);
    ball.generate_tangents();
    let sphere = scene.add_mesh(ball);
    let hair = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.24, 0.075, 0.025),
        hair: 1.0,
        thickness: 0.006 / 0.16,
        roughness: 0.34,
        anisotropyRotation: 0.42,
        ..Default::default()
    });
    let skin = StandardMaterial {
        color: Vec3::new(0.64, 0.31, 0.19),
        roughness: 0.47,
        ior: 1.4,
        subsurface: 1.0,
        ..Default::default()
    };
    let solid = scene.add_standard_material(skin);
    let sample = Vec3::new(0.055, 0.13, 0.004);
    let thin = scene.add_standard_material(StandardMaterial {
        thickness: sample.z * 3.0 / sample.element_sum(),
        ..skin
    });
    for (material, x, scale) in [
        (hair, -0.055, Vec3::splat(0.16)),
        (solid, 0.12, Vec3::splat(0.16)),
        (thin, 0.24, sample),
    ] {
        let centre = Vec3::new(x, 0.01 + 0.5 * scale.y, 4.0);
        scene.add_instance(
            sphere,
            material,
            Mat4::from_translation(centre) * Mat4::from_scale(scale),
        );
    }
    let folds = scene.add_mesh(crate::stage::square::drape_grid(2.4, 3.4, 128, 64));
    let cloth = scene.add_standard_material(velvet());
    scene.add_instance(
        folds,
        cloth,
        Mat4::from_translation(Vec3::new(-0.25, 0.01, 4.0)) * Mat4::from_scale(Vec3::splat(0.08)),
    );
    crate::stage::light::physical_light_under(scene, Vec3::new(0.72, 0.47, -0.51));
    scene.frame.camera.target = Vec3::new(-0.03, 0.11, 4.0);
    g.update = Some(|scene, tick| {
        let angle = 0.32 * (tick as f32 * std::f32::consts::TAU / 180.0).sin();
        let camera = &mut scene.frame.camera;
        camera.position = camera.target + Vec3::new(0.45 * angle.sin(), 0.05, 0.45 * angle.cos());
    });
    Ok(())
}
