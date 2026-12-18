//! A pinned unit spring stretched to twice its length. Read simulation
//! positions, not pixels: more iterations must not advance time again.
use og_render::wgpu::{self, util::DeviceExt};

#[test]
#[ignore = "requires GPU"]
fn visual_garment_preserves_compliance_across_iterations() {
    let renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 16,
        height: 16,
        ..Default::default()
    })
    .unwrap();
    let device = renderer.device();
    let source = og_render::shader_sources()
        .into_iter()
        .find(|s| s.label == "visual garment")
        .unwrap();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(&source.label),
        source: wgpu::ShaderSource::Wgsl(source.wgsl.into()),
    });
    let solve = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("solve"),
        compilation_options: Default::default(),
        cache: None,
    });
    let storage = |words: &[u32]| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(words),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        })
    };
    // Stiffness, mass, iterations, old and new substeps per 0.1 s tick.
    let cases = [
        (0., 1., 6, 1, 1),
        (1., 1., 6, 1, 1),
        (100., 1., 1, 1, 1),
        (100., 1., 6, 1, 1),
        (10000., 1., 6, 1, 1),
        (100., 2., 6, 1, 1),
        (100., 0., 6, 1, 1),
        (0., 1., 6, 1, 4),
        (0., 1., 6, 4, 1),
    ];
    let results = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: cases.len() as u64 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    for (index, &(k, density, iterations, old, sub)) in cases.iter().enumerate() {
        // visual_body.wgsl header, then one colour, its edge, inverse masses and reach.
        let mut body = [0u32; 112];
        body[..7].copy_from_slice(&[2, 3, 0, 0, 1, 0, sub]);
        body[8] = 0.1f32.to_bits();
        body[9] = 1f32.to_bits();
        body[22] = if k > 0. { 1f32 / k } else { -1. }.to_bits();
        body[27..30].copy_from_slice(&[1, 80, 86]);
        body[36..38].copy_from_slice(&[u32::MAX, 88]);
        body[67] = 92;
        body[70] = f32::to_bits(density);
        body[77] = iterations;
        body[79] = (old as f32 / sub as f32).to_bits();
        body[80..86].copy_from_slice(&[82, 1, 0, 1, 1f32.to_bits(), 0]);
        body[87] = 1f32.to_bits();
        body[89] = 2f32.to_bits();
        let mut state = [0u32; 56];
        for row in state.as_chunks_mut::<8>().0.iter_mut().take(4) {
            row[4] = 2f32.to_bits();
        }
        if old != sub {
            // Free flight at 2 m/s, encoded as the previous substep's displacement.
            state[12] = (2.0 - 0.2 / old as f32).to_bits();
        }
        let buffers = [
            storage(&body),
            storage(&[0; 4]),
            storage(&state),
            storage(&[0; 4]),
            storage(&[0; 8]),
        ];
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &solve.get_bind_group_layout(0),
            entries: &std::array::from_fn::<_, 5, _>(|i| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: buffers[i].as_entire_binding(),
            }),
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&solve);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&buffers[2], 16, &results, index as u64 * 4, 4);
    }
    renderer.queue().submit([encoder.finish()]);
    results.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = results.slice(..).get_mapped_range().unwrap();
    for (&x, (k, mass, iterations, old, sub)) in
        bytemuck::cast_slice::<_, f32>(&data).iter().zip(cases)
    {
        let expected = if old != sub {
            2.2
        } else if mass == 0. {
            2.
        } else {
            1. + mass / (mass + 0.01 * k)
        };
        assert!(
            (x - expected).abs() < 1e-5,
            "{k} N/m, {mass} kg, {iterations} iterations, {old} -> {sub} substeps: {x} != {expected}"
        );
    }
}
