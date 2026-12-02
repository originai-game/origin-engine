//! Bloom and the tone curves: the high street on a festival night, five
//! paper lanterns in saturated colours hung across it.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::night;
use crate::stage::square::{high_street, light_lanterns, wares};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, LightDesc, LightKind, Material, RenderScene, ScreenBlur, ScreenBlurKind, Tonemap,
    shapes,
};

/// `post-bloom`: the default bloom (the compute chain) and tone curve
/// (AgX) over [`lantern_night_scene`]: each lantern's core rolls to
/// white without skewing its hue, its glow spreading round it and over
/// the line it hangs from; the street lamps glow warm down the street.
pub(super) fn bloom(g: &mut GfxScene) -> Result<(), String> {
    g.scene = lantern_night_scene();
    Ok(())
}

/// `post-bloom@neutral`: Khronos PBR Neutral: the lanterns' bodies keep
/// their authored colour and only the brightest cores roll to white.
pub(super) fn neutral(g: &mut GfxScene) -> Result<(), String> {
    g.scene.look.post.tonemap = Tonemap::Neutral;
    Ok(())
}

/// `post-bloom@aces`: the fitted ACES curve, for comparing its contrast
/// and hue shifts with AgX's.
pub(super) fn aces(g: &mut GfxScene) -> Result<(), String> {
    g.scene.look.post.tonemap = Tonemap::Aces;
    Ok(())
}

/// `post-bloom@unreal`: three.js's UnrealBloomPass chain (radius 0.5) in
/// place of the compute one: a wider, softer halo.
pub(super) fn unreal(g: &mut GfxScene) -> Result<(), String> {
    g.scene.look.post.bloom_unreal = Some(0.5);
    Ok(())
}

/// `post-bloom@zoom-blur`: a zoom blur towards a point left of and above
/// the centre (strength 0.15): the lanterns streak along the lines to it,
/// and bloom, after the blur, glows round the streaks.
pub(super) fn zoom_blur(g: &mut GfxScene) -> Result<(), String> {
    g.scene.look.post.screen_blur = Some(ScreenBlur {
        kind: ScreenBlurKind::Zoom,
        strength: 0.15,
        center: Vec2::new(0.42, 0.4),
        ..Default::default()
    });
    Ok(())
}

/// The lanterns' colours (linear, emissive): orange, ice blue, green,
/// white and magenta. Bloom's subject is light far above display white,
/// so they are lights' brightness, not a surface's.
const LANTERNS: [[f32; 3]; 5] = [
    [8.0, 2.0, 0.5],
    [0.5, 3.0, 10.0],
    [2.0, 9.0, 3.0],
    [12.0, 12.0, 12.0],
    [10.0, 0.5, 6.0],
];

/// The high street on a festival night: five paper lanterns hung across
/// it on a line, each lighting the setts under it in its colour, the
/// street lamps lit warm down to the watchtower, a stall's wares on each
/// side.
fn lantern_night_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    let lamps = high_street(&mut scene, 90.0);
    wares(&mut scene, Vec3::new(-2.4, 0.0, -1.0), 1.4);
    wares(&mut scene, Vec3::new(2.7, 0.0, -9.0), -1.7);
    night(&mut scene);
    light_lanterns(&mut scene, &lamps[2..], 6.0, 0, 3.0);
    let globe = scene.add_mesh(shapes::sphere(32, 24));
    let cord = scene.add_mesh(shapes::cuboid(Vec3::new(1.0, 0.015, 0.015)));
    let dark = scene.add_material(Material {
        base_color: [0.05, 0.04, 0.035, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    for (i, c) in LANTERNS.iter().enumerate() {
        let x = -3.0 + 1.5 * i as f32;
        let p = Vec3::new(x, 3.2 + 0.45 * (i % 2) as f32, -1.5 - 1.1 * i as f32);
        let m = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: *c,
            ..Default::default()
        });
        scene.add_instance(
            globe,
            m,
            Mat4::from_scale_rotation_translation(Vec3::new(0.55, 0.65, 0.55), Quat::IDENTITY, p),
        );
        // Its cord up to the line across the street.
        scene.add_instance(
            cord,
            dark,
            Mat4::from_translation(p + Vec3::Y * 0.6)
                * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)
                * Mat4::from_scale(Vec3::new(0.6, 1.0, 1.0)),
        );
        let c = Vec3::from(*c);
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: p - Vec3::Y * 0.5,
            color: c / c.max_element(),
            intensity: 12.0,
            range: 10.0,
            radius: 0.0,
            cast_shadows: false,
            mobility: og_render::LightMobility::Movable,
        });
    }
    let line = scene.add_mesh(kit::block(
        Vec3::new(-4.4, 4.45, -0.02),
        Vec3::new(4.4, 4.47, 0.02),
        1.0,
    ));
    scene.add_instance(
        line,
        dark,
        Mat4::from_translation(Vec3::new(0.0, 0.0, -3.7)) * Mat4::from_rotation_y(-0.6),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 1.7, 6.5),
        target: Vec3::new(0.0, 2.6, -8.0),
        far: 2500.0,
        ..Default::default()
    };
    scene
}
