//! The frame's water ([`WaterRenderer`]): its systems brought to the tick
//! and each body's uniform and group made, in order:
//!
//! 1. before the particles' frame ([`WaterRenderer::prepare_spray`]): the
//!    rivers' falls (their curtains and mist kept per course, their impacts
//!    on their pools), their spray and the sea's as particle systems;
//! 2. with the frame's targets known ([`WaterRenderer::prepare`]): the
//!    seabeds' and the rivers' maps, the wave composer (its fields and the
//!    clipmap), the disturbance, the foam field (the nearest sea's
//!    whitecaps, the rivers' and lakes' raster, the falls' impacts, the
//!    disturbance's foam, the rain) and the caustics' grid (fields.rs),
//!    then each body's uniform and group (bodies.rs); a reflection probe's
//!    faces draw the same bodies with their own groups
//!    ([`WaterRenderer::face_draws`]);
//! 3. in the frame's encoder before the graph ([`WaterRenderer::encode_fields`]):
//!    the composer's, the disturbance's, the foam's and the caustics'
//!    compute, in that order.

use super::bind::{BodyViews, WaterBinds};
use super::bodies::{Prepared, Slot, WaterBindKey, shore_view};
use super::body::{LakeOutline, WaterBody, WaterForm};
use super::caustics::CausticsPass;
use super::disturbance::{DisturbFrame, Disturbance, Stir};
use super::draw::WaterDraw;
use super::extent::surface_height;
use super::fall::{Falls, FallsFrame};
use super::foam::FoamSystem;
use super::pipelines::{Geometry, WaterPipelines};
use super::quality::WaterQuality;
use super::river::RiverMesh;
use super::uniform::{BodyLook, WaterGpu, falls_gpu};
use super::waves::{WaveFrame, WaveSystem};
use crate::pipeline_features::Features;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

/// What [`WaterRenderer::prepare`] reads of a frame.
pub(crate) struct WaterFrame<'a> {
    pub scene: &'a crate::RenderScene,
    pub eyes: &'a [(Vec3, f32)],
    /// The tick's time (s) the water is drawn at (`extent::seconds`).
    pub seconds: f64,
    /// The target's width and height.
    pub screen: (u32, u32),
    /// The frame drawn so far (the refraction's source) and its mips past
    /// the first (where the quality blurs the refraction, the
    /// transmission's mip-chained copy).
    pub scene_color: &'a wgpu::TextureView,
    pub blur_mips: u32,
    /// The view depth of what lies under the surfaces (`under-depth`).
    pub under_depth: &'a wgpu::TextureView,
    /// The irradiance field's light on the surfaces, where the frame
    /// gathered it on the screen (post/probe_light.rs `Surfaces::Water`).
    pub gathered: Option<&'a wgpu::TextureView>,
    /// The bodies drawn with this frame's planar reflections and their
    /// textures.
    pub planar: &'a [(usize, &'a wgpu::TextureView)],
    /// The bodies are in the depth prepass and the screen's reflections are
    /// traced for them.
    pub traced: bool,
    /// The camera's unjittered view projection now and a frame earlier.
    pub motion: [Mat4; 2],
    /// The caustics' grid (frame group binding 10).
    pub caustic_grid: &'a wgpu::Buffer,
    /// A mesh's vertex and index buffers, first index, index count and first vertex.
    pub mesh_buffers:
        &'a dyn Fn(crate::MeshHandle) -> Option<(wgpu::Buffer, wgpu::Buffer, u32, u32, i32)>,
}

/// A reflection probe's face the bodies are drawn in: its texels along an
/// edge, the copy of it drawn so far (what the water refracts) and its view
/// depth.
pub(crate) struct Face<'a> {
    pub size: u32,
    pub below: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
}

pub(super) type WaterFaceSlot = (
    wgpu::Buffer,
    crate::gpu::bind_cache::SingleBindCache<WaterBindKey>,
);
pub(super) type WaterFacePool = (usize, Vec<WaterFaceSlot>);

/// Draws the frame's bodies of water. See the module documentation.
pub(crate) struct WaterRenderer {
    pub(super) compute: bool,
    pub(super) binds: WaterBinds,
    pub(super) pipelines: WaterPipelines,
    pub(super) waves: WaveSystem,
    pub(super) foam: FoamSystem,
    pub(super) falls: Falls,
    pub(super) falls_frame: FallsFrame,
    pub(super) splashes: super::splash::Splashes,
    pub(super) plunges: super::plunge::Plunges,
    pub(super) parted: super::parted::Parted,
    pub(super) disturbance: Disturbance,
    pub(super) stir: Vec<Stir>,
    /// The caustics' pass, made with the first frame with caustics (none in
    /// a renderer made without them: no lit module reads its grid).
    pub(super) caustics: Option<CausticsPass>,
    pub(super) caustics_left_out: bool,
    /// The seabeds' textures of this frame's seas and the rivers' ribbons.
    pub(super) shores: Vec<(Arc<og_env::ocean::Shore>, wgpu::TextureView)>,
    pub(super) rivers: Vec<RiverMesh>,
    /// A level quad (POSITION_NORMAL_UV, ±0.5): a rectangular lake's
    /// outline in the foam's raster.
    pub(super) quad: (wgpu::Buffer, wgpu::Buffer),
    pub(super) slots: Vec<Slot>,
    /// Persistent uniform + bind-group pool for reflection-probe face draws
    /// (reset per frame so multiple faces never overwrite each other before submit).
    pub(super) face_slots: std::cell::RefCell<WaterFacePool>,
    pub(super) prepared: Vec<Prepared>,
    /// The foam field this frame's bodies read.
    pub(super) foam_view: Option<wgpu::TextureView>,
    /// The foam field's steps taken this frame (`FrameStats::foam_steps`).
    pub(crate) foam_steps: u32,
}

impl WaterRenderer {
    // Made in the 3D world's engine module through its OnDemand closure
    // (renderer/resources.rs), never inlined into it.
    #[inline(never)]
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame_layout: &wgpu::BindGroupLayout,
        off: Features,
        samples: u32,
        compute: bool,
        pcss: bool,
    ) -> WaterRenderer {
        let binds = WaterBinds::new(device, queue);
        let pipelines =
            WaterPipelines::new(device, frame_layout, &binds.layout, off, samples, pcss);
        WaterRenderer {
            compute,
            pipelines,
            binds,
            waves: WaveSystem::new(device, compute),
            foam: FoamSystem::new(device, compute),
            falls: Falls::new(),
            falls_frame: FallsFrame::default(),
            splashes: Default::default(),
            plunges: Default::default(),
            parted: Default::default(),
            disturbance: Disturbance::new(compute),
            stir: Vec::new(),
            caustics: None,
            caustics_left_out: off.contains(Features::CAUSTICS),
            shores: Vec::new(),
            rivers: Vec::new(),
            quad: super::fields::quad(device, queue),
            slots: Vec::new(),
            face_slots: std::cell::RefCell::new((0, Vec::new())),
            prepared: Vec::new(),
            foam_view: None,
            foam_steps: 0,
        }
    }

    pub(crate) fn ahead(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
    ) -> bool {
        let quality = WaterQuality::preset(scene.frame.quality.water);
        let bodies = &scene.world.water;
        let caustics = !self.caustic_grid_drawn(bodies, &quality)
            || self
                .caustics
                .get_or_insert_with(|| CausticsPass::new(device))
                .pipeline
                .ahead();
        caustics
            & self
                .waves
                .ahead(device, quality.fft_size, bodies.iter().any(clip_drawn))
            & self.foam.ahead(device, queue, &quality)
            & self.disturbance.ahead(
                device,
                bodies,
                quality.disturbance,
                !scene.atmosphere.wind_motors.is_empty(),
            )
    }

    /// Starts compiling the pipelines `bodies` draw with on worker threads
    /// (deferred.rs). `features`: the frame's (pipeline_features.rs);
    /// `marked`: its main pass draws them with the reactive target;
    /// `gathered`: with the light the screen gathered.
    pub(crate) fn start(
        &self,
        bodies: &[WaterBody],
        features: Features,
        prepass: bool,
        marked: bool,
        gathered: bool,
    ) {
        use crate::{deferred::Start, post::reactive::cell};
        let start = |geometry| {
            self.pipelines
                .lit(geometry, marked, gathered)
                .start(features);
            if prepass {
                self.pipelines.prepass[geometry as usize].start();
            }
        };
        if bodies.iter().any(clip_drawn) {
            start(Geometry::Clip);
        }
        if bodies.iter().any(|b| !clip_drawn(b)) {
            start(Geometry::Mesh);
        }
        if bodies
            .iter()
            .any(|b| matches!(&b.form, WaterForm::River(r) if !r.course.falls().is_empty()))
        {
            cell(&self.pipelines.curtain, marked).start();
            cell(&self.pipelines.mist, marked).start();
        }
        // The underwater option alone doesn't mean the waterline is in
        // view. Let the web pass request it from the actual draw list.
        if !cfg!(target_arch = "wasm32") && bodies.iter().any(|b| b.underwater) {
            for p in &self.pipelines.waterline {
                cell(p, marked).start();
            }
        }
    }

    /// Makes a pipeline no frame used yet (Renderer::warm). `features` and
    /// `marked` as [`WaterRenderer::start`]'s.
    pub(crate) fn warm(&self, features: Features, marked: bool) -> bool {
        use crate::post::reactive::cell;
        let p = &self.pipelines;
        let gathered = self.compute && features.contains(Features::GI);
        crate::deferred::warm_one(&[
            p.lit(Geometry::Clip, marked, gathered).full_for(features),
            p.lit(Geometry::Mesh, marked, gathered).full_for(features),
            &p.prepass[Geometry::Clip as usize],
            &p.prepass[Geometry::Mesh as usize],
            cell(&p.curtain, marked),
            cell(&p.mist, marked),
            cell(&p.waterline[0], marked),
            cell(&p.waterline[1], marked),
        ])
    }

    /// Draw at `samples` per pixel from now on.
    pub(crate) fn set_samples(&self, samples: u32) {
        self.pipelines.set_samples(samples);
    }

    pub(crate) fn set_filter(&self, index: usize) {
        self.pipelines.curtain.set_variant(index);
    }

    /// Whether this frame's caustics are drawn from the grid of the
    /// caustics' pass (`FrameUniform::caustics`): with compute, a lit
    /// module that reads it, a body with caustics and the quality's grid.
    pub(crate) fn caustic_grid_drawn(&self, bodies: &[WaterBody], quality: &WaterQuality) -> bool {
        self.compute
            && !self.caustics_left_out
            && quality.caustics
            && bodies.iter().any(|b| b.caustics > 0.0)
    }

    /// Step 1: prepare the falls and gather both sources of airborne water.
    pub(crate) fn prepare_spray(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        (eye, focal): (Vec3, f32),
        fluid: bool,
    ) -> &[crate::particles::InternalSystem] {
        let quality = WaterQuality::preset(scene.frame.quality.water);
        let now = scene.frame.render_time_s();
        self.falls_frame = self.falls.prepare(
            device,
            queue,
            &scene.world.water,
            &quality,
            (eye, focal, now),
            (fluid, scene.look.stylise.material.toon),
        );
        self.waves
            .spray(scene, eye, quality.spray, &mut self.falls_frame.spray);
        self.waves
            .impact(scene, eye, quality.spray, &mut self.falls_frame);
        self.splash(scene, quality.spray);
        self.part(scene, eye, quality.spray);
        self.plunge(scene, eye, quality.spray);
        &self.falls_frame.spray
    }

    /// Step 1 of a frame that sees no water.
    pub(crate) fn no_spray(&mut self) -> &[crate::particles::InternalSystem] {
        self.falls_frame = FallsFrame::default();
        &[]
    }

    pub(crate) fn wet_faces(&self) -> [[f32; 4]; 8] {
        self.waves.wet_faces()
    }

    /// The water the wind drives at the lens out of the falls' mist this
    /// frame ([`FallsFrame::driven`]).
    pub(crate) fn driven(&self) -> Vec3 {
        self.falls_frame.driven
    }

    /// Step 2 (the module documentation): the frame's systems and each
    /// body's draw, in the order of `bodies`.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[WaterBody],
        frame: &WaterFrame<'_>,
    ) -> Vec<WaterDraw> {
        let scene = frame.scene;
        // Don't advance simulation histories or submit a partially initialized
        // field while the browser is still compiling its passes.
        #[cfg(target_arch = "wasm32")]
        if !crate::deferred::waits() && !self.ahead(device, queue, scene) {
            crate::deferred::skip();
            return Vec::new();
        }
        let quality = WaterQuality::preset(scene.frame.quality.water);
        let camera = &scene.frame.camera;
        let eye = camera.position;
        let origin = scene.frame.origin;
        self.maps(
            device,
            queue,
            bodies,
            og_env::river::SurfaceView {
                eyes: frame.eyes,
                tick: scene.frame.tick,
                cut: scene.frame.camera_cut,
                tick_seconds: 1.0 / scene.frame.tick_rate.max(1.0),
                foam_texel: super::foam::TEXELS[0] as f32,
            },
        );
        let seabeds: Vec<Option<&wgpu::TextureView>> =
            bodies.iter().map(|b| shore_view(&self.shores, b)).collect();
        let dt = if scene.frame.frame_dt_s > 0.0 {
            scene.frame.frame_dt_s
        } else {
            1.0 / scene.frame.tick_rate.max(1.0)
        };
        let waves = self.waves.prepare(
            device,
            queue,
            &WaveFrame {
                bodies,
                seabeds: &seabeds,
                wind: scene.atmosphere.wind.as_ref(),
                quality,
                seconds: frame.seconds,
                dt,
                origin: origin.as_dvec3(),
                eye,
                far: camera.far,
            },
        );
        self.stir = self.disturbance.prepare(
            device,
            queue,
            &DisturbFrame {
                bodies,
                parted: &self.parted,
                side: quality.disturbance,
                camera,
                origin,
                motors: &scene.atmosphere.wind_motors,
                tick: scene.frame.tick,
                dt: 1.0 / scene.frame.tick_rate.max(1.0),
            },
            &self.pipelines,
        );
        let foam = self.prepare_foam(device, queue, bodies, frame, &quality);
        self.foam_steps = foam.steps as u32;
        self.foam_view = Some(foam.view.clone());
        self.prepare_caustics(device, queue, bodies, frame, &quality);
        let look = BodyLook {
            screen: frame.screen,
            wind: scene.atmosphere.wind,
            motion: frame.motion,
            seconds: frame.seconds,
            dt,
            blur_mips: frame.blur_mips,
            falls: if scene.look.stylise.material.toon {
                falls_gpu(&self.falls_frame.impacts, eye)
            } else {
                Default::default()
            },
        };
        let line = super::underwater::waterline(bodies, camera, frame.seconds, origin);
        let sea = nearest_sea(bodies, eye);
        self.face_slots.borrow_mut().0 = 0;
        while self.slots.len() < bodies.len() {
            self.slots.push(Slot {
                uniform: crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("water"),
                        size: std::mem::size_of::<WaterGpu>() as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                ),
                heights: None,
                bind_cache: crate::gpu::bind_cache::SingleBindCache::default(),
            });
        }
        self.prepared.clear();
        let mut draws = Vec::with_capacity(bodies.len());
        for (i, (body, w)) in bodies.iter().zip(waves).enumerate() {
            let planar = frame.planar.iter().find(|(p, _)| *p == i).map(|(_, v)| *v);
            let at = Vec2::new(eye.x, eye.z);
            let lens = super::extent::lens(body, at, w.gpu.levels[0][2]);
            // An eye whose lens the surface crosses is in the water too: a
            // hair over it, it sees some of the surface from below.
            let within = line == Some(i)
                || surface_height(body, at, frame.seconds, origin)
                    .is_some_and(|height| eye.y < height);
            let mut body_foam = foam.gpu.for_body(sea == Some(i));
            if let WaterForm::River(r) = &body.form
                && let Some(end) = r.course.points().last()
                && let Some(y) = sea
                    .and_then(|j| super::extent::rest_height(&bodies[j], Vec2::new(end.x, end.z)))
            {
                body_foam.tiles[3] = (end.y - y).abs();
            }
            let prepared = self.prepare_body(
                device,
                queue,
                i,
                body,
                w,
                &look,
                (planar.is_some(), frame.traced, lens, within),
                body_foam,
                frame.mesh_buffers,
            );
            let stir_view = prepared.stir.as_ref();
            let slot = &mut self.slots[i];
            crate::traffic::write_buffer(
                queue,
                &slot.uniform,
                0,
                bytemuck::bytes_of(&prepared.gpu),
            );
            let key: WaterBindKey = (
                prepared.waves.clone(),
                foam.view.clone(),
                frame.scene_color.clone(),
                frame.under_depth.clone(),
                planar.cloned(),
                prepared.form_map.clone(),
                stir_view.cloned(),
                slot.heights.as_ref().map(|h| h.2.clone()),
                prepared.clip_grid.clone(),
                frame.gathered.cloned(),
            );
            let uniform = &slot.uniform;
            let heights = slot.heights.as_ref().map(|h| &h.2);
            let binds = &self.binds;
            let group = slot
                .bind_cache
                .get_or_insert_with(key, || {
                    binds.group(
                        device,
                        &BodyViews {
                            uniform,
                            waves: &prepared.waves,
                            foam: &foam.view,
                            scene_color: frame.scene_color,
                            under_depth: frame.under_depth,
                            reflection: planar,
                            form_map: prepared.form_map.as_ref(),
                            disturbance: stir_view,
                            heights,
                            clip_grid: prepared.clip_grid.as_ref(),
                            gathered: frame.gathered,
                        },
                    )
                })
                .clone();
            if stir_view.is_some() && body.disturbance > 0.0 {
                self.disturbance
                    .bind_surface(i, body, &group, prepared.shape.as_ref(), &self.quad);
            }
            if let Some(shape) = prepared.shape.clone() {
                draws.push(WaterDraw {
                    body: i,
                    group,
                    shape,
                    waterline: line == Some(i),
                });
            }
            self.prepared.push(prepared);
        }
        draws
    }

    /// The bodies as a reflection probe's `face` draws them (after
    /// [`WaterRenderer::prepare`]), without the planar reflection or the
    /// screen's reflections.
    pub(crate) fn face_draws(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        face: &Face<'_>,
    ) -> Vec<WaterDraw> {
        let (size, below, depth) = (face.size, face.below, face.depth);
        let Some(foam) = &self.foam_view else {
            return Vec::new();
        };
        let n = size as f32;
        let mut pool = self.face_slots.borrow_mut();
        self.prepared
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let shape = p.shape.clone()?;
                let mut gpu = p.gpu;
                gpu.body.screen = [n, n, 1.0 / n, 1.0 / n];
                gpu.body.look[0] = 0.0;
                gpu.body.look[1] = 0.0;
                gpu.body.look[3] = 0.0;
                let idx = pool.0;
                pool.0 += 1;
                if pool.1.len() <= idx {
                    let uniform = crate::traffic::create_buffer(
                        device,
                        &wgpu::BufferDescriptor {
                            label: Some("water (probe face)"),
                            size: std::mem::size_of::<WaterGpu>() as u64,
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        },
                    );
                    pool.1
                        .push((uniform, crate::gpu::bind_cache::SingleBindCache::default()));
                }
                let (uniform, cache) = &mut pool.1[idx];
                crate::traffic::write_buffer(queue, uniform, 0, bytemuck::bytes_of(&gpu));
                let stir_view = p.stir.as_ref();
                let heights = self.slots[i].heights.as_ref().map(|h| &h.2);
                let key: WaterBindKey = (
                    p.waves.clone(),
                    foam.clone(),
                    below.clone(),
                    depth.clone(),
                    None,
                    p.form_map.clone(),
                    stir_view.cloned(),
                    heights.cloned(),
                    p.clip_grid.clone(),
                    None,
                );
                let group = cache
                    .get_or_insert_with(key, || {
                        self.binds.group(
                            device,
                            &BodyViews {
                                uniform,
                                waves: &p.waves,
                                foam,
                                scene_color: below,
                                under_depth: depth,
                                reflection: None,
                                form_map: p.form_map.as_ref(),
                                disturbance: stir_view,
                                heights,
                                clip_grid: p.clip_grid.as_ref(),
                                gathered: None,
                            },
                        )
                    })
                    .clone();
                Some(WaterDraw {
                    body: i,
                    group,
                    shape,
                    waterline: false,
                })
            })
            .collect()
    }

    /// Step 3 (the module documentation): records the compute
    /// [`WaterRenderer::prepare`] planned, in the frame's encoder before
    /// any pass that draws water or reads the caustics. Answers the GPU
    /// queries they wrote.
    pub(crate) fn encode_fields(
        &mut self,
        encoder: &mut crate::Encoder,
        fluids: Option<&impl crate::fluid::FluidWater>,
    ) -> Option<std::ops::Range<u32>> {
        let q0 = encoder.used();
        self.waves.encode(encoder);
        self.disturbance.encode(encoder, &self.pipelines, fluids);
        self.foam.encode(encoder, fluids);
        if let Some(c) = &mut self.caustics {
            c.encode(encoder);
        }
        (encoder.timed() && encoder.used() > q0).then(|| q0..encoder.used())
    }
}

/// Whether `body` is drawn as the clipmap (a sea, a rectangular lake).
pub(super) fn clip_drawn(body: &WaterBody) -> bool {
    match &body.form {
        WaterForm::Sea(_) => true,
        WaterForm::Lake(l) => matches!(l.outline, LakeOutline::Rect(_)),
        WaterForm::River(_) => false,
    }
}

/// The nearest sea to `eye` (frame): the one the foam field steps.
pub(super) fn nearest_sea(bodies: &[WaterBody], eye: Vec3) -> Option<usize> {
    bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b.form, WaterForm::Sea(_)))
        .map(|(i, b)| {
            let (_, _, lo, hi) = super::extent::surface(b);
            let p = Vec2::new(eye.x, eye.z);
            (i, (p.clamp(lo, hi) - p).length_squared())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}
