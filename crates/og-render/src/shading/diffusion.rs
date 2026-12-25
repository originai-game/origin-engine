//! The light under skin and the like, spread over the screen
//! (`subsurface.wgsl`, `diffusion.wgsl`): the camera's opaque surfaces that
//! scatter leave their diffuse light on an image of its own, which is blurred
//! at its size in metres and added back through their colour.
//!
//! Only frames that show such a surface have the images and the passes. A
//! blended surface, a lightmapped or a crowd's one, a frame without a depth
//! prepass and one whose light spreads under a quarter of a pixel blur the
//! light's falloff by the surface's curvature instead.

use crate::HDR_FORMAT;
use crate::deferred::{Deferred, OwnedRenderPipelineDesc, Start};
use crate::particles::blend::KEEP_ALPHA;
use std::sync::Mutex;

const DIFFUSION_WGSL: &str = wgsl_library!("diffusion.wgsl");
const ADD_WGSL: &str = wgsl_library!("diffusion_add.wgsl");

/// The square root of the surface's colour: ten bits, as `diffused_of` rounds.
pub(crate) const ALBEDO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

/// The widest ladder: its last blur is 148 pixels wide (one deviation).
const LEVELS: u32 = 8;

/// The blurs at the full size: the rest are at half of it (diffusion.wgsl).
const HALF_FROM: u32 = 2;

/// The spread, in pixels, under which a frame leaves it to the curvature.
const LEAST: f32 = 0.25;

/// Makes the physical lit pipeline `d` the one that leaves the light on its
/// own targets (`OG_DIFFUSED`).
pub(crate) fn diffused(mut d: OwnedRenderPipelineDesc) -> OwnedRenderPipelineDesc {
    let f = d.fragment.as_mut().expect("a lit pipeline shades");
    f.entry_point = "fs_diffused".into();
    f.overrides.push(("OG_DIFFUSED".into(), 1.0));
    f.targets
        .extend([HDR_FORMAT, ALBEDO_FORMAT, HDR_FORMAT].map(|f| Some(f.into())));
    d
}

/// What a frame spreads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spread {
    /// The pixels (x, y, width, height) its surfaces can cover.
    pub rect: [u32; 4],
    pub levels: u32,
}

impl Spread {
    /// For surfaces that cover `rect`, whose light's widest lobe is `reach`
    /// pixels where they stand nearest.
    pub(crate) fn new(rect: [u32; 4], reach: f32) -> Option<Self> {
        // The last blur's variance, (4^n - 1) / 3, past two deviations.
        let levels = (3.0 * (2.0 * reach).powi(2) + 1.0).log2() / 2.0;
        (reach >= LEAST).then_some(Self {
            rect,
            levels: (levels.ceil().max(1.0) as u32).min(LEVELS),
        })
    }
}

/// `Blur` in diffusion.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Blur {
    size: [f32; 2],
    metres: f32,
    flat_view: f32,
    levels: f32,
    pad: [f32; 3],
}

/// The images of a frame that spreads light.
pub(crate) struct Images<'a> {
    pub light: &'a wgpu::TextureView,
    pub reach: &'a wgpu::TextureView,
    pub across: &'a wgpu::TextureView,
    pub sum: &'a wgpu::TextureView,
    /// The light, its blur across and their sum again, at half the size.
    pub half: [&'a wgpu::TextureView; 3],
    /// With the scene's samples.
    pub albedo: &'a wgpu::TextureView,
    /// The prepass's view depth.
    pub depth: &'a wgpu::TextureView,
}

/// The blurs' across and down, at each size, the half sum's enlargement, and
/// the sum's addition.
#[derive(Clone)]
struct Groups {
    from_light: wgpu::BindGroup,
    from_across: wgpu::BindGroup,
    from_half_light: wgpu::BindGroup,
    from_half_across: wgpu::BindGroup,
    up: wgpu::BindGroup,
    add: wgpu::BindGroup,
}

/// The blurs' pipelines, for a scene of `samples`.
pub(crate) struct Diffusion {
    pub samples: u32,
    blur_layout: wgpu::BindGroupLayout,
    up_layout: wgpu::BindGroupLayout,
    add_layout: wgpu::BindGroupLayout,
    first: Deferred<wgpu::RenderPipeline>,
    across: Deferred<wgpu::RenderPipeline>,
    down: Deferred<wgpu::RenderPipeline>,
    half: Deferred<wgpu::RenderPipeline>,
    up: Deferred<wgpu::RenderPipeline>,
    add: Deferred<wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    groups: Mutex<Option<([wgpu::TextureView; 9], Groups)>>,
}

/// Light added, the target's alpha kept.
const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: KEEP_ALPHA,
};

/// The sum of the levels, its alpha too.
const SUM: wgpu::BlendState = wgpu::BlendState {
    color: ADD.color,
    alpha: ADD.color,
};

impl Diffusion {
    pub(crate) fn new(device: &wgpu::Device, samples: u32) -> Self {
        let load = |binding, multisampled| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled,
            },
            count: None,
        };
        let entries = [
            crate::uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
            crate::tex2d(1),
            load(2, false),
            load(3, false),
            crate::sampler_entry(4, wgpu::SamplerBindingType::Filtering),
            load(5, false),
            load(6, false),
        ];
        let layout = |label, entries| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let blur_layout = layout("diffusion blur", &entries[..5]);
        let up_layout = layout("diffusion up", &entries);
        let msaa = samples > 1;
        let add_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("diffusion add"),
            entries: &[load(0, false), load(1, msaa)],
        });
        let pipeline_layout = |label, layout: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            })
        };
        let module = crate::deferred::module(device, "diffusion", DIFFUSION_WGSL.to_string());
        let blur_pl = pipeline_layout("diffusion blur", &blur_layout);
        let up_pl = pipeline_layout("diffusion up", &up_layout);
        let blur = |fs: &'static str,
                    layout: &wgpu::PipelineLayout,
                    blends: &'static [Option<wgpu::BlendState>]| {
            let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
            Deferred::anywhere(move || {
                let targets: Vec<Option<wgpu::ColorTargetState>> = blends
                    .iter()
                    .map(|&blend| {
                        Some(wgpu::ColorTargetState {
                            format: HDR_FORMAT,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })
                    })
                    .collect();
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("diffusion blur"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: module.get(),
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: module.get(),
                            entry_point: Some(fs),
                            compilation_options: Default::default(),
                            targets: &targets,
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        let add = {
            let kind = ["texture_2d<f32>", "texture_multisampled_2d<f32>"][usize::from(msaa)];
            let module = crate::deferred::module(
                device,
                "diffusion add",
                ADD_WGSL.replace("ALBEDO;", &format!("{kind};")),
            );
            let (device, layout) = (
                device.clone(),
                pipeline_layout("diffusion add", &add_layout),
            );
            Deferred::anywhere(move || {
                crate::hdr_pipeline(
                    &device,
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label: "diffusion add",
                        layout: &layout,
                        module: module.get(),
                        vs: "vs",
                        fs: if msaa { "fs_sample" } else { "fs" },
                        buffers: &[],
                        cull: None,
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::Always,
                        blend: Some(ADD),
                        samples,
                    },
                )
            })
        };
        let made = Self {
            samples,
            first: blur("fs_first", &blur_pl, &[None, None]),
            across: blur("fs_across", &blur_pl, &[None]),
            down: blur("fs_down", &blur_pl, &[None, Some(SUM)]),
            half: blur("fs_half", &blur_pl, &[None]),
            up: blur("fs_up", &up_pl, &[Some(SUM)]),
            blur_layout,
            up_layout,
            add_layout,
            add,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("diffusion"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform: crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("diffusion"),
                    size: std::mem::size_of::<Blur>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            groups: Mutex::new(None),
        };
        for p in made.pipelines() {
            p.start();
        }
        made
    }

    fn pipelines(&self) -> [&Deferred<wgpu::RenderPipeline>; 6] {
        [
            &self.first,
            &self.across,
            &self.down,
            &self.half,
            &self.up,
            &self.add,
        ]
    }

    /// Whether every pipeline is made: a frame draws the whole of it or none.
    pub(crate) fn ready(&self) -> bool {
        self.pipelines().iter().all(|p| p.get().is_some())
    }

    /// A frame of `size` pixels, `metres` across each at a metre of depth
    /// (`orthographic`: at any).
    pub(crate) fn write(
        &self,
        queue: &wgpu::Queue,
        spread: &Spread,
        size: (u32, u32),
        metres: f32,
        orthographic: bool,
    ) {
        let blur = Blur {
            size: [size.0 as f32, size.1 as f32],
            metres,
            flat_view: f32::from(u8::from(orthographic)),
            levels: spread.levels as f32,
            pad: [0.0; 3],
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&blur));
    }

    fn groups(&self, device: &wgpu::Device, i: &Images<'_>) -> Groups {
        let [half_light, half_across, half_sum] = i.half;
        let key = [
            i.light,
            i.reach,
            i.across,
            i.sum,
            i.albedo,
            i.depth,
            half_light,
            half_across,
            half_sum,
        ]
        .map(Clone::clone);
        let mut held = self.groups.lock().expect("diffusion groups");
        if let Some((k, g)) = &*held
            && *k == key
        {
            return g.clone();
        }
        let group = |layout, entries: &[wgpu::BindingResource<'_>]| {
            let entries: Vec<_> = entries
                .iter()
                .enumerate()
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource: resource.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("diffusion"),
                layout,
                entries: &entries,
            })
        };
        let view = wgpu::BindingResource::TextureView;
        let blur = |from| {
            [
                self.uniform.as_entire_binding(),
                view(from),
                view(i.depth),
                view(i.reach),
                wgpu::BindingResource::Sampler(&self.sampler),
            ]
        };
        let from = |image| group(&self.blur_layout, &blur(image));
        let [a, b, c, d, e] = blur(i.light);
        let made = Groups {
            from_light: from(i.light),
            from_across: from(i.across),
            from_half_light: from(half_light),
            from_half_across: from(half_across),
            up: group(
                &self.up_layout,
                &[a, b, c, d, e, view(half_sum), view(half_light)],
            ),
            add: group(&self.add_layout, &[view(i.sum), view(i.albedo)]),
        };
        *held = Some((key, made.clone()));
        made
    }

    /// Blurs the light into the sum. Returns the draws.
    pub(crate) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        images: &Images<'_>,
        spread: &Spread,
    ) -> u32 {
        let (Some(first), Some(across), Some(down), Some(half), Some(up)) = (
            self.first.get(),
            self.across.get(),
            self.down.get(),
            self.half.get(),
            self.up.get(),
        ) else {
            return 0;
        };
        let groups = self.groups(device, images);
        let to = |view, load| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut draws = 0;
        let mut draw = |size: u32,
                        targets: &[Option<wgpu::RenderPassColorAttachment<'_>>],
                        pipeline: &wgpu::RenderPipeline,
                        group: &wgpu::BindGroup,
                        step: u32| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main: diffusion"),
                color_attachments: targets,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // The texels, `size` pixels wide, that the surfaces' pixels lie in.
            let [x, y, w, h] = spread.rect;
            let (left, top) = (x / size, y / size);
            let (right, bottom) = ((x + w).div_ceil(size), (y + h).div_ceil(size));
            pass.set_scissor_rect(left, top, right - left, bottom - top);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, step..step + 1);
            draws += 1;
        };
        let load = wgpu::LoadOp::Load;
        for level in 0..spread.levels.min(HALF_FROM) {
            if level == 0 {
                let targets = [to(images.across, clear), to(images.sum, clear)];
                draw(1, &targets, first, &groups.from_light, 0);
            } else {
                let targets = [to(images.across, load)];
                draw(1, &targets, across, &groups.from_light, 2 * level);
            }
            let targets = [to(images.light, load), to(images.sum, load)];
            draw(1, &targets, down, &groups.from_across, 2 * level + 1);
        }
        if spread.levels > HALF_FROM {
            let [half_light, half_across, half_sum] = images.half;
            draw(2, &[to(half_light, clear)], half, &groups.from_light, 0);
            for level in HALF_FROM..spread.levels {
                let load = if level == HALF_FROM { clear } else { load };
                let targets = [to(half_across, load)];
                draw(2, &targets, across, &groups.from_half_light, 2 * level);
                let targets = [to(half_light, wgpu::LoadOp::Load), to(half_sum, load)];
                draw(2, &targets, down, &groups.from_half_across, 2 * level + 1);
            }
            draw(1, &[to(images.sum, load)], up, &groups.up, 0);
        }
        draws
    }

    /// Adds the spread light to the scene in the open main pass, whose group
    /// 0 is left as this. Returns the draws.
    pub(crate) fn add(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        images: &Images<'_>,
        spread: &Spread,
        whole: (u32, u32),
    ) -> u32 {
        let Some(add) = self.add.get() else {
            return 0;
        };
        let group = self.groups(device, images).add;
        let [x, y, w, h] = spread.rect;
        pass.set_scissor_rect(x, y, w, h);
        pass.set_pipeline(add);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..self.samples);
        pass.set_scissor_rect(0, 0, whole.0, whole.1);
        1
    }
}
