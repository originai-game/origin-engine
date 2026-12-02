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
//! probe is (`ibl.rs`'s probe filter: the mip chain, the irradiance
//! convolution and the GGX-prefiltered levels, the latter at the bound
//! cube's [`crate::ibl::PREFILTER_SIZE`]) into cubes of its own, and
//! copied into the cubes the frame binds when they are complete, so a
//! frame never samples a half-made sky and no binding is added. The work
//! completes in the current frame by default: delayed daylight otherwise
//! keeps terrain bright after sunset while the visible sky has darkened.
//! Low quality may spread it over [`STEPS`] frames, trading lighting
//! latency for peak GPU cost. The first capture always completes at once.
//!
//! Clouds use the current clear sky's ambient, not the previous capture,
//! so their lighting does not feed back into itself.

use crate::frame::FrameUniform;
use crate::ibl::{IblGenerator, PREFILTER_MIPS, ProbeFilter};
use crate::scene::Camera;
use crate::{Encoder, HDR_FORMAT};
use std::ops::Range;

/// The face size of the capture: its sky shader is drawn over six of
/// them whenever it is due (every fourth tick under moving clouds), so it
/// stays a quarter of the prefiltered cube's level 0, which is resampled
/// from it.
pub(crate) const CAPTURE_SIZE: u32 = 128;
/// The frames one capture is spread over (6 single-face capture frames from
/// one frozen snapshot + 6 filter frames + 1 copy frame).
pub(crate) const STEPS: usize = 13;

/// What one step draws: capture faces, the filter's passes, and whether
/// it copies the filtered cubes into the bound ones.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    pub faces: Range<u32>,
    pub filter: Range<usize>,
    pub copy: bool,
}

/// Step `k` of a capture whose radiance has `mips` levels (`None`: every
/// step at once). The filter's passes are the probe filter's with
/// irradiance: 6 copies, 6 per lower level, 6 irradiance, 6 per
/// prefiltered level ([`ProbeFilter::len`]).
pub(crate) fn step(k: Option<usize>, mips: u32) -> Step {
    const { assert!(PREFILTER_MIPS >= 3) };
    let p = 6 * (mips as usize + 1);
    let all = p + 6 * PREFILTER_MIPS as usize;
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
        // Irradiance convolution (6 faces).
        Some(7) => s(0..0, 6 * mips as usize..p, false),
        // The prefiltered levels by their GGX samples (`prefilter_samples`):
        // level 0 (one sample a texel) with half of level 1, the other half
        // of level 1, level 2 alone, the four smallest together.
        Some(8) => s(0..0, p..p + 9, false),
        Some(9) => s(0..0, p + 9..p + 12, false),
        Some(10) => s(0..0, p + 12..p + 18, false),
        Some(11) => s(0..0, p + 18..all, false),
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
    irradiance: wgpu::Texture,
    prefiltered: wgpu::Texture,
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
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ibl: &IblGenerator,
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
                            compilation_options: Default::default(),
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
        let irradiance =
            crate::ibl::cube_texture(device, "live sky irradiance", ibl.bound().0.width(), 1);
        let prefiltered = crate::ibl::cube_texture(
            device,
            "live sky prefiltered",
            ibl.bound().1.width(),
            PREFILTER_MIPS,
        );
        let filter = ibl.probe_filter(
            device,
            queue,
            &capture,
            &radiance,
            Some(&irradiance),
            &prefiltered,
            CAPTURE_SIZE,
        );
        debug_assert_eq!(filter.len(), step(None, mips).filter.end);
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
            irradiance,
            prefiltered,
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

    /// GPU bytes of its cubes.
    pub(crate) fn bytes(&self) -> u64 {
        use crate::gpu::texture::texture_bytes;
        self._textures
            .iter()
            .chain([&self.irradiance, &self.prefiltered])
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
        step(self.next.get(), self.mips)
    }

    /// Writes one coherent snapshot for every face. Unsliced captures
    /// complete now; sliced captures retain that snapshot for their cycle.
    pub fn write(&self, queue: &wgpu::Queue, base: &FrameUniform, camera: &Camera, sliced: bool) {
        if !sliced {
            self.next.set(None);
        }
        if !matches!(self.next.get(), None | Some(0)) {
            return;
        }
        // Aurora evolves rapidly; steady cloud wind drifts slowly and refreshes
        // on a deterministic 4-tick cadence once complete (skipping paused frames),
        // while sun, weather, flash, altitude (10 m bands) or, under clouds,
        // large horizontal travel refresh immediately with zero temporal
        // latency.
        let mut atmosphere = base.atmosphere;
        let clouds_on = crate::clouds::on(&atmosphere.clouds);
        let aurora_on = atmosphere.aurora[0][1] > 0.5;
        let seconds = atmosphere.time[0];
        let tick = atmosphere.time[1].max(0.0) as u64;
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
        let time_moved = (seconds - self.last_seconds.get()).abs() > 1e-6;
        let cloud_due = clouds_on && time_moved && tick.is_multiple_of(4);
        self.active
            .set(aurora_on || cloud_due || changed || !self.complete.get());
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
            // No stars: they would only add noise to the light. The sky
            // as drawn: it is the environment the intensity then scales.
            u.view_up[3] = 0.0;
            u.atmosphere.sky[2][3] = 0.0;
            let at = face as usize * self.stride as usize;
            bytes[at..at + size].copy_from_slice(bytemuck::bytes_of(&u));
        }
        crate::traffic::write_buffer(queue, &self.uniforms, 0, &bytes);
    }

    /// Records this frame's step: its faces (each with `frame(uniform)`,
    /// the frame group over the face's uniform, and the sky group), its
    /// filter passes and its copy into `ibl`'s bound cubes; then moves to
    /// the next.
    pub fn record(
        &self,
        encoder: &mut Encoder,
        ibl: &IblGenerator,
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
        ibl.record_filter_range(encoder, &self.filter, filter);
        if copy {
            self.complete.set(true);
            let (irradiance, prefiltered) = ibl.bound();
            for (from, to) in [
                (&self.irradiance, irradiance),
                (&self.prefiltered, prefiltered),
            ] {
                for mip in 0..from.mip_level_count() {
                    let side = (from.width() >> mip).max(1);
                    encoder.copy_texture_to_texture(
                        level(from, mip),
                        level(to, mip),
                        wgpu::Extent3d {
                            width: side,
                            height: side,
                            depth_or_array_layers: 6,
                        },
                    );
                }
            }
        }
        self.next
            .set(Some(self.next.get().map_or(0, |k| (k + 1) % STEPS)));
    }
}

/// A texture's level `mip` as a copy's source or destination.
fn level(texture: &wgpu::Texture, mip: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: mip,
        origin: wgpu::Origin3d::ZERO,
        aspect: wgpu::TextureAspect::All,
    }
}
