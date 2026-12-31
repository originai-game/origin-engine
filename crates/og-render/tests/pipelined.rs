//! Pipelined native rendering (`PipelinedRenderer`): runs `Renderer::render` on
//! a dedicated `"og-render"` worker thread while the caller continues work,
//! preserves `RenderScene::id()`, matches synchronous output, and joins cleanly.

use glam::{Mat4, Vec3};
use og_render::{
    Camera, Material, PipelinedRenderer, PipelinedTarget, RenderDesc, RenderScene, RenderTarget,
    Renderer, shapes,
};

fn make_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    let mesh = scene.add_mesh(shapes::sphere(24, 16));
    let mat = scene.add_material(Material {
        base_color: [0.35, 0.65, 0.85, 1.0],
        roughness: 0.5,
        ..Default::default()
    });
    scene.add_instance(mesh, mat, Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.5, 3.0),
        target: Vec3::ZERO,
        ..Default::default()
    };
    scene
}

#[test]
#[ignore = "requires GPU"]
fn pipelined_renderer_overlaps_and_matches_sync_output() {
    let desc = RenderDesc {
        width: 96,
        height: 64,
        ..Default::default()
    };
    // Synchronous reference (3 frames).
    let mut sync_renderer = Renderer::new_blocking(&desc).expect("GPU adapter");
    let mut sync_scene = make_scene();
    for tick in 1..=3u64 {
        sync_scene.frame.tick = tick;
        sync_renderer
            .render(&sync_scene, &RenderTarget::Offscreen)
            .expect("sync render");
    }
    let expected = sync_renderer.read_offscreen().expect("sync readback");

    // Pipelined worker (3 frames).
    let renderer = Renderer::new_blocking(&desc).expect("GPU adapter");
    let mut pipelined = PipelinedRenderer::new(renderer);
    let mut scene = make_scene();
    let scene_id = scene.id();
    for tick in 1..=3u64 {
        scene.frame.tick = tick;
        pipelined.start_render(scene, PipelinedTarget::Offscreen);
        assert!(pipelined.is_in_flight());
        assert!(pipelined.as_ref().is_none());
        // Simulate main-thread tick work overlapping the off-thread render.
        let mut checksum = 0u64;
        for i in 0..1024u64 {
            checksum = checksum.wrapping_add(i.wrapping_mul(tick));
        }
        std::hint::black_box(checksum);
        let (returned, res) = pipelined
            .finish_render()
            .expect("in-flight frame completes");
        res.expect("pipelined render");
        assert!(!pipelined.is_in_flight());
        assert_eq!(returned.id(), scene_id);
        scene = returned;
    }
    let unwrapped = pipelined.into_inner();
    let actual = unwrapped.read_offscreen().expect("pipelined readback");
    assert_eq!(actual.width, expected.width);
    assert_eq!(actual.height, expected.height);
    assert_eq!(actual.pixels, expected.pixels);
}

/// A frame that waits for its pipelines is told from one that is drawn, and
/// is neither lost nor waited for again once seen drawn.
#[test]
#[ignore = "requires GPU"]
fn a_frame_seen_drawn_is_still_handed_back() {
    use og_gpu::pipeline_pool::{Priority, global_pool};
    use std::time::Duration;
    let desc = RenderDesc {
        width: 96,
        height: 64,
        ..Default::default()
    };
    let mut pipelined = PipelinedRenderer::new(Renderer::new_blocking(&desc).expect("GPU adapter"));
    assert!(pipelined.drawn_within(Duration::ZERO), "none in flight");
    let driver = std::sync::Arc::new(std::sync::RwLock::new(()));
    let busy = driver.write().unwrap();
    let _others: Vec<_> = (0..32)
        .map(|_| {
            let driver = driver.clone();
            global_pool().submit_fn(Priority::Frame, move || drop(driver.read()))
        })
        .collect();
    pipelined.start_render(make_scene(), PipelinedTarget::Offscreen);
    assert!(!pipelined.drawn_within(Duration::from_millis(200)));
    drop(busy);
    assert!(pipelined.drawn_within(Duration::from_secs(120)));
    assert!(pipelined.drawn_within(Duration::ZERO), "asked again");
    let (scene, drawn) = pipelined.finish_render().expect("the frame");
    drawn.expect("pipelined render");
    // Dropped with a frame seen drawn and not taken.
    pipelined.start_render(scene, PipelinedTarget::Offscreen);
    assert!(pipelined.drawn_within(Duration::from_secs(120)));
}
