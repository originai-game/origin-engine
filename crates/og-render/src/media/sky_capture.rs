//! The live sky (`docs/design.md` §2.6): the image-based light and the
//! reflections' fallback (SSR's misses, surfaces outside every probe)
//! follow a procedural sky as it moves (drifting and flashing clouds, an
//! aurora, a fast day-night), not only when its sun steps.
//!
//! Unreal's real-time sky light capture, ported: while the background is
//! the per-pixel sky (`Background::Procedural`, `sky.wgsl`'s
//! `fs_sky_look`), the sky is drawn from the camera into a
//! [`CAPTURE_SIZE`]² cube with the same shader and the frame's uniform
//! under each face camera (stars off), then filtered as a reflection
//! probe is (`ibl.rs`'s probe filter: the mip chain, the harmonics and
//! the GGX-prefiltered levels of an atlas layer) into a layer and
//! harmonics of its own, and copied into the reflection atlas's
//! environment layer and the environment's harmonics (and the probe
//! buffer's header) when they are complete, so a frame never samples a
//! half-made sky and no binding is added. The work
//! completes in the current frame by default: delayed daylight otherwise
//! keeps terrain bright after sunset while the visible sky has darkened.
//! Low quality may spread it over [`STEPS`] frames, trading lighting
//! latency for peak GPU cost. The first capture always completes at once.
//!
//! Clouds use the current clear sky's ambient, not the previous capture,
//! so their lighting does not feed back into itself.

use crate::frame::FrameUniform;
use crate::ibl::{IblGenerator, ProbeFilter};
use crate::reflection_atlas::AtlasLayers;
use crate::scene::Camera;
use crate::sky_sh::SkySh;
use crate::{Encoder, HDR_FORMAT};
use std::ops::Range;

/// The face size of the capture: its sky shader is drawn over six of
/// them whenever it is due.
pub(crate) const CAPTURE_SIZE: u32 = 128;
/// How often drifting clouds are captured again, in seconds of the scene's
/// clock: each time spread over [`STEPS`] frames (a face a frame, then the
/// filter), so a moving deck costs one face's march a frame at most
/// instead of six every few ticks.
const CLOUD_REFRESH_SECONDS: f32 = 1.0;
/// The frames one capture is spread over (6 single-face capture frames from
/// one frozen snapshot + 6 filter frames + 1 copy frame).
pub(crate) const STEPS: usize = 13;

/// What one step draws: capture faces, the filter's passes, and whether
/// it copies the filtered layer and harmonics into the bound ones.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    pub faces: Range<u32>,
    pub filter: Range<usize>,
    pub copy: bool,
}

/// Step `k` of a capture whose radiance has `mips` levels and whose atlas
/// layer `levels` (`None`: every step at once). The filter's passes are
/// the probe filter's with harmonics: 6 copies, 6 per lower level, the
/// harmonics, one per atlas level ([`ProbeFilter::len`]).
pub(crate) fn step(k: Option<usize>, mips: u32, levels: u32) -> Step {
    let p = 6 * mips as usize + 1;
    let all = p + levels as usize;
    let s = |faces: Range<u32>, filter: Range<usize>, copy| Step {
        faces,
        filter,
        copy,
    };
    match k {
        None => s(0..6, 0..all, true),
        // Capture 1 face per frame using the single snapshot written into
        // `self.uniforms` at step 0, avoiding both 6-face GPU spikes and
        // temporal seams across cube edges.
        Some(f @ 0..=5) => s(f as u32..f as u32 + 1, 0..0, false),
        // Mip chain (6 copies + downsamples).
        Some(6) => s(0..0, 0..6 * mips as usize, false),
        // The harmonics.
        Some(7) => s(0..0, 6 * mips as usize..p, false),
        // The atlas levels by their GGX samples (reflection_atlas.rs
        // `level_samples`): level 0 (one sample a texel) with level 1, then
        // level 2 alone, the smaller ones together.
        Some(8) => s(0..0, p..(p + 2).min(all), false),
        Some(9) => s(0..0, (p + 2).min(all)..(p + 3).min(all), false),
        Some(10) => s(0..0, (p + 3).min(all)..all, false),
        Some(11) => s(0..0, 0..0, false),
        Some(_) => s(0..0, 0..0, true),
    }
}

/// The live sky's capture, filters and schedule.
pub(crate) struct SkyCapture {
    /// The faces' pipeline (`fs_sky_look`, the whole sky with its clouds'
    /// march): compiling on a worker from the frame that makes the
    /// capture, beside the frame's other work and compiles, until the
    /// frame's live sky pass draws with it.
    pipeline: crate::deferred::Deferred<wgpu::RenderPipeline>,
    faces: [wgpu::TextureView; 6],
    /// The layer and harmonics the filter fills, copied into the atlas's
    /// environment layer and the environment's harmonics when complete.
    layer: AtlasLayers,
    sh: SkySh,
    filter: ProbeFilter,
    mips: u32,
    /// The faces' frame uniforms, `stride` apart.
    uniforms: wgpu::Buffer,
    stride: u64,
    /// The next step (`None`: all at once, the next frame); a cell, as the
    /// frame's passes record with the renderer shared.
    next: std::cell::Cell<Option<usize>>,
    /// A clear sky depends on its atmosphere and viewer, not the clock.
    clear_key: std::cell::RefCell<Vec<u8>>,
    /// Clock seconds of the last captured live sky snapshot (skips redundant
    /// cloud captures while paused).
    last_seconds: std::cell::Cell<f32>,
    complete: std::cell::Cell<bool>,
    active: std::cell::Cell<bool>,
    _textures: [wgpu::Texture; 2],
}

impl SkyCapture {
    /// The capture for an atlas of side `atlas_size`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ibl: &IblGenerator,
        atlas_size: u32,
        layouts: [&wgpu::BindGroupLayout; 2],
        off: crate::pipeline_features::Features,
    ) -> SkyCapture {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("live sky"),
            bind_group_layouts: &[Some(layouts[0]), Some(layouts[1])],
            immediate_size: 0,
        });
        let pipeline = {
            let device = device.clone();
            crate::deferred::Deferred::anywhere(move || {
                crate::deferred::note(|| "live sky vs_sky/fs_sky_look".into());
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("live sky"),
                        source: wgpu::ShaderSource::Wgsl(
                            off.leave_out(super::sky::sky_source()).into(),
                        ),
                    },
                );
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("live sky"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_sky"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_sky_look"),
                            compilation_options: wgpu::PipelineCompilationOptions {
                                constants: &[("LIVE_SKY_CAPTURE", 1.0)],
                                ..Default::default()
                            },
                            targets: &[Some(wgpu::ColorTargetState {
                                format: HDR_FORMAT,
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
        crate::deferred::Start::start(&pipeline);
        let capture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("live sky capture"),
            size: wgpu::Extent3d {
                width: CAPTURE_SIZE,
                height: CAPTURE_SIZE,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            // Bound as a cube (WebGPU compatibility mode infers `2d-array` for six layers).
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
        });
        let mips = CAPTURE_SIZE.ilog2() + 1;
        let radiance = crate::ibl::cube_texture(device, "live sky radiance", CAPTURE_SIZE, mips);
        let layer = AtlasLayers::new(device, "live sky layer", 1, atlas_size);
        let sh = SkySh::new(device, "live sky harmonics");
        let filter = ibl.probe_filter(
            device,
            queue,
            &capture,
            &radiance,
            Some(&sh.target),
            CAPTURE_SIZE,
            (layer.size, layer.levels()),
        );
        debug_assert_eq!(filter.len(), step(None, mips, layer.levels()).filter.end);
        let faces = std::array::from_fn(|face| {
            capture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("live sky face"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: face as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let stride = (std::mem::size_of::<FrameUniform>() as u64)
            .next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as u64);
        let uniforms = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("live sky frames"),
                size: stride * 6,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        SkyCapture {
            pipeline,
            faces,
            layer,
            sh,
            filter,
            mips,
            uniforms,
            stride,
            next: std::cell::Cell::new(None),
            clear_key: std::cell::RefCell::new(Vec::new()),
            last_seconds: std::cell::Cell::new(f32::NAN),
            complete: std::cell::Cell::new(false),
            active: std::cell::Cell::new(true),
            _textures: [capture, radiance],
        }
    }

    /// GPU bytes of its cubes and its layer.
    pub(crate) fn bytes(&self) -> u64 {
        use crate::gpu::texture::texture_bytes;
        self._textures
            .iter()
            .chain([&self.layer.texture, &self.sh.texture])
            .map(texture_bytes)
            .sum()
    }

    /// Draws every step at once the next frame (a new sky, or the bound
    /// cubes regenerated under it).
    pub fn restart(&mut self) {
        self.next.set(None);
        self.last_seconds.set(f32::NAN);
        self.complete.set(false);
        self.active.set(true);
    }

    pub fn active(&self) -> bool {
        self.active.get()
    }

    /// Whether its pipeline and `ibl`'s filter's are ready: until they
    /// are, the live sky records no step (gpu/deferred.rs).
    pub fn ready(&self, ibl: &IblGenerator) -> bool {
        self.pipeline.ready().is_some() & ibl.ready()
    }

    /// This frame's step.
    pub fn due(&self) -> Step {
        step(self.next.get(), self.mips, self.layer.levels())
    }

    /// Writes one coherent snapshot for every face when a capture is due.
    /// A sky that changed (sun, weather, flash, altitude in 10 m bands or,
    /// under clouds, large horizontal travel), an aurora (it evolves
    /// rapidly) and a first capture are captured whole at once, unless the
    /// quality slices every capture (`sliced`); clouds that only drift are
    /// captured again every [`CLOUD_REFRESH_SECONDS`] of the clock
    /// (never while it is paused), sliced over [`STEPS`] frames, each
    /// slice from the one snapshot taken at its start.
    pub fn write(
        &self,
        queue: &wgpu::Queue,
        base: &FrameUniform,
        camera: &Camera,
        sliced: bool,
        scale: f32,
    ) {
        let mut atmosphere = base.atmosphere;
        let clouds_on = crate::clouds::on(&atmosphere.clouds);
        let aurora_on = atmosphere.aurora[0][1] > 0.5;
        let seconds = atmosphere.time[0];
        atmosphere.time = [0.0; 4];
        if clouds_on {
            crate::clouds::still(&mut atmosphere.clouds);
        }
        let mut key = bytemuck::bytes_of(&atmosphere).to_vec();
        if clouds_on {
            let wx =
                ((f64::from(base.view_pos[0]) + f64::from(base.origin[0])) / 250.0).floor() as i64;
            let wy =
                ((f64::from(base.view_pos[1]) + f64::from(base.origin[1])) / 10.0).floor() as i64;
            let wz =
                ((f64::from(base.view_pos[2]) + f64::from(base.origin[2])) / 250.0).floor() as i64;
            key.extend_from_slice(&wx.to_le_bytes());
            key.extend_from_slice(&wy.to_le_bytes());
            key.extend_from_slice(&wz.to_le_bytes());
        } else if base.env_dome[0][3] > 0.0 {
            // A ground-projected map is looked up from where the eye is.
            key.extend_from_slice(bytemuck::bytes_of(&base.view_pos));
            key.extend_from_slice(bytemuck::bytes_of(&base.origin));
        } else {
            // A clear sky reads the eye's height alone: the physical sky's
            // altitude and the height fog's in 10 m bands, the depth the
            // water's light falls off with (underwater fog) in finer ones.
            let band = if atmosphere.fog_color[3] > 1.5 {
                0.5
            } else {
                10.0
            };
            let y =
                ((f64::from(base.view_pos[1]) + f64::from(base.origin[1])) / band).floor() as i64;
            key.extend_from_slice(&y.to_le_bytes());
        }
        let changed = *self.clear_key.borrow() != key;
        // NaN after a restart: due.
        let since = seconds - self.last_seconds.get();
        let cloud_due = clouds_on && (since.is_nan() || since >= CLOUD_REFRESH_SECONDS);
        let urgent = aurora_on || changed || !self.complete.get();
        if urgent && !sliced {
            self.next.set(None);
        } else if !matches!(self.next.get(), None | Some(0)) {
            // Mid-way through a sliced capture: it keeps its snapshot.
            return;
        }
        self.active.set(urgent || cloud_due);
        if !self.active.get() {
            return;
        }
        *self.clear_key.borrow_mut() = key;
        self.last_seconds.set(seconds);
        let frames = crate::probes::face_frames(camera, camera.position, camera.far);
        let mut bytes = vec![0u8; (self.stride * 6) as usize];
        let size = std::mem::size_of::<FrameUniform>();
        for face in 0u32..6u32 {
            let mut u = crate::probes::face_uniform(base, &frames[face as usize], camera.position);
            // The source of sky_mean must be incident sky light. Applying
            // camera fog here would light the fog from its own previous
            // capture, then attenuate the result again on every refresh.
            u.atmosphere.fog_color[3] = 0.0;
            // No stars: they would only add noise to the light.
            u.view_up[3] = 0.0;
            u.atmosphere.sky[2][3] = 0.0;
            u.exposure = [scale, 1.0 / scale, 1.0 / scale, 0.0];
            crate::clouds::for_capture(&mut u.atmosphere.clouds);
            let at = face as usize * self.stride as usize;
            bytes[at..at + size].copy_from_slice(bytemuck::bytes_of(&u));
        }
        crate::traffic::write_buffer(queue, &self.uniforms, 0, &bytes);
    }

    /// Records this frame's step: its faces (each with `frame(uniform)`,
    /// the frame group over the face's uniform, and the sky group), its
    /// filter passes and its copy into the `atlas`'s environment layer,
    /// `ibl`'s harmonics and the probe buffer `probes`' header; then moves
    /// to the next.
    pub fn record(
        &self,
        encoder: &mut Encoder,
        ibl: &IblGenerator,
        (atlas, probes): (&AtlasLayers, &wgpu::Buffer),
        frame: impl Fn(wgpu::BindingResource) -> wgpu::BindGroup,
        sky_group: &wgpu::BindGroup,
    ) {
        let Step {
            faces,
            filter,
            copy,
        } = self.due();
        for face in faces {
            let group = frame(wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.uniforms,
                offset: self.stride * face as u64,
                size: wgpu::BufferSize::new(std::mem::size_of::<FrameUniform>() as u64),
            }));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("live sky face"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.faces[face as usize],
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
            pass.set_pipeline(self.pipeline.wait());
            pass.set_bind_group(0, &group, &[]);
            pass.set_bind_group(1, sky_group, &[]);
            pass.draw(0..3, 0..1);
        }
        ibl.record_filter_range(encoder, &self.filter, filter, self.layer.layer(0));
        if copy {
            self.complete.set(true);
            self.layer.copy_layer(encoder, 0, atlas, 0);
            self.sh.copy_into(encoder, &ibl.sh);
            self.sh.publish(encoder, probes);
        }
        self.next
            .set(Some(self.next.get().map_or(0, |k| (k + 1) % STEPS)));
    }
}
