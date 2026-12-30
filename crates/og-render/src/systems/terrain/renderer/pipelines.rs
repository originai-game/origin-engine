//! The terrain renderer's layouts and pipelines.

use super::*;

pub(super) fn heights_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 2,
        visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl TerrainRenderer {
    // Made in the 3D world's engine module through its OnDemand closure
    // (renderer/resources.rs), never inlined into it.
    #[inline(never)]
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: TerrainPipelines,
    ) -> TerrainRenderer {
        // Compute too: grass generation reads the terrain (blades.rs).
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE;
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vf,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let uniform = |binding, dynamic| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vf,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        // The vertex stage too: the displacement reads the layers' maps.
        let sampler = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vf,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        // The normals, the control map and the two packed layer arrays;
        // then the far albedo (`far.rs`), which its bake writes, and the
        // rock's detail, too fine for it: it binds the rest without them.
        let ground = [
            uniform(0, false),
            uniform(1, true),
            heights_entry(),
            tex(3),
            tex(4),
            tex(5),
            tex(6),
            sampler(7),
            sampler(8),
            uniform(9, false),
        ];
        let mut entries = ground.to_vec();
        entries.push(tex(10));
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 11,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain"),
            entries: &entries,
        });
        let far = FarBaker::new(device, &ground);
        let stamp_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain stamps"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let corners = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("terrain corners"),
                entries,
            })
        };
        // Linear storage buffer on Tier::Full (`Caps::VERTEX_STORAGE`), or a
        // data texture on Compat: read at binding 1 (the stamps' passes have
        // their uniform at 0 of group 2), written at 0 of the writer's group 0.
        let corners_layout = corners(&[if p.vertex_storage {
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }
        } else {
            crate::gpu::data_texture::data_entry(1, wgpu::ShaderStages::VERTEX, true)
        }]);
        let corners_out = if p.vertex_storage {
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }
        } else {
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: CORNERS_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            }
        };
        // The marks in the ground (`marks.rs`) beside it.
        let marks_entry = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::COMPUTE,
            ..heights_entry()
        };
        let corners_write_layout = corners(&[corners_out, marks_entry]);
        let seam = seam::SeamGround::new(device, &layout, p.vertex_storage);
        let lit_sources = [
            terrain_lit_source(p.vertex_storage),
            terrain_aged_source(p.vertex_storage),
        ]
        .map(|source| p.off.compose_lit(source, p.pcss));
        let passes = terrain_passes(
            device,
            TerrainPassLayouts {
                frame: p.frame_layout,
                shadow: p.shadow_layout,
                terrain: &layout,
                stamp: &stamp_layout,
                seam: &seam.layout,
                fx: p.fx_layout,
                corners: &corners_layout,
                corners_write: &corners_write_layout,
            },
            p.samples,
            p.mrt,
            lit_sources,
            terrain_shadow_source(p.vertex_storage),
            terrain_corners_source(p.vertex_storage),
        );
        let layer_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain layers"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let map_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain maps"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // One white layer, viewed as a 2D array.
        let white_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain no control"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            // Bound as a 1-layer array (WebGPU compatibility mode infers `2d`).
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        crate::traffic::write_texture(
            queue,
            white_tex.as_image_copy(),
            &[255; 4],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let white_array = white_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        TerrainRenderer {
            layout,
            far,
            passes,
            depth_targets: Default::default(),
            settled: false,
            features: crate::pipeline_features::Features::ALL,
            off: p.off,
            packer: LayerPacker::new(device, queue),
            vertex_storage: p.vertex_storage,
            layer_sampler,
            map_sampler,
            rock_detail: super::rock_detail::rock_detail(device, queue),
            white_array,
            indices: None,
            scene: 0,
            datas: Vec::new(),
            table_scratch: Vec::new(),
            level_scratch: Vec::new(),
            stamp_scratch: Vec::new(),
            stamp_hash: None,
            fade_tick: None,
            restored: None,
            slots: Vec::new(),
            unwritten: false,
            generations: 0,
            max_layers: device.limits().max_texture_array_layers,
            uploads: 0,
            resident: 0,
            corners_layout,
            corners_write_layout,
            stamp_layout,
            stamp_slots: None,
            stamp_meshes: Default::default(),
            seam,
            seams: false,
            marks: marks::MarksBuffer::new(device),
        }
    }
}
