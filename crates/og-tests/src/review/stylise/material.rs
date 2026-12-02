//! `stylise-material`: the look's material style (`MaterialStyle`) over
//! physical lobes, an opted-out material and voxel models, with its
//! outline's distance and flat shading as variants.

use crate::registry::GfxScene;
use crate::stage::textures::hash2;
use glam::{Mat4, Vec3};
use og_render::{
    Camera, ColorSpace, MaterialStyle, MeshData, RenderScene, StandardMaterial, shapes,
};

/// A fairground booth in the market square under the look's material
/// style (toon, a cool shadow tint, a rim and a 2 px outline). On the
/// plank deck, before a striped canvas, four prize balls of one red: a
/// plain one (left), which turns toon; a lacquered one (`clearcoat` 1),
/// which keeps its physical shading and its coat's sharp highlight; a
/// green jelly (`transmission`), which keeps refracting the stripes and
/// takes no outline (a transmissive material is not in the depth
/// prepass); and one with `styled` 0 (right), drawn exactly as declared:
/// smooth PBR, no rim, outline or tinted shadow of its own. Before the
/// booth stand voxel models meshed as a `.vox` import is, one quad per
/// exposed face with its own normal (unwelded): a tree (left), a slime
/// mound (front) and stone steps (right). Each is outlined at its silhouette and
/// where one part passes in front of another; the edges between its
/// faces, every voxel step of the canopy, stay clean.
pub(super) fn material(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::square::market_square(&mut scene);
    crate::stage::square::wares(&mut scene, Vec3::new(-6.0, 0.0, 0.5), 0.6);
    crate::stage::kit::prop(&mut scene, "streetlamp").place(
        &mut scene,
        Vec3::new(-4.9, 0.0, -2.6),
        0.0,
        4.2,
    );
    booth(&mut scene);
    voxel_props(&mut scene);
    scene.look.stylise.material = MaterialStyle {
        toon: true,
        shadow_tint: [0.18, 0.16, 0.42],
        shadow_tint_amount: 0.7,
        shadow_darkness: 0.0,
        rim_color: [1.0, 0.85, 0.7],
        rim_intensity: 0.4,
        rim_power: 3.0,
        outline_color: [0.04, 0.03, 0.06],
        outline_width: 2.0,
        ..Default::default()
    };
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.5, 0.75, 0.45));
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 1.9, 6.2),
        target: Vec3::new(0.0, 1.2, 0.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// The booth: a plank deck, two posts and an awning, a striped canvas
/// behind, and the four prize balls.
fn booth(scene: &mut RenderScene) {
    let planks = crate::stage::kit::surface(scene, "planks");
    const DECK: f32 = 0.12;
    for (min, max) in [
        (Vec3::new(-3.8, 0.0, -1.6), Vec3::new(3.8, DECK, 1.4)),
        (Vec3::new(-3.6, DECK, -1.45), Vec3::new(-3.35, 3.1, -1.2)),
        (Vec3::new(3.35, DECK, -1.45), Vec3::new(3.6, 3.1, -1.2)),
        (Vec3::new(-3.8, 3.1, -1.7), Vec3::new(3.8, 3.3, 0.4)),
    ] {
        let mesh = scene.add_mesh(crate::stage::kit::block(min, max, 1.0));
        scene.add_instance(mesh, planks, Mat4::IDENTITY);
    }
    // The canvas behind the jelly, red and cream stripes, so its
    // refraction shows.
    let stripes = scene.add_texture(crate::stage::textures::texture(
        128,
        ColorSpace::Srgb,
        |u, _| {
            if (u * 8.0).fract() < 0.5 {
                [196, 38, 34, 255]
            } else {
                [240, 228, 200, 255]
            }
        },
    ));
    let panel_material = scene.add_standard_material(StandardMaterial {
        map: stripes.slot(),
        roughness: 0.8,
        ..Default::default()
    });
    let panel = scene.add_mesh(shapes::cuboid(Vec3::new(6.7, 2.98, 0.1)));
    scene.add_instance(
        panel,
        panel_material,
        Mat4::from_translation(Vec3::new(0.0, DECK + 1.49, -1.3)),
    );
    let sphere = scene.add_mesh(shapes::sphere(64, 48));
    let red = Vec3::new(0.7, 0.08, 0.06);
    let balls = [
        StandardMaterial {
            color: red,
            roughness: 0.55,
            ..Default::default()
        },
        StandardMaterial {
            color: red,
            roughness: 0.55,
            clearcoat: 1.0,
            clearcoatRoughness: 0.06,
            ..Default::default()
        },
        StandardMaterial {
            color: Vec3::new(0.55, 0.95, 0.5),
            roughness: 0.15,
            transmission: 0.9,
            thickness: 0.8,
            attenuationColor: Vec3::new(0.3, 0.85, 0.3),
            attenuationDistance: 1.2,
            ior: 1.4,
            ..Default::default()
        },
        StandardMaterial {
            color: red,
            roughness: 0.55,
            styled: 0,
            ..Default::default()
        },
    ];
    for (i, m) in balls.into_iter().enumerate() {
        let material = scene.add_standard_material(m);
        scene.add_instance(
            sphere,
            material,
            Mat4::from_translation(Vec3::new(-2.4 + 1.6 * i as f32, DECK + 0.6, 0.0))
                * Mat4::from_scale(Vec3::splat(1.2)),
        );
    }
}

/// Voxels meshed as a MagicaVoxel import is (`.vox` through the cook):
/// one quad per exposed voxel face, its four vertices its own, so every
/// face carries its own normal (unwelded, flat-shaded), coloured per
/// voxel. `solid(x, y, z)` says which cells of `size` are filled; `voxel`
/// is the cell's edge in metres, the cluster centred on x and z and
/// standing on y 0.
fn voxel_mesh(
    size: [i32; 3],
    voxel: f32,
    solid: impl Fn(i32, i32, i32) -> bool,
    color: impl Fn(i32, i32, i32) -> [f32; 4],
) -> MeshData {
    let filled = |x: i32, y: i32, z: i32| {
        (0..size[0]).contains(&x)
            && (0..size[1]).contains(&y)
            && (0..size[2]).contains(&z)
            && solid(x, y, z)
    };
    let origin = Vec3::new(size[0] as f32 * 0.5, 0.0, size[2] as f32 * 0.5);
    // (normal, u, v) per face: corners at the cell's centre + (n ± u ± v) / 2.
    let faces = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    let mut mesh = MeshData::default();
    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                if !filled(x, y, z) {
                    continue;
                }
                let centre = Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5) - origin;
                for (n, u, v) in faces {
                    let (nx, ny, nz) = (n.x as i32, n.y as i32, n.z as i32);
                    if filled(x + nx, y + ny, z + nz) {
                        continue;
                    }
                    let base = mesh.vertices.len() as u32;
                    for (cu, cv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        let p = (centre + (n + u * cu + v * cv) * 0.5) * voxel;
                        mesh.vertices.push(og_render::Vertex {
                            position: p.to_array(),
                            normal: n.to_array(),
                            uv: [(cu + 1.0) * 0.5, (1.0 - cv) * 0.5],
                            color: color(x, y, z),
                            tangent: [0.0; 4],
                        });
                    }
                    mesh.indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base,
                        base + 2,
                        base + 3,
                    ]);
                }
            }
        }
    }
    mesh
}

/// The voxel models on the setts: a tree of 0.2 m voxels (a trunk two
/// wide, a ragged canopy of 9 x 7 x 9) left of the booth, a slime mound of
/// 0.15 m voxels before it and three stone steps of 0.4 m cubes right of
/// it.
fn voxel_props(scene: &mut RenderScene) {
    let lit = scene.add_standard_material(StandardMaterial {
        roughness: 0.85,
        ..Default::default()
    });
    let tree = scene.add_mesh(voxel_mesh(
        [9, 14, 9],
        0.2,
        |x, y, z| {
            let (dx, dz) = (x as f32 - 4.0, z as f32 - 4.0);
            if y < 6 {
                return (3..5).contains(&x) && (3..5).contains(&z);
            }
            let dy = y as f32 - 9.5;
            let r = (dx * dx + dz * dz + dy * dy * 1.4).sqrt();
            r < 4.3 - hash2(x, y, z as u32) * 1.3
        },
        |x, y, z| {
            if y < 6 {
                [0.36, 0.2, 0.1, 1.0]
            } else {
                let s = 0.75 + 0.25 * hash2(z, x, y as u32);
                [0.2 * s, 0.5 * s, 0.18 * s, 1.0]
            }
        },
    ));
    scene.add_instance(
        tree,
        lit,
        Mat4::from_translation(Vec3::new(-4.7, 0.0, -0.4))
            * Mat4::from_rotation_y(0.4)
            * Mat4::from_scale(Vec3::splat(0.9)),
    );
    let slime = scene.add_mesh(voxel_mesh(
        [7, 5, 7],
        0.15,
        |x, y, z| {
            let (dx, dy, dz) = (x as f32 - 3.0, y as f32 + 0.5, z as f32 - 3.0);
            dx * dx + dz * dz + dy * dy * 1.6 < 13.0
        },
        |_, y, _| [0.35 + 0.05 * y as f32, 0.75, 0.42, 1.0],
    ));
    scene.add_instance(
        slime,
        lit,
        Mat4::from_translation(Vec3::new(0.2, 0.0, 2.3))
            * Mat4::from_rotation_y(-0.3)
            * Mat4::from_scale(Vec3::splat(0.7)),
    );
    let steps = scene.add_mesh(voxel_mesh(
        [3, 3, 2],
        0.4,
        |x, y, _| y <= 2 - x,
        |x, y, z| {
            let s = 0.8 + 0.2 * hash2(x, y, z as u32);
            [0.75 * s, 0.68 * s, 0.6 * s, 1.0]
        },
    ));
    scene.add_instance(
        steps,
        lit,
        Mat4::from_translation(Vec3::new(4.3, 0.0, -0.6)) * Mat4::from_rotation_y(-0.5),
    );
}

/// `@flat`: the style's flat shading (each face lit by its own normal)
/// and an outline that thins with distance (`outline_distance` 8 m), as a
/// low-poly game draws.
pub(super) fn flat(g: &mut GfxScene) -> Result<(), String> {
    let style = &mut g.scene.look.stylise.material;
    style.flat_shading = true;
    style.outline_distance = 8.0;
    Ok(())
}

/// `@far-ground`: an outline that thins with distance over ground that
/// runs to the horizon, as a racing game's neon-vector look draws it: a
/// 1.4 px cyan outline with `outline_distance` 120 m, from a chase camera
/// 1.2 m over a 1,600 m ground (one mesh) at a grazing angle, the rival's
/// car ahead, barriers, pylons and the city's towers down the right side
/// only. The barriers are lined; the ground's left half is plane alone and
/// is lined only where it ends, never washed over.
pub(super) fn far_ground(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let asphalt = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.05, 0.05, 0.08),
        roughness: 0.85,
        ..Default::default()
    });
    let plane = scene.add_mesh(shapes::plane(1600.0, 1.0));
    scene.add_instance(plane, asphalt, Mat4::IDENTITY);
    let wall = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.12, 0.1, 0.16),
        roughness: 0.6,
        ..Default::default()
    });
    let barrier = scene.add_mesh(shapes::cuboid(Vec3::new(0.4, 0.9, 6.0)));
    for k in 0..12 {
        let z = -6.0 - 9.0 * k as f32;
        scene.add_instance(
            barrier,
            wall,
            Mat4::from_translation(Vec3::new(5.0, 0.45, z)),
        );
    }
    // The rival's car ahead in the right lane, its tail lamps lit.
    let car = crate::stage::kit::prop(&mut scene, "car");
    car.place(
        &mut scene,
        Vec3::new(2.0, 0.0, -10.0),
        std::f32::consts::FRAC_PI_2,
        1.45,
    );
    let lamp = scene.add_mesh(shapes::cuboid(Vec3::new(0.35, 0.1, 0.04)));
    let tail = scene.add_standard_material(StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.08, 0.2),
        emissiveIntensity: 6.0,
        ..Default::default()
    });
    for x in [1.45, 2.55] {
        scene.add_instance(
            lamp,
            tail,
            Mat4::from_translation(Vec3::new(x, 0.78, -8.44)),
        );
    }
    // Pylons past the barriers, and the city's towers beyond the right
    // side: the left half stays the ground alone to its far edge.
    let pylon = scene.add_mesh(shapes::cuboid(Vec3::new(0.3, 7.0, 0.3)));
    let head = scene.add_mesh(shapes::cuboid(Vec3::new(1.6, 0.12, 0.3)));
    let neon = scene.add_standard_material(StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.25, 0.85),
        emissiveIntensity: 5.0,
        ..Default::default()
    });
    for k in 0..8 {
        let z = -10.0 - 16.0 * k as f32;
        scene.add_instance(pylon, wall, Mat4::from_translation(Vec3::new(6.4, 3.5, z)));
        scene.add_instance(head, neon, Mat4::from_translation(Vec3::new(5.8, 7.0, z)));
    }
    let tower = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    for k in 0..14 {
        let h = |n: i32| crate::stage::textures::hash2(k, n, 0x9e1);
        let (w, tall) = (20.0 + h(0) * 30.0, 40.0 + h(1) * 140.0);
        scene.add_instance(
            tower,
            wall,
            Mat4::from_translation(Vec3::new(
                40.0 + 45.0 * k as f32 + h(2) * 20.0,
                tall * 0.5,
                -260.0 - h(3) * 300.0,
            )) * Mat4::from_scale(Vec3::new(w, tall, w)),
        );
    }
    scene.look.stylise.material = MaterialStyle {
        outline_color: [0.25, 0.94, 1.0],
        outline_width: 1.4,
        outline_distance: 120.0,
        ..Default::default()
    };
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.2, 0.0),
        target: Vec3::new(0.0, 0.7, -20.0),
        far: 2000.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
