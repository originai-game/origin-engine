//! Baked light: og-bake's lightmaps and a baked irradiance region in a cellar.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::dark;
use crate::stage::mesh::{glow, matte, put, quad, transformed};
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Camera, ColorSpace, LightDesc, LightKind, MeshData, Mips, RenderScene, StandardMaterial,
    TextureData, shapes,
};

/// og-bake's lightmaps and a baked irradiance region, baked when the scene is built
/// (xatlas charts, 64 paths a texel, one thread: the same pages every
/// build), drawn through every kind of lit batch. A monastery's closed
/// cellar at night, 4 × 3 × 4 m, seen from just inside its front wall,
/// lit by one lantern hung under the middle of its ceiling (a stationary
/// spot thrown down): a plank floor, a limewashed ceiling and back wall,
/// the left wall painted red and the right green, a plastered pier
/// standing out of the back wall on the left and a plank chest at the
/// front right, every one of them lightmapped, and wine barrels and
/// crates lit by the cellar's irradiance region. The ceiling is a physical
/// material, the back wall a plain one from compact vertices, the pier
/// an array-map material and the chest a material shader; the floor and
/// side walls standard: each draws its bake (one that ignored it would
/// take the dark ambient instead, the ceiling near black). The lantern
/// and its shadows are drawn live; the bake carries the bounces: the
/// pier's side and the floor take red from the left wall, the chest green
/// from the right, and the ceiling is lit by bounces alone.
pub(super) fn gi_baked(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    dark(&mut scene, 0.1);
    let [planks, planks_normal, _] = kit::surface_textures(&mut scene, "planks");
    let [_, stone_normal, _] = kit::surface_textures(&mut scene, "stone");
    let paint = |color: Vec3| StandardMaterial {
        color,
        normalMap: stone_normal.slot(),
        roughness: 0.9,
        ..Default::default()
    };
    let wood = |tint: Vec3| StandardMaterial {
        color: tint,
        map: planks.slot(),
        normalMap: planks_normal.slot(),
        roughness: 0.85,
        ..Default::default()
    };
    // The planks' mean linear albedo (their colour map averaged), which
    // og-bake bakes them with.
    let planks_albedo = Vec3::new(0.165, 0.143, 0.115);
    let (white, red, green) = (
        Vec3::new(0.78, 0.75, 0.68),
        Vec3::new(0.6, 0.07, 0.04),
        Vec3::new(0.09, 0.36, 0.11),
    );
    let block = |min: Vec3, max: Vec3| {
        let size = max - min;
        transformed(
            shapes::cuboid(size),
            Mat4::from_translation((min + max) * 0.5),
        )
    };
    // (mesh, the albedo it is baked with, how it draws)
    let parts: Vec<(MeshData, Vec3, StandardMaterial)> = vec![
        (
            quad(
                Vec3::new(-2.0, 0.0, 2.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(2.0, 0.0, -2.0),
                Vec3::new(-2.0, 0.0, -2.0),
            ),
            planks_albedo * 1.2,
            wood(Vec3::splat(1.2)),
        ),
        (
            quad(
                Vec3::new(-2.0, 3.0, -2.0),
                Vec3::new(2.0, 3.0, -2.0),
                Vec3::new(2.0, 3.0, 2.0),
                Vec3::new(-2.0, 3.0, 2.0),
            ),
            white,
            paint(white),
        ),
        (
            quad(
                Vec3::new(-2.0, 0.0, -2.0),
                Vec3::new(2.0, 0.0, -2.0),
                Vec3::new(2.0, 3.0, -2.0),
                Vec3::new(-2.0, 3.0, -2.0),
            ),
            white,
            paint(white),
        ),
        (
            quad(
                Vec3::new(-2.0, 0.0, 2.0),
                Vec3::new(-2.0, 0.0, -2.0),
                Vec3::new(-2.0, 3.0, -2.0),
                Vec3::new(-2.0, 3.0, 2.0),
            ),
            red,
            paint(red),
        ),
        (
            quad(
                Vec3::new(2.0, 0.0, -2.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(2.0, 3.0, 2.0),
                Vec3::new(2.0, 3.0, -2.0),
            ),
            green,
            paint(green),
        ),
        (
            block(Vec3::new(-1.5, 0.0, -2.0), Vec3::new(-0.7, 3.0, -1.45)),
            white,
            paint(white),
        ),
        (
            block(Vec3::new(0.7, 0.0, 0.2), Vec3::new(1.8, 0.6, 0.9)),
            planks_albedo * 1.2,
            wood(Vec3::splat(1.2)),
        ),
        // The front wall behind the camera: the cellar is closed, so what
        // faces the camera takes the light the front wall bounces back.
        (
            quad(
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(-2.0, 0.0, 2.0),
                Vec3::new(-2.0, 3.0, 2.0),
                Vec3::new(2.0, 3.0, 2.0),
            ),
            white,
            paint(white),
        ),
    ];
    let lantern = Vec3::new(0.0, 2.75, 0.0);
    let spot = LightDesc {
        kind: LightKind::Spot {
            direction: Vec3::NEG_Y,
            angle_degrees: 62.0,
            penumbra: 0.4,
        },
        position: lantern - Vec3::Y * 0.12,
        color: Vec3::new(1.0, 0.78, 0.5),
        intensity: 16.0,
        range: 8.0,
        radius: 0.0,
        cast_shadows: true,
        sheltered: false,
        exposure_weight: 1.0,
        mobility: og_render::LightMobility::Stationary,
    };
    scene.lighting.lights.push(spot);
    put(
        &mut scene,
        shapes::sphere(16, 12),
        glow(Vec3::new(1.0, 0.78, 0.5), 6.0),
        Mat4::from_scale_rotation_translation(Vec3::splat(0.16), Quat::IDENTITY, lantern),
    );
    // The lantern's chain and the cellar's stores, lit by its irradiance region.
    put(
        &mut scene,
        shapes::cuboid(Vec3::new(0.02, 0.17, 0.02)),
        matte(Vec3::splat(0.05), 0.5),
        Mat4::from_translation(lantern + Vec3::Y * 0.165),
    );
    let barrel = kit::prop(&mut scene, "winebarrel");
    barrel.place(&mut scene, Vec3::new(-1.5, 0.0, 0.25), 0.4, 0.95);
    barrel.place(&mut scene, Vec3::new(-1.45, 0.0, -0.6), 1.5, 0.95);
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(1.3, 0.0, -1.5), 0.2, 0.6);
    crate_.place(&mut scene, Vec3::new(1.35, 0.6, -1.55), -0.15, 0.55);
    let lights = [spot];
    let (meshes, materials): (Vec<_>, Vec<_>) = parts
        .into_iter()
        .map(|(m, albedo, draw)| ((m, albedo), draw))
        .unzip();
    bake_parts(
        &mut scene,
        meshes,
        BakeLight {
            sky: Vec3::splat(0.02),
            lights: &lights,
            volume: og_bake::VolumeDesc {
                min: Vec3::new(-1.9, 0.05, -1.9),
                max: Vec3::new(1.9, 2.9, 1.9),
                spacing: 0.4,
            },
        },
        &mut |scene: &mut RenderScene, i, mesh, _| {
            if i == 2 {
                scene.set_vertex_encoding(mesh, og_render::VertexEncoding::Compact);
            }
            let material = part_material(scene, i, materials[i]);
            scene.add_instance(mesh, material, Mat4::IDENTITY);
        },
    )?;
    // Inside, at the front wall.
    scene.frame.camera = Camera {
        position: Vec3::new(0.5, 1.55, 1.85),
        target: Vec3::new(-0.2, 1.1, -1.0),
        projection: og_render::Projection::Perspective {
            fov_y_degrees: 62.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// The material of the cellar's part `i` (0 floor, 1 ceiling, 2 back
/// wall, 3 and 4 the side walls, 5 the pier, 6 the chest, 7 the front
/// wall): `m`, drawn by the batch kind [`gi_baked`] names for it (the
/// back wall's compact vertices are set by the caller).
fn part_material(
    scene: &mut RenderScene,
    i: usize,
    m: StandardMaterial,
) -> og_render::MaterialHandle {
    use og_render::{MaterialShader, ParamKind, ShaderParam, TextureArrayData, TextureSource};
    match i {
        // Physical: an ior other than 1.5 is a physical lobe.
        1 => scene.add_standard_material(StandardMaterial { ior: 1.45, ..m }),
        5 => {
            let white = TextureData {
                width: 4,
                height: 4,
                rgba: vec![255; 64],
                color_space: ColorSpace::Srgb,
                mips: Mips::Generate,
            };
            let array = scene
                .add_texture_array(TextureArrayData {
                    layers: vec![
                        TextureSource::Rgba(white.clone()),
                        TextureSource::Rgba(white),
                    ],
                })
                .expect("two white layers");
            scene.add_standard_material(StandardMaterial {
                mapArray: array.slot(),
                mapLayer: 1,
                ..m
            })
        }
        6 => {
            let shader = scene.add_shader(MaterialShader {
                name: "tint".into(),
                code: "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {\n  return vec4<f32>(c.rgb * p.gain, c.a);\n}\n".into(),
                params: vec![ShaderParam {
                    name: "gain".into(),
                    kind: ParamKind::Float,
                    default: [1.0, 0.0, 0.0, 0.0],
                }],
                mode: Default::default(),
            });
            let material = scene.add_standard_material(m);
            scene.set_material_shader(material, Some(shader));
            material
        }
        _ => scene.add_standard_material(m),
    }
}

/// What [`bake_parts`] bakes its parts under: the sky's radiance, the
/// lights and the irradiance region's box.
struct BakeLight<'a> {
    sky: Vec3,
    lights: &'a [LightDesc],
    volume: og_bake::VolumeDesc,
}

/// Adds `parts` (each a mesh and the linear albedo og-bake bakes it with)
/// to `scene`, each drawn by `place` (its index, its mesh, its albedo),
/// lightmapped by og-bake under `light` (xatlas charts 16 texels a metre
/// in pages up to 256, 64 paths a texel, one thread: the same pages every
/// build), and bakes the irradiance region over its `volume` (L1 harmonics),
/// its pages and volume added to the scene's bake.
fn bake_parts(
    scene: &mut RenderScene,
    parts: Vec<(MeshData, Vec3)>,
    light: BakeLight,
    place: &mut dyn FnMut(&mut RenderScene, usize, og_render::MeshHandle, Vec3),
) -> Result<(), String> {
    use og_render::{BakedMesh, LightmapPages, LightmapUvs, ProbeVolume};
    use std::sync::Arc;

    let mut bake = og_bake::Scene {
        sky: og_bake::SkyModel::Constant(light.sky),
        ..Default::default()
    };
    for (i, (mesh, color)) in parts.iter().enumerate() {
        bake.materials.push(og_bake::Material {
            base_color: *color,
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
    bake.lights.extend_from_slice(light.lights);
    let unwrap: Vec<og_bake::UnwrapMesh> = parts
        .iter()
        .map(|(m, _)| og_bake::UnwrapMesh {
            positions: m.vertices.iter().map(|v| v.position).collect(),
            normals: m.vertices.iter().map(|v| v.normal).collect(),
            indices: m.indices.clone(),
        })
        .collect();
    let atlas = og_bake::unwrap(
        &unwrap,
        &og_bake::PackSettings {
            texels_per_unit: 16.0,
            max_size: 256,
            ..Default::default()
        },
    )?;
    let lit: Vec<usize> = (0..parts.len()).collect();
    let lightmap_profile = og_bake::BakeProfile::CanonicalCpu {
        samples: 64,
        pass: 32,
        bounces: 3,
        denoise: true,
        threads: 1,
        seed: 1,
    };
    let lightmap =
        og_bake::lightmap::bake(&bake, &atlas, &lit, &lightmap_profile, &mut |_, _, _| {});
    let volume_profile = og_bake::BakeProfile::CanonicalCpu {
        samples: 64,
        pass: 32,
        bounces: 3,
        denoise: false,
        threads: 1,
        seed: 1,
    };
    let volume = og_bake::volume::bake(&bake, &light.volume, &volume_profile);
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
    for (i, ((mesh, color), a)) in parts.into_iter().zip(&atlas.meshes).enumerate() {
        let lit = MeshData {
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
        let handle = scene.add_mesh(lit);
        scene.lighting.baked.meshes.insert(
            handle.index(),
            BakedMesh {
                pages: pages.clone(),
                uvs: Arc::new(LightmapUvs { uvs }),
            },
        );
        place(scene, i, handle, color);
    }
    scene.lighting.baked.volumes.push(ProbeVolume {
        min: volume.min,
        max: volume.max,
        counts: volume.counts,
        probes: Arc::new(volume.probes),
    });
    Ok(())
}
