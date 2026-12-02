//! Image-based lighting generated on the GPU with render passes: a
//! procedural sky cubemap with mips, its light's harmonics (sky_sh.rs), its
//! GGX-prefiltered levels in the reflection atlas's environment layer
//! (reflection_atlas.rs) and the split-sum BRDF LUT.
//!
//! The generator is made once per renderer and keeps its pipelines, its
//! textures and their bind groups: a new sky (a day-night cycle moving the
//! sun) rewrites one uniform buffer and re-records the passes into the same
//! textures, and the BRDF LUT, which does not depend on the sky, is drawn
//! once. Every regeneration draws the same passes as the first.
//!
//! A cooked environment map ([`IblGenerator::generate_map`]) takes the sky's
//! place: its level 0 is copied, turned and scaled, into the sky cube (its
//! lower mips downsampled as for the sky), its prefiltered levels into the
//! atlas's levels at their roughness, and its harmonics, turned, are the
//! sky's.

use crate::HDR_FORMAT;
use crate::atmosphere::SkyLook;
use crate::deferred::Deferred;
use crate::reflection_atlas::{AtlasLayers, CONTENT, level_roughness, level_samples};
use glam::Vec3;
pub use og_render_data::ibl::*;

mod bake;
mod probe_filter;

pub(crate) use probe_filter::ProbeFilter;

pub const SKY_SIZE: u32 = 256;
const LUT_SIZE: u32 = 256;
/// Uniform slots: one per pass, a multiple of the 256-byte dynamic offset
/// alignment that holds [`Params`].
const SLOT: u64 = 1024;
/// The most levels an atlas layer has (reflection_atlas.rs MAX_SIZE).
const MAX_LEVELS: usize = 8;

/// The generator's pipelines, by index (`IblGenerator::new`).
const SKY: usize = 0;
const DOWN: usize = 1;
const PREFILTER: usize = 2;
const LUT: usize = 3;
const ENV_COPY: usize = 4;
const PROBE_COPY: usize = 5;
const EQUIRECT: usize = 6;
const SKY_SH: usize = 7;
const OCT_PREFILTER: usize = 8;
const OCT_ENV_COPY: usize = 9;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    face: u32,
    roughness: f32,
    sample_count: u32,
    source_size: f32,
    /// An atlas level drawn: its side and the map's share of it.
    oct: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    /// The look (`SkyLook::gpu`); zenith.w 0 is the built-in sky.
    look: [[f32; 4]; 5],
    /// A cooked map's turn (cos, sin), scale and blended map's weight;
    /// unused by the sky's passes.
    env: [f32; 4],
    /// The physical sky's block (`PhysicalAtmosphere::gpu`; zero: the
    /// gradient or the built-in sky).
    scatter: [[f32; 4]; crate::sky_physical::SCATTER_VEC4S],
    /// The moon the physical sky scatters: towards it, then its light
    /// (`SkyLook::moon_light`; zero: none).
    moon: [[f32; 4]; 2],
}

const _: () = assert!(std::mem::size_of::<Params>() as u64 <= SLOT);

impl Params {
    /// The parameters of no pass in particular, reading a source of
    /// `source_size` texels a face.
    fn of(source_size: u32) -> Params {
        Params {
            face: 0,
            roughness: 0.0,
            sample_count: 0,
            source_size: source_size as f32,
            oct: [0.0; 4],
            sun_dir: [0.0; 4],
            sun_color: [0.0; 4],
            look: [[0.0; 4]; 5],
            env: [0.0; 4],
            scatter: [[0.0; 4]; crate::sky_physical::SCATTER_VEC4S],
            moon: [[0.0; 4]; 2],
        }
    }

    /// `self` drawing level `level` of an atlas layer of side `size` and
    /// `levels` levels, GGX-filtered from its source with up to `samples`
    /// samples a texel.
    fn level(self, level: u32, levels: u32, size: u32, samples: u32) -> Params {
        Params {
            roughness: level_roughness(level, levels),
            sample_count: level_samples(level, levels, samples),
            oct: [(size >> level) as f32, CONTENT, 0.0, 0.0],
            ..self
        }
    }
}

/// The generator's module: its passes, the visibility and the sheen its
/// BRDF table integrates, and the physical sky's functions.
pub(crate) fn ibl_source() -> String {
    format!(
        "{}{}{IBL_WGSL}{SHEEN_WGSL}{}",
        crate::LIBRARY_WGSL,
        crate::GGX_WGSL,
        crate::sky_physical::sky_scatter_wgsl("params.scatter")
    )
}

/// The views the frame and the sky pass bind.
pub struct Ibl {
    /// The sky itself (full mip chain): the background the sky pass draws.
    pub sky: wgpu::TextureView,
    pub brdf_lut: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

pub(crate) fn cube_texture(
    device: &wgpu::Device,
    label: &str,
    size: u32,
    mips: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        // Copies: a probe's prefiltered cube read back (probes.rs).
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        // Bound as a cube (WebGPU compatibility mode infers `2d-array` for six layers).
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
    })
}

fn cube_view(tex: &wgpu::Texture, label: &str) -> wgpu::TextureView {
    tex.create_view(&wgpu::TextureViewDescriptor {
        label: Some(label),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

fn cube_view_mips(
    tex: &wgpu::Texture,
    label: &str,
    base_mip: u32,
    count: u32,
) -> wgpu::TextureView {
    tex.create_view(&wgpu::TextureViewDescriptor {
        label: Some(label),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: base_mip,
        mip_level_count: Some(count),
        ..Default::default()
    })
}

fn face_view(tex: &wgpu::Texture, face: u32, mip: u32) -> wgpu::TextureView {
    tex.create_view(&wgpu::TextureViewDescriptor {
        label: Some("ibl face"),
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

/// What one pass draws: its target, pipeline, the source it samples and
/// its parameters (all but the sky's, which every pass shares).
struct Pass {
    target: wgpu::TextureView,
    pipeline: usize,
    group: wgpu::BindGroup,
    face: u32,
}

/// The IBL generator: made once, regenerates for every new sky.
pub struct IblGenerator {
    /// Made on first use ([`IblGenerator::warm`]).
    pipelines: Vec<Deferred<wgpu::RenderPipeline>>,
    layout: wgpu::BindGroupLayout,
    /// The sky mips' level count (the downsample passes follow the sky's).
    sky_mips: u32,
    params: wgpu::Buffer,
    /// The sky's faces, then its lower mips.
    passes: Vec<Pass>,
    /// What reads the whole sky cube: its harmonics and its prefilter.
    sky_group: wgpu::BindGroup,
    lut_pass: Pass,
    lut_drawn: bool,
    /// The environment's harmonics (sky_sh.rs), which each frame copies
    /// into the probe buffer.
    pub sh: crate::sky_sh::SkySh,
    /// Kept alive for the bind groups and views.
    _textures: Vec<wgpu::Texture>,
    views: Ibl,
    /// Binding 4's placeholder for every pass but an equirect bake's.
    flat: wgpu::TextureView,
}

impl IblGenerator {
    /// Whether every pipeline is ready (asked for when not yet): a bake
    /// waits for them (gpu/deferred.rs). Every one is asked, so all
    /// compile side by side.
    pub(crate) fn ready(&self) -> bool {
        self.pipelines
            .iter()
            .filter(|p| p.ready().is_none())
            .count()
            == 0
    }

    /// Makes one pipeline not yet made; false when all are
    /// ([`crate::Renderer::warm`]).
    pub(crate) fn warm(&self) -> bool {
        self.pipelines.iter().any(crate::deferred::Warm::warm)
    }

    /// GPU bytes of its cubes.
    pub(crate) fn bytes(&self) -> u64 {
        self._textures
            .iter()
            .chain([&self.sh.texture])
            .map(crate::gpu::texture::texture_bytes)
            .sum()
    }
}

/// Records `draws` (target, pipeline, group, dynamic offset), each its own
/// render pass.
fn record<'a>(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: &[Deferred<wgpu::RenderPipeline>],
    draws: impl IntoIterator<Item = (&'a wgpu::TextureView, usize, &'a wgpu::BindGroup, u32)>,
) {
    for (target, pipeline, group, offset) in draws {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ibl pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipelines[pipeline].wait());
        pass.set_bind_group(0, group, &[offset]);
        pass.draw(0..3, 0..1);
    }
}

impl IblGenerator {
    pub fn new(device: &wgpu::Device) -> IblGenerator {
        // Parsed when its first pipeline is made: each pipeline is made
        // on first use, so a frame compiles only the passes it runs.
        let shader = crate::deferred::module(device, "ibl", ibl_source());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ibl sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let cube_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ibl layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<Params>() as u64
                        ),
                    },
                    count: None,
                },
                cube_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The map blended towards (`EnvironmentBlend`; the source
                // again elsewhere).
                cube_entry(3),
                // An uncooked environment's equirectangular image
                // (`bake_equirect`; a placeholder elsewhere).
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ibl pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make_pipeline = |entry: &'static str, format: wgpu::TextureFormat| {
            let (device, pipeline_layout, shader) =
                (device.clone(), pipeline_layout.clone(), shader.clone());
            Deferred::anywhere(move || {
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(entry),
                        layout: Some(&pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &shader,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &shader,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        let pipelines = vec![
            make_pipeline("fs_sky", HDR_FORMAT),
            make_pipeline("fs_downsample", HDR_FORMAT),
            make_pipeline("fs_prefilter", HDR_FORMAT),
            make_pipeline("fs_brdf_lut", HDR_FORMAT),
            make_pipeline("fs_env_copy", HDR_FORMAT),
            make_pipeline("fs_probe_copy", HDR_FORMAT),
            make_pipeline("fs_equirect", HDR_FORMAT),
            make_pipeline("fs_sky_sh", crate::sky_sh::FORMAT),
            make_pipeline("fs_oct_prefilter", HDR_FORMAT),
            make_pipeline("fs_oct_env_copy", HDR_FORMAT),
        ];
        // The environment's first bake's (the sky, its harmonics and
        // prefilter, the LUT) compile side by side on the compile workers
        // (deferred.rs) while the renderer sets up; the rest are made when
        // first used.
        #[cfg(not(target_arch = "wasm32"))]
        for p in [SKY, DOWN, LUT, SKY_SH, OCT_PREFILTER] {
            crate::deferred::Start::start(&pipelines[p]);
        }

        let sky_mips = SKY_SIZE.ilog2() + 1;
        let sky = cube_texture(device, "sky", SKY_SIZE, sky_mips);
        let lut = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("brdf lut"),
            size: wgpu::Extent3d {
                width: LUT_SIZE,
                height: LUT_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let count = 6 * sky_mips as usize + 1 + MAX_LEVELS + 1;
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("ibl params"),
                size: SLOT * count as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        // binding 4's placeholder: never a pass's target (the LUT's own
        // pass would read and write it at once).
        let placeholder = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ibl equirect placeholder"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let flat = placeholder.create_view(&Default::default());
        // The passes that sample no cube bind a placeholder one: a cube of
        // one texel, never a target.
        let empty = cube_texture(device, "ibl placeholder cube", 1, 1);
        let dummy = cube_view(&empty, "dummy");
        let group = |source: &wgpu::TextureView| -> wgpu::BindGroup {
            Self::group_over(device, &layout, &params, &sampler, source, source, &flat)
        };
        let pass = |target, pipeline, group, face| Pass {
            target,
            pipeline,
            group,
            face,
        };
        let mut passes = Vec::new();
        for face in 0..6 {
            passes.push(pass(face_view(&sky, face, 0), SKY, group(&dummy), face));
        }
        // Sky mips: each level samples the one above through a view restricted to it.
        for mip in 1..sky_mips {
            let above = cube_view_mips(&sky, "sky above", mip - 1, 1);
            for face in 0..6 {
                passes.push(pass(face_view(&sky, face, mip), DOWN, group(&above), face));
            }
        }
        let sky_group = group(&cube_view(&sky, "sky"));
        let lut_pass = pass(lut.create_view(&Default::default()), LUT, group(&dummy), 0);
        let views = Ibl {
            sky: cube_view(&sky, "sky"),
            brdf_lut: lut.create_view(&Default::default()),
            sampler,
        };
        IblGenerator {
            pipelines,
            layout,
            sky_mips,
            params,
            passes,
            sky_group,
            lut_pass,
            lut_drawn: false,
            sh: crate::sky_sh::SkySh::new(device, "sky harmonics"),
            _textures: vec![sky, lut, placeholder, empty],
            views,
            flat,
        }
    }

    /// A group of the generator's layout over `params`: `source` the cube
    /// read, `blend` the map blended towards, `flat` the equirect image.
    fn group_over(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        params: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        source: &wgpu::TextureView,
        blend: &wgpu::TextureView,
        flat: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ibl bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: params,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(blend),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(flat),
                },
            ],
        })
    }

    /// The views the frame binds (the same textures after every regeneration).
    pub fn views(&self) -> &Ibl {
        &self.views
    }

    /// Writes `params` into the uniform's slots, in order.
    fn write_params(&self, queue: &wgpu::Queue, params: &[Params]) {
        let mut bytes = vec![0u8; SLOT as usize * params.len()];
        for (i, p) in params.iter().enumerate() {
            let at = i * SLOT as usize;
            bytes[at..at + std::mem::size_of::<Params>()].copy_from_slice(bytemuck::bytes_of(p));
        }
        crate::traffic::write_buffer(queue, &self.params, 0, &bytes);
    }

    /// Draws the sky of `sun_dir`, `sun_color` and `look` (`None`: the
    /// built-in sky), its harmonics and its prefiltered levels into the
    /// atlas's environment layer.
    pub fn generate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &AtlasLayers,
        sun_dir: Vec3,
        sun_color: Vec3,
        look: Option<&SkyLook>,
    ) {
        let scatter = look
            .and_then(|l| l.physical.as_ref())
            .map_or([[0.0; 4]; crate::sky_physical::SCATTER_VEC4S], |p| p.gpu());
        let moon = look.map_or([[0.0; 4]; 2], |l| {
            [
                l.moon_toward(sun_dir).extend(0.0).to_array(),
                l.moon_light().extend(0.0).to_array(),
            ]
        });
        let look = look.map_or([[0.0; 4]; 5], |l| l.gpu(true, sun_color));
        let base = Params {
            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
            sun_color: [sun_color.x, sun_color.y, sun_color.z, 0.0],
            look,
            scatter,
            moon,
            ..Params::of(SKY_SIZE)
        };
        let levels = atlas.levels();
        let lut = (!self.lut_drawn).then_some(&self.lut_pass);
        // The sky's faces and mips, its harmonics, its levels, the LUT.
        let mut params: Vec<Params> = self
            .passes
            .iter()
            .map(|p| Params {
                face: p.face,
                ..base
            })
            .collect();
        params.push(base);
        params.extend((0..levels).map(|level| base.level(level, levels, atlas.size, 128)));
        params.extend(lut.map(|_| base));
        self.write_params(queue, &params);
        let layer = atlas.layer(0);
        let draws = self
            .passes
            .iter()
            .map(|p| (&p.target, p.pipeline, &p.group))
            .chain([(&self.sh.target, SKY_SH, &self.sky_group)])
            .chain(layer.iter().map(|t| (t, OCT_PREFILTER, &self.sky_group)))
            .chain(lut.map(|p| (&p.target, p.pipeline, &p.group)))
            .enumerate()
            .map(|(i, (t, p, g))| (t, p, g, (i as u64 * SLOT) as u32));
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ibl") });
        record(&mut encoder, &self.pipelines, draws);
        queue.submit(Some(encoder.finish()));
        self.lut_drawn = true;
    }

    /// Fills the environment from a cooked environment map instead of the
    /// sky: `map` (a cube view of its [`crate::ENVIRONMENT_MAP_LEVELS`]
    /// levels) turned by `rotation` radians about +y, level 0 into the sky
    /// cube scaled by `background` (its mips downsampled as for the sky),
    /// its levels into the atlas's environment layer at each level's
    /// roughness, and `irradiance` (the map's harmonics) turned as the
    /// sky's harmonics.
    /// `blend`: a second map and its weight (0..1), mixed into every
    /// level as the light and background blend (its harmonics already
    /// mixed into `irradiance` by the caller).
    #[allow(clippy::too_many_arguments)]
    pub fn generate_map(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &AtlasLayers,
        map: &wgpu::TextureView,
        blend: Option<(&wgpu::TextureView, f32)>,
        irradiance: &[[f32; 3]; 9],
        rotation: f32,
        background: f32,
    ) {
        let (to, weight) = blend.unwrap_or((map, 0.0));
        let group = Self::group_over(
            device,
            &self.layout,
            &self.params,
            &self.views.sampler,
            map,
            to,
            &self.flat,
        );
        let turn = |scale: f32| [rotation.cos(), rotation.sin(), scale, weight];
        let base = Params::of(0);
        // The sky's faces from the map, its mips as the sky's, the
        // atlas's levels from the map's.
        let down = 6 * (self.sky_mips as usize - 1);
        let levels = atlas.levels();
        let lut = (!self.lut_drawn).then_some(&self.lut_pass);
        let mut params: Vec<Params> = (0..6)
            .map(|face| Params {
                face,
                env: turn(background),
                ..base
            })
            .collect();
        params.extend(self.passes[6..6 + down].iter().map(|p| Params {
            face: p.face,
            ..base
        }));
        params.extend((0..levels).map(|level| Params {
            roughness: prefilter_lod(level_roughness(level, levels)),
            oct: [(atlas.size >> level) as f32, CONTENT, 0.0, 0.0],
            env: turn(1.0),
            ..base
        }));
        params.extend(lut.map(|_| base));
        self.write_params(queue, &params);
        let layer = atlas.layer(0);
        let draws = self.passes[..6]
            .iter()
            .map(|p| (&p.target, ENV_COPY, &group))
            .chain(
                self.passes[6..6 + down]
                    .iter()
                    .map(|p| (&p.target, p.pipeline, &p.group)),
            )
            .chain(layer.iter().map(|t| (t, OCT_ENV_COPY, &group)))
            .chain(lut.map(|p| (&p.target, p.pipeline, &p.group)))
            .enumerate()
            .map(|(i, (t, p, g))| (t, p, g, (i as u64 * SLOT) as u32));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ibl from a map"),
        });
        record(&mut encoder, &self.pipelines, draws);
        queue.submit(Some(encoder.finish()));
        self.sh
            .write(queue, &crate::sky_sh::turned(irradiance, rotation));
        self.lut_drawn = true;
    }

    /// Copies cooked environment map `map` (unturned, unscaled) into atlas
    /// layer `layer`'s levels at their roughness: a reflection probe that
    /// brings its bake (probes.rs).
    pub(crate) fn copy_map(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        map: &wgpu::TextureView,
        atlas: &AtlasLayers,
        layer: u32,
    ) {
        let levels = atlas.levels();
        let params: Vec<Params> = (0..levels)
            .map(|level| Params {
                roughness: prefilter_lod(level_roughness(level, levels)),
                oct: [(atlas.size >> level) as f32, CONTENT, 0.0, 0.0],
                env: [1.0, 0.0, 1.0, 0.0],
                ..Params::of(0)
            })
            .collect();
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("probe map copy params"),
                size: SLOT * params.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut bytes = vec![0u8; SLOT as usize * params.len()];
        for (i, p) in params.iter().enumerate() {
            let at = i * SLOT as usize;
            bytes[at..at + std::mem::size_of::<Params>()].copy_from_slice(bytemuck::bytes_of(p));
        }
        crate::traffic::write_buffer(queue, &buffer, 0, &bytes);
        let group = Self::group_over(
            device,
            &self.layout,
            &buffer,
            &self.views.sampler,
            map,
            map,
            &self.flat,
        );
        let draws = atlas
            .layer(layer)
            .iter()
            .enumerate()
            .map(|(i, t)| (t, OCT_ENV_COPY, &group, (i as u64 * SLOT) as u32));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("probe map copy"),
        });
        record(&mut encoder, &self.pipelines, draws);
        queue.submit(Some(encoder.finish()));
    }
}

/// The IBL generator's module (`crate::shaders` validates it).
pub(crate) const IBL_WGSL: &str = wgsl!("ibl.wgsl");

/// The GGX samples a texel of prefiltered level `mip` takes: one for level
/// 0, whose roughness 0 sends every sample along the texel's own direction
/// (a copy of the radiance's level 0); else up to `samples`, fewer for a
/// smooth level (twice its roughness of them, at least a quarter): each
/// sample reads the radiance at the level of its own solid angle
/// (`fs_prefilter`'s filtered importance sampling), so a narrow lobe's few
/// samples cover it as smoothly as many cover a wide one.
pub(crate) fn prefilter_samples(mip: u32, samples: u32) -> u32 {
    if mip == 0 {
        return 1;
    }
    let scaled = (2.0 * prefilter_roughness(mip) * samples as f32).round() as u32;
    scaled.clamp((samples / 4).max(1), samples)
}
