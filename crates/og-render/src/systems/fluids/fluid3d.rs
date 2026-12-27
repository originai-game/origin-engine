//! 3D particle fluids (owed row 29): [`Fluid3d`], og-physics'
//! `og.Fluid3D` particles drawn as one screen-space surface (see
//! `shaders/fluid3d.wgsl`). The CPU uploads the particles each frame as
//! instances (their positions come from the CPU solver anyway), and the
//! surface is drawn in render passes with no storage buffer or compute:
//!
//! 1. sphere imposters write the nearest view depth (`fluid.depth`, with
//!    `fluid.zbuf` for the depth test), cut by the depth prepass;
//! 2. the same spheres add up their chords through each pixel weighted by
//!    the fluid's optical density, and their colour (`fluid.thick`);
//! 3. six passes of the narrow-range filter (Truong and Yuksel 2018, as
//!    matsuoka-601/Splash runs it: four one-dimensional, two over a small
//!    square) smooth the depth, ping-ponging between `fluid.blur` and
//!    `fluid.smooth`, over the drawn radius times the smoothing as seen at
//!    that depth, rounding free surfaces and silhouettes off;
//! 4. the particles the air has broken into drops are no surface: their
//!    drops add up as optical depth (`fluid.white`), and the nearest of the
//!    threads they fall in is drawn as the white water's face, tested in
//!    depth as the spheres are, into `fluid.blur` once the smoothing is
//!    done with it;
//! 5. the light within the white water, taken over a third of a metre of it,
//!    is found once for each two by two pixels (`fluid.within`);
//! 6. the composite, in the main pass after the scene is copied (as for
//!    water), rebuilds normals from the smoothed depth, refracts and
//!    absorbs the scene behind by the thickness (read through a Gaussian
//!    over a particle's radius, as the depth is smoothed), scatters the sun, the
//!    image-based light and the clustered local lights, reflects the
//!    environment and writes depth; over it the white water, lit as the
//!    scattering volume it is on the face its threads make.
//!
//! A reflection probe's due faces draw the same passes through their own
//! cameras into face-sized targets ([`Fluid3dTargets`],
//! [`Fluid3dRenderer::camera_frame`]: uniforms of their own over the
//! frame's instances), over each face's depth prepass and copy (probes.rs).
//!
//! All the frame's fluids share the surface: they merge where they meet,
//! each particle carrying its own colour and density; the look (how much
//! it reflects, refracts and scatters, how much it is smoothed) is the first fluid's.
//! Marching cubes was not built: the screen-space surface costs eleven
//! passes over the pixels the fluid covers whatever the particle count,
//! where a polygonised surface needs a density grid and a mesh rebuilt
//! every frame.

use crate::Fluid3d;
use crate::deferred::{AsModule, Deferred};
use glam::{Mat4, Vec3};
use std::sync::Arc;

/// A visual fluid's place among the frame's instances, and its draw.
pub(crate) struct VisualSlot {
    pub fluid: Arc<crate::VisualFluid>,
    /// Its first instance.
    pub first: u32,
    pub radius: f32,
    pub color: Vec3,
    /// Optical density per metre of chord (the instances' `color_k.w`).
    pub density: f32,
}

/// `FluidUniform` in fluid3d.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FluidGpu {
    right: [f32; 4],
    up: [f32; 4],
    screen: [f32; 4],
    look: [f32; 4],
    scattered: [f32; 4],
}

/// `BlurUniform` in fluid3d_blur.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BlurGpu {
    dir: [f32; 4],
    params: [f32; 4],
    screen: [f32; 4],
}

/// One particle as an instance: position and drawn radius; colour and
/// optical density per metre of chord; and its white water (fluid3d.wgsl
/// `white`): the share of it the air has broken into drops, their optical
/// cross-section (m²), the radius they are spread over (m) and the
/// particle's own number; and its velocity (m/s).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    center_radius: [f32; 4],
    color_k: [f32; 4],
    white: [f32; 4],
    flow: [f32; 4],
}

/// The instance's size in vec4s (`visual_fluid.wgsl` writes them).
pub(crate) const INSTANCE_VEC4S: u32 = (std::mem::size_of::<Instance>() / 16) as u32;

/// The largest blur radius, in pixels.
const MAX_BLUR_PX: f32 = 24.0;

/// The targets of [`crate::post::FramePass::Fluid3d`] and what it reads.
pub(crate) struct Fluid3dViews<'a> {
    pub scene_depth: &'a wgpu::TextureView,
    pub scene_color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub zbuf: &'a wgpu::TextureView,
    pub thick: &'a wgpu::TextureView,
    pub white: &'a wgpu::TextureView,
    pub blur: &'a wgpu::TextureView,
    pub smooth: &'a wgpu::TextureView,
    pub within: &'a wgpu::TextureView,
}

/// The frame's targets for the fluid (`None` without them).
pub(crate) fn views<'a>(
    graph: &'a crate::post::FrameGraph,
    scene_depth: &'a wgpu::TextureView,
) -> Option<Fluid3dViews<'a>> {
    use crate::graph::GraphTarget;
    Some(Fluid3dViews {
        scene_depth,
        scene_color: graph
            .try_view(GraphTarget::WaterCopy)
            .or_else(|| graph.try_view(GraphTarget::SceneCopy))?,
        depth: graph.try_view(GraphTarget::FluidDepth)?,
        zbuf: graph.try_view(GraphTarget::FluidZbuf)?,
        thick: graph.try_view(GraphTarget::FluidThick)?,
        white: graph.try_view(GraphTarget::FluidWhite)?,
        blur: graph.try_view(GraphTarget::FluidBlur)?,
        smooth: graph.try_view(GraphTarget::FluidSmooth)?,
        within: graph.try_view(GraphTarget::FluidWithin)?,
    })
}

struct FaceSlot {
    uniform: wgpu::Buffer,
    blur_uniforms: [wgpu::Buffer; 3],
    groups: Option<(FluidBindKey, Fluid3dGroups)>,
}

/// The fluid's targets for a camera outside the frame graph (a reflection
/// probe's faces: probes.rs), of one square size.
pub(crate) struct Fluid3dTargets {
    depth: wgpu::TextureView,
    zbuf: wgpu::TextureView,
    thick: wgpu::TextureView,
    white: wgpu::TextureView,
    blur: wgpu::TextureView,
    smooth: wgpu::TextureView,
    within: wgpu::TextureView,
    slots: std::sync::Mutex<Vec<FaceSlot>>,
}

impl Fluid3dTargets {
    pub fn new(device: &wgpu::Device, size: u32) -> Fluid3dTargets {
        let make = |label, size: u32, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size,
                        height: size,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let both = attach | wgpu::TextureUsages::TEXTURE_BINDING;
        let lindepth = crate::post::LINDEPTH_FORMAT;
        Fluid3dTargets {
            depth: make("fluid 3d depth (face)", size, lindepth, both),
            zbuf: make("fluid 3d zbuf (face)", size, crate::DEPTH_FORMAT, attach),
            thick: make("fluid 3d thickness (face)", size, crate::HDR_FORMAT, both),
            white: make("fluid 3d white (face)", size, crate::HDR_FORMAT, both),
            blur: make("fluid 3d blur (face)", size, lindepth, both),
            smooth: make("fluid 3d smooth (face)", size, lindepth, both),
            within: make(
                "fluid 3d within (face)",
                size.div_ceil(2),
                crate::HDR_FORMAT,
                both,
            ),
            slots: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Its targets with what the camera's fluid reads: its depth prepass and
    /// the copy of its image drawn so far.
    pub fn views<'a>(
        &'a self,
        scene_depth: &'a wgpu::TextureView,
        scene_color: &'a wgpu::TextureView,
    ) -> Fluid3dViews<'a> {
        Fluid3dViews {
            scene_depth,
            scene_color,
            depth: &self.depth,
            zbuf: &self.zbuf,
            thick: &self.thick,
            white: &self.white,
            blur: &self.blur,
            smooth: &self.smooth,
            within: &self.within,
        }
    }
}

/// The camera as the fluid needs it.
pub(crate) struct Fluid3dCamera {
    pub view: Mat4,
    pub proj: Mat4,
    pub orthographic: bool,
}

/// A frame's fluid surface, ready to record.
pub(crate) struct Fluid3dFrame {
    instances: u32,
    spheres: wgpu::BindGroup,
    blur: [wgpu::BindGroup; 5],
    within: wgpu::BindGroup,
    composite: wgpu::BindGroup,
}

#[derive(Clone, PartialEq)]
struct FluidBindKey {
    depth: wgpu::TextureView,
    blur: wgpu::TextureView,
    smooth: wgpu::TextureView,
    within: wgpu::TextureView,
    thick: wgpu::TextureView,
    white: wgpu::TextureView,
    scene_color: wgpu::TextureView,
    scene_depth: wgpu::TextureView,
}

#[derive(Clone)]
struct Fluid3dGroups {
    spheres: wgpu::BindGroup,
    blur: [wgpu::BindGroup; 5],
    within: wgpu::BindGroup,
    composite: wgpu::BindGroup,
}

pub(crate) struct Fluid3dRenderer {
    sphere_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
    within_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    depth: Deferred<wgpu::RenderPipeline>,
    thick: Deferred<wgpu::RenderPipeline>,
    white: Deferred<wgpu::RenderPipeline>,
    front: Deferred<wgpu::RenderPipeline>,
    blur: Deferred<wgpu::RenderPipeline>,
    within: Deferred<wgpu::RenderPipeline>,
    composite: crate::deferred::Sampled<wgpu::RenderPipeline>,
    veil: crate::deferred::Sampled<wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    blur_uniforms: [wgpu::Buffer; 3],
    instances: wgpu::Buffer,
    capacity: u64,
    scratch: Vec<Instance>,
    /// This frame's visual fluids (`prepare`), after the CPU particles.
    pub(crate) visual: Vec<VisualSlot>,
    /// How many more the device had no room for.
    left_out: u32,
    /// Its targets for the cameras outside the frame graph, by their
    /// square size ([`Fluid3dRenderer::keep_faces`]).
    faces: Vec<(u32, Fluid3dTargets)>,
    /// Cached main-camera bind groups (rebuilt only when graph target views change).
    main_groups_cache: Option<(FluidBindKey, Fluid3dGroups)>,
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn instance_buffer(device: &wgpu::Device, count: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("fluid 3d instances"),
            size: count * std::mem::size_of::<Instance>() as u64,
            // Storage too: visual fluids write their particles into it.
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        },
    )
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    entries: &[(u32, wgpu::BindingResource)],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = entries
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fluid 3d"),
        layout,
        entries: &entries,
    })
}

impl Fluid3dRenderer {
    /// Composite into a target of `samples` per pixel from now on.
    pub(crate) fn set_samples(&self, samples: u32) {
        self.composite.set_samples(samples);
        self.veil.set_samples(samples);
    }

    pub(crate) fn set_filter(&self, index: usize) {
        self.composite.set_variant(index);
        self.veil.set_variant(index);
    }

    /// Makes one of its pipelines no frame used yet (Renderer::warm);
    /// `marked`: a frame with water, or with effects the reactive target
    /// is for, composites it into that too, and one with neither does not.
    pub(crate) fn warm(&self, marked: bool) -> bool {
        crate::deferred::warm_one(&[
            &self.depth,
            &self.thick,
            &self.white,
            &self.front,
            &self.blur,
            &self.within,
            &self.composite,
            &self.veil,
        ]) || (marked && crate::deferred::warm_one(&[self.composite.extra(), self.veil.extra()]))
    }

    // Made in the 3D world's engine module through its OnDemand closure
    // (renderer/resources.rs), never inlined into it.
    #[inline(never)]
    pub(crate) fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        shared_wgsl: &str,
        samples: u32,
    ) -> Fluid3dRenderer {
        let sphere_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fluid 3d spheres"),
            entries: &[uniform_entry(0), texture_entry(5, false)],
        });
        let sampler = wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fluid 3d composite"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, false),
                texture_entry(2, true),
                texture_entry(3, true),
                sampler,
                texture_entry(5, false),
                texture_entry(6, true),
                texture_entry(7, false),
                texture_entry(8, false),
            ],
        });
        let within_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fluid 3d within"),
            entries: &[
                uniform_entry(0),
                sampler,
                texture_entry(5, false),
                texture_entry(6, true),
                texture_entry(7, false),
            ],
        });
        let blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fluid 3d blur"),
            entries: &[uniform_entry(0), texture_entry(1, false)],
        });
        // Made when a fluid is first drawn (deferred.rs).
        let module = crate::deferred::module(device, "fluid 3d", fluid_source(shared_wgsl));
        let blur_module = crate::deferred::module(device, "fluid 3d blur", FLUID_BLUR_WGSL.into());
        let sphere_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fluid 3d spheres"),
            bind_group_layouts: &[Some(frame_layout), Some(&sphere_layout)],
            immediate_size: 0,
        });
        let composite_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fluid 3d composite"),
            bind_group_layouts: &[Some(frame_layout), Some(&composite_layout)],
            immediate_size: 0,
        });
        let within_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fluid 3d within"),
            bind_group_layouts: &[Some(frame_layout), Some(&within_layout)],
            immediate_size: 0,
        });
        let blur_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fluid 3d blur"),
            bind_group_layouts: &[Some(&blur_layout)],
            immediate_size: 0,
        });
        let sphere = |label: &'static str, fs: &'static str, format, blend, depth: bool| {
            let (device, sphere_pl, module) = (device.clone(), sphere_pl.clone(), module.clone());
            Deferred::anywhere(move || {
                let module = module.module();
                let attributes = wgpu::vertex_attr_array![
                    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4
                ];
                let instance_layout = Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                });
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(&sphere_pl),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some("vs_sphere"),
                            compilation_options: Default::default(),
                            buffers: std::slice::from_ref(&instance_layout),
                        },
                        primitive: Default::default(),
                        depth_stencil: depth.then(|| wgpu::DepthStencilState {
                            format: crate::DEPTH_FORMAT,
                            depth_write_enabled: Some(true),
                            depth_compare: Some(wgpu::CompareFunction::Greater),
                            stencil: Default::default(),
                            bias: Default::default(),
                        }),
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some(fs),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        let depth = sphere(
            "fluid 3d depth",
            "fs_depth",
            crate::post::LINDEPTH_FORMAT,
            None,
            true,
        );
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let thick = sphere(
            "fluid 3d thickness",
            "fs_thick",
            crate::HDR_FORMAT,
            Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
            false,
        );
        let white = sphere(
            "fluid 3d white",
            "fs_white",
            crate::HDR_FORMAT,
            Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
            false,
        );
        let front = sphere(
            "fluid 3d white front",
            "fs_front",
            crate::post::LINDEPTH_FORMAT,
            None,
            true,
        );
        let blur = crate::post::deferred_fullscreen(
            device,
            "fluid 3d blur",
            &blur_module,
            "fs",
            &blur_pl,
            crate::post::LINDEPTH_FORMAT,
            None,
        );
        let within = crate::post::deferred_fullscreen(
            device,
            "fluid 3d within",
            &module,
            "fs_within",
            &within_pl,
            crate::HDR_FORMAT,
            None,
        );
        let composite = |fs: &'static str, depth_write| {
            crate::deferred_hdr(
                device,
                &composite_pl,
                module.clone(),
                samples,
                true,
                move |layout, module| crate::HdrPipeline {
                    alpha_to_coverage: false,
                    label: "fluid 3d composite",
                    layout,
                    module,
                    vs: "vs",
                    fs,
                    buffers: &[],
                    cull: None,
                    depth_write,
                    depth_compare: wgpu::CompareFunction::Greater,
                    // Over what the pass drew: its white water is a veil over
                    // the water and the scene behind it.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    samples,
                },
            )
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fluid 3d"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buffer = |label, size: usize| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: size as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let blur_size = std::mem::size_of::<BlurGpu>();
        Fluid3dRenderer {
            sphere_layout,
            blur_layout,
            within_layout,
            composite_layout,
            depth,
            thick,
            white,
            front,
            blur,
            within,
            composite: composite("fs_composite", true),
            veil: composite("fs_veil", false),
            sampler,
            uniform: buffer("fluid 3d", std::mem::size_of::<FluidGpu>()),
            blur_uniforms: [
                buffer("fluid 3d blur x", blur_size),
                buffer("fluid 3d blur y", blur_size),
                buffer("fluid 3d blur square", blur_size),
            ],
            instances: instance_buffer(device, 1024),
            capacity: 1024,
            scratch: Vec::new(),
            visual: Vec::new(),
            left_out: 0,
            faces: Vec::new(),
            main_groups_cache: None,
        }
    }

    /// Uploads the frame's particles and uniforms and makes the bind
    /// groups. `None` when there is nothing to draw.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fluids: &[Fluid3d],
        camera: &Fluid3dCamera,
        screen: (u32, u32),
        views: &Fluid3dViews,
        simulates: bool,
    ) -> Option<Fluid3dFrame> {
        self.scratch.clear();
        let mut visual = Vec::new();
        for f in fluids {
            let r = f.radius;
            if !(r.is_finite() && r > 0.0) {
                continue;
            }
            let k = -(1.0 - f.opacity.clamp(0.0, 0.999)).ln();
            let share = f.volume.max(0.0) / (4.0 / 3.0 * std::f32::consts::PI * r * r * r);
            let density = if share.is_finite() { k * share } else { 0.0 };
            let clean = |c: Vec3| {
                Vec3::new(
                    if c.x.is_finite() { c.x.max(0.0) } else { 0.0 },
                    if c.y.is_finite() { c.y.max(0.0) } else { 0.0 },
                    if c.z.is_finite() { c.z.max(0.0) } else { 0.0 },
                )
            };
            // A visual fluid's particles are the GPU's, after these; where
            // the device does not simulate, its spawn box still.
            let rest;
            let particles: &[Vec3] = match &f.visual {
                Some(v) if simulates => {
                    visual.push((v.clone(), r, clean(f.color), density));
                    continue;
                }
                Some(v) => {
                    rest = crate::fluid::at_rest(v);
                    &rest
                }
                None => &f.particles,
            };
            let colors = f.colors.as_ref().filter(|c| c.len() == particles.len());
            for (i, p) in particles.iter().enumerate() {
                if !p.is_finite() {
                    continue;
                }
                let c = clean(colors.map_or(f.color, |c| c[i]));
                self.scratch.push(Instance {
                    center_radius: p.extend(r).to_array(),
                    color_k: c.extend(density).to_array(),
                    white: [0.0; 4],
                    flow: [0.0; 4],
                });
            }
        }
        let first = fluids
            .iter()
            .find(|f| !f.particles.is_empty() || f.visual.is_some())?;
        let mut count = self.scratch.len() as u64;
        self.visual.clear();
        // The most instances one of the device's buffers holds.
        let limits = device.limits();
        let most = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size)
            / std::mem::size_of::<Instance>() as u64;
        let mut left_out = 0;
        for (fluid, radius, color, density) in visual {
            let n = crate::fluid::Grid::of(&fluid, 1.0 / 60.0).n;
            let spray = if fluid.lip.is_some() {
                n.div_ceil(4)
            } else {
                0
            };
            // One too many is not drawn, rather than losing the device.
            if count + u64::from(n + spray) > most {
                left_out += 1;
                continue;
            }
            self.visual.push(VisualSlot {
                fluid,
                first: count as u32,
                radius,
                color,
                density,
            });
            count += u64::from(n + spray);
        }
        if left_out > self.left_out {
            log::warn!(
                "og-render: {left_out} of the frame's simulated fluids are not drawn: their particles pass the {most} this device holds in a buffer; lower og.Fluid3D.maxCount"
            );
        }
        self.left_out = left_out;
        if count == 0 {
            return None;
        }
        if count > self.capacity {
            self.capacity = count.next_power_of_two().min(most.max(count));
            self.instances = instance_buffer(device, self.capacity);
        }
        if !self.scratch.is_empty() {
            crate::traffic::write_buffer(
                queue,
                &self.instances,
                0,
                bytemuck::cast_slice(&self.scratch),
            );
        }
        let (gpu, blur) = camera_uniforms(first, camera, screen);
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&gpu));
        for (buffer, b) in self.blur_uniforms.iter().zip(&blur) {
            crate::traffic::write_buffer(queue, buffer, 0, bytemuck::bytes_of(b));
        }
        let key = FluidBindKey {
            depth: views.depth.clone(),
            blur: views.blur.clone(),
            smooth: views.smooth.clone(),
            within: views.within.clone(),
            thick: views.thick.clone(),
            white: views.white.clone(),
            scene_color: views.scene_color.clone(),
            scene_depth: views.scene_depth.clone(),
        };
        let hit = self
            .main_groups_cache
            .as_ref()
            .is_some_and(|(k, _)| *k == key);
        if !hit {
            let [x, y, square] = &self.blur_uniforms;
            let built = self.frame(device, &self.uniform, [x, y, square], views, count as u32);
            self.main_groups_cache = Some((
                key,
                Fluid3dGroups {
                    spheres: built.spheres.clone(),
                    blur: built.blur.clone(),
                    within: built.within.clone(),
                    composite: built.composite.clone(),
                },
            ));
            return Some(built);
        }
        let (_, cached) = self.main_groups_cache.as_ref().expect("checked above");
        Some(Fluid3dFrame {
            instances: count as u32,
            spheres: cached.spheres.clone(),
            blur: cached.blur.clone(),
            within: cached.within.clone(),
            composite: cached.composite.clone(),
        })
    }

    /// The frame's fluid as another camera draws it (a reflection probe's
    /// face: probes.rs), into `views` of `screen` pixels, after
    /// [`Fluid3dRenderer::prepare`] uploaded the particles for `main`:
    /// uniforms of its own over the same instances.
    /// Its targets for the square faces another camera draws it into (a
    /// reflection probe's): kept for the `sizes` those faces have, and made
    /// for the ones of `due` (the faces a fluid is drawn into this frame).
    pub(crate) fn keep_faces(&mut self, device: &wgpu::Device, sizes: &[u32], due: &[u32]) {
        self.faces.retain(|(s, _)| sizes.contains(s));
        for &size in due {
            if !self.faces.iter().any(|(s, _)| *s == size) {
                self.faces.push((size, Fluid3dTargets::new(device, size)));
            }
        }
    }

    /// Its targets for a face of `size` ([`Fluid3dRenderer::keep_faces`]).
    pub(crate) fn face(&self, size: u32) -> &Fluid3dTargets {
        let at = self.faces.iter().find(|(s, _)| *s == size);
        &at.expect("made with the fluids").1
    }

    /// The instance buffer visual fluids write into.
    pub(crate) fn instances(&self) -> &wgpu::Buffer {
        &self.instances
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn camera_frame(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fluids: &[Fluid3d],
        main: &Fluid3dFrame,
        camera: &Fluid3dCamera,
        screen: (u32, u32),
        targets: &Fluid3dTargets,
        slot_idx: usize,
        views: &Fluid3dViews,
    ) -> Option<Fluid3dFrame> {
        let first = fluids
            .iter()
            .find(|f| !f.particles.is_empty() || f.visual.is_some())?;
        let (gpu, blur) = camera_uniforms(first, camera, screen);
        let mut slots = targets.slots.lock().expect("fluid 3d face slots");
        while slots.len() <= slot_idx {
            let make_buf = |label, size| {
                crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some(label),
                        size,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                )
            };
            slots.push(FaceSlot {
                uniform: make_buf("fluid 3d (camera)", size_of::<FluidGpu>() as u64),
                blur_uniforms: std::array::from_fn(|_| {
                    make_buf("fluid 3d blur (camera)", size_of::<BlurGpu>() as u64)
                }),
                groups: None,
            });
        }
        let slot = &mut slots[slot_idx];
        crate::traffic::write_buffer(queue, &slot.uniform, 0, bytemuck::bytes_of(&gpu));
        for (buf, data) in slot.blur_uniforms.iter().zip(&blur) {
            crate::traffic::write_buffer(queue, buf, 0, bytemuck::bytes_of(data));
        }
        let key = FluidBindKey {
            depth: views.depth.clone(),
            blur: views.blur.clone(),
            smooth: views.smooth.clone(),
            within: views.within.clone(),
            thick: views.thick.clone(),
            white: views.white.clone(),
            scene_color: views.scene_color.clone(),
            scene_depth: views.scene_depth.clone(),
        };
        if slot.groups.as_ref().is_none_or(|(k, _)| *k != key) {
            let [x, y, square] = &slot.blur_uniforms;
            let built = self.frame(device, &slot.uniform, [x, y, square], views, main.instances);
            slot.groups = Some((
                key,
                Fluid3dGroups {
                    spheres: built.spheres.clone(),
                    blur: built.blur.clone(),
                    within: built.within.clone(),
                    composite: built.composite.clone(),
                },
            ));
            return Some(built);
        }
        let (_, cached) = slot.groups.as_ref().expect("checked above");
        Some(Fluid3dFrame {
            instances: main.instances,
            spheres: cached.spheres.clone(),
            blur: cached.blur.clone(),
            within: cached.within.clone(),
            composite: cached.composite.clone(),
        })
    }

    /// The bind groups of a camera's fluid over its uniforms and targets.
    fn frame(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        blur_uniforms: [&wgpu::Buffer; 3],
        views: &Fluid3dViews,
        instances: u32,
    ) -> Fluid3dFrame {
        let tex = wgpu::BindingResource::TextureView;
        let spheres = group(
            device,
            &self.sphere_layout,
            &[
                (0, uniform.as_entire_binding()),
                (5, tex(views.scene_depth)),
            ],
        );
        // The smoothing's passes (encode): x from the depth, y, x, y, then
        // two square ones, ping-ponging between blur and smooth.
        let blur = [
            (0, views.depth),
            (1, views.blur),
            (0, views.smooth),
            (2, views.smooth),
            (2, views.blur),
        ]
        .map(|(i, src)| {
            group(
                device,
                &self.blur_layout,
                &[(0, blur_uniforms[i].as_entire_binding()), (1, tex(src))],
            )
        });
        let composite = group(
            device,
            &self.composite_layout,
            &[
                (0, uniform.as_entire_binding()),
                (1, tex(views.smooth)),
                (2, tex(views.thick)),
                (3, tex(views.scene_color)),
                (4, wgpu::BindingResource::Sampler(&self.sampler)),
                (5, tex(views.scene_depth)),
                (6, tex(views.white)),
                // The white water's face, drawn into the smoothing's
                // scratch once the smoothing is done with it (encode).
                (7, tex(views.blur)),
                (8, tex(views.within)),
            ],
        );
        let within = group(
            device,
            &self.within_layout,
            &[
                (0, uniform.as_entire_binding()),
                (4, wgpu::BindingResource::Sampler(&self.sampler)),
                (5, tex(views.scene_depth)),
                (6, tex(views.white)),
                (7, tex(views.blur)),
            ],
        );
        Fluid3dFrame {
            instances,
            spheres,
            blur,
            within,
            composite,
        }
    }

    /// Records the depth, thickness, white water and smoothing passes, then
    /// the white water's face and the light within it. Returns the draw calls.
    pub(crate) fn encode(
        &self,
        encoder: &mut crate::Encoder,
        frame: &Fluid3dFrame,
        frame_group: &wgpu::BindGroup,
        views: &Fluid3dViews,
    ) -> u32 {
        // Skipped whole while a pipeline is not ready (gpu/deferred.rs).
        let (Some(depth), Some(thick), Some(white), Some(front), Some(blur), Some(within)) = (
            self.depth.get(),
            self.thick.get(),
            self.white.get(),
            self.front.get(),
            self.blur.get(),
            self.within.get(),
        ) else {
            return 0;
        };
        let far = wgpu::Color {
            r: crate::post::FAR_DEPTH as f64,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        let attachment = |view, clear| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluid 3d depth"),
                color_attachments: &[attachment(views.depth, far)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: views.zbuf,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(crate::frame::projection::DEPTH_CLEAR),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(depth);
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &frame.spheres, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..frame.instances);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluid 3d thickness"),
                color_attachments: &[attachment(views.thick, wgpu::Color::TRANSPARENT)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(thick);
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &frame.spheres, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..frame.instances);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluid 3d white"),
                color_attachments: &[attachment(views.white, wgpu::Color::TRANSPARENT)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(white);
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &frame.spheres, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..frame.instances);
        }
        let [x_depth, y, x, square_smooth, square_blur] = &frame.blur;
        // SAFETY: Every smoothing pass draws a fullscreen triangle covering all pixels.
        let dont_care = wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() });
        for (target, group) in [
            (views.blur, x_depth),
            (views.smooth, y),
            (views.blur, x),
            (views.smooth, y),
            (views.blur, square_smooth),
            (views.smooth, square_blur),
        ] {
            crate::post::fullscreen_pass(
                encoder,
                "fluid 3d smoothing",
                target,
                dont_care,
                Some(blur),
                group,
            );
        }
        // The white water's face: the nearest of its drops, into the
        // smoothing's scratch, which the surface is done with.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluid 3d white front"),
                color_attachments: &[attachment(views.blur, far)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: views.zbuf,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(crate::frame::projection::DEPTH_CLEAR),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(front);
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &frame.spheres, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..frame.instances);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluid 3d within"),
                color_attachments: &[attachment(views.within, wgpu::Color::TRANSPARENT)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(within);
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &frame.within, &[]);
            pass.draw(0..3, 0..1);
        }
        11
    }

    /// Draws the surface into the main pass (group 0: the frame). Returns
    /// the draw calls.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        frame: &Fluid3dFrame,
        marked: bool,
    ) -> u32 {
        let (Some(composite), Some(veil)) = (
            crate::post::reactive::pick(&self.composite, marked),
            crate::post::reactive::pick(&self.veil, marked),
        ) else {
            return 0;
        };
        pass.set_pipeline(composite);
        pass.set_bind_group(1, &frame.composite, &[]);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(veil);
        pass.draw(0..3, 0..1);
        2
    }
}

/// The fluid's and its blur's uniforms for `camera` drawing `screen`
/// pixels, with the look of the frame's first fluid.
fn camera_uniforms(
    first: &Fluid3d,
    camera: &Fluid3dCamera,
    screen: (u32, u32),
) -> (FluidGpu, [BlurGpu; 3]) {
    let (w, h) = (screen.0 as f32, screen.1 as f32);
    let screen_v = [w, h, 1.0 / w.max(1.0), 1.0 / h.max(1.0)];
    let right = camera.view.row(0).truncate();
    let up = camera.view.row(1).truncate();
    // Pixels per metre at view depth 1 (per metre when orthographic).
    let scale = camera.proj.y_axis.y.abs() * h * 0.5;
    let ortho = f32::from(camera.orthographic);
    let gpu = FluidGpu {
        right: right.extend(scale).to_array(),
        up: up.extend(first.reflectivity.max(0.0)).to_array(),
        screen: screen_v,
        look: [
            first.refraction.max(0.0),
            ortho,
            -(1.0 - first.opacity.clamp(0.0, 0.999)).ln(),
            first.radius.max(1e-4),
        ],
        scattered: first.scattered.map_or([0.0; 4], |c| {
            c.clamp(Vec3::ZERO, Vec3::ONE).extend(1.0).to_array()
        }),
    };
    let radius = first.radius.max(1e-4) * first.smoothing.max(0.0);
    let blur = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|dir| BlurGpu {
        dir: [dir[0], dir[1], ortho, MAX_BLUR_PX],
        params: [scale, radius, first.radius.max(1e-4), dir[2]],
        screen: screen_v,
    });
    (gpu, blur)
}

/// The 3D fluid's module after `shared` (`fluid_shared_source`), as the
/// renderer compiles it: the shared shading reads no screen occlusion here.
pub(crate) fn fluid_source(shared: &str) -> String {
    crate::assemble(
        &[shared, wgsl!("fluid3d.wgsl")],
        &[crate::Capability::ScreenAo],
    )
}

/// The 3D fluid's blur module.
pub(crate) const FLUID_BLUR_WGSL: &str = wgsl_library!("fluid3d_blur.wgsl");
