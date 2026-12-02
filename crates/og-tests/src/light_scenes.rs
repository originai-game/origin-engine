//! Light scenes' shared pieces (transformed meshes, quads, matte and
//! glowing materials, a dark stage) and the pine wood in volumetric fog
//! (`lights-volumetric-fog`).

use glam::{Mat3, Mat4, Quat, Vec3};
use og_render::{
    Background, Camera, Environment, LightDesc, LightKind, MeshData, RenderScene, StandardMaterial,
    VolumetricFog, shapes,
};

/// A mesh with every vertex moved by `m` (positions, normals).
pub fn transformed(mut mesh: MeshData, m: Mat4) -> MeshData {
    let n = Mat3::from_mat4(m).inverse().transpose();
    for v in &mut mesh.vertices {
        v.position = m.transform_point3(Vec3::from(v.position)).to_array();
        v.normal = (n * Vec3::from(v.normal)).normalize_or_zero().to_array();
    }
    mesh
}

/// A quad `a b c d`, counter-clockwise seen from its front.
pub(crate) fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> MeshData {
    let mut mesh = shapes::plane(1.0, 1.0);
    let normal = (b - a).cross(d - a).normalize();
    // shapes::plane's corners: (-,-) (+,-) (+,+) (-,+) in x and z, wound
    // 0 2 1, 0 3 2 for +y; here a b c d with the winding a b c, a c d.
    for (v, p) in mesh.vertices.iter_mut().zip([a, b, c, d]) {
        v.position = p.to_array();
        v.normal = normal.to_array();
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    mesh
}

pub(crate) fn matte(color: Vec3, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        color,
        roughness,
        ..Default::default()
    }
}

pub(crate) fn glow(color: Vec3, strength: f32) -> StandardMaterial {
    StandardMaterial {
        color: Vec3::ZERO,
        emissive: color,
        emissiveIntensity: strength,
        ..Default::default()
    }
}

pub(crate) fn put(scene: &mut RenderScene, mesh: MeshData, m: StandardMaterial, t: Mat4) {
    let mesh = scene.add_mesh(mesh);
    let h = scene.add_standard_material(m);
    scene.add_instance(mesh, h, t);
}

pub(crate) fn dark(scene: &mut RenderScene, ambient: f32) {
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.lighting.environment = Environment {
        intensity: ambient,
        background: Background::Color(Vec3::new(0.004, 0.006, 0.015)),
        ..Default::default()
    };
}

/// Fog lit as a medium: a pine wood at sunrise, the sun low behind the
/// trees ahead throwing shafts between their trunks and crowns towards the
/// camera (anisotropy 0.6, forward scattering) and bright bars on the
/// forest floor; a lantern over the watchtower's door in the clearing
/// draws its warm cone in the fog (the clustered lights light the froxels,
/// and the raymarch's steps).
pub fn volumetric_fog_scene() -> RenderScene {
    use crate::stage::kit;
    let mut scene = RenderScene::new();
    let floor = kit::surface_tinted(&mut scene, "grass", [0.62, 0.7, 0.5]);
    let ground = scene.add_mesh(kit::slab(
        glam::Vec2::splat(-300.0),
        glam::Vec2::splat(300.0),
        0.0,
        6.0,
    ));
    scene.add_instance(ground, floor, Mat4::IDENTITY);
    kit::hills(&mut scene, None);
    let pine = kit::prop(&mut scene, "pine");
    // Pines all round, thickest ahead where the sun comes through; none in
    // the clearing before the camera.
    for k in 0..150 {
        let h = |n: i32| crate::fx_scenes::hash2(k, n, 0xf06);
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
    crate::sky_scenes::physical_light_under(&mut scene, sun);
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
    scene
}
