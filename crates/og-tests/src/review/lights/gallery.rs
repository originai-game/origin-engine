//! A dark gallery lit by area lights and a shadowed spot.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::dark;
use crate::stage::mesh::{glow, matte, put};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, ColorSpace, LightDesc, LightKind, Material, Mips, RenderScene, StandardMaterial, shapes,
};

/// `lights-gallery`: a dark gallery (its sky put out, a faint ambient:
/// the local lights are the subject) with a polished concrete floor that
/// draws long reflections.
///
/// - Left and middle, area lights (rect lights, linearly transformed
///   cosines): a warm strip overhead and two tall panels, teal on the left
///   and magenta on the right, each drawn where it is; a black glass
///   ball, a copper ball and a white marble plinth with a white ball take
///   their light, each showing the rectangles' shapes in its highlights.
/// - Right, behind the magenta panel, one shadowed spot from up and to
///   the left aimed at a granite block, a stone lantern and a black ball:
///   their shadows start at their bases with no lit line under them,
///   their edges soft and straight (the tent PCF), and the ball's touches
///   the floor at one point.
pub(super) fn gallery(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    dark(&mut scene, 0.02);
    // Polished dark concrete.
    let floor = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.06),
        roughness: 0.22,
        ..Default::default()
    });
    let mesh = scene.add_mesh(kit::slab(
        Vec2::new(-14.0, -8.0),
        Vec2::new(14.0, 12.0),
        0.0,
        2.0,
    ));
    scene.add_instance(mesh, floor, Mat4::IDENTITY);
    let wall = kit::plaster(&mut scene, [0.11, 0.11, 0.12]);
    let mesh = scene.add_mesh(kit::block(
        Vec3::new(-14.0, 0.0, -3.4),
        Vec3::new(14.0, 8.0, -3.0),
        2.0,
    ));
    scene.add_instance(mesh, wall, Mat4::IDENTITY);
    area_lights(&mut scene);
    spot_corner(&mut scene, Vec3::new(5.2, 0.0, -0.4));
    scene.frame.camera = Camera {
        position: Vec3::new(2.0, 1.4, 7.4),
        target: Vec3::new(2.0, 0.8, -0.6),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// A ball of radius `r` at `at` (shapes::sphere is 1 m across).
fn ball(r: f32, at: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(2.0 * r), Quat::IDENTITY, at)
}

/// The three rect lights about the origin and what they light.
fn area_lights(scene: &mut RenderScene) {
    put(
        scene,
        shapes::sphere(48, 32),
        StandardMaterial {
            color: Vec3::splat(0.015),
            roughness: 0.1,
            ..Default::default()
        },
        ball(0.55, Vec3::new(-1.0, 0.55, 0.1)),
    );
    put(
        scene,
        shapes::sphere(48, 32),
        StandardMaterial {
            color: Vec3::new(0.95, 0.64, 0.54),
            metalness: 1.0,
            roughness: 0.28,
            ..Default::default()
        },
        ball(0.38, Vec3::new(1.05, 0.38, 0.7)),
    );
    // The plinth in white marble: grey veins wandering through it.
    let mut veins = crate::stage::textures::texture(512, ColorSpace::Srgb, |u, v| {
        // Thin veins where a warped diagonal band crosses zero.
        let warp = crate::stage::textures::tiling_fbm(u, v, 3, 0x6a) * 2.5;
        let band = ((u * 1.0 + v * 2.0 + warp) * std::f32::consts::PI)
            .sin()
            .abs();
        let vein = 1.0 - crate::stage::textures::smooth(0.0, 0.08, band);
        let cloud = crate::stage::textures::tiling_fbm(u * 2.0, v * 2.0, 6, 0x6b);
        let g = 0.92 - 0.55 * vein - 0.1 * cloud;
        [(g * 250.0) as u8, (g * 247.0) as u8, (g * 240.0) as u8, 255]
    });
    veins.mips = Mips::Generate;
    let veins = scene.add_texture(veins);
    let marble = scene.add_material(Material {
        base_color: [1.0; 4],
        base_color_texture: Some(veins),
        roughness: 0.28,
        ..Default::default()
    });
    let plinth = scene.add_mesh(shapes::cuboid(Vec3::new(0.7, 1.1, 0.7)));
    scene.add_instance(
        plinth,
        marble,
        Mat4::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::new(0.25, 0.55, -1.3)),
    );
    put(
        scene,
        shapes::sphere(48, 32),
        matte(Vec3::splat(0.85), 0.3),
        ball(0.24, Vec3::new(0.25, 1.34, -1.3)),
    );
    let lights = [
        // Overhead, facing down: right × up = +y, so up is -z.
        rect(
            Vec3::new(0.0, 3.0, -0.5),
            Vec3::X,
            Vec3::NEG_Z,
            (3.6, 0.3),
            Vec3::new(1.0, 0.78, 0.52),
            8.0,
        ),
        // Left, facing +x: right × up = -x.
        rect(
            Vec3::new(-2.7, 1.3, -0.3),
            Vec3::Z,
            Vec3::Y,
            (0.3, 2.3),
            Vec3::new(0.25, 0.8, 1.0),
            14.0,
        ),
        // Right, facing -x: right × up = +x.
        rect(
            Vec3::new(2.7, 1.3, -0.3),
            Vec3::NEG_Z,
            Vec3::Y,
            (0.3, 2.3),
            Vec3::new(1.0, 0.25, 0.65),
            14.0,
        ),
    ];
    for l in lights {
        fixture(scene, &l);
        scene.lighting.lights.push(l);
    }
}

/// A one-sided rect light centred on `position`: `right` and `up` span
/// it, and it faces `right × up` reversed (the entity's -Z).
fn rect(
    position: Vec3,
    right: Vec3,
    up: Vec3,
    size: (f32, f32),
    color: Vec3,
    intensity: f32,
) -> LightDesc {
    LightDesc {
        kind: LightKind::Rect {
            half_width: right.normalize() * size.0 * 0.5,
            half_height: up.normalize() * size.1 * 0.5,
            two_sided: false,
        },
        position,
        color,
        intensity,
        range: 12.0,
        radius: 0.0,
        cast_shadows: false,
        sheltered: false,
        exposure_weight: 1.0,
        mobility: og_render::LightMobility::Movable,
    }
}

/// The emissive slab drawn where a rect light is.
fn fixture(scene: &mut RenderScene, light: &LightDesc) {
    let LightKind::Rect {
        half_width,
        half_height,
        ..
    } = light.kind
    else {
        return;
    };
    let (x, y) = (half_width.normalize(), half_height.normalize());
    let basis = Mat4::from_cols(
        x.extend(0.0),
        y.extend(0.0),
        x.cross(y).extend(0.0),
        light.position.extend(1.0),
    );
    let size = Vec3::new(half_width.length() * 2.0, half_height.length() * 2.0, 0.02);
    put(scene, shapes::cuboid(size), glow(light.color, 2.0), basis);
}

/// A granite block at `at`, a stone lantern on its left and a black ball
/// on its right, lit by one shadowed spot from up and to the left.
fn spot_corner(scene: &mut RenderScene, at: Vec3) {
    let granite = kit::surface_tinted(scene, "stone", [0.62, 0.6, 0.58]);
    let block = scene.add_mesh(kit::block(
        Vec3::new(-0.4, 0.0, -0.4),
        Vec3::new(0.4, 0.8, 0.4),
        1.0,
    ));
    scene.add_instance(
        block,
        granite,
        Mat4::from_translation(at) * Mat4::from_rotation_y(0.4),
    );
    kit::prop(scene, "toro").place(scene, at + Vec3::new(-1.15, 0.0, 0.35), 0.3, 1.5);
    put(
        scene,
        shapes::sphere(48, 32),
        StandardMaterial {
            color: Vec3::splat(0.02),
            roughness: 0.15,
            ..Default::default()
        },
        ball(0.3, at + Vec3::new(1.15, 0.3, 0.6)),
    );
    let position = at + Vec3::new(-2.0, 3.0, 1.6);
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Spot {
            direction: (at + Vec3::new(0.3, 0.0, -0.2) - position).normalize(),
            angle_degrees: 40.0,
            penumbra: 0.3,
        },
        position,
        color: Vec3::new(1.0, 0.84, 0.64),
        intensity: 90.0,
        range: 12.0,
        radius: 0.0,
        cast_shadows: true,
        sheltered: false,
        exposure_weight: 1.0,
        mobility: og_render::LightMobility::Movable,
    });
}
