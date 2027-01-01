//! The tone curves of an HDR output against SDR's (tonemap.wgsl).

use og_render::wgpu;
use wgpu::util::DeviceExt;

const ENTRY: &str = "
@group(3) @binding(0) var<storage, read_write> colours: array<vec4<f32>>;
@compute @workgroup_size(1)
fn curves(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = arrayLength(&colours) / 4u;
  let c = colours[id.x];
  let look = vec4<f32>(1.15, 1.2, 1.0, 0.0);
  colours[id.x] = vec4<f32>(tone_curve(c.rgb, c.a, look), 0.0);
  for (var i = 1u; i < 4u; i++) {
    let top = array<f32, 4>(0.0, 1.0, 2.0, 4.926)[i];
    let hdr = vec4<f32>(top, 0.0, 0.0, 0.0);
    colours[id.x + i * n] = vec4<f32>(tone_curve_hdr(c.rgb, c.a, hdr, look), 0.0);
  }
}";

/// Each colour under SDR's curve, and HDR's with a headroom of 1, 2 and 4.926.
async fn shown(colours: &[[f32; 4]]) -> [Vec<[f32; 4]>; 4] {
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
        .find(|s| s.label == "post")
        .expect("the post module");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("curves"),
        source: wgpu::ShaderSource::Wgsl((source.wgsl + ENTRY).into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("curves"),
        layout: None,
        module: &module,
        entry_point: Some("curves"),
        compilation_options: Default::default(),
        cache: None,
    });
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&colours.repeat(4)),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(3),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: buffer.size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(3, &group, &[]);
        pass.dispatch_workgroups(colours.len() as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&buffer, 0, &read, 0, buffer.size());
    queue.submit([encoder.finish()]);
    read.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("maps"));
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = read.slice(..).get_mapped_range().unwrap();
    let all: &[[f32; 4]] = bytemuck::cast_slice(&data);
    std::array::from_fn(|i| all[i * colours.len()..][..colours.len()].to_vec())
}

#[test]
#[ignore = "requires GPU"]
fn hdr_shows_what_is_not_a_highlight_as_sdr_does() {
    const STEPS: usize = 300;
    let tints = [[1.0, 1.0, 1.0], [1.0, 0.45, 0.1], [0.15, 0.5, 1.0]];
    for (curve, name) in [(0.0, "aces"), (2.0, "agx"), (3.0, "neutral")] {
        for tint in tints {
            let colours: Vec<[f32; 4]> = (0..STEPS)
                .map(|k| {
                    let light = (k as f32 / 15.0 - 13.0).exp2();
                    let [r, g, b] = tint.map(|t| t * light);
                    [r, g, b, curve]
                })
                .collect();
            let [sdr, one, two, five] = pollster::block_on(shown(&colours));
            let peak = |c: &[f32; 4]| c[0].max(c[1]).max(c[2]);
            for k in 0..STEPS {
                let at = format!("{name} {tint:?} step {k}: {:?}", sdr[k]);
                assert_eq!(one[k], sdr[k], "{at}");
                for (hdr, top) in [(&two, 2.0), (&five, 4.926)] {
                    let (s, h) = (sdr[k], hdr[k]);
                    if peak(&s) <= 0.6 {
                        for i in 0..3 {
                            assert!((h[i] - s[i]).abs() <= 0.03 * s[i].abs(), "{at} {h:?}");
                        }
                    }
                    assert!(peak(&h) <= top * 1.001, "{at} {h:?}");
                    // (A strong colour dims a little in SDR as it bleaches.)
                    let rises = |of: &[[f32; 4]]| k == 0 || peak(&of[k]) >= peak(&of[k - 1]);
                    let grey = tint == tints[0];
                    assert!(rises(hdr) || !grey && !rises(&sdr), "{at} {h:?}");
                }
            }
            // White reaches what the display has over SDR's.
            let (two, five) = (peak(&two[STEPS - 1]), peak(&five[STEPS - 1]));
            assert!(two > 1.8 && five > 4.0, "{name} {tint:?}: {two} {five}");
        }
    }
}
