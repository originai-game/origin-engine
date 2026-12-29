//! The shaders and the CPU skin a vertex by one rule, bad data included.
use glam::{Mat4, Vec3};
use og_render::wgpu::{self, util::DeviceExt};

#[test]
#[ignore = "requires GPU"]
fn the_shader_and_the_cpu_put_a_skinned_vertex_in_one_place() {
    let renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 16,
        height: 16,
        ..Default::default()
    })
    .unwrap();
    let device = renderer.device();
    let source = og_render::shader_sources()
        .into_iter()
        .find(|s| s.label == "pre-skin")
        .unwrap();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(&source.label),
        source: wgpu::ShaderSource::Wgsl(source.wgsl.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("cs_pre_skin"),
        compilation_options: Default::default(),
        cache: None,
    });
    let palette = [
        Mat4::from_translation(Vec3::new(3.0, 0.0, 0.0)),
        Mat4::from_rotation_z(0.7) * Mat4::from_scale(Vec3::new(1.0, 2.0, 0.5)),
        Mat4::from_translation(Vec3::new(0.0, -5.0, 1.0)) * Mat4::from_rotation_x(-1.1),
    ];
    let p = Vec3::new(0.3, -1.2, 2.5);
    let last = palette[2].transform_point3(p);
    // Joints, weights, and where the vertex goes if that is plain.
    let cases: [([u16; 4], [f32; 4], Option<Vec3>); 8] = [
        ([1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0], None),
        ([0, 1, 2, 1], [0.4, 0.3, 0.2, 0.1], None),
        // Weights that do not sum to one.
        ([0, 2, 0, 0], [3.0, 1.0, 0.0, 0.0], None),
        // The first joint without weight.
        ([0, 2, 0, 0], [0.0, 1.0, 0.0, 0.0], Some(last)),
        // Joints past the last.
        ([3, 0, 0, 0], [1.0, 0.0, 0.0, 0.0], Some(last)),
        ([0, 900, 1, u16::MAX], [0.25, 0.25, 0.25, 0.25], None),
        // No weights, or none to speak of.
        ([1, 2, 0, 0], [0.0; 4], Some(p)),
        ([1, 0, 0, 0], [1e-7, 0.0, 0.0, 0.0], Some(p)),
    ];
    let buffer = |contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    let mut vertices = Vec::new();
    let mut skin = Vec::new();
    for (j, w, _) in cases {
        let mut vertex = [0f32; 16];
        vertex[..3].copy_from_slice(&p.to_array());
        vertex[4] = 1.0;
        vertices.extend(vertex);
        skin.extend([0, 2].map(|k| u32::from(j[k]) | u32::from(j[k + 1]) << 16));
        skin.extend(w.map(f32::to_bits));
    }
    // The palette starts at slot 1, after one that no vertex may read.
    let mut joints = vec![Mat4::from_scale(Vec3::splat(1e3))];
    joints.extend(palette);
    let storage = wgpu::BufferUsages::STORAGE;
    let joints = buffer(bytemuck::cast_slice(&joints), storage);
    let vertices = buffer(bytemuck::cast_slice(&vertices), storage);
    let skin = buffer(bytemuck::cast_slice(&skin), storage);
    let texture = |usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 1024,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let morphs = texture(wgpu::TextureUsages::TEXTURE_BINDING);
    for palette in [&palette[..], &[]] {
        let mut params = [0u32; 28];
        params[..4].copy_from_slice(&[cases.len() as u32, 1, palette.len() as u32, 0]);
        let params = buffer(bytemuck::cast_slice(&params), wgpu::BufferUsages::UNIFORM);
        let out = texture(wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC);
        let views = [&morphs, &out].map(|t| t.create_view(&Default::default()));
        let resources = [
            joints.as_entire_binding(),
            vertices.as_entire_binding(),
            skin.as_entire_binding(),
            params.as_entire_binding(),
            wgpu::BindingResource::TextureView(&views[0]),
            wgpu::BindingResource::TextureView(&views[1]),
        ];
        let entries: Vec<_> = (0..).zip(resources).collect();
        let entries: Vec<_> = entries
            .into_iter()
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let result = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 1024 * 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        encoder.copy_texture_to_buffer(
            out.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &result,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(1024 * 16),
                    rows_per_image: None,
                },
            },
            out.size(),
        );
        renderer.queue().submit([encoder.finish()]);
        result.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = result.slice(..).get_mapped_range().unwrap();
        // A vertex takes two texels: its position, then its normal.
        let drawn = bytemuck::cast_slice::<_, [f32; 4]>(&data).iter().step_by(2);
        for (drawn, (j, w, plain)) in drawn.zip(cases) {
            let drawn = Vec3::from_slice(drawn);
            let cpu = og_render::posed_position(p, 0, &[], &[], palette, Some((&j, &w)));
            assert!(
                drawn.abs_diff_eq(cpu, 1e-5),
                "joints {j:?}, weights {w:?} of {}: drawn at {drawn}, {cpu} on the CPU",
                palette.len()
            );
            let plain = if palette.is_empty() { Some(p) } else { plain };
            if let Some(plain) = plain {
                assert!(
                    cpu.abs_diff_eq(plain, 1e-5),
                    "{j:?} {w:?}: {cpu}, not {plain}"
                );
            }
        }
    }
}

/// People near by whose vertices are skinned ahead take what the palette has
/// left; the crowd behind them needs its own of it, and so does everyone
/// whose slots are counted after theirs.
#[test]
#[ignore = "requires GPU"]
fn detailed_people_leave_room_for_the_crowd_behind_them() {
    use og_render::*;
    let mut scene = RenderScene::new();
    let material = scene.add_material(Material::default());
    let mut man = shapes::cuboid(Vec3::new(0.6, 2.0, 0.6));
    let one = man.vertices[0];
    man.vertices.resize(4096, one);
    let skin = SkinData {
        joints: vec![[0; 4]; man.vertices.len()],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; man.vertices.len()],
    };
    let other = man.clone();
    let man = scene.add_skinned_mesh(man, skin.clone());
    // (Drawn after `man`: batches go by mesh.)
    let other = scene.add_skinned_mesh(other, skin);
    // Two of a palette's slots for each of a man's vertex pairs: more men
    // than it holds.
    for i in 0..300u32 {
        let at = Mat4::from_translation(Vec3::new(i as f32 - 150.0, 0.0, -20.0));
        let palette = JointPalette { matrices: vec![at] };
        scene.objects.joint_palettes.push(palette.clone());
        scene.objects.previous_joint_palettes.push(palette);
        scene
            .objects
            .skinned_instances
            .push(SkinnedInstance::new(man, material, at, i));
    }
    scene.objects.baked_clips.push(BakedClip {
        joints: 1,
        frames: [Mat4::IDENTITY; 2].into(),
        ..Default::default()
    });
    // Each keeps one slot for its transform of the frame before.
    for i in 0..2000u32 {
        let at = Mat4::from_translation(Vec3::new((i % 100) as f32, 0.0, -80.0));
        let mut one = SkinnedInstance::new(other, material, at, 1000 + i);
        one.baked = Some(BakedPose {
            clip: 0,
            frame: 0.0,
            previous_clip: 0,
            previous_frame: 0.0,
            previous_transform: at,
        });
        scene.objects.skinned_instances.push(one);
    }
    scene.objects.crowds.push(Crowd {
        parts: vec![CrowdPart {
            levels: vec![man],
            material,
            level_materials: Vec::new(),
        }],
        radius: 1.1,
        members: (0..4000)
            .map(|i| Vec3::new((i % 100) as f32, 0.0, -30.0 - (i / 100) as f32))
            .map(|at| CrowdMember::new(Mat4::from_translation(at), 0, 0.0))
            .collect(),
        ..Default::default()
    });
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .unwrap();
    for _ in 0..3 {
        scene.frame.tick += 1;
        renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
    }
}
