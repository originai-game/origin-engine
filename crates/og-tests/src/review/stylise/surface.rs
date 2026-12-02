//! `stylise-surface`: a drawing laid on the surfaces (`StyliseSpace::Surface`)
//! and, as `@object`, on each instance's own faces (`StyliseSpace::Object`).

use super::sets::{paper_grain, prop_styled, restyle_all};
use crate::registry::GfxScene;
use glam::{Mat4, Quat, Vec3};
use og_render::{
    Background, Camera, DirectionalLight, Hatching, Ink, Paint, RenderScene, StandardMaterial,
    StyliseSpace, shapes,
};

/// A drawing's clay: the material's own shape (its normals) in one pale
/// colour, no albedo map, no metal, no glow.
fn clay(m: &mut StandardMaterial) {
    m.color = Vec3::new(0.8, 0.78, 0.74);
    m.map = 0;
    m.metalness = 0.0;
    m.metalnessMap = 0;
    m.emissive = Vec3::ZERO;
}

/// A pencil study of a market corner in surface space, all of one clay
/// (the drawing's tone is the light's) on paper: a row of houses behind, a
/// stall's wares right of centre, a column and a boulder by the camera, a
/// streetlamp, pines and the watchtower far off. Hatching in surface space
/// (strokes on the three world planes, wrapping round the forms, keeping
/// about their pixel spacing by octaves from the near boulder to the far
/// tower), a paper canvas on the surfaces (the grain foreshortened on the
/// floor; the paper-coloured background keeps the screen grain), and ink
/// from the prepass's depth and normal edges with its thresholds set: the
/// silhouettes and creases of one-coloured clay, which luminance alone
/// would not find.
pub(super) fn surface(g: &mut GfxScene) -> Result<(), String> {
    g.scene = surface_scene();
    Ok(())
}

fn surface_scene() -> RenderScene {
    use crate::stage::kit::prop;
    let mut scene = RenderScene::new();
    let floor = scene.add_mesh(shapes::plane(240.0, 1.0));
    let ground = scene.add_standard_material(StandardMaterial::default());
    scene.add_instance(floor, ground, Mat4::IDENTITY);
    let house = prop(&mut scene, "townhouse");
    for (k, x) in [-8.6f32, -0.8, 7.0].into_iter().enumerate() {
        house.place(
            &mut scene,
            Vec3::new(x, 0.0, -8.0),
            0.0,
            11.0 + 1.5 * k as f32,
        );
    }
    crate::stage::square::wares(&mut scene, Vec3::new(1.6, 0.0, -2.0), -0.35);
    prop(&mut scene, "column").place(&mut scene, Vec3::new(-2.8, 0.0, 1.2), 0.3, 3.4);
    crate::stage::kit::boulder(&mut scene).place(&mut scene, Vec3::new(-1.2, 0.0, 3.0), 0.8, 0.9);
    prop(&mut scene, "streetlamp").place(&mut scene, Vec3::new(4.6, 0.0, -0.5), 0.0, 4.2);
    let pine = prop(&mut scene, "pine");
    for k in 0..6 {
        let h = |n: i32| crate::stage::textures::hash2(k, n, 0x3c9);
        let at = Vec3::new(
            -30.0 + 12.0 * k as f32 + h(0) * 4.0,
            0.0,
            -34.0 - h(1) * 8.0,
        );
        pine.place(&mut scene, at, h(2) * 6.0, 11.0 + h(3) * 5.0);
    }
    prop(&mut scene, "watchtower").place(&mut scene, Vec3::new(-16.0, 0.0, -48.0), 1.1, 22.0);
    restyle_all(&mut scene, clay);
    let paper = scene.add_texture(paper_grain());
    // The sun high from the right and behind the camera, so each form has
    // a lit face, a shaded face and a cast shadow to hatch.
    scene.lighting.light = DirectionalLight {
        direction_to_light: Vec3::new(0.5, 0.7, 0.45),
        ..Default::default()
    };
    // The paper the drawing is on (the subject, not a tone setting).
    scene.lighting.environment.background = Background::Color(Vec3::new(0.86, 0.84, 0.78));
    scene.frame.camera = Camera {
        position: Vec3::new(0.6, 2.4, 8.5),
        target: Vec3::new(-0.2, 2.2, -4.0),
        ..Default::default()
    };
    scene.look.stylise.hatching = Some(Hatching {
        strength: 0.9,
        scale: 7.0,
        levels: 4,
        angle_degrees: 30.0,
        color: [0.05, 0.045, 0.04],
        paper: [1.0; 3],
        space: StyliseSpace::Surface,
        depth: 0.0,
        distance: 0.0,
        keep_color: false,
    });
    scene.look.stylise.paint = Some(Paint {
        radius: 0.0,
        anisotropy: 0.0,
        edge_darkening: 0.0,
        bleed: 0.0,
        canvas: Some(paper),
        canvas_strength: 0.7,
        canvas_scale: 1.0,
        canvas_space: StyliseSpace::Surface,
        canvas_world_scale: 96.0,
        ..Paint::DEFAULT
    });
    scene.look.stylise.ink = Some(Ink {
        threshold: 0.5,
        width: 1.5,
        color: [0.03, 0.025, 0.02],
        depth: 1.0,
        depth_threshold: 0.03,
        normal_threshold: 0.3,
    });
    scene
}

/// `@object`: the same drawing in object space (the object pass), with a
/// crate fallen against the boulder, tilted on two axes, and a beam (a
/// unit box scaled 4 x 0.4 x 0.5) laid across the floor in front: each
/// instance's strokes and grain run along its own faces (square on the
/// beam despite its scale), where world space blends the world's planes
/// across a turned face.
pub(super) fn object(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let crate_ = prop_styled(scene, "crate", clay);
    crate_.place_by(
        scene,
        Mat4::from_scale_rotation_translation(
            Vec3::ONE,
            Quat::from_rotation_y(-0.5) * Quat::from_rotation_x(0.45) * Quat::from_rotation_z(0.3),
            Vec3::new(0.4, 0.45, 2.4),
        ) * crate_.transform(Vec3::new(0.0, -0.35, 0.0), 0.0, 0.7),
    );
    let beam = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.8, 0.78, 0.74),
        roughness: 0.9,
        ..Default::default()
    });
    let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    scene.add_instance(
        cube,
        beam,
        Mat4::from_scale_rotation_translation(
            Vec3::new(4.0, 0.4, 0.5),
            Quat::from_rotation_y(-0.4),
            Vec3::new(2.8, 0.2, 3.0),
        ),
    );
    let stylise = &mut scene.look.stylise;
    if let Some(h) = stylise.hatching.as_mut() {
        h.space = StyliseSpace::Object;
    }
    if let Some(p) = stylise.paint.as_mut() {
        p.canvas_space = StyliseSpace::Object;
    }
    Ok(())
}
