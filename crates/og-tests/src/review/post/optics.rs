//! The camera's own effects: metered exposure at deep dusk, depth of
//! field down the high street, lens flare from the sun and from lamps,
//! and god rays through the ruined colonnade.

use crate::registry::GfxScene;
use crate::stage::court::{court, light_toro, toro};
use crate::stage::ground::meadow;
use crate::stage::kit;
use crate::stage::light::night;
use crate::stage::light::physical_light_under;
use crate::stage::square::{high_street, light_lanterns, wares};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, DepthOfField, DofQuality, GodRays, LensFlare, LightDesc, LightKind, Projection,
    RenderScene, shapes,
};

/// `post-exposure`: the shrine court at deep dusk, the sun gone below the
/// hills and two stone lanterns just lit by the torii: a view a fixed
/// exposure leaves near black, brought to a dusk's key by the default
/// metered exposure (its numbers are `tests/exposure.rs`'s).
pub(super) fn exposure(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    court(&mut scene);
    kit::prop(&mut scene, "torii").place(&mut scene, Vec3::new(0.0, 0.0, -2.0), 0.0, 4.2);
    kit::prop(&mut scene, "stone_bench").place(&mut scene, Vec3::new(-4.2, 0.0, 0.4), 0.25, 0.48);
    let lantern = kit::prop(&mut scene, "toro");
    for x in [-3.2f32, 3.2] {
        let fire = toro(&mut scene, &lantern, Vec3::new(x, 0.0, -0.6), 0.0, 1.7);
        light_toro(&mut scene, fire, 8.0, false);
    }
    physical_light_under(&mut scene, Vec3::new(-0.7, -0.035, -0.71));
    scene.frame.camera = Camera {
        position: Vec3::new(2.2, 1.2, 5.6),
        target: Vec3::new(-0.6, 1.9, -6.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `post-dof`: a fruit seller's counter on the high street at dusk seen
/// from beside a barrel, at high quality: the counter in focus 5 m off,
/// the barrel at the camera's shoulder and the lamps down the street out
/// of focus, their glass spread into bokeh.
pub(super) fn dof(g: &mut GfxScene) -> Result<(), String> {
    g.scene = dof_market_scene(DofQuality::High);
    Ok(())
}

/// `post-dof@low`: the same at the low quality.
pub(super) fn dof_low(g: &mut GfxScene) -> Result<(), String> {
    g.scene = dof_market_scene(DofQuality::Low);
    Ok(())
}

fn dof_market_scene(quality: DofQuality) -> RenderScene {
    let mut scene = RenderScene::new();
    let lamps = high_street(&mut scene, 120.0);
    let counter = Vec3::new(-0.6, 0.0, 1.0);
    wares(&mut scene, counter, 0.35);
    wares(&mut scene, Vec3::new(2.6, 0.0, -12.0), -1.7);
    kit::prop(&mut scene, "winebarrel").place(&mut scene, Vec3::new(2.0, 0.0, 5.2), 0.6, 1.0);
    physical_light_under(&mut scene, Vec3::new(-0.7, 0.04, -0.71));
    light_lanterns(&mut scene, &lamps, 8.0, 2, 4.0);
    let eye = Vec3::new(1.4, 1.35, 6.0);
    let subject = counter + Vec3::new(0.0, 1.0, 0.0);
    // A shallow focus (a wide aperture): 1.2 m in focus, a blur reaching
    // 1.4 % of the frame, so the out-of-focus lamps' bokeh is the subject.
    scene.look.post.depth_of_field = Some(DepthOfField {
        focus_distance: eye.distance(subject),
        focus_range: 1.2,
        max_blur: 0.014,
        falloff: 3.0,
        tilt_shift: 0.0,
        quality,
    });
    scene.frame.camera = Camera {
        position: eye,
        target: subject + Vec3::new(0.0, 0.2, -1.0),
        far: 2500.0,
        ..Default::default()
    };
    scene
}

/// `post-god-rays`: the ruined colonnade late in the day, the camera
/// beside the way looking obliquely down its left row into a sun low over
/// the arch: column after column cuts its glow into shafts that fan out
/// towards the viewer.
pub(super) fn god_rays(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::stage::colonnade::colonnade(&mut scene);
    let eye = Vec3::new(4.0, 1.7, 6.0);
    let along = (Vec3::new(-6.0, 0.0, -60.0) - eye).normalize();
    let sun = (along + Vec3::Y * 0.2).normalize();
    physical_light_under(&mut scene, sun);
    scene.look.post.god_rays = Some(GodRays::default());
    scene.frame.camera = Camera {
        position: eye,
        target: eye + along + Vec3::Y * 0.16,
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// How high the sun's line crosses the torii, as a share of its height:
/// a little under its lintel's top, which runs level across the middle.
const KASAGI_MIDDLE: f32 = 0.98;

/// The sun's elevation in `post-flare` (the slope of its direction).
const FLARE_SUN: f32 = 0.1;

/// `post-flare`: the sun low over the hills behind the top of a torii far
/// out on a lawn, seen through a long lens (16°): the gate's black lintel
/// hides a little more than the lower half of the sun's disc and the
/// camera is turned a little right of it, so the flare's ghosts and halo
/// come from the part of the disc in view.
pub(super) fn flare(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let eye = Vec3::new(1.4, 1.2, 8.0);
    let along = Vec3::new(-0.04, 0.0, -1.0).normalize();
    meadow(&mut scene, None, 0.0, Some(Vec2::new(along.x, along.z)));
    let sun = (along + Vec3::Y * FLARE_SUN).normalize();
    physical_light_under(&mut scene, sun);
    // The gate on the sun's line from the eye, as far off as puts its
    // lintel's top on that line.
    let h = 12.0;
    let d = (h * KASAGI_MIDDLE - eye.y) / FLARE_SUN;
    let foot = eye + along * d;
    kit::prop(&mut scene, "torii").place(&mut scene, Vec3::new(foot.x, 0.0, foot.z), 0.0, h);
    scene.look.post.lens_flare = Some(LensFlare::default());
    let right = Vec3::new(-along.z, 0.0, along.x);
    scene.frame.camera = Camera {
        position: eye,
        target: eye + along + right * 0.05 + Vec3::Y * (FLARE_SUN - 0.02),
        projection: Projection::Perspective {
            fov_y_degrees: 16.0,
        },
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `post-flare@lights`: local lights' flare: a shrine path at night
/// between two rows of stone lanterns, lit at different distances and
/// flaring through their own glow, the third on the left half hidden
/// behind the post of a nearer torii, and at the path's end a lamp on the
/// last gate aimed down the path into the lens (a spot).
pub(super) fn flare_lights(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    meadow(&mut scene, None, 0.0, None);
    let flags = kit::surface_tinted(&mut scene, "stone", [1.05, 0.98, 0.88]);
    let path = scene.add_mesh(kit::slab(
        Vec2::new(-2.4, -60.0),
        Vec2::new(2.4, 10.0),
        0.01,
        2.5,
    ));
    scene.add_instance(path, flags, Mat4::IDENTITY);
    night(&mut scene);
    let torii = kit::prop(&mut scene, "torii");
    for z in [-3.0f32, -27.0, -45.0] {
        torii.place(&mut scene, Vec3::new(0.0, 0.0, z), 0.0, 4.2);
    }
    let lantern = kit::prop(&mut scene, "toro");
    let mut fires = Vec::new();
    for k in 0..6 {
        let z = 2.0 - 8.0 * k as f32;
        for x in [-3.2f32, 3.2] {
            fires.push(toro(&mut scene, &lantern, Vec3::new(x, 0.0, z), 0.0, 1.7));
        }
    }
    for fire in &fires {
        light_toro(&mut scene, *fire, 24.0, false);
    }
    // The lamp under the far gate's tie beam, aimed at the eye.
    let eye0 = Vec3::new(-1.0, 1.5, 9.0);
    let lamp = Vec3::new(0.0, 3.1, -45.0);
    let glow = scene.add_standard_material(og_render::StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.92, 0.8),
        emissiveIntensity: 40.0,
        ..Default::default()
    });
    let bulb = scene.add_mesh(shapes::sphere(12, 8));
    scene.add_instance(
        bulb,
        glow,
        Mat4::from_scale_rotation_translation(Vec3::splat(0.22), Quat::IDENTITY, lamp),
    );
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Spot {
            direction: (eye0 - lamp).normalize(),
            angle_degrees: 28.0,
            penumbra: 0.4,
        },
        position: lamp,
        color: Vec3::new(1.0, 0.92, 0.8),
        intensity: 400.0,
        range: 70.0,
        radius: 0.0,
        cast_shadows: false,
        mobility: og_render::LightMobility::Movable,
    });
    // The eye slid sideways so the near gate's left post (x = -2.0 at
    // z = -3, 0.12 m in radius) hides the left half of the third left
    // lantern's fire.
    let (post, far) = (Vec3::new(-2.0, 0.0, -3.0), fires[4]);
    let mut eye = eye0;
    let t = (post.z - eye.z) / (far.z - eye.z);
    eye.x = (post.x + 0.12 - t * far.x) / (1.0 - t);
    scene.look.post.lens_flare = Some(LensFlare::default());
    scene.frame.camera = Camera {
        position: eye,
        target: Vec3::new(0.2, 2.0, -40.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
