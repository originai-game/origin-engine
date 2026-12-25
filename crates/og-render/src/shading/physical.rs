//! The physical material lobes (three.js `MeshPhysicalMaterial`, glTF
//! `KHR_materials_clearcoat`, `_sheen`, `_transmission`, `_volume`, `_ior`,
//! `_iridescence`, `_anisotropy`): the pipelines a
//! [`StandardMaterial::is_physical`] material draws its lit pass with, and
//! the packing of its maps.
//!
//! A physical material has fourteen maps beyond the base colour, normal,
//! emissive and toon ramp, and a lit pipeline has sixteen texture slots
//! per stage (the downlevel limits the device is asked for). So its scalar
//! maps are packed, once per set of maps, into the layers of
//! one RGBA16F array texture by a render pass per layer and mip level
//! (`shaders/pack.wgsl`; the implicit derivatives pick each source's mip):
//!
//! | layer | r | g | b | a |
//! |---|---|---|---|---|
//! | standard | metalness (`metalnessMap` b) | roughness (`roughnessMap` g) | `aoMap` r | `dissolveMap` r |
//! | coat | `clearcoatMap` r | `clearcoatRoughnessMap` g | `transmissionMap` r | `thicknessMap` g |
//! | sheen | `sheenColorMap` rgb (linear) | | | `sheenRoughnessMap` a |
//! | film | `clearcoatNormalMap` xyz (z rebuilt for two channels) | | | `iridescenceMap` r |
//! | anisotropy | `anisotropyMap` rgb | | | `iridescenceThicknessMap` g |
//! | leaf optical depth (opt-in) | `roughnessMap` r | | | |
//!
//! Only the layers a material has maps for are made (the uniform names each
//! group's layer, -1 for none), and materials with the same maps share one
//! pack; one texture that is all of them is bound as the pack itself
//! ([`Plan::direct`]). The physical material group is then the uniform, the base colour,
//! normal, emissive and gradient textures, the pack and the physical
//! uniform: five textures. The physical effect group adds the copy of the
//! opaque scene that transmission refracts: frame 5, material 5, effects 3
//! and skin 1 make fourteen, within the sixteen.
//! The shadow, prepass, reflection and scatter passes draw a physical
//! material through its standard group like any other.

use std::collections::HashMap;

use crate::material::StandardMaterial;
use crate::scene::TextureHandle;
use crate::{Coat, PbrKey, sampler_entry, tex2d, texture_entry, uniform_entry};

pub(crate) mod volume;

/// The pack's format: linear 16-bit float so linear sheen colour and scalar
/// maps filter and blend linearly without 8-bit sRGB re-encoding.
pub(crate) const PACK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// `struct PhysicalFactors` in material_physical.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PhysicalUniform {
    /// xy: clearcoat normal scale, z: 1 with a clearcoat normal map, w: 1
    /// with an anisotropy map.
    pub coat: [f32; 4],
    /// rgb: sheen colour times sheen, w: sheen roughness.
    pub sheen: [f32; 4],
    /// x: transmission, y: thickness, z: ior, w: attenuation distance (0: none).
    pub transmission: [f32; 4],
    /// rgb: attenuation colour, w: chromatic dispersion (0: none).
    pub attenuation: [f32; 4],
    /// x: iridescence, y: the film's ior, zw: its thickness range (nm).
    pub iridescence: [f32; 4],
    /// x: anisotropy, yz: cos and sin of its rotation, w: how much of the
    /// surface is hair.
    pub anisotropy: [f32; 4],
    /// The pack layer of the standard, coat, sheen and film groups (-1: none).
    pub layers: [f32; 4],
    /// x: the pack layer of the anisotropy group, y: the iris's radius in
    /// uv (0: no eye), z: its depth under the cornea in radii, w: leaf depth layer.
    pub layers2: [f32; 4],
    /// rgb: the scatter distance per channel (m), w: how much of the
    /// diffuse light scatters under the surface.
    pub subsurface: [f32; 4],
    /// rgb: dielectric specular colour, w: dielectric specular intensity.
    pub specular: [f32; 4],
    /// [`Plan::direct`]'s channels, w: 1 with one.
    pub direct: [u32; 4],
}

/// `struct Pack` in pack.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PackUniform {
    /// Per output channel: source * 4 + channel, or [`DEFAULT`].
    pub pick: [u32; 4],
    pub fallback: [f32; 4],
    /// x: unused, y: 1 to rebuild b as a two-channel normal's z.
    pub flags: [u32; 4],
}

/// "Take the fallback" in [`PackUniform::pick`].
const DEFAULT: u32 = 255;

/// One layer of a pack: up to four source textures and its uniform.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PackLayer {
    pub sources: Vec<TextureHandle>,
    pub uniform: PackUniform,
}

/// One map group (a pack layer): each output channel as (slot, source
/// channel), the fallbacks, and whether it is a normal map (its z is
/// rebuilt when the source has two channels).
struct Group {
    channels: [(u32, u32); 4],
    fallback: [f32; 4],
    normal: bool,
}

/// The map groups in layer order.
fn groups(m: &StandardMaterial) -> [Group; 6] {
    let group = |channels, fallback, normal| Group {
        channels,
        fallback,
        normal,
    };
    [
        group(
            [
                (m.metalnessMap, 2),
                (m.roughnessMap, 1),
                (m.aoMap, 0),
                (m.dissolveMap, 0),
            ],
            [1.0; 4],
            false,
        ),
        group(
            [
                (m.clearcoatMap, 0),
                (m.clearcoatRoughnessMap, 1),
                (m.transmissionMap, 0),
                (m.thicknessMap, 1),
            ],
            [1.0; 4],
            false,
        ),
        group(
            [
                (m.sheenColorMap, 0),
                (m.sheenColorMap, 1),
                (m.sheenColorMap, 2),
                (m.sheenRoughnessMap, 3),
            ],
            [1.0; 4],
            false,
        ),
        group(
            [
                (m.clearcoatNormalMap, 0),
                (m.clearcoatNormalMap, 1),
                (m.clearcoatNormalMap, 2),
                (m.iridescenceMap, 0),
            ],
            [0.5, 0.5, 1.0, 1.0],
            true,
        ),
        group(
            [
                (m.anisotropyMap, 0),
                (m.anisotropyMap, 1),
                (m.anisotropyMap, 2),
                (m.iridescenceThicknessMap, 1),
            ],
            [1.0, 0.5, 1.0, 1.0],
            false,
        ),
        group(
            [
                (
                    if m.thicknessFromRoughness != 0 {
                        m.roughnessMap
                    } else {
                        0
                    },
                    0,
                ),
                (0, 0),
                (0, 0),
                (0, 0),
            ],
            [0.0; 4],
            false,
        ),
    ]
}

/// The slots of every map a pack holds, in [`groups`] order: what makes two
/// materials' packs the same.
pub(crate) type PackKey = [u32; 24];

/// The pack of a standard or physical material's near detail
/// (material_relief.wgsl), bound in the dissolve map's place: r the
/// `dissolveMap`'s r, g the `heightMap`'s r, ba the `detailNormalMap`'s x
/// and y.
pub(crate) fn relief_plan(
    m: &StandardMaterial,
    normal_encoding: impl Fn(TextureHandle) -> crate::material::NormalEncoding,
) -> (PackKey, PackLayer) {
    let y = match TextureHandle::from_slot(m.detailNormalMap).map(normal_encoding) {
        Some(crate::material::NormalEncoding::Ra) => 3,
        _ => 1,
    };
    let group = Group {
        channels: [
            (m.dissolveMap, 0),
            (m.heightMap, 0),
            (m.detailNormalMap, 0),
            (m.detailNormalMap, y),
        ],
        fallback: [1.0, 1.0, 0.5, 0.5],
        normal: false,
    };
    // Slots a physical pack never holds together: its last group has one map.
    let mut key = [0; 24];
    for (c, (slot, _)) in group.channels.iter().enumerate() {
        key[20 + c] = *slot;
    }
    key[23] = u32::MAX;
    (
        key,
        pack_layer(&group, crate::material::NormalEncoding::Xyz),
    )
}

/// The layer that packs `group`, whose maps store their normals as `enc`.
fn pack_layer(group: &Group, enc: crate::material::NormalEncoding) -> PackLayer {
    let mut sources: Vec<TextureHandle> = Vec::new();
    let mut pick = [DEFAULT; 4];
    for (c, &(slot, channel)) in group.channels.iter().enumerate() {
        let Some(h) = TextureHandle::from_slot(slot) else {
            continue;
        };
        let at = sources.iter().position(|&s| s == h).unwrap_or_else(|| {
            sources.push(h);
            sources.len() - 1
        });
        // Dual-plane RRRG normal maps store Y in alpha (channel 3).
        let src_channel = if group.normal && c == 1 && enc == crate::material::NormalEncoding::Ra {
            3
        } else {
            channel
        };
        pick[c] = at as u32 * 4 + src_channel;
    }
    let rebuild = group.normal && enc != crate::material::NormalEncoding::Xyz;
    PackLayer {
        sources,
        uniform: PackUniform {
            pick,
            fallback: group.fallback,
            flags: [0, rebuild as u32, 0, 0],
        },
    }
}

/// A material's pack ([`pack_plan`]).
pub(crate) struct Plan {
    pub key: PackKey,
    /// The layer of each group (-1: none).
    pub indices: [f32; 6],
    /// The layers to make.
    pub layers: Vec<PackLayer>,
    /// The one texture that is every map, as glTF's occlusion, roughness and
    /// metalness are: it can be bound as the pack, whose layer it is, with
    /// the channel each of metalness, roughness and ao is in it (4: no map).
    /// A pack of it would hold the same texels again, at eight bytes each.
    pub direct: Option<(TextureHandle, [u32; 3])>,
}

impl Plan {
    /// The plan with its source bound as the pack: every layer is the first.
    pub fn bound_directly(mut self) -> Plan {
        self.indices = self.indices.map(|i| i.min(0.0));
        self.layers.clear();
        self
    }
}

/// The material's pack. `normal_encoding` tells how a normal texture stores
/// its tangent-space channels (`Xyz`, `Rg`, or dual-plane `Ra`).
pub(crate) fn pack_plan(
    m: &StandardMaterial,
    normal_encoding: impl Fn(TextureHandle) -> crate::material::NormalEncoding,
) -> Plan {
    let mut key = [0; 24];
    let mut indices = [-1.0; 6];
    let mut layers = Vec::new();
    for (g, group) in groups(m).into_iter().enumerate() {
        for (c, (slot, _)) in group.channels.iter().enumerate() {
            key[g * 4 + c] = *slot;
        }
        if group.channels.iter().all(|(slot, _)| *slot == 0) {
            continue;
        }
        let enc = if group.normal {
            TextureHandle::from_slot(group.channels[0].0)
                .map(&normal_encoding)
                .unwrap_or(crate::material::NormalEncoding::Xyz)
        } else {
            crate::material::NormalEncoding::Xyz
        };
        indices[g] = layers.len() as f32;
        layers.push(pack_layer(&group, enc));
    }
    // The groups read as the source has them: the leaf depth is its red, and
    // the uniform names the standard group's channels.
    let direct = match &layers[..] {
        [first, rest @ ..]
            if indices[1..5].iter().all(|&i| i < 0.0)
                && m.dissolveMap == 0
                && first.sources.len() == 1
                && rest.iter().all(|l| l.sources == first.sources) =>
        {
            let channel = |slot: u32, channel: u32| if slot == 0 { 4 } else { channel };
            let channels = [
                channel(m.metalnessMap, 2),
                channel(m.roughnessMap, 1),
                channel(m.aoMap, 0),
            ];
            Some((first.sources[0], channels))
        }
        _ => None,
    };
    Plan {
        key,
        indices,
        layers,
        direct,
    }
}

/// The material's physical uniform, with its groups' pack layers and, where
/// the pack is a source itself, the standard group's channels in it.
pub(crate) fn uniform(
    m: &StandardMaterial,
    layers: [f32; 6],
    direct: Option<[u32; 3]>,
) -> PhysicalUniform {
    let sheen = m.sheenColor.max(glam::Vec3::ZERO) * m.sheen.clamp(0.0, 1.0);
    let range = m.iridescenceThicknessRange.max(glam::Vec2::ZERO);
    PhysicalUniform {
        coat: [
            m.clearcoatNormalScale.x,
            m.clearcoatNormalScale.y,
            (m.clearcoatNormalMap != 0) as u32 as f32,
            (m.anisotropyMap != 0) as u32 as f32,
        ],
        sheen: [sheen.x, sheen.y, sheen.z, m.sheenRoughness.clamp(0.0, 1.0)],
        transmission: [
            m.transmission.clamp(0.0, 1.0),
            m.thickness.max(0.0),
            m.ior.clamp(1.0, 2.333),
            m.attenuationDistance.max(0.0),
        ],
        attenuation: [
            m.attenuationColor.x,
            m.attenuationColor.y,
            m.attenuationColor.z,
            m.dispersion.clamp(0.0, 10.0),
        ],
        iridescence: [
            m.iridescence.clamp(0.0, 1.0),
            m.iridescenceIOR.clamp(1.0, 2.333),
            range.x,
            range.y,
        ],
        anisotropy: [
            m.anisotropy.clamp(0.0, 1.0),
            m.anisotropyRotation.cos(),
            m.anisotropyRotation.sin(),
            m.hair.clamp(0.0, 1.0),
        ],
        layers: [layers[0], layers[1], layers[2], layers[3]],
        layers2: [
            layers[4],
            m.irisRadius.max(0.0),
            m.irisDepth.max(0.0),
            layers[5],
        ],
        subsurface: {
            let r = m.subsurfaceRadius.max(glam::Vec3::ZERO);
            [r.x, r.y, r.z, m.subsurface.clamp(0.0, 1.0)]
        },
        specular: [
            m.specularColor.x.max(0.0),
            m.specularColor.y.max(0.0),
            m.specularColor.z.max(0.0),
            m.specularIntensity.clamp(0.0, 1.0),
        ],
        direct: direct.map_or([0; 4], |[x, y, z]| [x, y, z, 1]),
    }
}

/// The physical lit pipelines' layouts, shader and pipelines, and the pack
/// pass. Made when a scene first draws a physical material.
pub(crate) struct PhysicalPipelines {
    /// Group 1: the material (see the module docs).
    pub material_layout: wgpu::BindGroupLayout,
    /// Group 2: the effects plus the scene copy transmission reads.
    pub fx_layout: wgpu::BindGroupLayout,
    /// Static and skinned.
    pub layouts: (wgpu::PipelineLayout, wgpu::PipelineLayout),
    /// The physical shader with the built-in hooks.
    pub module: wgpu::ShaderModule,
    /// The optional features the module's source declares.
    pub declared: crate::pipeline_features::Features,
    /// By key, coat and whether the light is spread over the screen
    /// (diffusion.rs).
    pub pipelines: HashMap<
        (PbrKey, Coat, bool),
        crate::pipeline_features::Variants<crate::deferred::Deferred<wgpu::RenderPipeline>>,
    >,
    /// A pack for a material without packed maps (one layer).
    pub empty_pack: wgpu::TextureView,
    /// No captured exit (also bound while the real exit buffer is written).
    pub empty_exits: wgpu::TextureView,
    /// The effect groups made (`Renderer::bind_frame`: the frame's and the
    /// backfaces'), each by what it binds: made again only when one of its
    /// views or its buffer is, so the frame's draws stay the same
    /// (gpu/bundle.rs).
    pub fx_groups: std::sync::Mutex<Vec<(PhysicalFxKey, wgpu::BindGroup)>>,
}

/// What a physical effect group binds besides its fixed sampler: the AO,
/// decal atlas, scene copy and exit views, the effects buffer, and the
/// decal buffers' generation.
pub(crate) type PhysicalFxKey = ([wgpu::TextureView; 4], wgpu::Buffer, u32);

impl PhysicalPipelines {
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        palette_layout: &wgpu::BindGroupLayout,
        source: String,
    ) -> PhysicalPipelines {
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("physical material"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                tex2d(1),
                tex2d(2),
                tex2d(3),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
                tex2d(5),
                texture_entry(6, true, wgpu::TextureViewDimension::D2Array),
                uniform_entry(7, wgpu::ShaderStages::FRAGMENT),
                uniform_entry(8, wgpu::ShaderStages::FRAGMENT),
                tex2d(9),
            ],
        });
        let decals = crate::decals::decal_layout_entries();
        let fx_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("physical fx"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                texture_entry(1, true, wgpu::TextureViewDimension::D2Array),
                tex2d(2),
                sampler_entry(3, wgpu::SamplerBindingType::Filtering),
                tex2d(4),
                decals[0],
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let layout = |label, groups: &[&wgpu::BindGroupLayout]| {
            let groups: Vec<_> = groups.iter().map(|l| Some(*l)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let layouts = (
            layout("physical", &[frame_layout, &material_layout, &fx_layout]),
            layout(
                "physical skinned",
                &[frame_layout, &material_layout, &fx_layout, palette_layout],
            ),
        );
        let declared = crate::pipeline_features::Features::declared(&source);
        let module = crate::shader(device, "physical", source);
        let empty_pack = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("empty pack"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: PACK_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                // Bound as the material pack's array.
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
            })
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
        let empty_exits = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("no transmission exit"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: volume::FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        PhysicalPipelines {
            material_layout,
            fx_layout,
            layouts,
            module,
            declared,
            pipelines: HashMap::new(),
            empty_pack,
            empty_exits,
            fx_groups: Default::default(),
        }
    }
}

/// The pass that packs maps into the channels of one texture
/// (`shaders/pack.wgsl`). Made when a scene first draws a material that
/// needs it.
pub(crate) struct Packer {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl Packer {
    pub fn new(device: &wgpu::Device) -> Packer {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pack"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex2d(1),
                tex2d(2),
                tex2d(3),
                tex2d(4),
                sampler_entry(5, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pack"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = crate::shader(device, "pack", PACK_WGSL.to_string());
        let pipeline = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("pack"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: PACK_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        Packer { layout, pipeline }
    }

    /// Records the passes that pack `layers` (each with its sources' views,
    /// four, the unused ones a placeholder) into a new texture of
    /// `size` with a full mip chain; returns its view as `dimension` (an
    /// array, or the one layer).
    #[allow(clippy::too_many_arguments)]
    pub fn pack(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        layers: &[(PackUniform, [wgpu::TextureView; 4])],
        (width, height): (u32, u32),
        sampler: &wgpu::Sampler,
        dimension: wgpu::TextureViewDimension,
    ) -> wgpu::TextureView {
        let levels = crate::mips::mip_count(width, height);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("material pack"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers.len() as u32,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PACK_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            // (WebGPU compatibility mode infers `2d` for an array of one.)
            texture_binding_view_dimension: Some(dimension),
        });
        for (layer, (uniform, views)) in layers.iter().enumerate() {
            let buffer = crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("pack"),
                    contents: bytemuck::bytes_of(uniform),
                    usage: wgpu::BufferUsages::UNIFORM,
                },
            );
            let group = crate::bind_group(
                device,
                "pack",
                &self.layout,
                &[
                    buffer.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&views[0]),
                    wgpu::BindingResource::TextureView(&views[1]),
                    wgpu::BindingResource::TextureView(&views[2]),
                    wgpu::BindingResource::TextureView(&views[3]),
                    wgpu::BindingResource::Sampler(sampler),
                ],
            );
            for level in 0..levels {
                let target = texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("pack level"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("pack"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("material pack"),
            dimension: Some(dimension),
            ..Default::default()
        })
    }
}

/// The texture pack pass's module (`crate::shaders` validates it).
pub(crate) const PACK_WGSL: &str = wgsl_library!("fullscreen.wgsl", "pack.wgsl");

#[test]
fn leaf_depth_needs_both_the_texture_and_the_opt_in() {
    use crate::pipeline_features::Features;
    let depth = Features::declared(wgsl!("physical.wgsl"));
    assert_ne!(depth, Features::NONE);
    for (enabled, map, expected) in [(0, 0, -1.), (0, 1, -1.), (1, 0, -1.), (1, 1, 1.)] {
        let m = StandardMaterial {
            thicknessFromRoughness: enabled,
            roughnessMap: map,
            sheen: 0.4,
            ..Default::default()
        };
        let plan = pack_plan(&m, |_| unreachable!());
        assert_eq!(uniform(&m, plan.indices, None).layers2[3], expected);
        assert_eq!(
            plan.layers.len(),
            map as usize + usize::from(expected >= 0.)
        );
        // One map is its own pack; a second texture needs a pack made.
        let direct = plan.direct.map(|d| d.1);
        assert_eq!(direct, (map == 1).then_some([4, 1, 4]));
        // Near detail has a pack of its own.
        let near = StandardMaterial {
            heightMap: 3,
            detailNormalMap: 4,
            ..m
        };
        let near = pack_plan(&near, |_| unreachable!());
        assert_eq!(near.direct.map(|d| d.1), direct);
        let two = pack_plan(&StandardMaterial { aoMap: 2, ..m }, |_| unreachable!());
        assert!(two.direct.is_some() == (map == 0));
        let disabled = Features::of_material(&m).constants(depth);
        assert_eq!(disabled.contains(&("OG_LEAF_DEPTH", 0.)), expected < 0.);
    }
}
