//! The paint pass (og-ui's new core) drawing on each of its targets, read
//! back as pixels (no reference frame): a translucent fill blended as CSS
//! blends, on the output, its plain view, a caller's view and a float
//! output.
use glam::Vec3;
use og_render::paint::{PaintEffect, PaintGroup, PaintKind, PaintQuad};
use og_render::{
    Background, ColorSpace, Overlay, RenderDesc, RenderScene, RenderTarget, Renderer, TextureData,
};

const W: u32 = 128;

/// Where a frame is drawn: each is another target of the paint pass.
#[derive(Clone, Copy, Debug)]
enum To {
    /// The offscreen sRGB output: its plain view.
    Offscreen,
    /// A plain offscreen output: the output itself.
    Plain,
    /// A caller's sRGB view, which has no plain view: the pass's layer.
    View,
    /// A float offscreen output (a wide-gamut or HDR display's): the
    /// pass's layer, over a copy of what is behind it.
    Float,
}

/// One frame of the quads `quads` makes, at one device px per CSS px.
fn render_to(to: To, quads: impl FnOnce(&mut RenderScene) -> Vec<PaintQuad>) -> Vec<u8> {
    use og_render::wgpu;
    let mut scene = RenderScene::new();
    scene.ui.overlay = Some(Overlay::new(W as f32, W as f32, 1.0));
    scene.ui.paint.clear();
    let made = quads(&mut scene);
    let p = &mut scene.ui.paint;
    (p.width, p.height) = (W as f32, W as f32);
    p.quads = made;
    p.generation = 1;
    // Colours read as authored: the flat look.
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: W,
        height: W,
        output_format: match to {
            To::Plain => Some(wgpu::TextureFormat::Rgba8Unorm),
            To::Float => Some(wgpu::TextureFormat::Rgba16Float),
            _ => None,
        },
        ..Default::default()
    })
    .expect("renderer");
    if !matches!(to, To::View) {
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .expect("render");
        return renderer.read_offscreen().expect("capture").pixels;
    }
    let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: W,
            height: W,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.output_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    renderer
        .render(&scene, &RenderTarget::View(&view))
        .expect("render");
    let (device, queue) = (renderer.device(), renderer.queue());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (W * W * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                // W is a multiple of the 256-byte row alignment's 64 px.
                bytes_per_row: Some(W * 4),
                rows_per_image: Some(W),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    buffer
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec()
}

fn at(px: &[u8], x: u32, y: u32) -> [u8; 3] {
    px[((y * W + x) * 4) as usize..][..3].try_into().unwrap()
}

const WHITE: [u8; 3] = [255, 255, 255];

fn grey(v: u8) -> [u8; 3] {
    [v; 3]
}

/// sRGB's decoding of one channel.
fn linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn solid(rect: [f32; 4], [r, g, b]: [u8; 3], alpha: f32) -> PaintQuad {
    PaintQuad {
        rect,
        clip: [0.0, 0.0, W as f32, W as f32],
        color: [linear(r), linear(g), linear(b), alpha],
        radius: [0.0; 4],
        p: [0.0; 4],
        kind: PaintKind::Solid as u32,
        a: 0,
        b: 0,
        xf: 0,
        uv: [0.0; 4],
        wipe: [0.0; 4],
        mask: 0,
        filter: 0,
        round: 0,
        blend: 0,
        alpha: 0,
    }
}

#[test]
#[ignore = "requires GPU"]
fn a_translucent_fill_blends_in_encoded_srgb_as_css_does() {
    // A quarter of white over a dark red ground, and the ground alone.
    // CSS: 0.75 × (200, 40, 40) + 0.25 × 255 = (214, 94, 94); a blend in
    // linear light puts the green at 141.
    for to in [To::Offscreen, To::Plain, To::View, To::Float] {
        let px = render_to(to, |_| {
            vec![
                solid([0.0, 0.0, 128.0, 64.0], [200, 40, 40], 1.0),
                solid([32.0, 0.0, 64.0, 128.0], WHITE, 0.25),
            ]
        });
        let exact = |x, y, want: [u8; 3], what: &str| {
            let got = at(&px, x, y);
            let off = got.iter().zip(want).map(|(&g, w)| g.abs_diff(w)).max();
            assert!(off <= Some(2), "{to:?}, {what}: {got:?}, expected {want:?}");
        };
        exact(8, 32, [200, 40, 40], "the ground");
        exact(64, 32, [214, 94, 94], "white over the ground");
        // Over the frame itself (black): a quarter of white. A layer over a
        // caller's view meets it in the view's light instead (ui/paint.rs).
        if !matches!(to, To::View) {
            exact(64, 96, grey(64), "white over the frame");
        }
    }
}

#[test]
#[ignore = "requires GPU"]
fn a_backdrop_filter_captures_and_composites_the_underlying_paint() {
    // A surface with a backdrop filter takes this capture path. Its bind group
    // must be complete even though the capture operation uses textureLoad:
    // the filter shader also declares a sampler for its other operations.
    for to in [To::Offscreen, To::Plain, To::View, To::Float] {
        let px = render_to(to, |scene| {
            let mut dim = og_render::paint::COLOR_IDENTITY;
            for (i, row) in dim.iter_mut().enumerate().take(3) {
                row[i] = 0.5;
            }
            scene.ui.paint.filters.push(dim);
            scene
                .ui
                .paint
                .effects
                .extend([PaintEffect::Blur(2.0), PaintEffect::Matrix(0)]);
            scene.ui.paint.groups.push(PaintGroup {
                quad: 1,
                end: 2,
                first: 0,
                count: 2,
                xf: 0,
                backdrop: true,
                material: None,
            });
            let mut composite = solid([32.0, 16.0, 64.0, 96.0], WHITE, 1.0);
            composite.kind = PaintKind::Group as u32;
            vec![
                solid([0.0, 0.0, 128.0, 128.0], [200, 40, 70], 1.0),
                composite,
            ]
        });
        // The colour matrix dims the captured paint only inside the
        // composite. A missing capture or composite cannot pass.
        for (x, y, want) in [(8, 64, [200, 40, 70]), (64, 64, [100, 20, 35])] {
            let got = at(&px, x, y);
            assert!(
                got.iter().zip(want).all(|(&g, w)| g.abs_diff(w) <= 2),
                "{to:?} at ({x}, {y}): {got:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires GPU"]
fn a_filter_group_shows_an_image_replaced_after_it_was_drawn() {
    // A streamed picture replaces its stand-in with no change in the paint,
    // and a filter group keeps its result between frames.
    let picture = |rgb: [u8; 3]| {
        let rgba = [rgb[0], rgb[1], rgb[2], 255].repeat(16);
        TextureData {
            width: 4,
            height: 4,
            rgba,
            color_space: ColorSpace::Srgb,
            ..Default::default()
        }
    };
    let mut scene = RenderScene::new();
    scene.ui.overlay = Some(Overlay::new(W as f32, W as f32, 1.0));
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    let texture = scene.add_texture(picture([128, 128, 128]));
    let mut group = solid([32.0, 32.0, 64.0, 64.0], WHITE, 1.0);
    group.kind = PaintKind::Group as u32;
    let mut image = solid([32.0, 32.0, 64.0, 64.0], WHITE, 1.0);
    image.kind = PaintKind::Image as u32;
    image.a = texture.to_bits();
    image.b = og_render::paint::IMAGE_FILL;
    image.uv = [0.0, 0.0, 1.0, 1.0];
    let p = &mut scene.ui.paint;
    p.clear();
    (p.width, p.height) = (W as f32, W as f32);
    p.effects.push(PaintEffect::DropShadow {
        offset: [0.0, 4.0],
        sigma: 2.0,
        color: [0.0, 0.0, 0.0, 1.0],
    });
    p.groups.push(PaintGroup {
        quad: 0,
        end: 2,
        first: 0,
        count: 1,
        xf: 0,
        backdrop: false,
        material: None,
    });
    p.quads = vec![group, image];
    p.generation = 1;
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: W,
        height: W,
        ..Default::default()
    })
    .expect("renderer");
    let mut middle = |scene: &RenderScene| {
        // Twice: the second frame may keep what the first drew.
        for _ in 0..2 {
            renderer
                .render(scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        at(&renderer.read_offscreen().expect("capture").pixels, 64, 64)
    };
    let near = |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2);
    let first = middle(&scene);
    assert!(near(first, [128, 128, 128]), "the stand-in: {first:?}");
    assert!(scene.set_texture(texture, picture([200, 40, 70])));
    let then = middle(&scene);
    assert!(near(then, [200, 40, 70]), "its picture: {then:?}");
}
