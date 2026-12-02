//! Screen effects over the old town's market square: the grading stack,
//! a lens distortion and a custom post pass.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::square::{Lantern, light_lanterns, market_square, wares};
use glam::Vec3;
use og_render::{Camera, ColorAdjust, LensDistortion, Projection, RenderScene};

/// `post-grade`: the square at golden hour ([`square_golden`]) through the
/// whole grading stack at once: the teal-orange LUT with colour
/// adjustments baked into it (warmer, more contrast and vibrance, teal
/// shadows), a vignette darkening the corners, chromatic aberration
/// fringing the townhouses' edges towards the frame's sides, film grain,
/// and contrast-adaptive sharpening (`PostEffects::sharpen` at 1, its
/// strongest, so the setts' and the far roofs' detail shows it).
pub(super) fn grade(g: &mut GfxScene) -> Result<(), String> {
    g.scene = square_golden();
    crate::stage::grade::grade(&mut g.scene);
    g.scene.look.post.color_adjust = Some(ColorAdjust {
        temperature: 0.06,
        contrast: 0.15,
        vibrance: 0.25,
        shadows: Vec3::new(-0.04, 0.0, 0.05),
        ..Default::default()
    });
    g.scene.look.post.sharpen = Some(1.0);
    Ok(())
}

/// `post-lens`: the square at noon through an 80° (vertical) lens with a
/// centred barrel distortion of 0.35: the setts' courses and the houses'
/// eaves bow outwards, the frame fitted to its corners.
pub(super) fn lens(g: &mut GfxScene) -> Result<(), String> {
    g.scene = square_scene(
        Vec3::new(0.3, 0.85, 0.45),
        Camera {
            position: Vec3::new(0.0, 1.6, 12.0),
            target: Vec3::new(0.0, 4.0, -20.0),
            projection: Projection::Perspective {
                fov_y_degrees: 80.0,
            },
            ..Default::default()
        },
    );
    g.scene.look.post.lens_distortion = Some(LensDistortion {
        amount: 0.35,
        ..Default::default()
    });
    Ok(())
}

/// `post-crt`: a custom post pass (`type post`, `og_render::example_crt`)
/// over the square at dusk, its lamps lit: the frame curved as on a CRT,
/// its scanlines and dark corners.
pub(super) fn crt(g: &mut GfxScene) -> Result<(), String> {
    g.scene = square_scene(
        Vec3::new(-0.7, 0.02, -0.71),
        Camera {
            position: Vec3::new(4.0, 2.0, 14.0),
            target: Vec3::new(-2.0, 3.0, -20.0),
            ..Default::default()
        },
    );
    let crt = g.scene.add_post(og_render::example_crt());
    g.scene.look.custom_post.push(crt);
    Ok(())
}

/// The market square at golden hour from beside a stall, looking across
/// it to the townhouses.
fn square_golden() -> RenderScene {
    square_scene(
        Vec3::new(0.1, 0.42, 0.9),
        Camera {
            position: Vec3::new(-6.5, 1.7, 10.0),
            target: Vec3::new(4.0, 3.0, -20.0),
            ..Default::default()
        },
    )
}

/// The market square with stalls' wares and four street lamps, lit by a
/// sun towards `sun` (its lamps lit once the sun is low), seen from
/// `camera`.
fn square_scene(sun: Vec3, camera: Camera) -> RenderScene {
    let mut scene = RenderScene::new();
    market_square(&mut scene);
    wares(&mut scene, Vec3::new(-3.0, 0.0, 6.0), 0.5);
    wares(&mut scene, Vec3::new(6.5, 0.0, -2.0), -0.9);
    wares(&mut scene, Vec3::new(-9.0, 0.0, -14.0), 0.2);
    let lamp = kit::prop(&mut scene, "streetlamp");
    let mut glass = Vec::new();
    for (x, z) in [(-12.0, 4.0), (2.0, -6.0), (14.0, 3.0), (-4.0, -20.0)] {
        let foot = Vec3::new(x, 0.0, z);
        lamp.place(&mut scene, foot, 0.0, 4.2);
        glass.push(Lantern {
            glass: foot + Vec3::Y * 3.35,
            side: 1.0,
        });
    }
    physical_light_under(&mut scene, sun);
    if sun.y < 0.15 {
        light_lanterns(&mut scene, &glass, 10.0, 1, 3.0);
    }
    scene.frame.camera = Camera {
        far: 2500.0,
        ..camera
    };
    scene
}
