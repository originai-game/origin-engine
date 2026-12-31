//! Presentation (og-render's `renderer/presentation.rs`): a lost device and
//! the renderer made again on a new one. GPU test: the coordinator runs it
//! on the runners (metal on macrunner, DX12 on studio-win).
//!
//! Ways this could fail: a lost device's frame drawn anyway (a panic, or a
//! black frame passed as drawn); a recreated renderer missing what only
//! the first one uploaded (a texture, a material, the IBL), so its first
//! frame differs.

use og_render::{RenderError, RenderScene, RenderTarget, Renderer, RgbaImage};
use og_tests::registry;

#[test]
fn a_texture_replacement_needs_its_own_recovery_source() {
    let mut scene = RenderScene::new();
    let data = |value| og_render::TextureData {
        width: 1,
        height: 1,
        rgba: vec![value; 4],
        ..Default::default()
    };
    let h = scene.add_texture(data(1));
    scene.release_texture_source(h, move || Ok(og_render::TextureSource::Rgba(data(1))));
    assert_eq!(scene.texture(h).unwrap().rgba, [1; 4]);
    assert!(scene.release_if_recoverable(h));
    assert!(scene.cached_texture_source(h).is_some());
    assert!(scene.release_if_recoverable(h));
    assert!(scene.cached_texture_source(h).is_none());
    assert!(scene.set_texture(h, data(2)));
    assert!(!scene.release_if_recoverable(h));
    assert_eq!(scene.texture(h).unwrap().rgba, [2; 4]);
}

/// `frames` frames of `scene` (TAA's history, as the reference harness
/// draws), the last read back.
fn draw(renderer: &mut Renderer, scene: &RenderScene, frames: u32) -> RgbaImage {
    for _ in 0..frames.max(1) {
        renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("frame");
    }
    renderer.read_offscreen().expect("capture")
}

/// The frame after a loss is the frame before it: a renderer made again
/// from the same description uploads the whole scene (meshes, textures,
/// materials, the sky's light) on its first frame, and draws it as the
/// first renderer drew its first.
#[test]
#[ignore = "requires GPU"]
fn a_renderer_made_again_after_a_lost_device_draws_the_same_frame() {
    let mut g = registry::build("materials").expect("scene");
    let mut renderer = Renderer::new_blocking(&g.desc).expect("renderer");
    let before = draw(&mut renderer, &g.scene, g.frames);
    assert!(renderer.lost().is_none());

    let texture = og_render::TextureHandle::from_index(0);
    let source = g.scene.texture(texture).expect("material texture").clone();
    let recovered = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    assert!(renderer.texture_uploaded(&g.scene, texture));
    let reads = recovered.clone();
    g.scene.release_texture_source(texture, move || {
        reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(og_render::TextureSource::Rgba(source.clone()))
    });
    // The preceding CPU inspection pins it for one frame. No further CPU
    // reads: the second release must leave only its reload source.
    g.scene
        .release_texture_source(texture, || unreachable!("reload already registered"));

    let (owner, _) = renderer.compute().expect("compute before loss");
    renderer.lose_device();
    assert!(renderer.compute().is_none());
    let why = renderer.lost().expect("the device-lost callback ran");
    assert!(why.starts_with("destroyed"), "{why}");
    match renderer.render(&g.scene, &RenderTarget::Offscreen) {
        Err(RenderError::DeviceLost(m)) => assert_eq!(m, why),
        other => panic!("a frame on a lost device: {:?}", other.map(|_| ())),
    }

    let mut again = renderer.recreate_blocking().expect("a new device");
    drop(renderer);
    assert!(again.lost().is_none());
    assert_ne!(again.compute().expect("compute after recovery").0, owner);
    let after = draw(&mut again, &g.scene, g.frames);
    assert_eq!(recovered.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!((after.width, after.height), (before.width, before.height));
    assert!(
        after.pixels == before.pixels,
        "the frame after the loss differs from the frame before it"
    );
}

#[test]
#[ignore = "requires GPU"]
fn recovery_uploads_in_slices_before_presenting_and_new_streams_cannot_starve_it() {
    let mut scene = RenderScene::new();
    let texture = |size| og_render::TextureData {
        width: size,
        height: size,
        rgba: vec![255; (size * size * 4) as usize],
        mips: og_render::Mips::None,
        ..Default::default()
    };
    // Until a frame is drawn each is planned once beforehand, and the plan
    // and the frame upload a slice apiece: `first` and `second` in the first
    // call, `third` and `last` in the next.
    let first = scene.add_texture(texture(4));
    let second = scene.add_texture(texture(2048));
    let third = scene.add_texture(texture(2048));
    let last = scene.add_texture(texture(2048));
    let target = RenderTarget::Offscreen;
    let mut renderer = Renderer::new_blocking(&registry::default_desc()).unwrap();
    renderer.render(&scene, &target).unwrap();
    renderer.lose_device();
    let mut next = renderer.recreate_blocking().unwrap();
    scene.frame.display = true;
    next.render(&scene, &target).unwrap();
    assert!(next.texture_uploaded(&scene, first));
    assert!(next.texture_uploaded(&scene, second));
    assert!(!next.texture_uploaded(&scene, third));
    assert_eq!(next.history().0, 0);
    assert_ne!(og_render::frame_skipped(), 0);

    let streamed = scene.add_texture(texture(4));
    next.render(&scene, &target).unwrap();
    assert!(next.texture_uploaded(&scene, third));
    assert!(next.texture_uploaded(&scene, last));
    assert!(!next.texture_uploaded(&scene, streamed));
    assert_eq!(next.history().0, 1);
    next.render(&scene, &target).unwrap();
    assert!(next.texture_uploaded(&scene, streamed));
}

/// Reference lighting starts from the captured scene, not the last shot's
/// probes, and neither a capture nor a checkpoint changes display history.
/// The room holds fog: its froxels' jitter turns from the capture's first
/// frame, not from the frames drawn before it.
#[test]
#[ignore = "requires GPU"]
fn gi_reference_captures_are_pure_and_preserve_display_history() {
    let mut scene = og_tests::contract::room::gi_scene();
    og_tests::contract::room::room_probes(&mut scene);
    scene.look.post.ssr = Some(Default::default());
    scene.look.post.ao = Some(Default::default());
    scene.atmosphere.fog = Some(og_render::Fog {
        density: 0.05,
        ..Default::default()
    });
    let desc = og_render::RenderDesc {
        width: 320,
        height: 180,
        ..registry::default_desc()
    };
    let mut renderer = Renderer::new_blocking(&desc).expect("renderer");
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .expect("capture");
    let first = renderer.read_offscreen().expect("read capture");
    draw(&mut renderer, &scene, 17);
    let saved = renderer.save_state();
    let next = draw(&mut renderer, &scene, 1);
    assert_eq!(renderer.restore_state(saved), og_render::Restored::Whole);

    // A very different lighting history must not leak into the next
    // reference. Restore the scene, not just the renderer's checkpoint.
    let intensity = scene.lighting.light.intensity;
    scene.lighting.light.intensity = 0.0;
    draw(&mut renderer, &scene, 13);
    scene.lighting.light.intensity = intensity;
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .expect("capture");
    assert_eq!(
        first.pixels,
        renderer.read_offscreen().expect("read capture").pixels
    );

    assert_eq!(renderer.restore_state(saved), og_render::Restored::Whole);
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .expect("capture");
    let after = draw(&mut renderer, &scene, 1);
    assert_eq!(
        next.pixels, after.pixels,
        "capture changed the next display frame"
    );
}

/// A wall red by its half of a texture bounces the light a red wall does,
/// not the mean of its texture.
#[test]
#[ignore = "requires GPU"]
fn a_textured_wall_bounces_the_colour_it_shows() {
    let shot = |textured: bool| {
        let mut scene = og_tests::contract::room::gi_scene();
        og_tests::contract::room::room_probes(&mut scene);
        // The second wall is the red one on the left.
        let wall = scene.objects.instances[2];
        let red = [231, 80, 69, 255];
        if textured {
            // Red on the left, blue on the right; the wall wears the left.
            let texels =
                (0..64 * 64).flat_map(|i| if i % 64 < 32 { red } else { [0, 0, 255, 255] });
            let map = scene.add_texture(og_render::TextureData {
                width: 64,
                height: 64,
                rgba: texels.collect(),
                color_space: og_render::ColorSpace::Srgb,
                ..Default::default()
            });
            let material = scene.add_standard_material(og_render::StandardMaterial {
                map: map.slot(),
                mapRepeat: glam::Vec2::new(0.25, 1.0),
                mapOffset: glam::Vec2::new(0.1, 0.0),
                roughness: 0.9,
                ..Default::default()
            });
            scene.objects.instances[2].material = material;
        } else {
            let color =
                glam::Vec3::from([red[0], red[1], red[2]].map(og_core::color::srgb8_to_linear));
            let material = scene.add_standard_material(og_render::StandardMaterial {
                color,
                roughness: 0.9,
                ..Default::default()
            });
            scene.objects.instances[2].material = material;
        }
        assert_eq!(scene.objects.instances[2].mesh, wall.mesh);
        let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
            width: 320,
            height: 180,
            ..registry::default_desc()
        })
        .unwrap();
        renderer
            .render_capture(&scene, &RenderTarget::Offscreen)
            .unwrap();
        renderer.read_offscreen().unwrap().pixels
    };
    let (textured, plain) = (shot(true), shot(false));
    let off = (textured.iter().zip(&plain)).map(|(a, b)| f64::from(a.abs_diff(*b)));
    let mean = off.sum::<f64>() / plain.len() as f64;
    assert!(mean < 0.5, "{mean} levels apart");
}

/// A closed room in full sun is dark inside, however thin its roof beside
/// the probes' spacing.
#[test]
#[ignore = "requires GPU"]
fn daylight_stays_out_of_a_closed_room() {
    let mut scene = og_tests::contract::room::gi_scene();
    og_tests::contract::room::room_probes(&mut scene);
    let wall = scene.objects.instances[1];
    for (at, size) in [
        (
            glam::Vec3::new(0.0, 2.8, 0.0),
            glam::Vec3::new(6.0, 0.2, 5.2),
        ),
        (
            glam::Vec3::new(0.0, 1.5, 2.5),
            glam::Vec3::new(6.0, 3.0, 0.2),
        ),
    ] {
        let at = glam::Mat4::from_translation(at) * glam::Mat4::from_scale(size);
        scene.add_instance(wall.mesh, wall.material, at);
    }
    scene.frame.camera.position = glam::Vec3::new(0.0, 1.2, 2.2);
    scene.frame.camera.target = glam::Vec3::new(0.0, 1.9, -2.4);
    scene.frame.camera.exposure = og_render::Exposure::Manual { ev: 0.0 };
    let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
        width: 320,
        height: 180,
        ..registry::default_desc()
    })
    .unwrap();
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .unwrap();
    let image = renderer.read_offscreen().unwrap();
    let texels = image.pixels.as_chunks::<4>().0;
    let brightest = texels.iter().map(|p| p[1]).max().unwrap();
    assert!(brightest < 20, "{brightest} of 255 in the dark");
}

/// A small lamp far off lights no patch of the ground, though it stands where
/// a ray of the probe over it goes in every update.
#[test]
#[ignore = "requires GPU"]
fn a_small_far_lamp_does_not_light_a_probe_as_a_wide_one() {
    let shot = |glow: f32| {
        let mut scene = RenderScene::new();
        og_tests::stage::ground::ground(&mut scene, 30.0, 0.5, 0.9);
        og_tests::contract::room::room_probes(&mut scene);
        let lamp = scene.add_mesh(og_render::shapes::sphere(16, 12));
        let material = scene.add_standard_material(og_render::StandardMaterial {
            emissive: glam::Vec3::splat(glow),
            ..Default::default()
        });
        // The sixth of the sixteen that do not turn (gi_common.wgsl).
        let z = 1.0 - 11.0 / 16.0_f32;
        let (y, x) = (std::f32::consts::TAU * (5.0 * 0.618_034_f32).fract()).sin_cos();
        let ray = glam::Vec3::new(x, y, 0.0) * (1.0 - z * z).sqrt() + glam::Vec3::Z * z;
        let at = glam::Vec3::Y * 0.75 + 12.0 * ray;
        scene.add_instance(
            lamp,
            material,
            glam::Mat4::from_translation(at) * glam::Mat4::from_scale(glam::Vec3::splat(0.1)),
        );
        scene.frame.camera.position = glam::Vec3::new(0.0, 2.5, 2.5);
        scene.frame.camera.target = glam::Vec3::ZERO;
        scene.frame.camera.exposure = og_render::Exposure::Manual { ev: 0.0 };
        let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
            width: 320,
            height: 180,
            ..registry::default_desc()
        })
        .unwrap();
        draw(&mut renderer, &scene, 60).pixels
    };
    let (lit, dark) = (shot(100.0), shot(0.0));
    let most = (lit.iter().zip(&dark)).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most < Some(12), "{most:?} levels brighter");
}

/// The ground an object drove over brightens once it has gone: a probe that
/// was inside it does not start again from the dark it comes out into.
#[test]
#[ignore = "requires GPU"]
fn ground_an_object_drove_over_brightens_again() {
    // The light on the ground behind a box, ten frames after it stopped
    // there, `moves` frames from where it set out.
    let shot = |moves: i32| {
        let mut scene = og_tests::contract::room::gi_scene();
        og_tests::contract::room::room_probes(&mut scene);
        scene.lighting.light.intensity = 0.0;
        scene.objects.instances.truncate(1);
        let cube = scene.add_mesh(og_render::shapes::cuboid(glam::Vec3::ONE));
        let dark = scene.add_standard_material(og_render::StandardMaterial {
            color: glam::Vec3::splat(0.02),
            roughness: 1.0,
            ..Default::default()
        });
        let at = |left: i32| {
            glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.85, -2.5 + 0.4 * left as f32))
                * glam::Mat4::from_scale(glam::Vec3::new(2.0, 1.6, 4.0))
        };
        scene.add_instance(cube, dark, at(moves));
        // Behind it and above, at the ground it leaves.
        scene.frame.camera.position = glam::Vec3::new(0.0, 5.0, 5.5);
        scene.frame.camera.target = glam::Vec3::new(0.0, 0.0, 0.8);
        scene.frame.camera.exposure = og_render::Exposure::Manual { ev: 0.0 };
        let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
            width: 320,
            height: 180,
            ..registry::default_desc()
        })
        .unwrap();
        draw(&mut renderer, &scene, 90);
        for left in (0..moves).rev() {
            scene.objects.instances[1].transform = at(left);
            draw(&mut renderer, &scene, 1);
        }
        let image = draw(&mut renderer, &scene, 10);
        let rows = image.pixels.as_chunks::<4>().0.chunks(320);
        let texels = rows.skip(80).take(40).flat_map(|r| &r[130..190]);
        texels.map(|p| f64::from(p[1])).sum::<f64>() / 2400.0
    };
    let (passed, stood) = (shot(30), shot(0));
    assert!(passed > 0.85 * stood, "{passed} of {stood}");
}

/// The light falls and the exposure rises by as much, a little each frame:
/// what the screen's bounce holds of the brighter frames before does not
/// pile up.
#[test]
#[ignore = "requires GPU"]
fn a_dusk_does_not_keep_the_day_in_the_screens_bounce() {
    let mut scene = og_tests::contract::room::gi_scene();
    // Into the room from above, the sky out of view.
    scene.frame.camera.position = glam::Vec3::new(0.0, 2.6, 2.2);
    scene.frame.camera.target = glam::Vec3::new(0.0, 0.2, -1.2);
    let desc = og_render::RenderDesc {
        width: 320,
        height: 180,
        ..registry::default_desc()
    };
    let mut renderer = Renderer::new_blocking(&desc).unwrap();
    scene.frame.camera.exposure = og_render::Exposure::Manual { ev: 0.0 };
    draw(&mut renderer, &scene, 40);
    let day = (
        scene.lighting.light.intensity,
        scene.lighting.environment.intensity,
    );
    for frame in 1..=60 {
        let ev = 0.12 * frame as f32;
        scene.lighting.light.intensity = day.0 * (-ev).exp2();
        scene.lighting.environment.intensity = day.1 * (-ev).exp2();
        scene.frame.camera.exposure = og_render::Exposure::Manual { ev };
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    }
    let dusk = renderer.read_offscreen().unwrap().pixels;
    let settled = draw(&mut renderer, &scene, 100).pixels;
    let off = (dusk.iter().zip(&settled)).map(|(a, b)| f64::from(a.abs_diff(*b)));
    let mean = off.sum::<f64>() / settled.len() as f64;
    assert!(mean < 16.0, "{mean} levels apart");
}

/// The mean luma of each 20-pixel block of the 90 frames after the light in
/// `scene` falls, and of the frame it settles on.
fn after_the_light_falls(
    mut scene: RenderScene,
    light: impl Fn(&mut RenderScene, bool),
) -> (Vec<Vec<f32>>, Vec<f32>) {
    let (width, height) = (320, 180);
    let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
        width,
        height,
        ..registry::default_desc()
    })
    .unwrap();
    let mut blocks = |scene: &mut RenderScene| {
        scene.frame.tick += 1;
        let pixels = draw(&mut renderer, scene, 1).pixels;
        let mut sums = vec![0.0_f32; 16 * 9];
        for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (i % width as usize, i / width as usize);
            let [r, g, b, _] = p.map(f32::from);
            sums[y / 20 * 16 + x / 20] += (0.2126 * r + 0.7152 * g + 0.0722 * b) / 400.0;
        }
        sums
    };
    light(&mut scene, true);
    for _ in 0..120 {
        blocks(&mut scene);
    }
    light(&mut scene, false);
    let shown = (0..90).map(|_| blocks(&mut scene)).collect();
    for _ in 0..400 {
        blocks(&mut scene);
    }
    (shown, blocks(&mut scene))
}

/// A clock set from noon to night over `scene`: no block of it glows in any
/// frame after, and its sky, the top row, is never black, as it is where the
/// meter sees such a glow.
fn assert_night_falls_at_once(scene: RenderScene) {
    let (shown, settled) = after_the_light_falls(scene, |s, day| {
        let up = if day { 0.7 } else { -0.7 };
        og_tests::stage::light::physical_light_under(s, glam::Vec3::new(0.5, up, 0.5));
    });
    for (frame, blocks) in shown.iter().enumerate() {
        for (at, (now, then)) in blocks.iter().zip(&settled).enumerate() {
            // A few levels in the dark are no flash.
            assert!(
                now + 8.0 < 1.2 * (then + 8.0),
                "frame {frame}, block {at}: {now} glows over {then}"
            );
        }
        let sky = |b: &[f32]| b[..16].iter().sum::<f32>();
        assert!(
            sky(blocks) > 0.6 * sky(&settled),
            "frame {frame}: a black sky"
        );
    }
}

/// Grass is lit by the probes as this frame left them, not the frame before.
#[test]
#[ignore = "requires GPU"]
fn grass_keeps_none_of_the_day_in_the_first_frame_of_a_night() {
    let mut scene = RenderScene::new();
    let ground = scene.add_terrain(og_render::TerrainData::flat(
        glam::Vec2::splat(64.0),
        65,
        65,
    ));
    scene.world.terrains.push(og_render::Terrain::new(ground));
    scene.world.grass.push(og_render::GrassDraw {
        terrain: 0,
        grass: Default::default(),
    });
    scene.look.post.gi = Some(og_render::GlobalIllumination::default());
    scene.look.post.ssr = None;
    scene.frame.quality.ssgi = false;
    scene.frame.camera = og_render::Camera {
        position: glam::Vec3::new(0.0, 1.6, 14.0),
        target: glam::Vec3::new(0.0, 1.0, 0.0),
        ..Default::default()
    };
    assert_night_falls_at_once(scene);
}

/// Hair is lit by the probes as this frame left them, not the frame before.
#[test]
#[ignore = "requires GPU"]
fn hair_keeps_none_of_the_day_in_the_first_frame_of_a_night() {
    use glam::{Mat4, Vec3};
    let mut scene = RenderScene::new();
    let ground = scene.add_mesh(og_render::shapes::cuboid(Vec3::new(40.0, 0.2, 40.0)));
    let plain = scene.add_material(Default::default());
    scene.add_instance(ground, plain, Mat4::from_translation(Vec3::Y * -0.1));
    // A pelt hung up before the camera.
    let scalp = og_render::Scalp {
        positions: vec![
            Vec3::new(-1.5, 0.5, 0.0),
            Vec3::new(1.5, 0.5, 0.0),
            Vec3::new(1.5, 2.0, 0.0),
            Vec3::new(-1.5, 2.0, 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        colors: vec![],
    };
    let style = og_render::GroomStyle {
        seed: 1,
        guides: 200,
        strands: 60_000,
        segments: 4,
        length: 0.2,
        width: 0.012,
        clump: 0.0,
        curl: 0.0,
        turns: 0.0,
        comb: Vec3::ZERO,
        flow: vec![],
        lengths: vec![],
        tip_colors: vec![],
        tip_start: 0.0,
        density: vec![],
        roots: vec![],
        edges: vec![],
        stiffness: 0.25,
        drag: 5.0,
        separation: 0.0,
        hang: None,
        tied: false,
    };
    let groom = og_render::Groom::new(&scalp, &style).unwrap();
    let coat = scene.add_mesh(og_render::shapes::cuboid(Vec3::ONE));
    assert!(scene.set_strands(coat, &groom));
    let hair = scene.add_standard_material(og_render::StandardMaterial {
        hair: 1.0,
        ..Default::default()
    });
    scene.add_instance(coat, hair, Mat4::IDENTITY);
    scene.look.post.gi = Some(og_render::GlobalIllumination::default());
    scene.look.post.ssr = None;
    scene.frame.quality.ssgi = false;
    scene.frame.camera = og_render::Camera {
        position: Vec3::new(0.0, 1.4, 4.0),
        target: Vec3::new(0.0, 1.4, 0.0),
        ..Default::default()
    };
    assert_night_falls_at_once(scene);
}

/// The screen's bounce and its reflections take nothing from the day's last
/// frame, which would glow where things meet and on what is polished.
#[test]
#[ignore = "requires GPU"]
fn a_day_cut_to_night_neither_glows_nor_goes_black() {
    let mut scene = RenderScene::new();
    let cube = scene.add_mesh(og_render::shapes::cuboid(glam::Vec3::ONE));
    let mut block = |color: glam::Vec3, roughness: f32, at: glam::Vec3, size: glam::Vec3| {
        let material = scene.add_standard_material(og_render::StandardMaterial {
            color,
            roughness,
            ..Default::default()
        });
        let at = glam::Mat4::from_translation(at) * glam::Mat4::from_scale(size);
        scene.add_instance(cube, material, at);
    };
    let (ground, wall) = (
        glam::Vec3::new(0.25, 0.3, 0.15),
        glam::Vec3::new(0.6, 0.55, 0.45),
    );
    block(
        ground,
        0.9,
        glam::Vec3::Y * -0.5,
        glam::Vec3::new(200.0, 1.0, 200.0),
    );
    for (roughness, x, z, w, h, d) in [
        (0.9, -5.0, -4.0, 6.0, 5.0, 5.0),
        (0.9, 4.0, -7.0, 5.0, 7.0, 5.0),
        (0.2, 2.0, 2.0, 1.5, 1.5, 1.5),
        (0.9, -3.0, 4.0, 1.0, 2.5, 1.0),
    ] {
        block(
            wall,
            roughness,
            glam::Vec3::new(x, 0.5 * h, z),
            glam::Vec3::new(w, h, d),
        );
    }
    scene.look.post.gi = Some(og_render::GlobalIllumination::default());
    scene.look.post.ssr = Some(Default::default());
    scene.frame.quality.ssgi = true;
    scene.frame.camera = og_render::Camera {
        position: glam::Vec3::new(9.0, 3.0, 14.0),
        target: glam::Vec3::new(0.0, 1.5, 0.0),
        ..Default::default()
    };
    assert_night_falls_at_once(scene);
}

/// A lamp put out in a closed room leaves near the picture the probes alone
/// give: the screen's bounce does not flash with the light that went.
#[test]
#[ignore = "requires GPU"]
fn a_lamp_put_out_does_not_flash_in_the_screens_bounce() {
    let shown = |ssgi: bool| {
        let mut scene = og_tests::contract::room::gi_scene();
        og_tests::contract::room::room_probes(&mut scene);
        let cube = scene.add_mesh(og_render::shapes::cuboid(glam::Vec3::ONE));
        let white = scene.add_material(Default::default());
        // The roof, and the wall behind the camera.
        for (y, z, size) in [
            (3.1, 0.0, glam::Vec3::new(6.4, 0.2, 16.0)),
            (1.5, 7.5, glam::Vec3::new(6.4, 3.0, 0.2)),
        ] {
            let at = glam::Mat4::from_translation(glam::Vec3::new(0.0, y, z));
            scene.add_instance(cube, white, at * glam::Mat4::from_scale(size));
        }
        scene.lighting.light.intensity = 0.0;
        scene.lighting.environment.intensity = 0.0;
        // A flood light, and what little is left without it.
        scene.lighting.lights = [(LAMP, 0.5), (LAMP * 1e-6, -1.5)]
            .map(|(intensity, z)| og_render::LightDesc {
                position: glam::Vec3::new(0.0, 2.4, z),
                range: 12.0,
                intensity,
                ..Default::default()
            })
            .to_vec();
        scene.frame.quality.ssgi = ssgi;
        scene.frame.camera.exposure = og_render::Exposure::default();
        after_the_light_falls(scene, |s, on| {
            s.lighting.lights[0].intensity = if on { LAMP } else { 0.0 };
        })
        .0
    };
    const LAMP: f32 = 2000.0;
    for (frame, (with, without)) in shown(true).iter().zip(shown(false)).enumerate() {
        for (at, (now, probes)) in with.iter().zip(&without).enumerate() {
            assert!(
                now + 8.0 < 1.5 * (probes + 8.0),
                "frame {frame}, block {at}: {now}, without the bounce {probes}"
            );
        }
    }
}

#[test]
#[ignore = "requires GPU"]
fn settled_gi_survives_a_checkpoint_and_wakes_on_the_first_edit() {
    let mut scene = og_tests::contract::room::gi_scene();
    og_tests::contract::room::room_probes(&mut scene);
    scene.lighting.lights.push(og_render::LightDesc {
        position: glam::Vec3::Y,
        range: 6.0,
        intensity: 10.0,
        ..Default::default()
    });
    let mut renderer = Renderer::new_blocking(&og_render::RenderDesc {
        width: 64,
        height: 36,
        ..registry::default_desc()
    })
    .unwrap();
    // Only the scheduled pass names matter, not timings or timestamp support.
    renderer.set_pass_clock(Some(|| 0.0), false);
    let traced = |r: &mut Renderer, scene: &RenderScene| {
        r.render(scene, &RenderTarget::Offscreen).unwrap();
        r.pass_timings().iter().any(|p| p.name == "gi-probes")
    };
    assert!(traced(&mut renderer, &scene));
    // A slow refresh follows the light's settling, and ends as well.
    let rests = (1..=4096).any(|tick| {
        scene.frame.tick = tick;
        !traced(&mut renderer, &scene)
    });
    assert!(rests, "the probes never rest under light that holds");
    assert!(!traced(&mut renderer, &scene));
    let saved = renderer.save_state();
    scene.lighting.lights[0].intensity *= 2.0;
    assert!(traced(&mut renderer, &scene));
    scene.lighting.lights[0].intensity *= 0.5;
    assert_eq!(renderer.restore_state(saved), og_render::Restored::Whole);
    assert!(!traced(&mut renderer, &scene));
    scene.frame.camera.position.x += 2.0;
    assert!(traced(&mut renderer, &scene));
}
