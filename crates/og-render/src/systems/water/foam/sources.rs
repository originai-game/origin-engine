//! The foam field's sources' raster (`shaders/water_foam_sources.wgsl`):
//! once a frame that steps, the rivers' ribbons, the lakes' outlines and
//! the falls' impacts drawn from above into each level's window, one
//! square of an atlas a level (its texels the level's, not wrapped), for
//! the steps to read.

use super::block::{MAX_LEVELS, Placement, texel};
use super::{FoamImpact, FoamMesh};
use glam::{DVec2, Mat4};

pub(super) const SOURCES_WGSL: &str = wgsl_library!("water_white.wgsl", "water_foam_sources.wgsl");

/// `FoamSlot` in water_foam_sources.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SlotGpu {
    model: [[f32; 4]; 4],
    window: [f32; 4],
    flow: [f32; 4],
}

/// Bytes between two slots in the uniform buffer.
const STRIDE: u64 = 256;

/// A body's draws this frame: its bind group (its flow map), its mesh and
/// its first slot (one a level).
struct BodyDraw {
    group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    first_index: u32,
    count: u32,
    base_vertex: i32,
    slot: u32,
}

/// The frame's raster, planned.
struct Plan {
    levels: u32,
    size: u32,
    bodies: Vec<BodyDraw>,
    impacts: u32,
    /// The impacts' bind group and their first slot.
    impact_group: wgpu::BindGroup,
    contact_group: wgpu::BindGroup,
    impact_slot: u32,
}

struct Atlas {
    current: wgpu::TextureView,
    heights: wgpu::TextureView,
    contacts: wgpu::TextureView,
    levels: u32,
    size: u32,
}

pub(super) struct Sources {
    layout: wgpu::BindGroupLayout,
    body: super::Pipeline,
    impact: super::Pipeline,
    contact: super::Pipeline,
    body_bounds: super::Pipeline,
    impact_bounds: super::Pipeline,
    /// The flow map of a body without one.
    none: wgpu::TextureView,
    atlas: Option<Atlas>,
    uniform: Option<(wgpu::Buffer, usize)>,
    instances: Option<(wgpu::Buffer, usize)>,
    body_caches: Vec<crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, wgpu::TextureView)>>,
    impact_cache: crate::gpu::bind_cache::SingleBindCache<wgpu::Buffer>,
    contact_cache: crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, wgpu::TextureView)>,
    plan: Option<Plan>,
}

impl Sources {
    #[cfg(target_arch = "wasm32")]
    pub fn ahead(&self) -> bool {
        self.body.ahead()
            & self.impact.ahead()
            & self.contact.ahead()
            & self.body_bounds.ahead()
            & self.impact_bounds.ahead()
    }

    pub fn new(device: &wgpu::Device) -> Sources {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water foam sources"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<SlotGpu>() as u64
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("water foam sources"),
                source: wgpu::ShaderSource::Wgsl(SOURCES_WGSL.into()),
            },
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water foam sources"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let impact_layout = wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        };
        let maximum = wgpu::BlendComponent {
            operation: wgpu::BlendOperation::Max,
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
        };
        let pipeline = super::raster(device, &pl, &module);
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let bounds = Some(wgpu::BlendState {
            color: maximum,
            alpha: maximum,
        });
        let body_bounds = pipeline(
            "water foam body bounds",
            "vs_body",
            "fs_body_bounds",
            &[Some(crate::POSITION_NORMAL_UV_LAYOUT)],
            wgpu::TextureFormat::Rg16Float,
            bounds,
        );
        let impact_bounds = pipeline(
            "water foam impact bounds",
            "vs_impact",
            "fs_impact_bounds",
            &[Some(impact_layout.clone())],
            wgpu::TextureFormat::Rg16Float,
            bounds,
        );
        let body = pipeline(
            "water foam sources",
            "vs_body",
            "fs_body",
            &[Some(crate::POSITION_NORMAL_UV_LAYOUT)],
            super::FORMAT,
            None,
        );
        let impact = pipeline(
            "water foam impacts",
            "vs_impact",
            "fs_impact",
            &[Some(impact_layout)],
            super::FORMAT,
            Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
        );
        let contact = pipeline(
            "water foam contacts",
            "vs_contact",
            "fs_contact",
            &[Some(crate::visual_fluid::ENTRY_LAYOUT)],
            super::FORMAT,
            Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
        );
        let none = super::placeholder(device, wgpu::TextureViewDimension::D2);
        Sources {
            layout,
            body,
            impact,
            contact,
            body_bounds,
            impact_bounds,
            none,
            atlas: None,
            uniform: None,
            instances: None,
            body_caches: Vec::new(),
            impact_cache: crate::gpu::bind_cache::SingleBindCache::default(),
            contact_cache: crate::gpu::bind_cache::SingleBindCache::default(),
            plan: None,
        }
    }

    /// The atlas the steps read (`foam_sources`), made for the field's
    /// levels and texels.
    pub fn atlas(
        &mut self,
        device: &wgpu::Device,
        levels: u32,
        size: u32,
    ) -> (wgpu::TextureView, wgpu::TextureView, wgpu::TextureView) {
        if self
            .atlas
            .as_ref()
            .is_none_or(|a| (a.levels, a.size) != (levels, size))
        {
            let make = |format, rows| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("water foam sources"),
                        size: wgpu::Extent3d {
                            width: size,
                            height: size * rows,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2),
                    })
                    .create_view(&Default::default())
            };
            self.atlas = Some(Atlas {
                current: make(super::FORMAT, levels),
                heights: make(wgpu::TextureFormat::Rg16Float, levels),
                contacts: make(super::FORMAT, 1),
                levels,
                size,
            });
        }
        let a = self.atlas.as_ref().expect("made above");
        (a.current.clone(), a.heights.clone(), a.contacts.clone())
    }

    /// Plans the frame's raster of `meshes` and `impacts` into field `at`'s
    /// windows.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        at: &Placement,
        meshes: &[FoamMesh<'_>],
        impacts: &[FoamImpact],
    ) {
        let levels = at.levels as usize;
        let slots = (meshes.len() + 1) * levels;
        if self.uniform.as_ref().is_none_or(|(_, n)| *n < slots) {
            let n = slots.next_power_of_two();
            let buffer = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("water foam sources"),
                    size: STRIDE * n as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.uniform = Some((buffer, n));
        }
        let windows: [[f32; 4]; MAX_LEVELS] = std::array::from_fn(|l| {
            let ts = texel(at.levels, l);
            let snap = DVec2::new(f64::from(at.snaps[l][0]), f64::from(at.snaps[l][1]));
            let corner = (snap - DVec2::splat(f64::from(at.size / 2))) * ts - at.origin;
            [
                corner.x as f32,
                corner.y as f32,
                (ts * f64::from(at.size)) as f32,
                0.0,
            ]
        });
        let mut data = vec![0u8; STRIDE as usize * slots];
        let mut put = |slot: usize, model: Mat4, flow: [f32; 4], level: usize| {
            let g = SlotGpu {
                model: model.to_cols_array_2d(),
                window: windows[level],
                flow,
            };
            let o = slot * STRIDE as usize;
            data[o..o + std::mem::size_of::<SlotGpu>()].copy_from_slice(bytemuck::bytes_of(&g));
        };
        for (i, m) in meshes.iter().enumerate() {
            let flow = [
                m.top_speed,
                m.deepest,
                f32::from(u8::from(m.flow.is_some())),
                0.0,
            ];
            for l in 0..levels {
                put(i * levels + l, m.model, flow, l);
            }
        }
        let impact_slot = meshes.len() * levels;
        for l in 0..levels {
            let cell = texel(at.levels, l) as f32;
            put(impact_slot + l, Mat4::IDENTITY, [cell, 0.0, 0.0, 0.0], l);
        }
        let (buffer, _) = self.uniform.as_ref().expect("made above");
        crate::traffic::write_buffer(queue, buffer, 0, &data);
        if !impacts.is_empty() {
            if self
                .instances
                .as_ref()
                .is_none_or(|(_, n)| *n < impacts.len())
            {
                let n = impacts.len().next_power_of_two();
                let buffer = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("water foam impacts"),
                        size: 32 * n as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                );
                self.instances = Some((buffer, n));
            }
            let rows: Vec<[f32; 8]> = impacts
                .iter()
                .map(|i| {
                    [
                        i.centre.x,
                        i.centre.z,
                        i.radius.max(0.05),
                        i.strength,
                        i.outflow,
                        i.centre.y,
                        0.0,
                        0.0,
                    ]
                })
                .collect();
            let (instances, _) = self.instances.as_ref().expect("made above");
            crate::traffic::write_buffer(queue, instances, 0, bytemuck::cast_slice(&rows));
        }
        let layout = &self.layout;
        let none = &self.none;
        let make_group = |flow: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water foam sources"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<SlotGpu>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(flow),
                    },
                ],
            })
        };
        if self.body_caches.len() < meshes.len() {
            self.body_caches.resize_with(meshes.len(), Default::default);
        }
        let bodies = meshes
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let flow = m.flow.unwrap_or(none);
                let group = self.body_caches[i]
                    .get_or_insert_with((buffer.clone(), flow.clone()), || make_group(flow))
                    .clone();
                BodyDraw {
                    group,
                    vertices: m.vertices.clone(),
                    indices: m.indices.clone(),
                    first_index: m.first_index,
                    count: m.count,
                    base_vertex: m.base_vertex,
                    slot: (i * levels) as u32,
                }
            })
            .collect();
        let impact_group = self
            .impact_cache
            .get_or_insert_with(buffer.clone(), || make_group(none))
            .clone();
        let heights = &self.atlas.as_ref().expect("atlas allocated").heights;
        let contact_group = self
            .contact_cache
            .get_or_insert_with((buffer.clone(), heights.clone()), || make_group(heights))
            .clone();
        self.plan = Some(Plan {
            levels: at.levels,
            size: at.size,
            bodies,
            impacts: impacts.len() as u32,
            impact_group,
            contact_group,
            impact_slot: impact_slot as u32,
        });
    }

    /// Records the planned raster (the atlas cleared, then each level's
    /// bodies and impacts in its square).
    pub fn encode(
        &mut self,
        encoder: &mut crate::Encoder,
        fluids: Option<&crate::visual_fluid::VisualFluids>,
    ) {
        let Some(plan) = self.plan.take() else {
            return;
        };
        let Some(atlas) = &self.atlas else {
            return;
        };
        // Compute does not imply independent blend on multiple render targets.
        let empty = wgpu::Color {
            r: -65504.0,
            g: -65504.0,
            ..wgpu::Color::TRANSPARENT
        };
        for (view, clear, pipelines) in [
            (
                &atlas.current,
                wgpu::Color::TRANSPARENT,
                Some((&self.body, &self.impact)),
            ),
            (
                &atlas.heights,
                empty,
                Some((&self.body_bounds, &self.impact_bounds)),
            ),
            (&atlas.contacts, wgpu::Color::TRANSPARENT, None),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("water foam sources"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // Contacts read the completed height bounds, finest level only.
            let Some((body, impact)) = pipelines else {
                if let Some(fluids) = fluids {
                    for (buffer, capacity) in fluids.water_entries() {
                        pass.set_pipeline(self.contact.wait());
                        let offset = (u64::from(plan.impact_slot) * STRIDE) as u32;
                        pass.set_bind_group(0, &plan.contact_group, &[offset]);
                        pass.set_vertex_buffer(
                            0,
                            buffer.slice(crate::visual_fluid::ENTRY_OFFSET..),
                        );
                        pass.draw(0..6, 0..capacity);
                    }
                    // Acknowledge only the encoded raster, in GPU order. A
                    // queue write here would erase this frame's inputs too.
                    drop(pass);
                    for (buffer, _) in fluids.water_entries() {
                        encoder.clear_buffer(buffer, 0, None);
                    }
                }
                continue;
            };
            let size = plan.size as f32;
            for l in 0..plan.levels {
                pass.set_viewport(0.0, l as f32 * size, size, size, 0.0, 1.0);
                if !plan.bodies.is_empty() {
                    pass.set_pipeline(body.wait());
                    for b in &plan.bodies {
                        let offset = (u64::from(b.slot + l) * STRIDE) as u32;
                        pass.set_bind_group(0, &b.group, &[offset]);
                        pass.set_vertex_buffer(0, b.vertices.slice(..));
                        pass.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(
                            b.first_index..b.first_index + b.count,
                            b.base_vertex,
                            0..1,
                        );
                    }
                }
                if plan.impacts > 0
                    && let Some((instances, _)) = &self.instances
                {
                    pass.set_pipeline(impact.wait());
                    let offset = (u64::from(plan.impact_slot + l) * STRIDE) as u32;
                    pass.set_bind_group(0, &plan.impact_group, &[offset]);
                    pass.set_vertex_buffer(0, instances.slice(..));
                    pass.draw(0..6, 0..plan.impacts);
                }
            }
        }
    }
}
