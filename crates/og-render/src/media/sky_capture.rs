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
//! half-made sky and no binding is added. The work
//! completes in the current frame by default: delayed daylight otherwise
//! keeps terrain bright after sunset while the visible sky has darkened.
//! Low quality may spread it over [`STEPS`] frames, trading lighting
//! latency for peak GPU cost. The first capture always completes at once.
//!
//! Clouds use the current clear sky's ambient, not the previous capture,
//! so their lighting does not feed back into itself.

use crate::atmosphere::AtmosphereGpu;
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
    // The height fog's base: a shift its falloff turns into a thousandth
    // of its density at most (fog_column.wgsl `fog_depth`).
    let falloff = captured.fog_height[1].max(1e-4);
    hold(&mut a.fog_height[..1], &captured.fog_height[..1], |_, _| {
        DRIFT / falloff
    });
    a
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
    /// A clear sky depends on its atmosphere and viewer, not the clock:
    /// those of the last capture.
    captured: std::cell::RefCell<Option<Captured>>,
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
            let d = device.clone();
            crate::deferred::Deferred::from_render_desc_lazy(device, move || {
                use std::borrow::Cow;
                crate::deferred::note(|| "live sky vs_sky/fs_sky_look".into());
                let module = crate::gpu::shader_module(
                    &d,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("live sky"),
                        source: wgpu::ShaderSource::Wgsl(
                            off.leave_out(super::sky::sky_source()).into(),
                        ),
                    },
                );
                crate::deferred::OwnedRenderPipelineDesc {
                    label: Cow::Borrowed("live sky"),
                    layout: Some(layout),
                    vertex_module: module.clone(),
                    vertex_entry: Cow::Borrowed("vs_sky"),
                    vertex_buffers: Vec::new(),
                    vertex_overrides: Vec::new(),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(crate::deferred::OwnedFragmentState {
                        module,
                        entry_point: Cow::Borrowed("fs_sky_look"),
                        overrides: vec![(Cow::Borrowed("LIVE_SKY_CAPTURE"), 1.0)],
                        targets: vec![Some(wgpu::ColorTargetState {
                            format: HDR_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                }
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
            captured: std::cell::RefCell::new(None),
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
        // The lit surfaces' weather and the weather occlusion map that
        // follows the camera: no face reads them (sky.wgsl, frame.wgsl).
        atmosphere.weather = [[0.0; 4]; 4];
        atmosphere.shelter = [[0.0; 4]; 5];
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
            // altitude and the height fog's in 10 m bands, the depth the
            // water's light falls off with (underwater fog) in finer ones.
            let band = if atmosphere.fog_color[3] > 1.5 {
                0.5
            } else {
                10.0
            };
            let y =
                ((f64::from(base.view_pos[1]) + f64::from(base.origin[1])) / band).floor() as i64;
            place[..2].copy_from_slice(bytemuck::cast_slice(&[y]));
        }
        let changed = self.captured.borrow().as_ref().is_none_or(|c| {
            c.place != place
                || bytemuck::bytes_of(&settled(&c.atmosphere, &atmosphere))
                    != bytemuck::bytes_of(&c.atmosphere)
        });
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
        // The reference is what this capture's faces draw, never a frame
        // that only drifted, so drift is measured from what the cube holds.
        *self.captured.borrow_mut() = Some(Captured { atmosphere, place });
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

#[cfg(test)]
mod tests {
    use super::{AtmosphereGpu, settled};

    fn same(captured: &AtmosphereGpu, now: &AtmosphereGpu) -> bool {
        bytemuck::bytes_of(&settled(captured, now)) == bytemuck::bytes_of(captured)
    }

    /// A moonlit night under fog: the sun below the horizon, the moon up.
    fn night() -> AtmosphereGpu {
        let mut a: AtmosphereGpu = bytemuck::Zeroable::zeroed();
        a.fog_color = [0.5, 0.5, 0.5, 1.0];
        a.fog_height = [2.5, 0.35, 0.05, 1.0];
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
        now.fog_height[0] += 0.001;
        assert!(same(&captured, &now));
        // Drift that adds up past the bound, measured from the capture.
        now.sky[0][1] += 8e-4;
        assert!(!same(&captured, &now));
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
        let edits: [fn(&mut AtmosphereGpu); 6] = [
            |a| a.fog_color[3] = 0.0,                            // fog off
            |a| a.fog_height[2] += 1e-6,                         // its density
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
