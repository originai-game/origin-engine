//! `showcase-interior`: Vaulted stone & dark-timber architectural gallery hall
//! with tall arched clerestory windows casting volumetric sunbeams onto a tiled
//! floor, baked multi-bounce GI (`og-bake` on native), warm wall sconces and a
//! central chandelier, and 4 hero physical PBR material pedestals (brushed
//! brass, clearcoat crimson lacquer, transmissive frosted glass orb, woven
//! crimson-velvet cloth banner) with zero light leaks or crushed blacks.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::dark;
use crate::stage::mesh::{glow, matte, put, quad, transformed};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_env::volume::{Placement, Volume};
use og_render::{
    Camera, ColorSpace, FogVolume, LightDesc, LightKind, Material, MeshData, Mips, Projection,
    RenderScene, StandardMaterial, TextureData, Vertex, shapes,
};

/// Procedural tile pattern for the gallery floor: inlaid dark slate & warm limestone.
fn gallery_floor_texture(size: u32) -> TextureData {
    let mut tex = crate::stage::textures::texture(size, ColorSpace::Srgb, |u, v| {
        let tx = (u * 4.0).floor() as i32;
        let ty = (v * 4.0).floor() as i32;
        let fx = (u * 4.0).fract();
        let fy = (v * 4.0).fract();
        let grout = fx < 0.035 || fx > 0.965 || fy < 0.035 || fy > 0.965;
        let n = crate::stage::textures::tiling_fbm(u * 2.0, v * 2.0, 4, 0x711e);
        if grout {
            return [42, 39, 36, 255];
        }
        let light_tile = (tx + ty) % 2 == 0;
        let base = if light_tile {
            [178.0, 166.0, 148.0]
        } else {
            [74.0, 70.0, 68.0]
        };
        let v_mod = 0.88 + 0.22 * n;
        [
            (base[0] * v_mod).clamp(0.0, 255.0) as u8,
            (base[1] * v_mod).clamp(0.0, 255.0) as u8,
            (base[2] * v_mod).clamp(0.0, 255.0) as u8,
            255,
        ]
    });
    tex.mips = Mips::Generate;
    tex
}

/// Radial brushed-metal anisotropy direction map (`KHR_materials_anisotropy`).
fn brushed_anisotropy_map(size: u32) -> TextureData {
    crate::stage::textures::texture(size, ColorSpace::Linear, |u, v| {
        let d = Vec2::new(u - 0.5, 0.5 - v);
        let t = Vec2::new(-d.y, d.x).normalize_or(Vec2::X);
        [t.x * 0.5 + 0.5, t.y * 0.5 + 0.5, 1.0, 1.0]
    })
}

/// Builds a softly pleated woven cloth banner mesh hanging from `y = 0` down to `-height`.
fn draped_banner_mesh(width: f32, height: f32, cols: u32, rows: u32) -> MeshData {
    let mut vertices = Vec::with_capacity(((cols + 1) * (rows + 1)) as usize);
    let mut indices = Vec::with_capacity((cols * rows * 6) as usize);
    for r in 0..=rows {
        let v = r as f32 / rows as f32;
        let y = -v * height;
        let hang = v.powf(0.8);
        for c in 0..=cols {
            let u = c as f32 / cols as f32;
            let x = (u - 0.5) * width;
            let phase = u * std::f32::consts::TAU * 3.0;
            let z = phase.sin() * 0.09 * hang + (v * 3.2).sin() * 0.03 * hang;
            let dz_dx = (phase.cos() * std::f32::consts::TAU * 3.0 / width) * 0.09 * hang;
            let n = Vec3::new(-dz_dx, 0.0, 1.0).normalize();
            vertices.push(Vertex {
                position: [x, y, z],
                normal: n.to_array(),
                uv: [u, v],
                color: [1.0; 4],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    let stride = cols + 1;
    for r in 0..rows {
        for c in 0..cols {
            let a = r * stride + c;
            let b = a + 1;
            let d = a + stride;
            let e = d + 1;
            indices.extend_from_slice(&[a, d, b, b, d, e]);
        }
    }
    MeshData { vertices, indices }
}

/// Builds the closed vaulted architectural shell parts `(mesh, bake_albedo, draw_material)`.
fn build_gallery_shell(scene: &mut RenderScene) -> Vec<(MeshData, Vec3, StandardMaterial)> {
    let floor_tex = scene.add_texture(gallery_floor_texture(512));
    let [planks_col, planks_nrm, _] = kit::surface_textures(scene, "planks");
    let [stone_col, stone_nrm, _] = kit::surface_textures(scene, "stone");

    let floor_mat = StandardMaterial {
        color: Vec3::ONE,
        map: floor_tex.slot(),
        normalMap: stone_nrm.slot(),
        roughness: 0.34,
        ..Default::default()
    };
    let plaster = |tint: Vec3| StandardMaterial {
        color: tint,
        map: stone_col.slot(),
        normalMap: stone_nrm.slot(),
        roughness: 0.86,
        ..Default::default()
    };
    let timber = StandardMaterial {
        color: Vec3::new(0.42, 0.31, 0.22),
        map: planks_col.slot(),
        normalMap: planks_nrm.slot(),
        roughness: 0.72,
        ..Default::default()
    };

    let warm_stone = Vec3::new(0.62, 0.57, 0.50);
    let vault_stone = Vec3::new(0.55, 0.51, 0.45);
    let timber_albedo = Vec3::new(0.14, 0.10, 0.07);
    let floor_albedo = Vec3::new(0.24, 0.22, 0.20);

    let box_part = |min: Vec3, max: Vec3, albedo: Vec3, mat: StandardMaterial| {
        let size = max - min;
        (
            transformed(
                shapes::cuboid(size),
                Mat4::from_translation((min + max) * 0.5),
            ),
            albedo,
            mat,
        )
    };

    // Hall bounds: x in [-5.5, 5.5], y in [0.0, 5.8], z in [-9.0, 7.0].
    let mut parts: Vec<(MeshData, Vec3, StandardMaterial)> = vec![
        // Inlaid tiled floor (tiled UV via kit::slab).
        (
            kit::slab(Vec2::new(-5.5, -9.0), Vec2::new(5.5, 7.0), 0.0, 2.2),
            floor_albedo,
            floor_mat,
        ),
        // Vaulted dark-timber ceiling panels (pitched slightly for architectural depth).
        (
            quad(
                Vec3::new(-5.5, 5.4, -9.0),
                Vec3::new(0.0, 6.4, -9.0),
                Vec3::new(0.0, 6.4, 7.0),
                Vec3::new(-5.5, 5.4, 7.0),
            ),
            timber_albedo,
            timber,
        ),
        (
            quad(
                Vec3::new(0.0, 6.4, -9.0),
                Vec3::new(5.5, 5.4, -9.0),
                Vec3::new(5.5, 5.4, 7.0),
                Vec3::new(0.0, 6.4, 7.0),
            ),
            timber_albedo,
            timber,
        ),
        // Back apse wall (-z).
        (
            quad(
                Vec3::new(-5.5, 0.0, -9.0),
                Vec3::new(5.5, 0.0, -9.0),
                Vec3::new(5.5, 6.4, -9.0),
                Vec3::new(-5.5, 6.4, -9.0),
            ),
            warm_stone,
            plaster(warm_stone),
        ),
        // Front wall behind camera (+z) so multi-bounce GI stays sealed.
        (
            quad(
                Vec3::new(5.5, 0.0, 7.0),
                Vec3::new(-5.5, 0.0, 7.0),
                Vec3::new(-5.5, 6.4, 7.0),
                Vec3::new(5.5, 6.4, 7.0),
            ),
            warm_stone,
            plaster(warm_stone),
        ),
        // Right gallery wall (+x).
        (
            quad(
                Vec3::new(5.5, 0.0, -9.0),
                Vec3::new(5.5, 0.0, 7.0),
                Vec3::new(5.5, 5.4, 7.0),
                Vec3::new(5.5, 5.4, -9.0),
            ),
            warm_stone,
            plaster(warm_stone),
        ),
        // Left clerestory wall (-x): solid lower dado + solid upper lintel + solid piers
        // framing 3 tall clerestory window openings at z in [-7.2..-5.2], [-3.8..-1.8], [-0.4..1.6].
        box_part(
            Vec3::new(-5.8, 0.0, -9.0),
            Vec3::new(-5.45, 2.3, 7.0),
            warm_stone,
            plaster(warm_stone),
        ),
        box_part(
            Vec3::new(-5.8, 4.75, -9.0),
            Vec3::new(-5.45, 5.5, 7.0),
            vault_stone,
            plaster(vault_stone),
        ),
    ];

    // Clerestory window piers on the left wall (tightly sealed top & bottom).
    for (z0, z1) in [(-9.0, -7.2), (-5.2, -3.8), (-1.8, -0.4), (1.6, 7.0)] {
        parts.push(box_part(
            Vec3::new(-5.8, 2.3, z0),
            Vec3::new(-5.45, 4.75, z1),
            warm_stone,
            plaster(warm_stone),
        ));
    }

    // Transverse dark-timber roof tie-beams & stone pilasters framing the nave bays.
    for z in [-7.2, -3.8, -0.4, 3.0] {
        parts.push(box_part(
            Vec3::new(-5.5, 5.05, z - 0.16),
            Vec3::new(5.5, 5.45, z + 0.16),
            timber_albedo,
            timber,
        ));
        parts.push(box_part(
            Vec3::new(5.1, 0.0, z - 0.3),
            Vec3::new(5.5, 5.4, z + 0.3),
            vault_stone,
            plaster(vault_stone),
        ));
    }

    // Raised stone dais along the apse end anchoring the 4 hero pedestals.
    parts.push(box_part(
        Vec3::new(-4.4, 0.0, -6.2),
        Vec3::new(4.4, 0.22, -2.0),
        Vec3::new(0.46, 0.43, 0.39),
        plaster(Vec3::new(0.54, 0.50, 0.45)),
    ));

    parts
}

/// Adds baked multi-bounce GI lightmaps and L1 irradiance probe volume on native;
/// on wasm32 (`og-bake` is native-only), attaches the meshes directly with warm bounce lights.
fn bake_or_place_shell(
    scene: &mut RenderScene,
    parts: Vec<(MeshData, Vec3, StandardMaterial)>,
    lights: &[LightDesc],
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use og_render::{BakedMesh, LightmapPages, LightmapUvs, ProbeVolume};
        use std::sync::Arc;

        let mut bake = og_bake::Scene {
            sky: og_bake::SkyModel::Constant(Vec3::new(0.32, 0.29, 0.24)),
            ..Default::default()
        };
        for (i, (mesh, albedo, _)) in parts.iter().enumerate() {
            bake.materials.push(og_bake::Material {
                base_color: *albedo,
                ..Default::default()
            });
            bake.meshes.push(og_bake::Mesh {
                positions: mesh
                    .vertices
                    .iter()
                    .map(|v| Vec3::from(v.position))
                    .collect(),
                normals: mesh.vertices.iter().map(|v| Vec3::from(v.normal)).collect(),
                indices: mesh.indices.clone(),
                material: i,
                lightmapped: true,
                ..Default::default()
            });
        }
        bake.lights.extend_from_slice(lights);

        let unwrap: Vec<og_bake::UnwrapMesh> = parts
            .iter()
            .map(|(m, _, _)| og_bake::UnwrapMesh {
                positions: m.vertices.iter().map(|v| v.position).collect(),
                normals: m.vertices.iter().map(|v| v.normal).collect(),
                indices: m.indices.clone(),
            })
            .collect();
        let atlas = og_bake::unwrap(
            &unwrap,
            &og_bake::PackSettings {
                texels_per_unit: 8.0,
                max_size: 256,
                ..Default::default()
            },
        )?;
        let lit: Vec<usize> = (0..parts.len()).collect();
        let lm_profile = og_bake::BakeProfile::CanonicalCpu {
            samples: 48,
            pass: 24,
            bounces: 3,
            denoise: true,
            threads: 1,
            seed: 42,
        };
        let lightmap = og_bake::lightmap::bake(&bake, &atlas, &lit, &lm_profile, &mut |_, _, _| {});
        let vol_desc = og_bake::VolumeDesc {
            min: Vec3::new(-5.1, 0.25, -8.5),
            max: Vec3::new(5.1, 5.2, 6.0),
            spacing: 1.25,
        };
        let vol_profile = og_bake::BakeProfile::CanonicalCpu {
            samples: 48,
            pass: 24,
            bounces: 3,
            denoise: false,
            threads: 1,
            seed: 42,
        };
        let volume = og_bake::volume::bake(&bake, &vol_desc, &vol_profile);
        let pages = Arc::new(LightmapPages {
            width: lightmap.width,
            height: lightmap.height,
            pages: lightmap
                .pages
                .into_iter()
                .map(|p| og_render::LightmapPage {
                    irradiance: p.irradiance,
                    direction: p.direction,
                })
                .collect(),
        });

        for ((mesh, _, mat), a) in parts.into_iter().zip(&atlas.meshes) {
            let lit_mesh = MeshData {
                vertices: a
                    .vertices
                    .iter()
                    .map(|v| mesh.vertices[v.xref as usize])
                    .collect(),
                indices: a.indices.clone(),
            };
            let uvs = a
                .vertices
                .iter()
                .map(|v| {
                    [
                        v.uv[0] / atlas.width as f32,
                        v.uv[1] / atlas.height as f32,
                        v.page as f32,
                    ]
                })
                .collect();
            let handle = scene.add_mesh(lit_mesh);
            scene.lighting.baked.meshes.insert(
                handle.index(),
                BakedMesh {
                    pages: pages.clone(),
                    uvs: Arc::new(LightmapUvs { uvs }),
                },
            );
            let mat_h = scene.add_standard_material(mat);
            scene.add_instance(handle, mat_h, Mat4::IDENTITY);
        }
        scene.lighting.baked.volumes.push(ProbeVolume {
            min: volume.min,
            max: volume.max,
            counts: volume.counts,
            probes: Arc::new(volume.probes),
        });
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = lights;
        for (mesh, _, mat) in parts {
            let h = scene.add_mesh(mesh);
            let m = scene.add_standard_material(mat);
            scene.add_instance(h, m, Mat4::IDENTITY);
        }
        scene.lighting.environment.intensity = 0.22;
        Ok(())
    }
}

/// Builds the 4 hero physical PBR material pedestals across the gallery dais.
fn add_hero_pedestals(scene: &mut RenderScene) {
    let plinth_mat = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.14, 0.13, 0.13),
        roughness: 0.38,
        ..Default::default()
    });
    let trim_mat = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.86, 0.68, 0.34),
        metalness: 1.0,
        roughness: 0.28,
        ..Default::default()
    });
    let plinth_body = scene.add_mesh(shapes::cuboid(Vec3::new(0.95, 1.08, 0.95)));
    let plinth_cap = scene.add_mesh(shapes::cuboid(Vec3::new(1.06, 0.08, 1.06)));
    let sphere = scene.add_mesh(shapes::sphere(48, 36));
    let torus = scene.add_mesh(og_render::geometry::primitives::torus(
        0.34,
        0.11,
        24,
        48,
        std::f32::consts::TAU,
    ));

    let positions = [
        Vec3::new(-3.0, 0.22, -3.4),
        Vec3::new(-1.05, 0.22, -4.3),
        Vec3::new(1.05, 0.22, -4.3),
        Vec3::new(3.0, 0.22, -3.4),
    ];
    for p in positions {
        scene.add_instance(
            plinth_body,
            plinth_mat,
            Mat4::from_translation(p + Vec3::Y * 0.54),
        );
        scene.add_instance(
            plinth_cap,
            trim_mat,
            Mat4::from_translation(p + Vec3::Y * 1.12),
        );
    }

    // 1. Brushed anisotropic gold/brass orb + collar ring.
    let swirl = scene.add_texture(brushed_anisotropy_map(256));
    let brass_mat = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.94, 0.74, 0.34),
        metalness: 1.0,
        roughness: 0.24,
        anisotropy: 0.88,
        anisotropyMap: swirl.slot(),
        ..Default::default()
    });
    scene.add_instance(
        sphere,
        brass_mat,
        Mat4::from_translation(positions[0] + Vec3::Y * 1.62) * Mat4::from_scale(Vec3::splat(0.88)),
    );

    // 2. Crimson clearcoat lacquer sculpture (nested torus + glossy core).
    let lacquer_mat = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.62, 0.045, 0.045),
        roughness: 0.55,
        clearcoat: 1.0,
        clearcoatRoughness: 0.05,
        ..Default::default()
    });
    scene.add_instance(
        torus,
        lacquer_mat,
        Mat4::from_translation(positions[1] + Vec3::Y * 1.64)
            * Mat4::from_rotation_y(0.45)
            * Mat4::from_rotation_x(0.35),
    );
    scene.add_instance(
        sphere,
        lacquer_mat,
        Mat4::from_translation(positions[1] + Vec3::Y * 1.64) * Mat4::from_scale(Vec3::splat(0.38)),
    );

    // 3. Frosted transmissive glass orb refracting a warm backdrop column behind it.
    let glass_mat = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.92, 0.98, 1.0),
        roughness: 0.14,
        ior: 1.52,
        transmission: 0.92,
        thickness: 0.9,
        attenuationColor: Vec3::new(0.36, 0.82, 0.88),
        attenuationDistance: 1.35,
        ..Default::default()
    });
    scene.add_instance(
        sphere,
        glass_mat,
        Mat4::from_translation(positions[2] + Vec3::Y * 1.64) * Mat4::from_scale(Vec3::splat(0.92)),
    );

    // 4. Woven crimson-velvet cloth banner hung on a brass T-stand above pedestal 4.
    let stand_top = positions[3] + Vec3::Y * 2.55;
    put(
        scene,
        shapes::cuboid(Vec3::new(0.06, 1.4, 0.06)),
        StandardMaterial {
            color: Vec3::new(0.84, 0.66, 0.32),
            metalness: 1.0,
            roughness: 0.3,
            ..Default::default()
        },
        Mat4::from_translation(positions[3] + Vec3::new(0.0, 1.86, -0.18)),
    );
    put(
        scene,
        shapes::cuboid(Vec3::new(1.05, 0.06, 0.06)),
        StandardMaterial {
            color: Vec3::new(0.84, 0.66, 0.32),
            metalness: 1.0,
            roughness: 0.3,
            ..Default::default()
        },
        Mat4::from_translation(stand_top + Vec3::new(0.0, 0.0, -0.18)),
    );
    let velvet_mat = StandardMaterial {
        color: Vec3::new(0.14, 0.015, 0.035),
        roughness: 0.96,
        sheen: 1.0,
        sheenColor: Vec3::new(0.95, 0.52, 0.58),
        sheenRoughness: 0.45,
        side: 2,
        ..Default::default()
    };
    put(
        scene,
        draped_banner_mesh(0.9, 1.32, 24, 20),
        velvet_mat,
        Mat4::from_translation(stand_top + Vec3::new(0.0, -0.02, -0.1))
            * Mat4::from_rotation_y(-0.22),
    );
}

/// Builds the vaulted architectural gallery showcase scene (`showcase-interior`).
pub(super) fn showcase_interior(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    dark(&mut scene, 0.04);

    // 1. Clerestory sunbeam spot lights + warm wall sconces + central chandelier.
    let mut lights = Vec::new();
    for &z in &[-6.2_f32, -2.8, 0.6] {
        // Golden afternoon daylight pouring diagonally through each arched clerestory window.
        lights.push(LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(0.76, -0.62, 0.18).normalize(),
                angle_degrees: 34.0,
                penumbra: 0.45,
            },
            position: Vec3::new(-6.6, 4.4, z),
            color: Vec3::new(1.0, 0.88, 0.68),
            intensity: 190.0,
            range: 20.0,
            radius: 0.25,
            cast_shadows: true,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Stationary,
        });
        // Emissive window sky plane outside the clerestory aperture.
        put(
            &mut scene,
            shapes::cuboid(Vec3::new(0.06, 2.35, 1.9)),
            glow(Vec3::new(1.0, 0.90, 0.72), 4.5),
            Mat4::from_translation(Vec3::new(-5.95, 3.52, z)),
        );
    }

    // Warm wall sconces along the right masonry wall.
    for &z in &[-5.6_f32, -2.0, 1.6] {
        let sconce_pos = Vec3::new(5.0, 2.9, z);
        put(
            &mut scene,
            shapes::cuboid(Vec3::new(0.32, 0.14, 0.16)),
            matte(Vec3::splat(0.06), 0.4),
            Mat4::from_translation(Vec3::new(5.32, 2.75, z)),
        );
        put(
            &mut scene,
            shapes::sphere(14, 10),
            glow(Vec3::new(1.0, 0.64, 0.28), 5.5),
            Mat4::from_scale_rotation_translation(Vec3::splat(0.22), Quat::IDENTITY, sconce_pos),
        );
        lights.push(LightDesc {
            kind: LightKind::Point,
            position: sconce_pos + Vec3::new(-0.3, 0.0, 0.0),
            color: Vec3::new(1.0, 0.64, 0.30),
            intensity: 18.0,
            range: 10.0,
            radius: 0.12,
            cast_shadows: false,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Stationary,
        });
    }

    // Suspended iron-ring chandelier illuminating the central hero pedestals.
    let chand_pos = Vec3::new(0.0, 4.35, -3.5);
    let iron = scene.add_material(Material {
        base_color: [0.07, 0.07, 0.08, 1.0],
        metallic: 0.85,
        roughness: 0.42,
        ..Default::default()
    });
    let ring_mesh = scene.add_mesh(og_render::geometry::primitives::torus(
        1.05,
        0.05,
        12,
        36,
        std::f32::consts::TAU,
    ));
    scene.add_instance(
        ring_mesh,
        iron,
        Mat4::from_translation(chand_pos) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
    );
    let chain = scene.add_mesh(shapes::cuboid(Vec3::new(0.04, 2.0, 0.04)));
    scene.add_instance(
        chain,
        iron,
        Mat4::from_translation(chand_pos + Vec3::Y * 1.0),
    );
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        let candle = chand_pos + Vec3::new(a.cos() * 1.05, 0.14, a.sin() * 1.05);
        put(
            &mut scene,
            shapes::sphere(10, 8),
            glow(Vec3::new(1.0, 0.72, 0.36), 6.0),
            Mat4::from_scale_rotation_translation(Vec3::splat(0.14), Quat::IDENTITY, candle),
        );
    }
    lights.push(LightDesc {
        kind: LightKind::Point,
        position: chand_pos - Vec3::Y * 0.25,
        color: Vec3::new(1.0, 0.76, 0.46),
        intensity: 34.0,
        range: 14.0,
        radius: 0.25,
        cast_shadows: true,
        sheltered: false,
        exposure_weight: 1.0,
        mobility: og_render::LightMobility::Stationary,
    });

    scene.lighting.lights = lights.clone();

    // 2. Closed vaulted hall with baked multi-bounce GI lightmaps + irradiance probes.
    let shell_parts = build_gallery_shell(&mut scene);
    bake_or_place_shell(&mut scene, shell_parts, &lights)?;

    // 3. Architectural stone columns & apse arch framing the hero pedestals.
    let col = kit::prop(&mut scene, "column");
    for &(x, z) in &[(-4.5, -6.8), (4.5, -6.8), (-4.5, -1.6), (4.5, -1.6)] {
        col.place(&mut scene, Vec3::new(x, 0.0, z), 0.0, 5.15);
    }
    kit::prop(&mut scene, "arch").place(&mut scene, Vec3::new(0.0, 0.22, -7.8), 0.0, 4.9);

    // 4. Four hero physical PBR material pedestals.
    add_hero_pedestals(&mut scene);

    // 5. Localized volumetric fog volume across the nave so clerestory sunbeams glow.
    scene.atmosphere.fog_volumes.push(FogVolume {
        at: Placement::at(Vec3::new(-0.4, 2.6, -2.8)),
        volume: Some(Volume {
            size: Vec3::new(10.4, 5.0, 12.0),
            radius: 0.0,
            fade: 0.8,
        }),
        color: Vec3::new(1.0, 0.94, 0.84),
        density: 0.045,
        scattering: 1.35,
    });

    // 6. Balanced interior camera framing all 4 hero pedestals, sunbeams & vaulted ceiling.
    scene.frame.camera = Camera {
        position: Vec3::new(0.65, 2.05, 3.85),
        target: Vec3::new(-0.15, 1.75, -4.4),
        near: 0.1,
        far: 60.0,
        projection: Projection::Perspective {
            fov_y_degrees: 50.0,
        },
        ..Default::default()
    };

    g.scene = scene;
    g.frames = 12;
    Ok(())
}
