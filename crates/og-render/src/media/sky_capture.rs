//! The live sky: the image-based light and the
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
//! half-made sky and no binding is added; what a leap did not bring is eased
//! in over the frames until the next capture ([`Ease`]). The work
//! completes in the current frame when the sky leaps: delayed daylight
//! otherwise keeps terrain bright after sunset while the visible sky has
//! darkened. A sky that changes a little every frame (a weather closing in, a
//! fast day) is captured over four frames, over and over: at once, it drew
//! the clouds seven times a frame for as long as it changed. Low quality may
//! spread every capture over [`STEPS`] frames, trading lighting latency for
//! peak GPU cost. The first capture always completes at once.
//!
//! Clouds use the current clear sky's ambient, not the previous capture,
//! so their lighting does not feed back into itself.

use crate::atmosphere::AtmosphereGpu;
use crate::deferred::Deferred;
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

/// Where the frames of a capture end among its steps ([`step`]): all in one
/// frame, over four for a sky that is changing, a step a frame.
const WHOLE: &[usize] = &[STEPS];
const CHANGING: &[usize] = &[2, 4, 6, STEPS];
const DRIFTING: &[usize] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, STEPS];

/// The frames a capture's light is eased in over: a changing sky's captures
/// complete as many apart, so its light never stands still between two.
/// (Bound as each completed, a weather's change lit the world in steps, four
/// frames apart.)
const EASE_STEPS: u32 = CHANGING.len() as u32;

/// What one step draws: capture faces, the filter's passes, and whether
/// it copies the filtered layer and harmonics into the bound ones.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    pub faces: Range<u32>,
    pub filter: Range<usize>,
    pub copy: bool,
    /// The step after it.
    pub end: usize,
}

/// Steps `at` of a capture whose radiance has `mips` levels and whose atlas
/// layer `levels`. The filter's passes are the probe filter's with
/// harmonics: 6 copies, 6 per lower level, the harmonics, one per atlas
/// level ([`ProbeFilter::len`]).
pub(crate) fn step(at: Range<usize>, mips: u32, levels: u32) -> Step {
    let p = 6 * mips as usize + 1;
    let all = p + levels as usize;
    // Where the filter stands before each step past the faces: the mip chain
    // (6 copies and the downsamples); the harmonics; the atlas levels by
    // their GGX samples (reflection_atlas.rs `level_samples`), level 0 (one
    // sample a texel) with level 1, then level 2 alone, the smaller ones
    // together.
    let filtered = |k: usize| match k {
        0..=6 => 0,
        7 => p - 1,
        8 => p,
        9 => (p + 2).min(all),
        10 => (p + 3).min(all),
        _ => all,
    };
    Step {
        // A face a step, each from the one snapshot written into
        // `self.uniforms` at step 0: no seams across the cube's edges.
        faces: at.start.min(6) as u32..at.end.min(6) as u32,
        filter: filtered(at.start)..filtered(at.end),
        copy: at.contains(&(STEPS - 1)),
        end: at.end,
    }
}

/// How far a continuous value of the sky may drift from the captured one
/// before the sky is captured again: a thousandth of itself for a light,
/// a thousandth of a radian (0.06 degrees, under a quarter of the sun's
/// disc) for a direction. The sun and the moon move every tick and the
/// light they give with them; compared bit for bit, every frame of a
/// moving day captured and filtered the whole sky again. Measured against
/// the captured sky, never the last frame's, so drift cannot add up.
const DRIFT: f32 = 1e-3;

/// What the live sky last captured: the atmosphere its faces read and
/// where its eye stood (in the bands [`SkyCapture::write`] takes).
#[derive(Clone, Copy)]
struct Captured {
    atmosphere: AtmosphereGpu,
    place: [u32; 8],
}

/// `now` with each continuous value [`DRIFT`] allows put back to
/// `captured`'s while every value of its group lies within it; all else,
/// switches, packed words and the clouds' flash included, as it is.
fn settled(captured: &AtmosphereGpu, now: &AtmosphereGpu) -> AtmosphereGpu {
    fn hold(now: &mut [f32], captured: &[f32], within: impl Fn(f32, f32) -> f32) {
        // NaN is never within: the comparison after fails.
        if now
            .iter()
            .zip(captured)
            .all(|(&n, &c)| (n - c).abs() <= within(n, c))
        {
            now.copy_from_slice(captured);
        }
    }
    let light = |n: f32, c: f32| DRIFT * n.abs().max(c.abs());
    let unit = |_: f32, _: f32| DRIFT;
    let mut a = *now;
    // Towards the sun and the moon (unit vectors), and the light each
    // gives above the air (`ProceduralSky::gpu`).
    hold(&mut a.sky[0][..3], &captured.sky[0][..3], unit);
    hold(&mut a.sky[3][..3], &captured.sky[3][..3], unit);
    hold(&mut a.sky[1][..3], &captured.sky[1][..3], light);
    hold(&mut a.sky[4][..3], &captured.sky[4][..3], light);
    // The clear sky's light in the clouds' block (atmosphere.rs): overhead,
    // then the three horizontal rows with what lies under the horizon in
    // their w. Row 0's w is the altitude, held exact.
    let row = crate::clouds::CLEAR_SKY_ROW;
    hold(&mut a.clouds[row][..3], &captured.clouds[row][..3], light);
    for r in row + 1..row + 4 {
        hold(&mut a.clouds[r], &captured.clouds[r], light);
    }
    // The clouds' shadow's run per metre of rise (clouds/shadow.rs): a
    // thousandth moves it 2 m under a deck 2 km up, a tenth of the bake's
    // step. Its side and strength are held exact.
    let shadow = crate::clouds::SHADOW_ROW;
    hold(
        &mut a.clouds[shadow][..2],
        &captured.clouds[shadow][..2],
        unit,
    );
    a
}

/// `a` without its fog, as every face draws the sky and as captures are
/// compared: the source of sky_mean must be incident sky light. The camera's
/// fog here would light the fog from its own previous capture, then attenuate
/// the result again on every refresh; compared, a fog still thickening
/// captured the sky it is not drawn in again every few frames.
fn no_fog(a: &mut AtmosphereGpu) {
    a.fog_color = [0.0; 4];
    a.fog_distance = [0.0; 4];
    a.fog_height = [0.0; 4];
    a.fog_sun = [0.0; 4];
}

/// Whether the sky went further in `now` than one that changes a little every
/// frame does while a capture is spread over some: a tenth of its light, of
/// a radian, of the sky covered.
fn leapt(captured: &AtmosphereGpu, now: &AtmosphereGpu) -> bool {
    const FAR: f32 = 0.1;
    // NaN is far.
    let apart = |a: &[f32], b: &[f32]| !a.iter().zip(b).all(|(a, b)| (a - b).abs() <= FAR);
    let share = |a: &[f32], b: &[f32]| {
        !a.iter()
            .zip(b)
            .all(|(a, b)| (a - b).abs() <= FAR * a.abs().max(b.abs()))
    };
    let (a, b) = (captured, now);
    apart(&a.sky[0], &b.sky[0])
        || apart(&a.sky[3], &b.sky[3])
        || share(&a.sky[1][..3], &b.sky[1][..3])
        || share(&a.sky[4][..3], &b.sky[4][..3])
        || crate::clouds::leapt(&a.clouds, &b.clouds, FAR)
}

/// The easing's module (sky_ease.wgsl).
pub(crate) fn ease_source() -> String {
    format!("{}{}", crate::LIBRARY_WGSL, wgsl!("sky_ease.wgsl"))
}

/// The bound light on its way to a completed capture's, [`EASE_STEPS`]
/// frames long: over before the next capture's filter writes the layer it
/// reads, unless that sky leapt, which ends it.
struct Ease {
    /// The bound layer and harmonics as the capture completed.
    layer: AtlasLayers,
    sh: SkySh,
    /// Into a layer's level, into the harmonics.
    pipelines: [Deferred<wgpu::RenderPipeline>; 2],
    /// (last, next) of each level, then of the harmonics.
    groups: Vec<wgpu::BindGroup>,
    /// The next step; [`EASE_STEPS`]: none.
    step: std::cell::Cell<u32>,
}

impl Ease {
    /// From what is bound to `layer` and `sh`.
    fn new(device: &wgpu::Device, layer: &AtlasLayers, sh: &SkySh) -> Ease {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky ease"),
            entries: &[entry(0), entry(1)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky ease"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = crate::deferred::module(device, "sky ease", ease_source());
        let pipelines = [HDR_FORMAT, crate::sky_sh::FORMAT].map(|format| {
            let (device, pipeline_layout, shader) =
                (device.clone(), pipeline_layout.clone(), shader.clone());
            Deferred::anywhere(move || {
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("sky ease"),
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
                            entry_point: Some("fs"),
                            compilation_options: wgpu::PipelineCompilationOptions {
                                constants: &[("EASE_STEPS", f64::from(EASE_STEPS))],
                                ..Default::default()
                            },
                            targets: &[Some(format.into())],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        });
        for p in &pipelines {
            crate::deferred::Start::start(p);
        }
        let last = AtlasLayers::new(device, "live sky last layer", 1, layer.size);
        let last_sh = SkySh::new(device, "live sky last harmonics");
        let level = |texture: &wgpu::Texture, level: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("sky ease"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let group = |last: &wgpu::Texture, next: &wgpu::Texture, at: u32| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky ease"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&level(last, at)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&level(next, at)),
                    },
                ],
            })
        };
        let groups = (0..layer.levels())
            .map(|at| group(&last.texture, &layer.texture, at))
            .chain([group(&last_sh.texture, &sh.texture, 0)])
            .collect();
        Ease {
            layer: last,
            sh: last_sh,
            pipelines,
            groups,
            step: std::cell::Cell::new(EASE_STEPS),
        }
    }

    fn active(&self) -> bool {
        self.step.get() < EASE_STEPS
    }

    fn end(&self) {
        self.step.set(EASE_STEPS);
    }

    /// Sets out from what `atlas` and `sh` hold; false while its pipelines
    /// are not ready.
    fn begin(&self, encoder: &mut Encoder, atlas: &AtlasLayers, sh: &SkySh) -> bool {
        if !self.pipelines.iter().all(|p| p.ready().is_some()) {
            return false;
        }
        atlas.copy_layer(encoder, 0, &self.layer, 0);
        sh.copy_into(encoder, &self.sh);
        self.step.set(0);
        true
    }

    /// Draws this frame's step into `atlas`'s environment layer and `sh`.
    fn record(&self, encoder: &mut Encoder, atlas: &AtlasLayers, sh: &SkySh) {
        let step = self.step.get();
        let targets = atlas.layer(0).iter().map(|t| (t, 0));
        for ((target, pipeline), group) in targets.chain([(&sh.target, 1)]).zip(&self.groups) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sky ease"),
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
            pass.set_pipeline(self.pipelines[pipeline].wait());
            pass.set_bind_group(0, group, &[]);
            pass.draw(3 * step..3 * step + 3, 0..1);
        }
        self.step.set(step + 1);
    }
}

/// The live sky's capture, filters and schedule.
pub(crate) struct SkyCapture {
    /// One scratch attachment for all six faces. The shared sky pipeline
    /// tests GreaterEqual at the far plane, so a clear admits every pixel.
    depth: wgpu::TextureView,
    faces: [wgpu::TextureView; 6],
    /// The layer and harmonics the filter fills, copied into the atlas's
    /// environment layer and the environment's harmonics when complete.
    layer: AtlasLayers,
    sh: SkySh,
    ease: Ease,
    filter: ProbeFilter,
    mips: u32,
    /// The faces' frame uniforms, `stride` apart.
    uniforms: wgpu::Buffer,
    stride: u64,
    /// The next step and where the capture's frames end ([`WHOLE`] and on);
    /// cells, as the frame's passes record with the renderer shared.
    next: std::cell::Cell<usize>,
    ends: std::cell::Cell<&'static [usize]>,
    /// A clear sky depends on its atmosphere and viewer, not the clock:
    /// those of the last capture.
    captured: std::cell::RefCell<Option<Captured>>,
    /// Clock seconds of the last captured live sky snapshot (skips redundant
    /// cloud captures while paused).
    last_seconds: std::cell::Cell<f32>,
    complete: std::cell::Cell<bool>,
    active: std::cell::Cell<bool>,
    /// A sky waits for its pipelines ([`Self::missed`]), and the light of
    /// one that did is bound since [`Self::came_late`] was last asked.
    late: std::cell::Cell<bool>,
    came: std::cell::Cell<bool>,
    /// What is captured was drawn with a pipeline that leaves some of the
    /// sky out ([`Self::left_out`]).
    partial: std::cell::Cell<bool>,
    _textures: [wgpu::Texture; 2],
}

impl SkyCapture {
    /// The capture for an atlas of side `atlas_size`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ibl: &IblGenerator,
        atlas_size: u32,
    ) -> SkyCapture {
        let depth = crate::target_texture(
            device,
            "live sky depth",
            CAPTURE_SIZE,
            CAPTURE_SIZE,
            crate::DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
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
        debug_assert_eq!(
            filter.len(),
            step(0..STEPS, mips, layer.levels()).filter.end
        );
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
        let ease = Ease::new(device, &layer, &sh);
        SkyCapture {
            depth,
            faces,
            layer,
            sh,
            ease,
            filter,
            mips,
            uniforms,
            stride,
            next: std::cell::Cell::new(0),
            ends: std::cell::Cell::new(WHOLE),
            captured: std::cell::RefCell::new(None),
            last_seconds: std::cell::Cell::new(f32::NAN),
            complete: std::cell::Cell::new(false),
            active: std::cell::Cell::new(true),
            late: std::cell::Cell::new(false),
            came: std::cell::Cell::new(false),
            partial: std::cell::Cell::new(false),
            _textures: [capture, radiance],
        }
    }

    /// GPU bytes of the capture, scratch depth and filtered light.
    pub(crate) fn bytes(&self) -> u64 {
        use crate::gpu::texture::texture_bytes;
        self._textures
            .iter()
            .chain([self.depth.texture(), &self.layer.texture, &self.sh.texture])
            .chain([&self.ease.layer.texture, &self.ease.sh.texture])
            .map(texture_bytes)
            .sum()
    }

    /// Draws every step at once the next frame (a new sky, or the bound
    /// cubes regenerated under it).
    pub fn restart(&mut self) {
        self.next.set(0);
        self.last_seconds.set(f32::NAN);
        self.complete.set(false);
        self.active.set(true);
        self.partial.set(false);
        self.ease.end();
    }

    /// Cancels an in-flight sliced capture so a camera cut or scene switch
    /// does not finish committing faces captured from the previous shot.
    pub fn cancel_slice(&self) {
        if self.next.get() != 0 {
            self.next.set(0);
            self.captured.borrow_mut().take();
            self.last_seconds.set(f32::NAN);
            self.active.set(false);
        }
    }

    /// This frame could not take its step. A capture that has drawn nothing
    /// yet holds nothing of the sky it was to show: the next frame sets out
    /// again, though its sky is the same.
    pub fn missed(&self) {
        if self.active.get() && self.next.get() == 0 {
            self.captured.borrow_mut().take();
            self.late.set(true);
        }
    }

    /// This frame's step left out some of the sky, its pipeline not made.
    pub fn left_out(&self) {
        self.partial.set(self.active.get() || self.partial.get());
    }

    pub fn partial(&self) -> bool {
        self.partial.get()
    }

    /// Whether a sky's light came after frames lit by the one before it, once.
    pub fn came_late(&self) -> bool {
        self.came.take()
    }

    pub fn active(&self) -> bool {
        self.active.get() || self.ease.active()
    }

    /// This frame's step.
    pub fn due(&self) -> Step {
        let from = self.next.get();
        let to = self.ends.get().iter().find(|&&end| end > from);
        step(
            from..*to.expect("a capture ends at its last step"),
            self.mips,
            self.layer.levels(),
        )
    }

    /// Writes one coherent snapshot for every face when a capture is due.
    /// A sky that leapt (sun, weather, a flash, altitude in 10 m bands or,
    /// under clouds, large horizontal travel), an aurora (it evolves
    /// rapidly) and a first capture are captured whole at once, unless the
    /// quality slices every capture (`sliced`); one that changed by less
    /// ([`leapt`]) over four frames; clouds that only drift are
    /// captured again every [`CLOUD_REFRESH_SECONDS`] of the clock
    /// (never while it is paused), a step a frame. What one capture is
    /// spread over draws the one snapshot taken at its start.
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
        // The lit surfaces' weather and the weather occlusion map that
        // follows the camera: no face reads them (sky.wgsl, frame.wgsl).
        atmosphere.weather = [[0.0; 4]; 4];
        atmosphere.shelter = [[0.0; 4]; 6];
        no_fog(&mut atmosphere);
        if clouds_on {
            crate::clouds::still(&mut atmosphere.clouds);
        }
        let mut place = [0u32; 8];
        if clouds_on {
            let wx =
                ((f64::from(base.view_pos[0]) + f64::from(base.origin[0])) / 250.0).floor() as i64;
            let wy =
                ((f64::from(base.view_pos[1]) + f64::from(base.origin[1])) / 10.0).floor() as i64;
            let wz =
                ((f64::from(base.view_pos[2]) + f64::from(base.origin[2])) / 250.0).floor() as i64;
            place[..6].copy_from_slice(bytemuck::cast_slice(&[wx, wy, wz]));
        } else if base.env_dome[0][3] > 0.0 {
            // A ground-projected map is looked up from where the eye is.
            place[..4].copy_from_slice(bytemuck::cast_slice(&base.view_pos));
            place[4..].copy_from_slice(bytemuck::cast_slice(&base.origin));
        } else {
            // A clear sky reads the eye's height alone: the physical sky's
            // altitude, in 10 m bands.
            let y =
                ((f64::from(base.view_pos[1]) + f64::from(base.origin[1])) / 10.0).floor() as i64;
            place[..2].copy_from_slice(bytemuck::cast_slice(&[y]));
        }
        // Nothing to go on from: a restart, or a cut that ended a capture.
        let fresh = !self.complete.get() || self.captured.borrow().is_none();
        let (changed, leapt) = match &*self.captured.borrow() {
            Some(c) => (
                c.place != place
                    || bytemuck::bytes_of(&settled(&c.atmosphere, &atmosphere))
                        != bytemuck::bytes_of(&c.atmosphere),
                c.place != place || leapt(&c.atmosphere, &atmosphere),
            ),
            None => (true, true),
        };
        // NaN after a restart: due.
        let since = seconds - self.last_seconds.get();
        let cloud_due = clouds_on && (since.is_nan() || since >= CLOUD_REFRESH_SECONDS);
        let urgent = aurora_on || changed || fresh;
        let ends = if fresh {
            WHOLE
        } else if sliced || !urgent {
            DRIFTING
        } else if aurora_on || leapt {
            WHOLE
        } else {
            CHANGING
        };
        if self.next.get() != 0 {
            if ends != WHOLE {
                // Part way through a capture: it keeps its snapshot, and
                // hurries where the sky has begun to change.
                if ends == CHANGING {
                    self.ends.set(CHANGING);
                }
                return;
            }
            self.next.set(0);
        }
        self.ends.set(ends);
        self.active.set(urgent || cloud_due);
        if !self.active.get() {
            return;
        }
        // The reference is what this capture's faces draw, never a frame
        // that only drifted, so drift is measured from what the cube holds.
        *self.captured.borrow_mut() = Some(Captured { atmosphere, place });
        self.last_seconds.set(seconds);
        let frames = crate::probes::face_frames(camera, camera.position, camera.far);
        let mut bytes = vec![0u8; (self.stride * 6) as usize];
        let size = std::mem::size_of::<FrameUniform>();
        for face in 0u32..6u32 {
            let mut u = crate::probes::face_uniform(base, &frames[face as usize], camera.position);
            // Keep the cube-face flag, but light the ground from the clear sky.
            u.drawn[1] = 2;
            no_fog(&mut u.atmosphere);
            // No stars (and no sun disc, already zeroed by `face_uniform`):
            // they would add noise or double-count the analytic sun.
            u.view_up[3] = 0.0;
            u.atmosphere.sky[2][3] = 0.0;
            u.exposure = [scale, 1.0 / scale, 1.0 / scale, 0.0];
            crate::clouds::for_capture(&mut u.atmosphere.clouds);
            let at = face as usize * self.stride as usize;
            bytes[at..at + size].copy_from_slice(bytemuck::bytes_of(&u));
        }
        crate::traffic::write_buffer(queue, &self.uniforms, 0, &bytes);
    }

    /// Records this frame's step of a capture, if one is under way: its
    /// faces (each with `frame(uniform)`, the frame group over the face's
    /// uniform, and the sky group) and its filter passes; then the light a completed one gives into the `atlas`'s
    /// environment layer, `ibl`'s harmonics and the probe buffer `probes`'
    /// header, at once where the sky leapt, else eased in.
    pub fn record(
        &self,
        encoder: &mut Encoder,
        pipeline: &wgpu::RenderPipeline,
        ibl: &IblGenerator,
        (atlas, probes): (&AtlasLayers, &wgpu::Buffer),
        frame: impl Fn(wgpu::BindingResource) -> wgpu::BindGroup,
        sky_group: &wgpu::BindGroup,
    ) {
        let leap = self.ends.get() == WHOLE;
        let mut copied = false;
        if self.active.get() {
            let step = self.due();
            copied = step.copy;
            self.record_step(encoder, pipeline, ibl, step, frame, sky_group);
        }
        if copied {
            self.came.set(self.late.take() || self.came.get());
            let eased = self.complete.replace(true) && !leap;
            if !eased || !self.ease.begin(encoder, atlas, &ibl.sh) {
                self.ease.end();
                self.layer.copy_layer(encoder, 0, atlas, 0);
                self.sh.copy_into(encoder, &ibl.sh);
            }
        }
        if self.ease.active() {
            self.ease.record(encoder, atlas, &ibl.sh);
            copied = true;
        }
        if copied {
            ibl.sh.publish(encoder, probes);
        }
    }

    fn record_step(
        &self,
        encoder: &mut Encoder,
        pipeline: &wgpu::RenderPipeline,
        ibl: &IblGenerator,
        step: Step,
        frame: impl Fn(wgpu::BindingResource) -> wgpu::BindGroup,
        sky_group: &wgpu::BindGroup,
    ) {
        let Step {
            faces, filter, end, ..
        } = step;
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
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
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
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.set_bind_group(1, sky_group, &[]);
            pass.draw(0..3, 0..1);
        }
        ibl.record_filter_range(encoder, &self.filter, filter, self.layer.layer(0));
        self.next.set(end % STEPS);
    }
}

#[cfg(test)]
mod tests {
    use super::{AtmosphereGpu, CHANGING, DRIFTING, STEPS, WHOLE, leapt, settled, step};

    fn same(captured: &AtmosphereGpu, now: &AtmosphereGpu) -> bool {
        bytemuck::bytes_of(&settled(captured, now)) == bytemuck::bytes_of(captured)
    }

    /// A moonlit night: the sun below the horizon, the moon up.
    fn night() -> AtmosphereGpu {
        let mut a: AtmosphereGpu = bytemuck::Zeroable::zeroed();
        a.sky[0] = [0.0, -0.6, 0.8, 1.0];
        a.sky[1] = [20.0, 19.0, 18.0, 0.0047];
        a.sky[3] = [0.0, 0.6, -0.8, 0.0045];
        a.sky[4] = [2e-5, 2e-5, 2.2e-5, 0.5];
        let row = crate::clouds::CLEAR_SKY_ROW;
        a.clouds[row] = [3e-4, 3.5e-4, 5e-4, 0.0];
        a
    }

    #[test]
    fn the_bodies_drifting_a_tick_keep_the_capture() {
        let captured = night();
        let mut now = captured;
        now.sky[0][1] += 4e-4;
        now.sky[3][1] -= 4e-4;
        now.sky[4][0] *= 1.0005;
        now.clouds[crate::clouds::CLEAR_SKY_ROW][2] *= 0.9995;
        assert!(same(&captured, &now));
        // Drift that adds up past the bound, measured from the capture.
        now.sky[0][1] += 8e-4;
        assert!(!same(&captured, &now));
    }

    #[test]
    fn however_a_capture_is_spread_it_draws_everything_once() {
        let whole = step(0..STEPS, 8, 6);
        assert_eq!((whole.faces, whole.filter, whole.copy), (0..6, 0..55, true));
        for ends in [WHOLE, CHANGING, DRIFTING] {
            let (mut from, mut faces, mut filter) = (0, 0, 0);
            for &end in ends {
                let s = step(from..end, 8, 6);
                assert_eq!((s.faces.start, s.filter.start), (faces, filter));
                assert!(s.filter.is_empty() || s.faces.end == 6);
                assert_eq!(s.copy, end == STEPS);
                (from, faces, filter) = (end, s.faces.end, s.filter.end);
            }
            assert_eq!((faces, filter), (6, 55));
        }
    }

    #[test]
    fn a_sky_leaps_past_a_tenth_of_its_light() {
        let captured = night();
        let mut now = captured;
        now.sky[4][0] *= 1.05;
        now.sky[0][1] += 0.05;
        assert!(!leapt(&captured, &now));
        now.sky[4][0] *= 1.1;
        assert!(leapt(&captured, &now));
        let mut now = captured;
        now.clouds[2] = [3.0, 3.0, 3.0, 1.0]; // a flash
        assert!(leapt(&captured, &now));
        let mut now = captured;
        now.sky[0][0] = f32::NAN;
        assert!(leapt(&captured, &now));
    }

    #[test]
    fn faint_light_is_held_to_its_own_share() {
        let captured = night();
        // Moonlight doubling is a tiny absolute step, and a new sky.
        let mut now = captured;
        now.sky[4][0] *= 2.0;
        assert!(!same(&captured, &now));
        // So is the clear sky's faint light lit from nothing.
        let mut now = captured;
        now.clouds[crate::clouds::CLEAR_SKY_ROW + 2][3] = 1e-7;
        assert!(!same(&captured, &now));
    }

    #[test]
    fn switches_packed_words_and_flashes_are_exact() {
        let captured = night();
        let edits: [fn(&mut AtmosphereGpu); 4] = [
            |a| a.sky[1][3] += 1e-7,                             // the sun's disc
            |a| a.sky[4][3] += 1e-4,                             // the moon's phase
            |a| a.clouds[2] = [3.0, 3.0, 3.0, 1.0],              // a flash
            |a| a.clouds[crate::clouds::CLEAR_SKY_ROW][3] = 1.0, // altitude
        ];
        for edit in edits {
            let mut now = captured;
            edit(&mut now);
            assert!(!same(&captured, &now));
        }
        // Day to night in one step.
        let mut now = captured;
        now.sky[0] = [0.0, 0.6, -0.8, 1.0];
        assert!(!same(&captured, &now));
        let mut now = captured;
        now.sky[0][0] = f32::NAN;
        assert!(!same(&captured, &now));
    }
}
