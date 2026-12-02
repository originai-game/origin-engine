//! The kraken on the processional way (`atmo_scenes::colonnade`): its
//! tentacles, skinned on the GPU, burst through the paving round a pit
//! under a low afternoon sun. `characters-fx` draws them with the trickster
//! trio; `materials-hooks` draws one through a material shader.

use crate::registry::GfxScene;
use crate::stage::colonnade::colonnade;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::models::{CYLINDER_HEIGHT, bend_palette, skinned_cylinder};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Camera, InstanceFx, MeshData, RenderScene, SkinData, SkinnedInstance, StandardMaterial,
};

/// Where the kraken breaks through the processional way.
const PIT: Vec3 = Vec3::new(0.0, 0.0, -9.0);
/// The tentacles' size: [`CYLINDER_HEIGHT`] × this, about 4.3 m.
const TENTACLE_SCALE: f32 = 1.8;

/// A tentacle: [`skinned_cylinder`]'s mesh and skin (0.3 m thick at its
/// root), tapering to a sixth of that and closing round at its tip,
/// coloured by its vertices: dark maroon at the root to violet at the tip,
/// its pale sucker side (+x, the side its bend curls towards) and a mottle
/// along it.
pub(crate) fn tentacle() -> (MeshData, SkinData) {
    let base = 0.3;
    let (mut mesh, skin) = skinned_cylinder(base, 32, 24);
    let slope = base * 0.84 / CYLINDER_HEIGHT;
    for v in &mut mesh.vertices {
        let p = Vec3::from(v.position);
        let t = (p.y / CYLINDER_HEIGHT).clamp(0.0, 1.0);
        // The last eighth closes round, its cap to a point.
        let close = ((t - 0.88) / 0.12).clamp(0.0, 1.0);
        let taper = (1.0 - 0.84 * t.powf(1.3)) * (1.0 - close * close).max(0.0).sqrt().max(0.04);
        v.position = [p.x * taper, p.y, p.z * taper];
        let side = Vec3::from(v.normal);
        if side.y.abs() < 0.5 {
            // Along the taper, then turning up over the round tip.
            let n = (side + Vec3::Y * slope).normalize();
            v.normal = n.lerp(Vec3::Y, close).normalize().to_array();
        }
        let r = Vec2::new(p.x, p.z).length() / base;
        let along = if r > 0.01 { p.x / (r * base) } else { 0.0 };
        let mottle = 0.5 + 0.5 * ((p.y * 7.3).sin() * (along * 5.0 + p.y * 2.1).cos());
        let root = Vec3::new(0.09, 0.012, 0.03);
        let tip = Vec3::new(0.24, 0.05, 0.13);
        let pale = Vec3::new(0.62, 0.32, 0.3);
        let mut c = root.lerp(tip, t);
        c = c.lerp(c * 0.7, mottle * 0.5);
        c = c.lerp(pale, ((along - 0.35) / 0.65).clamp(0.0, 1.0) * 0.8);
        v.color = [c.x, c.y, c.z, 1.0];
    }
    (mesh, skin)
}

/// The tentacles' flesh: wet (a clear coat over a satin skin), coloured
/// by the mesh's vertices.
fn tentacle_skin() -> StandardMaterial {
    StandardMaterial {
        color: Vec3::ONE,
        roughness: 0.5,
        clearcoat: 0.7,
        clearcoatRoughness: 0.12,
        ..Default::default()
    }
}

/// The paving the kraken broke: boulders thrown up round the pit.
fn pit(scene: &mut RenderScene) {
    let boulder = kit::boulder(scene);
    for (x, z, yaw, h) in [
        (-3.6, 1.6, 0.4, 0.7),
        (-0.6, 1.4, 2.0, 0.45),
        (3.3, 1.8, 1.1, 0.6),
        (0.9, -1.9, 3.0, 0.8),
    ] {
        boulder.place(scene, PIT + Vec3::new(x, 0.0, z), yaw, h);
    }
}

/// The processional way late in the afternoon: a low sun from the left,
/// beyond the tentacles, under the physical sky.
fn storm_light(scene: &mut RenderScene) {
    colonnade(scene);
    physical_light_under(scene, Vec3::new(-0.75, 0.2, -0.3));
}

/// `characters-fx`: per-instance looks (`InstanceFx`) over shared
/// materials, and GPU skinning. In front, the trickster trio, one glTF
/// model whose instances share its materials (one draw per mesh and
/// material): the left one plain, the middle one flashing white as it is
/// hit, the right one tinted amber. Behind them two tentacles rear from
/// the pit, one mesh and one material, each posed by its own palette: the
/// left one plain GPU skinning, the right one flashing red
/// (`SkinnedInstance::fx`).
pub(super) fn characters_fx(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    storm_light(&mut scene);
    pit(&mut scene);
    let model = crate::stage::models::load("trickster.glb")?;
    let parts = model.add_to(&mut scene);
    let scale = 1.6 / (model.max - model.min).max_element().max(1e-3);
    let looks = [
        InstanceFx::NONE,
        InstanceFx {
            flash: 0.6,
            ..InstanceFx::NONE
        },
        InstanceFx {
            tint: Vec3::new(1.0, 0.6, 0.25),
            ..InstanceFx::NONE
        },
    ];
    for (i, fx) in looks.into_iter().enumerate() {
        let x = -1.6 + i as f32 * 1.6;
        let m = Mat4::from_translation(
            PIT + Vec3::new(x, -model.min.y * scale, 3.6 - (i % 2) as f32 * 0.5),
        ) * Mat4::from_rotation_y(crate::stage::models::TRICKSTER_TO_Z + x * 0.15)
            * Mat4::from_scale(Vec3::splat(scale));
        for &(mesh, material) in &parts.parts {
            scene.objects.instances.push(og_render::Instance {
                mesh,
                material,
                transform: m,
                material_layer: None,
                fx,
                cast_shadows: true,
                receive_shadows: true,
                sway: 0.0,
            });
        }
    }
    let (mesh, skin) = tentacle();
    let mesh = scene.add_skinned_mesh(mesh, skin);
    let flesh = scene.add_standard_material(tentacle_skin());
    for i in 0..2u32 {
        scene.objects.joint_palettes.push(bend_palette(0.45, 0.3));
        let x = -1.4 + i as f32 * 2.8;
        let mut inst = SkinnedInstance::new(
            mesh,
            flesh,
            Mat4::from_translation(PIT + Vec3::new(x, 0.0, 0.2))
                * Mat4::from_rotation_y(i as f32 * std::f32::consts::PI)
                * Mat4::from_scale(Vec3::splat(TENTACLE_SCALE)),
            i,
        );
        if i == 1 {
            inst.fx = InstanceFx {
                flash: 0.5,
                flash_color: Vec3::new(1.0, 0.1, 0.05),
                ..InstanceFx::NONE
            };
        }
        scene.objects.skinned_instances.push(inst);
    }
    scene.frame.camera = Camera {
        position: PIT + Vec3::new(0.6, 1.5, 8.4),
        target: PIT + Vec3::new(0.0, 1.7, 1.5),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
