//! The effects, asserted on frames: particles (determinism of a 600-tick
//! run on both paths).

use og_render::{
    FrameStats, ParticleSimulation, RenderDesc, RenderScene, RenderTarget, Renderer, RgbaImage,
};
use og_tests::contract::particles::particles_scene;
use og_tests::harness::pixels::save;
use og_tests::registry;
use og_tests::stage::clock::tick_all;

fn small() -> RenderDesc {
    RenderDesc {
        width: 320,
        height: 180,
        ..registry::default_desc()
    }
}

/// Renders `frames` frames (calling `update(scene, frame)` before each) and
/// returns the last one.
fn run(
    desc: &RenderDesc,
    scene: &mut RenderScene,
    frames: u32,
    update: impl Fn(&mut RenderScene, u32),
) -> (RgbaImage, FrameStats, Renderer) {
    let mut renderer = Renderer::new_blocking(desc).expect("renderer");
    let mut stats = FrameStats::default();
    for f in 0..frames.max(1) {
        update(scene, f);
        stats = renderer
            .render(scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    (renderer.read_offscreen().expect("capture"), stats, renderer)
}

/// The 600-tick determinism run for one simulation path: two identical
/// runs give byte-identical frames, and jumping straight to tick 600 (a
/// replay of the last lifetime) gives the same frame as stepping every tick.
fn particles_are_deterministic(path: ParticleSimulation) {
    let desc = RenderDesc {
        particles: path,
        ..small()
    };
    let stepped = |scene: &mut RenderScene, f: u32| tick_all(scene, f as u64);
    // The two runs one after the other on this thread, never at once on
    // two: the Vulkan loader from 1.3.290 to 1.4.344 (Debian trixie's
    // 1.4.309, CI's lavapipe) frees an instance's unused drivers in its
    // first vkEnumeratePhysicalDevices under one lock while another
    // thread's device walks that list under another (debug names, device
    // function lookups), and the walk segfaults on the freed entry
    // (fixed upstream in Vulkan 1.4.345). Each renderer is dropped before the next is made.
    // Display frames may switch lit shader variants as they compile.
    // Compare captures, whose full variants do not depend on that timing.
    let capture = |scene: &mut RenderScene, frames, update: fn(&mut RenderScene, u32)| {
        let (_, _, mut renderer) = run(&desc, scene, frames, update);
        let stats = renderer
            .render_capture(scene, &RenderTarget::Offscreen)
            .expect("render capture");
        (renderer.read_offscreen().expect("capture"), stats)
    };
    let (a, sa) = capture(&mut particles_scene(), 181, stepped);
    let (b, _) = capture(&mut particles_scene(), 181, stepped);
    let (c, _) = capture(&mut particles_scene(), 1, |s, _| tick_all(s, 180));
    save("og-effects", &format!("particles-180-{path:?}"), &a);
    assert!(sa.particle_systems >= 6, "{} systems", sa.particle_systems);
    let lit = a
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 200)
        .count();
    assert!(lit > 200, "the particles drew only {lit} bright pixels");
    assert_eq!(a.pixels, b.pixels, "two 180-tick runs differ ({path:?})");
    assert_eq!(
        a.pixels, c.pixels,
        "a jump to tick 180 differs from stepping there ({path:?})"
    );
}

#[test]
#[ignore = "requires GPU"]
fn a_600_tick_gpu_particle_run_is_deterministic() {
    particles_are_deterministic(ParticleSimulation::Auto);
}

#[test]
#[ignore = "requires GPU"]
fn a_600_tick_cpu_particle_run_is_deterministic() {
    particles_are_deterministic(ParticleSimulation::Cpu);
}

/// The two simulation paths are one description (decision: the CPU path
/// is the second implementation, for hosted systems and devices without
/// compute): the same scene stepped 120 ticks on each leaves every system
/// with the same particles alive, in the same slots, near the same places.
#[test]
#[ignore = "requires GPU"]
fn the_cpu_and_gpu_paths_simulate_alike() {
    let read = |path: ParticleSimulation| {
        let desc = RenderDesc {
            particles: path,
            ..small()
        };
        let mut scene = particles_scene();
        let (_, _, renderer) = run(&desc, &mut scene, 121, |s, f| tick_all(s, f as u64));
        scene
            .effects
            .particles
            .iter()
            .map(|p| {
                (
                    p.id,
                    renderer.read_particles(p.id).expect("a system's slots"),
                )
            })
            .collect::<Vec<_>>()
    };
    let gpu = read(ParticleSimulation::Auto);
    let cpu = read(ParticleSimulation::Cpu);
    for ((id, g), (_, c)) in gpu.iter().zip(&cpu) {
        assert_eq!(g.len(), c.len(), "system {id}: its ring");
        let alive = |s: &[og_render::ParticleState]| s.iter().filter(|p| p.alive()).count();
        assert!(alive(g) > 0, "system {id}: nothing alive");
        let mut far = 0;
        let mut both = 0;
        for (a, b) in g.iter().zip(c) {
            assert_eq!(
                a.alive(),
                b.alive(),
                "system {id}: a slot alive on one path only"
            );
            if a.alive() {
                both += 1;
                let d = glam::Vec3::from_slice(&a.pos_age[..3])
                    .distance(glam::Vec3::from_slice(&b.pos_age[..3]));
                far += usize::from(d > 0.05);
            }
        }
        // Noise and collisions amplify the last bits apart: most, not all.
        assert!(
            far * 10 <= both,
            "system {id}: {far} of {both} particles apart"
        );
    }
}

#[test]
#[ignore = "requires GPU"]
fn hooked_vfx_survives_scene_switch_and_samples_toggle_and_non_uniform_effect_mesh() {
    use glam::{Mat4, Vec3};
    use og_render::{
        Antialias, EffectMaterial, EffectMesh, FxLook, MaterialShader, ParticleEmitter,
        ParticleSystem, ShaderMode, Trail, TrailStyle,
    };

    let make_scene = |hook_rgb: [f32; 3]| {
        let mut scene = RenderScene::new();
        og_tests::stage::light::dark(&mut scene, 0.0);
        scene.frame.camera.position = Vec3::new(0.0, 0.0, 6.0);
        scene.frame.camera.target = Vec3::ZERO;
        scene.frame.camera.up = Vec3::Y;
        let shader = scene.add_shader(MaterialShader {
            name: "test-fx-hook".into(),
            code: format!(
                "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {{
                    let side = select(0.5, 1.0, h.front > 0.0);
                    return vec4<f32>({:.2}, {:.2}, {:.2}, c.a * side);
                }}",
                hook_rgb[0], hook_rgb[1], hook_rgb[2]
            ),
            params: Vec::new(),
            mode: ShaderMode::Hooks,
        });
        let mat = scene.add_effect_material(EffectMaterial {
            shader: Some(shader),
            look: Some(FxLook::Emissive {
                opacity: 1.0,
                exposure_weight: 0.0,
            }),
            double_sided: true,
            ..Default::default()
        });
        let mesh = scene.add_mesh(og_render::shapes::sphere(12, 8));
        scene.effects.effect_meshes.push(EffectMesh {
            id: 1,
            mesh,
            material: mat,
            transform: Mat4::from_scale(Vec3::new(2.5, 0.4, 1.0)),
            life: 0.5,
            seed: 1,
            color: [1.0; 4],
            look: FxLook::EMISSIVE,
            layers: 1,
            hue: 0.0,
            billboard: false,
            layer: None,
            time: Some(0.25),
        });
        scene.effects.effect_meshes.push(EffectMesh {
            id: 2,
            mesh,
            material: mat,
            transform: Mat4::from_translation(Vec3::new(1.5, 0.0, 0.0))
                * Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
            life: 0.5,
            seed: 2,
            color: [1.0; 4],
            look: FxLook::EMISSIVE,
            layers: 1,
            hue: 0.0,
            billboard: false,
            layer: None,
            time: Some(0.25),
        });
        let em = scene.add_emitter(ParticleEmitter {
            effect: Some(mat),
            max_particles: 32,
            rate: 60.0,
            ..Default::default()
        });
        // Submit duplicate ParticleSystem.id in the same frame to verify dedupe safety.
        let sys = ParticleSystem::new(99, em, Mat4::IDENTITY, 7, 10);
        scene.effects.particles.push(sys.clone());
        scene.effects.particles.push(sys);
        let style = scene.add_trail_style(TrailStyle {
            effect: Some(mat),
            ..Default::default()
        });
        scene.effects.trails.push(Trail {
            id: 77,
            sampling: true,
            style,
            position: Vec3::new(-1.0, 0.0, 0.0),
            drawn: Vec3::ZERO,
            tick: 10,
        });
        (scene, style)
    };

    let desc = RenderDesc {
        antialias: Antialias::Msaa4,
        ..small()
    };
    let mut renderer = Renderer::new_blocking(&desc).expect("renderer");
    let (mut scene_a, _) = make_scene([2.0, 0.1, 0.1]);
    let extra_style_from_a = scene_a.add_trail_style(TrailStyle::default());
    renderer
        .render_capture(&scene_a, &RenderTarget::Offscreen)
        .expect("render scene A");
    let img_a = renderer.read_offscreen().expect("capture A");
    let red_a = img_a
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 180 && p[2] < 80)
        .count();
    assert!(
        red_a > 50,
        "expected red hooked effect in scene A, got {red_a}"
    );

    // Toggle MSAA samples 4 -> 1 -> 4 to exercise forget_lit_pipelines() hook invalidation.
    scene_a.frame.quality.msaa_samples = 1;
    renderer
        .render_capture(&scene_a, &RenderTarget::Offscreen)
        .expect("render scene A 1x");
    scene_a.frame.quality.msaa_samples = 4;
    renderer
        .render_capture(&scene_a, &RenderTarget::Offscreen)
        .expect("render scene A 4x");

    // Switch to a new RenderScene whose shader slot 0 is bright blue instead of red.
    let (mut scene_b, _) = make_scene([0.1, 0.1, 2.0]);
    renderer
        .render_capture(&scene_b, &RenderTarget::Offscreen)
        .expect("render scene B");
    let img_b = renderer.read_offscreen().expect("capture B");
    let blue_b = img_b
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[2] > 180 && p[0] < 80)
        .count();
    assert!(
        blue_b > 50,
        "expected blue hooked effect after scene switch (not stale red cache), got {blue_b}"
    );

    // Invalid trail style handle (index 1, out of range for scene_b) returns Err without corrupting subsequent frames.
    scene_b.effects.trails.push(Trail {
        id: 88,
        sampling: true,
        style: extra_style_from_a,
        position: Vec3::ZERO,
        drawn: Vec3::ZERO,
        tick: 11,
    });
    assert!(
        renderer.render(&scene_b, &RenderTarget::Offscreen).is_err(),
        "invalid trail style handle should return Err"
    );
    scene_b.effects.trails.pop();
    renderer
        .render(&scene_b, &RenderTarget::Offscreen)
        .expect("frame recovers cleanly after invalid trail style error");
}
