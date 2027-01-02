//! `sim-garment`: a skirt simulated on the GPU over its skin's pose.

use super::stage::{cloth_material, daylight, next_tick};
use crate::harness::compare::Tolerance;
use crate::registry::GfxScene;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Camera, DeformedVertices, GarmentDeformation, GarmentTopology, JointPalette, Material,
    MeshData, RenderScene, SceneCollider, SkinData, SkinnedInstance, Vertex, VisualBody,
    VisualGarment, shapes,
};
use std::sync::Arc;

/// The ticks the garment runs before its frame.
const GARMENT_TICKS: u32 = 120;

/// `sim-garment`: a visual garment on the GPU (`VisualGarment` through a
/// skinned instance's `GarmentDeformation`, og.Garment's
/// SIMULATION_VISUAL), after [`GARMENT_TICKS`] ticks: a wine-red silk
/// skirt on a pale mannequin in a gusting wind, hung from its waist (the
/// top ring held), each ring below free to stray further from the skin's
/// pose (its reach), held off the legs and hips by their capsule colliders
/// and the backstop.
pub(super) fn sim_garment(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = daylight();
    scene.frame.camera = Camera {
        position: Vec3::new(0.3, 0.9, 1.95),
        target: Vec3::new(0.0, 0.66, 0.0),
        ..Default::default()
    };
    let stone = scene.add_material(Material {
        base_color: [0.56, 0.52, 0.47, 1.0],
        roughness: 0.9,
        ..Default::default()
    });
    let ground = scene.add_mesh(shapes::plane(30.0, 10.0));
    scene.add_instance(ground, stone, Mat4::IDENTITY);
    scene.world.colliders.push(SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    });
    // The mannequin: legs, hips, torso and head, its legs and hips solid.
    let form = scene.add_material(Material {
        base_color: [0.78, 0.72, 0.64, 1.0],
        roughness: 0.55,
        ..Default::default()
    });
    let ball = scene.add_mesh(shapes::sphere(32, 20));
    let part = |scene: &mut RenderScene, at: Vec3, size: Vec3| {
        let t = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, at);
        scene.add_instance(ball, form, t);
    };
    for x in [-0.1f32, 0.1] {
        part(
            &mut scene,
            Vec3::new(x, 0.5, 0.0),
            Vec3::new(0.15, 1.0, 0.15),
        );
        scene.world.colliders.push(SceneCollider::Capsule {
            a: Vec3::new(x, 0.1, 0.0),
            b: Vec3::new(x, 0.9, 0.0),
            radius: 0.07,
        });
    }
    part(
        &mut scene,
        Vec3::new(0.0, 0.98, 0.0),
        Vec3::new(0.38, 0.3, 0.27),
    );
    part(
        &mut scene,
        Vec3::new(0.0, 1.35, 0.0),
        Vec3::new(0.34, 0.62, 0.22),
    );
    part(
        &mut scene,
        Vec3::new(0.0, 1.82, 0.0),
        Vec3::new(0.2, 0.25, 0.22),
    );
    scene.world.colliders.push(SceneCollider::Capsule {
        a: Vec3::new(-0.06, 0.98, 0.0),
        b: Vec3::new(0.06, 0.98, 0.0),
        radius: 0.13,
    });
    // The skirt: rings from the waist (r 0.2 at 1.03 m) flaring to the hem
    // (r 0.46 at 0.3 m), welded around; the drawn seam repeats a column.
    let (rings, sides) = (24u32, 48u32);
    let mut rest = Vec::new();
    let mut normals = Vec::new();
    for j in 0..rings {
        let t = j as f32 / (rings - 1) as f32;
        let (y, r) = (1.03 - 0.73 * t, 0.2 + 0.26 * t.powf(0.8));
        let slope = 0.26 * 0.8 * t.max(0.02).powf(-0.2) / 0.73;
        for i in 0..sides {
            let a = std::f32::consts::TAU * i as f32 / sides as f32;
            let (sin, cos) = a.sin_cos();
            rest.push(Vec3::new(r * cos, y, r * sin));
            normals.push(Vec3::new(cos, slope, sin).normalize());
        }
    }
    let point = |j: u32, i: u32| j * sides + i % sides;
    let mut triangles = Vec::new();
    for j in 0..rings - 1 {
        for i in 0..sides {
            let (a, b, c, d) = (
                point(j, i),
                point(j, i + 1),
                point(j + 1, i),
                point(j + 1, i + 1),
            );
            triangles.extend([[a, c, b], [b, c, d]]);
        }
    }
    let mut vertices = Vec::new();
    let mut map = Vec::new();
    for j in 0..rings {
        for i in 0..=sides {
            let p = point(j, i);
            map.push((p, 1.0));
            vertices.push(Vertex {
                position: rest[p as usize].to_array(),
                normal: normals[p as usize].to_array(),
                uv: [i as f32 / sides as f32 * 4.0, j as f32 / (rings - 1) as f32],
                ..Default::default()
            });
        }
    }
    let mut indices = Vec::new();
    for j in 0..rings - 1 {
        for i in 0..sides {
            let v = |j: u32, i: u32| j * (sides + 1) + i;
            indices.extend([
                v(j, i),
                v(j + 1, i),
                v(j, i + 1),
                v(j, i + 1),
                v(j + 1, i),
                v(j + 1, i + 1),
            ]);
        }
    }
    let n = vertices.len();
    let topology = Arc::new(GarmentTopology {
        proxy: None,
        rest: rest.clone(),
        normals: normals.clone(),
        skin: vec![([0; 4], [1.0, 0.0, 0.0, 0.0]); rest.len()],
        triangles,
        vertices: map,
    });
    let reach: Vec<f32> = (0..rings)
        .flat_map(|j| {
            let t = j as f32 / (rings - 1) as f32;
            std::iter::repeat_n(if j == 0 { 0.0 } else { 0.45 * t }, sides as usize)
        })
        .collect();
    let body = VisualBody {
        pinned: (0..sides).collect(),
        reach: reach.into(),
        // Deep enough that the legs and hips, not the skin's cone, hold the
        // windward side.
        backstop: 0.3,
        substeps: 4,
        keep: 0.985_f32.powf(0.25),
        wind: Vec3::new(4.5, 0.0, 1.2),
        gust: 0.7,
        radius: 0.015,
        friction: 0.3,
        density: 0.088,
        fabric: og_core::cloth::Fabric::named(og_core::cloth::FABRIC_SILK).expect("silk"),
        garment: Some(VisualGarment {
            iterations: 6,
            teleport_distance: 0.,
            rest: Arc::new(rest.clone()),
            normals: Arc::new(normals),
            capsules: Arc::new(Vec::new()),
            ..Default::default()
        }),
        ..VisualBody::default()
    };
    let silk = cloth_material(&mut scene, Vec3::new(0.5, 0.05, 0.12), 0.7);
    let mesh = scene.add_skinned_mesh(
        MeshData { vertices, indices },
        SkinData {
            joints: vec![[0; 4]; n],
            weights: vec![[0.0; 4]; n],
        },
    );
    scene
        .objects
        .joint_palettes
        .push(JointPalette::from(vec![Mat4::IDENTITY]));
    let points = Arc::new(rest);
    scene.objects.deformed_vertices.push(DeformedVertices {
        garment: Some(GarmentDeformation {
            blend: 1.,
            key: (1, 0),
            topology,
            palette: Arc::new(vec![Mat4::IDENTITY]),
            points: points.clone(),
            targets: points,
            world: Mat4::IDENTITY,
            output_transform: Mat4::IDENTITY,
            visual: Some(Arc::new(body)),
        }),
        ..Default::default()
    });
    let mut skirt = SkinnedInstance::new(mesh, silk, Mat4::IDENTITY, 0);
    skirt.deformed = Some(0);
    scene.objects.skinned_instances.push(skirt);
    g.scene = scene;
    g.frames = GARMENT_TICKS;
    g.update = Some(next_tick);
    // The cloth is chaotic over its 120 ticks: each shader compiler
    // (Metal, DXC, NVIDIA's SPIR-V) rounds it its own way, so it hangs
    // differently on every backend, though identically run to run on one
    // (RMSE 0.0337 / 1.57 % outliers on DX12, 0.0324 / 1.55 % on Vulkan,
    // against Metal; 2026-11-08, RTX 5060).
    g.cross_tolerance = Tolerance {
        channel: 32,
        max_outlier_fraction: 0.024,
        rmse: 0.051,
        ..Tolerance::CROSS_PLATFORM
    };
    Ok(())
}
