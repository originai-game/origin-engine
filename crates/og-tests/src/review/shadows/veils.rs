//! Blended and transmissive casters' shadows: alpha-hashed, as dense as
//! the caster is opaque.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::models::{bend_palette, skinned_cylinder};
use crate::stage::textures::texture;
use glam::{Mat4, Vec3};
use og_render::{
    AlphaMode, Camera, ColorSpace, Material, RenderScene, SkinnedInstance, StandardMaterial,
};

/// A blended material of `color` and `opacity`.
fn veil(scene: &mut RenderScene, color: [f32; 3], opacity: f32) -> og_render::MaterialHandle {
    scene.add_material(Material {
        base_color: [color[0], color[1], color[2], opacity],
        roughness: 0.6,
        alpha_mode: AlphaMode::Blend,
        ..Default::default()
    })
}

/// `shadows-veils`: a paved yard in the late morning, the sun behind the
/// casters throwing their shadows towards the camera, every caster blended
/// or transmissive but the stone block on the far left (the opaque shadow
/// they are held to).
///
/// - Three upright panes of tinted film, a quarter, half and four fifths
///   opaque: each shadow as dense as its pane, an even grain the frames'
///   history smooths (the casters' texels alpha-hashed, turning each
///   frame).
/// - A lattice screen on the right, its texture's alpha cut into a grille
///   of holes and its film half opaque: the grille's shadow, its bars at
///   half density.
/// - A skinned tentacle of half-opaque glassy flesh in front: a blended
///   skinned caster casts too.
/// - A transmissive pane (a physical material letting 70 % through)
///   beside the block: its shadow keeps out the rest.
pub(super) fn veils(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    kit::ground(&mut scene, "cobbles", 60.0, 2.0);
    // The sun 40° up behind the casters, a little to the right.
    physical_light_under(&mut scene, Vec3::new(0.35, 0.72, -0.6));
    let pane = scene.add_mesh(kit::block(
        Vec3::new(-0.8, 0.0, -0.01),
        Vec3::new(0.8, 2.2, 0.01),
        1.0,
    ));
    for (x, color, opacity) in [
        (-1.6f32, [0.85, 0.25, 0.2], 0.25f32),
        (0.4, [0.25, 0.6, 0.85], 0.5),
        (2.4, [0.9, 0.75, 0.2], 0.8),
    ] {
        let film = veil(&mut scene, color, opacity);
        scene.add_instance(pane, film, Mat4::from_translation(Vec3::new(x, 0.0, -1.5)));
    }
    // The lattice: a square grille of round holes in its texture's alpha.
    let grille = scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let (cu, cv) = ((u * 8.0).fract() - 0.5, (v * 8.0).fract() - 0.5);
        let hole = (cu * cu + cv * cv).sqrt() < 0.32;
        [235u8, 225, 200, if hole { 0 } else { 255 }]
    }));
    let lattice = scene.add_material(Material {
        base_color: [1.0, 1.0, 1.0, 0.5],
        base_color_texture: Some(grille),
        roughness: 0.7,
        alpha_mode: AlphaMode::Blend,
        ..Default::default()
    });
    let screen = scene.add_mesh(kit::block(
        Vec3::new(-1.1, 0.0, -0.01),
        Vec3::new(1.1, 2.2, 0.01),
        1.0,
    ));
    scene.add_instance(
        screen,
        lattice,
        Mat4::from_translation(Vec3::new(5.4, 0.0, -2.0)) * Mat4::from_rotation_y(-0.35),
    );
    // The opaque reference: a stone block on the left.
    let stone = kit::surface(&mut scene, "stone");
    let block = scene.add_mesh(kit::block(
        Vec3::new(-0.5, 0.0, -0.5),
        Vec3::new(0.5, 1.6, 0.5),
        1.0,
    ));
    scene.add_instance(
        block,
        stone,
        Mat4::from_translation(Vec3::new(-5.8, 0.0, -1.6)),
    );
    // The transmissive pane, between the block and the films.
    let glass = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.8, 0.95, 0.9),
        roughness: 0.05,
        transmission: 0.7,
        ..Default::default()
    });
    scene.add_instance(
        pane,
        glass,
        Mat4::from_translation(Vec3::new(-3.6, 0.0, -1.5)),
    );
    // The tentacle in front, curled towards the camera.
    let (mesh, skin) = skinned_cylinder(0.22, 32, 24);
    let mesh = scene.add_skinned_mesh(mesh, skin);
    let flesh = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.55, 0.3, 0.75),
        roughness: 0.3,
        opacity: 0.5,
        transparent: 1,
        ..Default::default()
    });
    scene.objects.joint_palettes.push(bend_palette(0.35, 0.2));
    scene.objects.skinned_instances.push(SkinnedInstance::new(
        mesh,
        flesh,
        Mat4::from_translation(Vec3::new(1.4, 0.0, 1.0)) * Mat4::from_rotation_y(2.2),
        0,
    ));
    scene.frame.camera = Camera {
        position: Vec3::new(0.2, 4.2, 10.5),
        target: Vec3::new(0.0, 0.4, -0.8),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
