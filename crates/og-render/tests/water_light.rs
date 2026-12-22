//! What water sends back of the light that enters it (water_light.wgsl),
//! against a path trace of a flat body over a black bed: photons followed
//! through the same absorption, scattering and phase function, refracted
//! and reflected at the surface by Fresnel's equations.

use og_render::wgpu::{self, util::DeviceExt};

/// Absorption and scattering (1/m), the sun's and the view's cosines from
/// the vertical in the air, the azimuth's cosine between the sun and the way
/// the view goes, the depth (m); then the radiance traced to the eye per
/// unit of the sun's irradiance across its beam, and of the sky's on the
/// level.
const TRACED: [[f32; 8]; 9] = [
    [0.022, 0.012, 0.87, 0.8, 1.0, 1e4, 2.61e-3, 3.01e-3],
    [0.022, 0.012, 0.87, 0.8, 1.0, 1.5, 1.84e-4, 2.23e-4],
    [0.022, 0.012, 0.35, 0.25, 1.0, 1e4, 1.40e-3, 3.43e-3],
    [0.10, 0.035, 0.87, 0.8, 1.0, 1e4, 1.68e-3, 1.91e-3],
    [0.10, 0.035, 0.35, 0.25, -1.0, 1.5, 2.73e-4, 7.57e-4],
    [0.05, 0.26, 0.87, 0.8, 1.0, 1e4, 2.24e-2, 2.55e-2],
    [0.05, 0.26, 0.87, 0.8, 1.0, 1.5, 4.41e-3, 5.40e-3],
    [0.05, 0.26, 0.35, 0.25, 1.0, 1.5, 3.01e-3, 7.06e-3],
    [0.05, 0.26, 0.35, 0.25, -1.0, 1e4, 9.88e-3, 2.88e-2],
];

/// Inside a body lit by a sun at a cosine of 0.6 in the air: absorption and
/// scattering, how much the view rises a metre, the eye's depth (m); then
/// the light scattered on to an endless view that goes the sun's azimuth
/// and one that goes away from it, and the sky's.
const TRACED_WITHIN: [[f32; 8]; 7] = [
    [0.022, 0.012, 0.95, 1.972, 0.00627, 0.000612, 0.00979, 0.0],
    [0.022, 0.012, -0.95, 19.716, 0.00181, 0.00175, 0.00296, 0.0],
    [0.022, 0.012, 0.0, 19.716, 0.00727, 0.00389, 0.0076, 0.0],
    [0.2, 0.11, 0.3, 2.166, 0.0152, 0.00451, 0.0108, 0.0],
    [0.2, 0.11, -0.5, 6.499, 0.00086, 0.000732, 0.0013, 0.0],
    [0.05, 0.26, -0.95, 0.407, 0.0267, 0.0263, 0.0423, 0.0],
    [0.05, 0.26, 0.0, 4.072, 0.0501, 0.0324, 0.0598, 0.0],
];

const ENTRY: &str = "
@group(0) @binding(0) var<storage, read> cases: array<array<f32, 8>>;
@group(0) @binding(1) var<storage, read_write> sent: array<vec4<f32>>;
const PI: f32 = 3.14159265;
fn hg_phase(cos_t: f32, g: f32) -> f32 {
  return (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cos_t, 1.5));
}
fn within(c: f32) -> f32 { return sqrt(1.0 - (1.0 - c * c) / (WATER_IOR * WATER_IOR)); }
@compute @workgroup_size(1)
fn send(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = cases[id.x];
  let m = water_light(vec3<f32>(c[0]), vec3<f32>(c[1]));
  let down = within(c[2]);
  let up = within(c[3]);
  let r = water_return(m, up, down, c[5] / up);
  let turn = c[4] * sqrt((1.0 - c[2] * c[2]) * (1.0 - c[3] * c[3])) / (WATER_IOR * WATER_IOR) - down * up;
  let sun = (r.once * hg_water(turn) + r.more) * water_entering(c[2], down);
  let sky = water_sky_return(m, up, c[5] / up) / PI;
  sent[id.x] = vec4<f32>(sun.x, sky.x, 0.0, 0.0) * WATER_LEAVING;
}
@compute @workgroup_size(1)
fn send_within(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = cases[id.x];
  let m = water_light(vec3<f32>(c[0]), vec3<f32>(c[1]));
  let path = select(1e5, c[3] / c[2], c[2] > 0.0);
  let sun = water_bent(vec3<f32>(0.8, 0.6, 0.0));
  let r = water_within(m, c[3], c[2], path, sun.y);
  let level = sqrt(1.0 - c[2] * c[2]);
  let enters = water_entering(0.6, sun.y);
  let toward = r.once * hg_water(level * sun.x + c[2] * sun.y) + r.more;
  let away = r.once * hg_water(-level * sun.x + c[2] * sun.y) + r.more;
  sent[id.x] = vec4<f32>(toward.x * enters, away.x * enters, water_sky_within(m, c[3], c[2], path).x / PI, 0.0);
}
";

/// What `entry` sends of each of `cases`.
fn sent(entry: &str, cases: &[[f32; 8]]) -> Vec<[f32; 4]> {
    let renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 16,
        height: 16,
        ..Default::default()
    })
    .unwrap();
    let device = renderer.device();
    let source = [
        include_str!("../../og-render-data/shaders/water_light.wgsl"),
        ENTRY,
    ]
    .concat();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("water light"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let send = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = cases.len() as u64 * 16;
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let output = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &send.get_bind_group_layout(0),
        entries: &std::array::from_fn::<_, 2, _>(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: [&input, &output][i].as_entire_binding(),
        }),
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&send);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(cases.len() as u32, 1, 1);
    drop(pass);
    encoder.copy_buffer_to_buffer(&output, 0, &read, 0, size);
    renderer.queue().submit([encoder.finish()]);
    read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = read.slice(..).get_mapped_range().unwrap();
    bytemuck::cast_slice(&data).to_vec()
}

fn agree(case: &[f32; 8], sent: &[f32], traced: &[f32], within: f32) {
    for (got, traced) in sent.iter().zip(traced) {
        assert!(
            (got / traced - 1.0).abs() < within,
            "{case:?}: {got} sent, {traced} traced"
        );
    }
}

#[test]
#[ignore = "requires GPU"]
fn water_returns_the_light_a_path_trace_does() {
    for (got, case) in sent("send", &TRACED).iter().zip(&TRACED) {
        agree(case, &got[..2], &case[6..], 0.13);
    }
    for (got, case) in sent("send_within", &TRACED_WITHIN)
        .iter()
        .zip(&TRACED_WITHIN)
    {
        agree(case, &got[..3], &case[4..7], 0.25);
    }
}
