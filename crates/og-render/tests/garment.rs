//! A pinned unit spring stretched to twice its length. Read simulation
//! positions, not pixels: more iterations must not advance time again.
use glam::{Mat4, Vec3};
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

/// A cloth folded up on itself has corners whose normal, the larger side's,
/// is turned from the smaller side's. It is drawn where its points are there
/// too, and nowhere else.
#[test]
#[ignore = "requires GPU"]
fn a_folded_cloth_is_drawn_where_its_points_are() {
    use og_render::{Camera, MeshData, Projection, RenderScene, SimulationSurface, Vertex};
    const SIZE: usize = 192;
    // 1 m by 1.5 m: down a metre, then half a metre back up.
    let mut mesh = MeshData::default();
    for (row, (y, z)) in [(0.5, 0.0), (-0.5, 0.0), (0.0, 0.05)]
        .into_iter()
        .enumerate()
    {
        for column in [0.0, 1.0] {
            mesh.vertices.push(Vertex {
                position: [column - 0.5, y, z],
                uv: [column, row as f32 / 2.0],
                tangent: [1.0, 1.5, 0.0, 0.0],
                ..Default::default()
            });
        }
    }
    mesh.indices = vec![0, 2, 1, 1, 2, 3, 2, 4, 3, 3, 4, 5];
    let kind = SimulationSurface::Cloth {
        columns: 2,
        rows: 3,
    };
    let mut scene = RenderScene::new();
    let cloth = scene.add_mesh(MeshData::default());
    assert!(scene.set_simulation_surface(cloth, mesh, kind));
    let red = scene.add_material(og_render::Material {
        base_color: [0.8, 0.05, 0.05, 1.0],
        ..Default::default()
    });
    scene.add_instance(cloth, red, Mat4::IDENTITY);
    // From the side, 24 pixels a metre.
    scene.frame.camera = Camera {
        position: Vec3::new(7.0, 0.0, 4.0),
        target: Vec3::ZERO,
        projection: Projection::Orthographic { height: 8.0 },
        ..Default::default()
    };
    let desc = og_render::RenderDesc {
        width: SIZE as u32,
        height: SIZE as u32,
        antialias: og_render::Antialias::Off,
        ..Default::default()
    };
    let drawn = og_render::render_to_rgba(&desc, &scene).expect("renders");
    // What is behind the cloth is one grey.
    let behind = &drawn.pixels[..4];
    let mut covered = 0;
    for (k, pixel) in drawn.pixels.chunks(4).enumerate() {
        if pixel.iter().zip(behind).all(|(a, b)| a.abs_diff(*b) <= 24) {
            continue;
        }
        let from_middle = |k: usize| (k as f32 + 0.5 - SIZE as f32 / 2.0).abs() / 24.0;
        let (x, y) = (from_middle(k % SIZE), from_middle(k / SIZE));
        assert!(
            x < 0.6 && y < 0.6,
            "drawn {x} m across and {y} m up from its middle"
        );
        covered += 1;
    }
    assert!(
        covered > 200,
        "half a square metre covers 288 pixels, not {covered}"
    );
}
