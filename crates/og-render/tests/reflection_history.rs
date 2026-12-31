//! What the screen-space reflections' temporal pass keeps of a light that
//! has gone out (ssr.wgsl `temporal`).

use og_render::wgpu;
use wgpu::util::DeviceExt;

/// A flash as bright as fire in a night's exposure (300), then the dark: its
/// reflection on a still, half-glossy floor is gone within a quarter of a
/// second at 60 frames a second. It hung on for 54 frames.
#[test]
#[ignore = "requires GPU"]
fn a_flash_leaves_the_reflections_as_it_goes_out() {
    const FLASH: f32 = 300.0;
    let shown = history(|frame| if frame < 80 { FLASH } else { 0.01 }, 80 + 15);
    assert!(shown[79] > 0.8 * FLASH, "the flash shows: {}", shown[79]);
    let last = shown[80 + 14];
    assert!(last < 0.1, "15 frames after the flash: {last}");
}

/// The middle texel's red after each of `frames` frames in which every ray
/// of a floor under a still camera brought back `light(frame)`.
fn history(light: impl Fn(usize) -> f32, frames: usize) -> Vec<f32> {
    pollster::block_on(run(&light, frames))
}

async fn run(light: &dyn Fn(usize) -> f32, frames: usize) -> Vec<f32> {
    const SIZE: u32 = 16;
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("GPU adapter");
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        })
        .await
        .expect("a device");
    let source = og_render::shader_sources()
        .into_iter()
        .find(|s| s.label == "ssr")
        .expect("the reflections' module");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ssr"),
        source: wgpu::ShaderSource::Wgsl(source.wgsl.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("temporal"),
        layout: None,
        module: &module,
        entry_point: Some("temporal"),
        compilation_options: Default::default(),
        cache: None,
    });

    let texture = |format| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let half = || texture(wgpu::TextureFormat::Rgba16Float);
    let view = |t: &wgpu::Texture| t.create_view(&Default::default());
    // The floor: 5 m away, facing the camera, still, of roughness 0.3.
    let depth = view(&texture(wgpu::TextureFormat::Rgba32Float));
    let gbuffer = view(&half());
    let rays = view(&half());
    let resolved = view(&half());
    let written: [[wgpu::Texture; 4]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| half()));
    let kept = written.each_ref().map(|slot| slot.each_ref().map(&view));

    let identity = glam::Mat4::IDENTITY.to_cols_array();
    let uniform = |history: f32| {
        let n = SIZE as f32;
        let mut u: Vec<f32> = identity.repeat(5);
        u.extend([n, n, 1.0 / n, 1.0 / n]); // screen
        u.extend([100.0, 0.1, 32.0, 1.0]); // trace
        u.extend([0.1, 0.1, 1000.0, 0.0]); // params
        u.extend([1.0, history, 1.0, 9.0]); // flags
        u.extend([n, n, 0.0, 0.0]); // ray
        u.extend([n, n, 1.0 / n, 1.0 / n]); // chain
        u.extend([0.0; 8]); // jitter, lit_offset
        u.extend([1.0, 1.0, 1.0, 0.0]); // exposure
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        })
    };
    let uniforms = [uniform(0.0), uniform(1.0)];
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let bind = |group: u32, entries: &[(u32, wgpu::BindingResource)]| {
        let entries: Vec<_> = entries
            .iter()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: resource.clone(),
            })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(group),
            entries: &entries,
        })
    };
    let tex = wgpu::BindingResource::TextureView;
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * frames as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    let clear = |encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, c: [f64; 4]| {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: c[0],
                        g: c[1],
                        b: c[2],
                        a: c[3],
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    };
    clear(&mut encoder, &depth, [5.0, 178.0, 0.0, 0.0]);
    clear(&mut encoder, &gbuffer, [0.0; 4]);
    clear(&mut encoder, &rays, [0.0; 4]);
    for frame in 0..frames {
        let (now, before) = (&kept[frame % 2], &kept[1 - frame % 2]);
        let l = f64::from(light(frame));
        clear(&mut encoder, &resolved, [l, l, l, 1.0]);
        let common = bind(
            0,
            &[
                (0, uniforms[usize::from(frame > 0)].as_entire_binding()),
                (1, tex(&depth)),
                (2, tex(&gbuffer)),
                (3, wgpu::BindingResource::Sampler(&sampler)),
                // The light on the surfaces: read under an auto exposure alone.
                (4, tex(&depth)),
            ],
        );
        let passed = bind(
            1,
            &[
                (7, tex(&rays)),
                (9, tex(&resolved)),
                (16, tex(&resolved)),
                (10, tex(&before[0])),
                (11, tex(&before[1])),
                (24, tex(&before[2])),
                (17, tex(&before[3])),
                (12, tex(&now[0])),
                (13, tex(&now[1])),
                (14, tex(&now[2])),
                (18, tex(&now[3])),
            ],
        );
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &common, &[]);
        pass.set_bind_group(1, &passed, &[]);
        pass.dispatch_workgroups(SIZE.div_ceil(8), SIZE.div_ceil(8), 1);
        drop(pass);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &written[frame % 2][0],
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: SIZE / 2,
                    y: SIZE / 2,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 256 * frame as u64,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }
    queue.submit([encoder.finish()]);
    read.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the frames"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let bytes = read.slice(..).get_mapped_range().expect("the frames");
    (0..frames)
        .map(|f| {
            og_core::half::f16_to_f32(u16::from_le_bytes([bytes[f * 256], bytes[f * 256 + 1]]))
        })
        .collect()
}
