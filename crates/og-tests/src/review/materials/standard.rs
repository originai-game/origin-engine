//! The standard material: every feature of it on one board.

use crate::registry::GfxScene;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Camera, ColorSpace, Instance, InstanceFx, Mips, RenderScene, StandardMaterial,
    TextureArrayData, TextureData, TextureSource, shapes,
};

/// A tangent-space normal map of round bumps (linear RGB), `cells` across.
pub(super) fn bump_normal_map(size: u32, cells: f32) -> og_render::TextureData {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = ((x as f32 + 0.5) / size as f32 * cells).fract() - 0.5;
            let v = ((y as f32 + 0.5) / size as f32 * cells).fract() - 0.5;
            // A dome per cell: the slope of sqrt(r^2 - d^2) inside radius r;
            // glTF's convention, green up the image (rows run down it).
            let r2 = 0.16f32;
            let d2 = u * u + v * v;
            let n = if d2 < r2 {
                let h = (r2 - d2).sqrt().max(0.05);
                Vec3::new(u / h, -v / h, 1.0).normalize()
            } else {
                Vec3::Z
            };
            let enc = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
            rgba.extend_from_slice(&[enc(n.x), enc(n.y), enc(n.z), 255]);
        }
    }
    og_render::TextureData {
        width: size,
        height: size,
        rgba,
        color_space: og_render::ColorSpace::Linear,
        mips: og_render::Mips::Generate,
    }
}

/// A grille: opaque bars with holes of alpha 0 between them (sRGB).
fn grille(size: u32, bars: u32) -> og_render::TextureData {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let cell = size / bars;
            let bar = x % cell < cell / 3 || y % cell < cell / 3;
            rgba.extend_from_slice(if bar {
                &[230, 200, 120, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    og_render::TextureData {
        width: size,
        height: size,
        rgba,
        color_space: og_render::ColorSpace::Srgb,
        mips: og_render::Mips::None,
    }
}

/// An open half cylinder (no caps), its inside facing +z: double-sided
/// materials show both faces.
fn half_shell(segments: u32) -> og_render::MeshData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=segments {
        let a = std::f32::consts::PI * i as f32 / segments as f32;
        let (s, c) = a.sin_cos();
        for (y, v) in [(-0.5f32, 1.0f32), (0.5, 0.0)] {
            vertices.push(og_render::Vertex {
                position: [c * 0.5, y, -s * 0.5],
                normal: [c, 0.0, -s],
                uv: [i as f32 / segments as f32, v],
                ..Default::default()
            });
        }
    }
    for i in 0..segments {
        let a = i * 2;
        indices.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
    }
    og_render::MeshData { vertices, indices }
}

/// Four 128² tiles as one sRGB texture array's layers: red bricks, a blue
/// checker, green stripes, yellow dots on slate (alpha 1).
fn tile_layers() -> Vec<TextureData> {
    let bricks = crate::stage::textures::texture(128, ColorSpace::Srgb, |u, v| {
        let row = (v * 4.0) as u32;
        let x = (u * 2.0 + if row % 2 == 1 { 0.5 } else { 0.0 }).fract();
        let mortar = (v * 4.0).fract() < 0.08 || x < 0.04;
        if mortar {
            [0.8, 0.78, 0.72, 1.0]
        } else {
            [0.62, 0.2, 0.12, 1.0]
        }
    });
    let checker = crate::stage::textures::texture(128, ColorSpace::Srgb, |u, v| {
        if ((u * 4.0) as u32 + (v * 4.0) as u32).is_multiple_of(2) {
            [0.12, 0.3, 0.8, 1.0]
        } else {
            [0.92, 0.94, 0.96, 1.0]
        }
    });
    let stripes = crate::stage::textures::texture(128, ColorSpace::Srgb, |u, v| {
        if ((u + v) * 5.0).fract() < 0.5 {
            [0.15, 0.6, 0.25, 1.0]
        } else {
            [0.75, 0.9, 0.55, 1.0]
        }
    });
    let dots = crate::stage::textures::texture(128, ColorSpace::Srgb, |u, v| {
        let d = Vec2::new((u * 3.0).fract() - 0.5, (v * 3.0).fract() - 0.5).length();
        if d < 0.3 {
            [0.98, 0.8, 0.15, 1.0]
        } else {
            [0.2, 0.22, 0.26, 1.0]
        }
    });
    vec![bricks, checker, stripes, dots]
}

/// Every feature of the standard material (`StandardMaterial`, three.js
/// MeshStandardMaterial) on one board of rows seen from above, under the
/// sun and the sky:
/// 1. metalness 0 to 1 on gold;
/// 2. roughness 0.05 to 1 on a blue dielectric;
/// 3. emissive, a normal map on a sphere and a box, clearcoat glossy and
///    rough over a rough red base;
/// 4. an alpha-tested grille (double-sided), blended glass, a
///    double-sided shell (both faces), unlit (`StandardMaterial::basic`),
///    a flattened ellipsoid (the normal matrix);
/// 5. texture arrays (`mapArray`, `normalMapArray`): four cubes of one
///    tile material (a four-layer colour array and a four-layer normal
///    array), three picking their layer per instance
///    (`Instance::material_layer`: bricks, checker, dots) and the fourth
///    the material's own (stripes), one batch; a sphere with only a
///    normal array, its colour the white stand-in times orange;
/// 6. a blended, double-sided pane of one array material, the left half
///    on the instance's layer 0, the right on the material's 3.
pub(super) fn materials(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::ground::ground(&mut scene, 40.0, 0.5, 0.8);
    let sphere = scene.add_mesh(shapes::sphere(48, 32));
    let cube = scene.add_mesh(shapes::cuboid(Vec3::splat(0.8)));
    let quad = scene.add_mesh(shapes::plane(1.0, 1.0));
    let shell = scene.add_mesh(half_shell(32));
    let bumps = scene.add_texture(bump_normal_map(256, 6.0));
    let grille = scene.add_texture(grille(128, 4));
    let mut checker = shapes::checker(64, 4);
    checker.mips = Mips::Generate;
    let checker = scene.add_texture(checker);
    let at = |x: f32, row: f32| Vec3::new(x * 1.3 - 2.6, 0.5, -row * 1.6 + 1.6);
    let put = |scene: &mut RenderScene, mesh, m: StandardMaterial, t: Mat4| {
        let h = scene.add_standard_material(m);
        scene.add_instance(mesh, h, t);
    };
    let gold = Vec3::new(1.0, 0.78, 0.34);
    for i in 0..5 {
        let f = i as f32 / 4.0;
        // Metalness 0 to 1.
        put(
            &mut scene,
            sphere,
            StandardMaterial {
                color: gold,
                metalness: f,
                roughness: 0.3,
                ..Default::default()
            },
            Mat4::from_translation(at(i as f32, 0.0)),
        );
        // Roughness 0.05 to 1 on a blue dielectric.
        put(
            &mut scene,
            sphere,
            StandardMaterial {
                color: Vec3::new(0.12, 0.3, 0.75),
                roughness: 0.05 + 0.95 * f,
                ..Default::default()
            },
            Mat4::from_translation(at(i as f32, 1.0)),
        );
    }
    // Row 3: emissive, normal map (sphere, box), clearcoat glossy and rough.
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::splat(0.05),
            emissive: Vec3::new(1.0, 0.45, 0.1),
            emissiveIntensity: 3.0,
            ..Default::default()
        },
        Mat4::from_translation(at(0.0, 2.0)),
    );
    let bumpy = StandardMaterial {
        color: Vec3::new(0.75, 0.72, 0.68),
        roughness: 0.45,
        normalMap: bumps.slot(),
        ..Default::default()
    };
    put(
        &mut scene,
        sphere,
        bumpy,
        Mat4::from_translation(at(1.0, 2.0)),
    );
    put(
        &mut scene,
        cube,
        bumpy,
        Mat4::from_translation(at(2.0, 2.0) - Vec3::Y * 0.1) * Mat4::from_rotation_y(0.6),
    );
    for (i, coat_rough) in [(3.0, 0.03), (4.0, 0.35)] {
        put(
            &mut scene,
            sphere,
            StandardMaterial {
                color: Vec3::new(0.7, 0.06, 0.05),
                roughness: 0.75,
                clearcoat: 1.0,
                clearcoatRoughness: coat_rough,
                ..Default::default()
            },
            Mat4::from_translation(at(i, 2.0)),
        );
    }
    // Row 4: alpha mask, blended glass, double-sided, unlit, the ellipsoid.
    put(
        &mut scene,
        quad,
        StandardMaterial {
            map: grille.slot(),
            alphaTest: 0.5,
            side: 2,
            roughness: 0.6,
            ..Default::default()
        },
        Mat4::from_translation(at(0.0, 3.0) + Vec3::Y * 0.1)
            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
            * Mat4::from_scale(Vec3::splat(1.0)),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::new(0.6, 0.9, 0.8),
            opacity: 0.35,
            transparent: 1,
            roughness: 0.05,
            ..Default::default()
        },
        Mat4::from_translation(at(1.0, 3.0)),
    );
    put(
        &mut scene,
        shell,
        StandardMaterial {
            map: checker.slot(),
            color: Vec3::new(1.0, 0.85, 0.6),
            side: 2,
            roughness: 0.7,
            ..Default::default()
        },
        Mat4::from_translation(at(2.0, 3.0)) * Mat4::from_rotation_y(-0.5),
    );
    put(
        &mut scene,
        cube,
        StandardMaterial::basic(Vec3::new(0.95, 0.3, 0.7)),
        Mat4::from_translation(at(3.0, 3.0) - Vec3::Y * 0.1) * Mat4::from_rotation_y(0.4),
    );
    put(
        &mut scene,
        sphere,
        StandardMaterial {
            color: Vec3::new(0.85, 0.85, 0.82),
            roughness: 0.2,
            ..Default::default()
        },
        Mat4::from_translation(at(4.0, 3.0) - Vec3::Y * 0.25)
            * Mat4::from_scale(Vec3::new(1.15, 0.45, 1.15)),
    );
    // Row 5: texture arrays, one tile material picking its layer per
    // instance.
    let colours = tile_layers();
    let normals: Vec<TextureData> = [3.0, 5.0, 8.0, 2.0]
        .map(|cells| bump_normal_map(128, cells))
        .to_vec();
    let array = |scene: &mut RenderScene, layers: &[TextureData]| {
        scene
            .add_texture_array(TextureArrayData {
                layers: layers.iter().cloned().map(TextureSource::Rgba).collect(),
            })
            .expect("same-sized layers")
            .slot()
    };
    let tiles = array(&mut scene, &colours);
    let bumps = array(&mut scene, &normals);
    let tile_material = scene.add_standard_material(StandardMaterial {
        mapArray: tiles,
        mapLayer: 2,
        normalMapArray: bumps,
        normalMapLayer: 2,
        roughness: 0.55,
        ..Default::default()
    });
    let layered = |scene: &mut RenderScene, mesh, material, transform, layer| {
        scene.objects.instances.push(Instance {
            mesh,
            material,
            transform,
            material_layer: layer,
            fx: InstanceFx::NONE,
            cast_shadows: true,
            receive_shadows: true,
            sway: 0.0,
        });
    };
    for (i, layer) in [Some(0), Some(1), Some(3), None].into_iter().enumerate() {
        layered(
            &mut scene,
            cube,
            tile_material,
            Mat4::from_translation(at(i as f32, 4.0) - Vec3::Y * 0.1) * Mat4::from_rotation_y(0.35),
            layer,
        );
    }
    let bumpy = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.95, 0.5, 0.15),
        normalMapArray: bumps,
        normalMapLayer: 1,
        roughness: 0.35,
        ..Default::default()
    });
    scene.add_instance(sphere, bumpy, Mat4::from_translation(at(4.0, 4.0)));
    // Row 6: a blended pane of one array material, double-sided, standing
    // across the board's back; two instances, side by side.
    let glass = scene.add_standard_material(StandardMaterial {
        mapArray: tiles,
        mapLayer: 3,
        transparent: 1,
        opacity: 0.65,
        side: 2,
        roughness: 0.3,
        ..Default::default()
    });
    let pane = scene.add_mesh(shapes::plane(1.6, 1.0));
    for (x, layer) in [(1.0, Some(0)), (3.0, None)] {
        layered(
            &mut scene,
            pane,
            glass,
            Mat4::from_translation(at(x, 5.0) + Vec3::Y * 0.3)
                * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
            layer,
        );
    }
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.55, 0.6, 0.5));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 7.8, 4.8),
        target: Vec3::new(0.0, 0.0, -2.6),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
