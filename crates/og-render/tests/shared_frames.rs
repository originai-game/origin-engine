//! Shared frames (`og_render::shared_frames`): a host on the other end of
//! the socket, playing Origin Desktop's part with a device of its own,
//! sees in each ready slot exactly the frame the renderer drew offscreen;
//! a resize it asks for reallocates the slots at that size. The loading
//! screen goes on moving there while one frame's work goes on.

use glam::{Mat4, Vec3};
use og_render::shared_frames::{
    FrameLink, Msg, OUTPUT_FORMAT, Presented, SLOTS, UnixListener, UnixStream, import_slot, recv,
    recv_hello, send,
};
use og_render::{Camera, Material, RenderDesc, RenderScene, Renderer, shapes};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn ball(colour: [f32; 4]) -> RenderScene {
    let mut scene = RenderScene::new();
    let ball = scene.add_mesh(shapes::sphere(32, 16));
    let m = scene.add_material(Material {
        base_color: colour,
        ..Default::default()
    });
    scene.add_instance(ball, m, Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 0.3, 3.0),
        target: Vec3::ZERO,
        ..Default::default()
    };
    scene
}

fn renderer(
    width: u32,
    height: u32,
    output_format: Option<og_render::wgpu::TextureFormat>,
) -> Option<Renderer> {
    Renderer::new_blocking(&RenderDesc {
        width,
        height,
        output_format,
        ..Default::default()
    })
    .ok()
}

/// A texture's pixels as RGBA8 rows, top first (BGRA reordered).
fn read_rgba(
    device: &og_render::wgpu::Device,
    queue: &og_render::wgpu::Queue,
    texture: &og_render::wgpu::Texture,
) -> Vec<u8> {
    use og_render::wgpu;
    let (w, h) = (texture.width(), texture.height());
    let row = w * 4;
    let padded = row.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (padded * h) as u64,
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
                bytes_per_row: Some(padded),
                rows_per_image: Some(h),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    let mut pixels: Vec<u8> = (0..h)
        .flat_map(|y| data[(y * padded) as usize..(y * padded + row) as usize].to_vec())
        .collect();
    if matches!(
        texture.format(),
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    ) {
        for px in pixels.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
    }
    pixels
}

/// Temporary Unix socket path that stays within `sun_path` (`SUN_LEN` is 104
/// bytes on macOS) even when `TMPDIR` lies inside a deep checkout path, and
/// removes the socket file on drop.
struct SocketPath(std::path::PathBuf);

impl std::ops::Deref for SocketPath {
    type Target = std::path::Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<std::path::Path> for SocketPath {
    fn as_ref(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for SocketPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn socket(name: &str) -> SocketPath {
    let file = format!("og-sf-{name}-{}.sock", std::process::id());
    let candidate = std::env::temp_dir().join(&file);
    #[cfg(unix)]
    let path = if candidate.as_os_str().len() < 100 {
        candidate
    } else {
        std::path::PathBuf::from("/tmp").join(&file)
    };
    #[cfg(not(unix))]
    let path = candidate;
    let _ = std::fs::remove_file(&path);
    SocketPath(path)
}

/// What the host saw in a ready slot.
struct Seen {
    generation: u32,
    slot: u32,
    seq: u64,
    width: u32,
    pixels: Vec<u8>,
}

/// The host: accepts the engine, imports each generation's slots on its own
/// device, reads every ready slot back (keeping it, so the engine runs out)
/// and, after `resize_after` frames, asks for `resize`. It ends after `frames`
/// or when the engine leaves.
fn host(
    listener: UnixListener,
    resize_after: usize,
    resize: (u32, u32),
    frames: usize,
    seen: mpsc::Sender<Seen>,
) {
    let host = renderer(16, 16, None).expect("the host's device");
    let (device, queue) = (host.device(), host.queue());
    let (stream, _) = listener.accept().unwrap();
    let mut reader: UnixStream = stream.try_clone().unwrap();
    let mut writer = stream.try_clone().unwrap();
    let import = |stream: &UnixStream| {
        let (hello, handles) = recv_hello(stream).unwrap();
        let slots: Vec<_> = handles
            .iter()
            .map(|h| import_slot(device, &hello, h).unwrap())
            .collect();
        (hello.width, slots)
    };
    let (mut width, mut slots) = import(&stream);
    let mut generation = 0;
    let mut n = 0;
    while n < frames {
        if n == resize_after {
            send(
                &mut writer,
                &Msg::Resize {
                    width: resize.0,
                    height: resize.1,
                },
            )
            .unwrap();
        }
        let Ok(msg) = recv(&mut reader) else { break };
        match msg {
            Msg::Ready {
                generation: g,
                slot,
                seq,
                ..
            } => {
                assert_eq!(g, generation, "a Ready of another generation");
                let pixels = read_rgba(device, queue, &slots[slot as usize]);
                // Released at once: this host holds nothing.
                send(
                    &mut writer,
                    &Msg::Release {
                        generation: g,
                        slot,
                    },
                )
                .unwrap();
                n += 1;
                let _ = seen.send(Seen {
                    generation: g,
                    slot,
                    seq,
                    width,
                    pixels,
                });
            }
            Msg::Rehello => {
                (width, slots) = import(&stream);
                generation += 1;
            }
            other => panic!("the engine sent {other:?}"),
        }
    }
}

#[test]
#[ignore = "requires GPU"]
fn a_host_sees_each_frame_exactly_as_drawn_and_its_resize_reallocates_the_slots() {
    let mut engine = renderer(96, 64, Some(OUTPUT_FORMAT)).expect(
        "a GPU adapter: a GPU test, run where there is one (OG_RENDERER=none takes it away)",
    );
    let path = socket("frames");
    let listener = UnixListener::bind(&*path).unwrap();
    let (tx, seen) = mpsc::channel();
    // The resize is asked for after two frames, when every slot may hold one of
    // the old size on its way and the engine be drawing another: some past them.
    let frames = 2 + SLOTS as usize + 3;
    let h = std::thread::spawn(move || host(listener, 2, (80, 48), frames, tx));
    let mut link = FrameLink::connect(&*path, &engine);
    let scenes = [ball([0.9, 0.2, 0.1, 1.0]), ball([0.1, 0.3, 0.9, 1.0])];
    // What the engine drew for each frame it sent, by sequence.
    let mut drawn = std::collections::BTreeMap::new();
    let mut got = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut frame = 0usize;
    while got.len() < frames && Instant::now() < deadline {
        if let Some((w, h)) = link.take_resize() {
            engine.resize(w, h);
        }
        let scene = &scenes[frame % 2];
        engine
            .render(scene, &og_render::RenderTarget::Offscreen)
            .unwrap();
        if let Presented::Slot { seq, .. } = link.present(&engine) {
            drawn.insert(
                seq,
                (engine.size(), engine.read_offscreen().unwrap().pixels),
            );
            frame += 1;
        }
        while let Ok(s) = seen.try_recv() {
            got.push(s);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    h.join().unwrap();
    assert_eq!(got.len(), frames, "the frames reached the host");
    for s in &got {
        let ((w, _), pixels) = &drawn[&s.seq];
        assert_eq!(s.width, *w, "frame {} at its generation's size", s.seq);
        assert!(
            *pixels == s.pixels,
            "frame {} (slot {}) as drawn",
            s.seq,
            s.slot
        );
    }
    // The two scenes differ, so a slot holding another frame would fail.
    assert_ne!(got[1].pixels, got[2].pixels);
    assert_eq!(got[0].generation, 0);
    assert_eq!((got[0].width, got.last().unwrap().width), (96, 80));
    assert_eq!(
        got.last().unwrap().generation,
        1,
        "the resize made generation 1"
    );
    assert_eq!(engine.size(), (80, 48));
    let _ = std::fs::remove_file(&path);
}

/// One frame's work behind the loading screen, longer than the screen may
/// stand still: the host is sent it again before the work ends.
#[test]
#[ignore = "requires GPU"]
fn the_loading_screen_reaches_the_host_in_the_middle_of_a_long_frame() {
    let mut engine = renderer(96, 64, Some(OUTPUT_FORMAT)).expect("a GPU adapter");
    let path = socket("loading");
    let listener = UnixListener::bind(&*path).unwrap();
    let (tx, seen) = mpsc::channel();
    let h = std::thread::spawn(move || host(listener, usize::MAX, (0, 0), usize::MAX, tx));
    let mut link = Some(FrameLink::connect(&*path, &engine));
    let scene = ball([0.9, 0.2, 0.1, 1.0]);
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut got: Vec<Seen> = engine.loading_on(&mut link, |r| {
        r.render(&scene, &og_render::RenderTarget::Offscreen)
            .unwrap();
        r.present_loading(0.5, 1.0).unwrap();
        // The long work, which only says now and then that it goes on.
        let mut got = Vec::new();
        while got.len() < 3 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            r.keep_loading();
            got.extend(seen.try_iter());
        }
        got
    });
    assert!(got.len() >= 3, "the loading screens sent during the work");
    // A frame drawn to be shown takes its place: nothing is presented over
    // it, so the next one shown follows it.
    let mut drawn = Vec::new();
    while drawn.len() < 2 {
        assert!(Instant::now() < deadline, "the frames are shown");
        engine
            .render(&scene, &og_render::RenderTarget::Offscreen)
            .unwrap();
        if let Presented::Slot { seq, .. } = link.as_mut().unwrap().present(&engine) {
            drawn.push((seq, engine.read_offscreen().unwrap().pixels));
        }
        std::thread::sleep(Duration::from_millis(40));
        engine.loading_on(&mut link, Renderer::keep_loading);
    }
    assert_eq!(drawn[1].0, drawn[0].0 + 1);
    while got.last().is_none_or(|s| s.seq < drawn[1].0) && Instant::now() < deadline {
        got.extend(seen.recv_timeout(Duration::from_millis(100)));
    }
    drop(link);
    h.join().unwrap();
    let shown = got.split_off(got.len() - 2);
    for (s, (seq, pixels)) in shown.iter().zip(&drawn) {
        assert_eq!(s.seq, *seq);
        assert!(s.pixels == *pixels, "frame {seq} as drawn");
    }
    for s in &got {
        // The screen's ink at the corner, and its mark on it.
        assert_eq!(s.pixels[..4], [20, 22, 27, 255]);
        assert!(s.pixels.iter().any(|&v| v > 100 && v < 255));
    }
}
