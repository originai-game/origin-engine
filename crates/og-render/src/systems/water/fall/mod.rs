//! A river's falls, drawn by the renderer from the river alone
//! ([`super::body::RiverForm`]: its course, `og_env::river::River::falls`,
//! and its mist): where the course drops steeper than it runs, the water
//! leaves its lip as a jet ([`jet`]) and the renderer draws
//!
//! - its **curtain** ([`curtain`], `water_curtain.wgsl`): the jet as a body
//!   with thickness, bending over the brink and falling in a parabola,
//!   thinned by continuity and opened by the air it takes; shaded as
//!   aerated water, clear and refracting over the brink, whitening as the
//!   air eats into it, torn into strands past its break-up length; where
//!   the device simulates visual fluids, only its brink, and not that
//!   where the river solves it ([`River::resolves`]), the water from the
//!   lip on a fluid ([`fluid`]) the host draws with the scene's;
//! - its **mist** ([`mist`], `water_mist.wgsl`): soft clouds of droplets
//!   over its pool, on every quality;
//! - its **drops and spray** ([`spray`]): emitters of the engine's particle
//!   system, a share of their full counts by `WaterQuality::spray`;
//! - its **impact** on the pool ([`FoamImpact`]): where and how hard it
//!   strikes, the foam field's source (the pool's boil is the foam field's
//!   and the disturbance's, not drawn here).
//!
//! A course's curtain, mist and emitters are made once for its record (in
//! the scene's frame, as the course is) and kept while a body draws it; a
//! frame only sorts its mist for the eye. They are drawn with the river's
//! uniform, whose model is the identity.

pub(crate) mod curtain;
mod fluid;
mod jet;
pub(crate) mod mist;
mod spray;

use super::body::{WaterBody, WaterForm};
use super::foam::FoamImpact;
use super::quality::WaterQuality;
use crate::particles::InternalSystem;
pub use fluid::fall_fluids;
use jet::Jet;
use og_env::river::River;
use std::sync::Arc;

/// The falls of one body this frame ([`Falls::draw`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FallDraw {
    /// The body's index in the frame's bodies.
    pub body: usize,
    /// Its course in [`Falls`]'s keeping.
    slot: usize,
}

/// What a frame's falls draw and add: the bodies' curtains and mist, the
/// foam field's impacts, and the particle systems to run.
#[derive(Debug, Default)]
pub(crate) struct FallsFrame {
    pub draws: Vec<FallDraw>,
    pub impacts: Vec<FoamImpact>,
    pub spray: Vec<InternalSystem>,
    /// Whether the water from the lips on is fluids.
    pub fluid: bool,
}

/// One course's falls as made for a body.
struct Course {
    course: Arc<River>,
    /// The river's mist and the quality's spray share it was made with,
    /// and whether its water in the air is a fluid.
    mist: f32,
    spray: f32,
    fluid: bool,
    /// Its curtains' vertices, indices and index count.
    curtain: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    /// Its mist in the body's frame, and the buffer the frame's sorted
    /// copy is written to.
    blobs: Vec<mist::MistBlob>,
    blob_buffer: Option<wgpu::Buffer>,
    impacts: Vec<FoamImpact>,
    /// Each fall emitter and the size of the fall (m) it adds detail to.
    sprays: Vec<(InternalSystem, f32)>,
    /// Drawn this frame.
    used: bool,
}

impl Course {
    fn fits(&self, course: &Arc<River>, mist: f32, spray: f32, fluid: bool) -> bool {
        self.course.same_course(course)
            && self.mist == mist
            && self.spray == spray
            && self.fluid == fluid
    }

    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        course: &Arc<River>,
        mist: f32,
        spray: f32,
        fluid: bool,
    ) -> Course {
        let jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
        // The river's own surface runs to a lip it is solved to.
        let drawn: Vec<Jet> = jets
            .iter()
            .filter(|j| !(fluid && course.resolves(j.fall.point)))
            .copied()
            .collect();
        let (vertices, indices) = curtain::curtains(&drawn, fluid);
        // Simulated falls generate spray, mist and pressure from contacts.
        // Only the mesh fallback needs predicted emitters and impacts.
        let jets = if fluid { &[][..] } else { jets.as_slice() };
        let buffer = |label: &'static str, contents: &[u8], usage| {
            crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                },
            )
        };
        let curtain = (!indices.is_empty()).then(|| {
            (
                buffer(
                    "water curtain",
                    bytemuck::cast_slice(&vertices),
                    wgpu::BufferUsages::VERTEX,
                ),
                buffer(
                    "water curtain",
                    bytemuck::cast_slice(&indices),
                    wgpu::BufferUsages::INDEX,
                ),
                indices.len() as u32,
            )
        });
        let blobs: Vec<mist::MistBlob> = jets.iter().flat_map(|j| mist::blobs(j, mist)).collect();
        let blob_buffer = (!blobs.is_empty()).then(|| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("water mist"),
                    size: std::mem::size_of_val(blobs.as_slice()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        });
        let impacts = jets
            .iter()
            .map(|j| {
                let strike = j.impact();
                FoamImpact {
                    centre: j.fall.foot,
                    radius: j.pool_radius(),
                    // A plunge entrains air from a metre a second
                    // (Ervine & Falvey 1987); it boils whitest once it
                    // shatters.
                    strength: (0.25 + 0.75 * j.shatter()) * ((strike - 1.0) / 3.0).clamp(0.0, 1.0),
                    // The boil runs out over the pool at a small share of
                    // the speed the jet strikes it at, no slower than the
                    // river ran over the lip.
                    outflow: (0.15 * strike).clamp(0.5 * j.fall.speed, 3.0),
                }
            })
            .collect();
        let share = spray * mist;
        let sprays = jets
            .iter()
            .flat_map(|j| {
                let size = j.fall.lip.distance(j.fall.foot).max(2.0 * j.pool_radius());
                spray::sprays(j, share).into_iter().map(move |s| (s, size))
            })
            .collect();
        Course {
            course: course.clone(),
            mist,
            spray,
            fluid,
            curtain,
            blobs,
            blob_buffer,
            impacts,
            sprays,
            used: true,
        }
    }
}

/// Every river's falls the renderer draws. See the module documentation.
#[derive(Default)]
pub(crate) struct Falls {
    courses: Vec<Course>,
}

impl Falls {
    pub fn new() -> Self {
        Falls::default()
    }

    /// This frame's falls of `bodies` (each river's: its curtains and mist,
    /// kept for its course), their impacts on their pools and
    /// their emitters at `quality`'s spray share, the mist sorted for `eye`
    /// (the frame's coordinates); with `fluid`, their water from the lip on
    /// is the fluids the host drew of them ([`fall_fluids`]). Courses no
    /// body draws any more are let go.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[WaterBody],
        quality: &WaterQuality,
        (eye, focal): (glam::Vec3, f32),
        fluid: bool,
    ) -> FallsFrame {
        for c in &mut self.courses {
            c.used = false;
        }
        let mut slots = Vec::new();
        for (i, body) in bodies.iter().enumerate() {
            let WaterForm::River(river) = &body.form else {
                continue;
            };
            let (mist, spray) = (river.mist.max(0.0), quality.spray.max(0.0));
            let found = self
                .courses
                .iter()
                .position(|c| !c.used && c.fits(&river.course, mist, spray, fluid));
            let slot = found.unwrap_or_else(|| {
                self.courses.push(Course::new(
                    device,
                    queue,
                    &river.course,
                    mist,
                    spray,
                    fluid,
                ));
                self.courses.len() - 1
            });
            self.courses[slot].used = true;
            slots.push((i, slot));
        }
        // Let go of the courses no body drew, keeping the slots' order.
        let mut moved = Vec::with_capacity(self.courses.len());
        let mut kept = 0;
        for c in &self.courses {
            moved.push(c.used.then(|| {
                kept += 1;
                kept - 1
            }));
        }
        self.courses.retain(|c| c.used);
        let mut frame = FallsFrame {
            fluid,
            ..FallsFrame::default()
        };
        for (body, slot) in slots {
            let Some(slot) = moved[slot] else {
                continue;
            };
            let c = &self.courses[slot];
            frame.impacts.extend_from_slice(&c.impacts);
            for (s, size) in &c.sprays {
                let span = size * focal;
                let to_eye = eye - s.transform.w_axis.truncate();
                if to_eye.length_squared() * quality.spray_pixels.powi(2) <= span * span {
                    frame.spray.push(s.clone());
                }
            }
            if let Some(buffer) = &c.blob_buffer {
                let sorted = mist::sorted(&c.blobs, eye);
                crate::traffic::write_buffer(queue, buffer, 0, bytemuck::cast_slice(&sorted));
            }
            if c.curtain.is_some() || c.blob_buffer.is_some() {
                frame.draws.push(FallDraw { body, slot });
            }
        }
        frame
    }

    /// Draws body `body`'s falls of `frame` into `pass`: its curtains, then
    /// its mist over them. The frame's group (0) and the body's own (1) are
    /// bound by the caller; `curtain` is the surface module's
    /// `vs_curtain`/`fs_curtain` over [`curtain::CURTAIN_LAYOUT`], `mist` its
    /// `vs_mist`/`fs_mist` over [`mist::MIST_LAYOUT`]. Returns the draw calls.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        frame: &FallsFrame,
        body: usize,
        curtain: &wgpu::RenderPipeline,
        mist: &wgpu::RenderPipeline,
    ) -> u32 {
        let mut calls = 0;
        for d in frame.draws.iter().filter(|d| d.body == body) {
            let c = &self.courses[d.slot];
            if let Some((vertices, indices, count)) = &c.curtain {
                pass.set_pipeline(curtain);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*count, 0, 0..1);
                calls += 1;
            }
            if let Some(blobs) = &c.blob_buffer {
                pass.set_pipeline(mist);
                pass.set_vertex_buffer(0, blobs.slice(..));
                pass.draw(0..6, 0..c.blobs.len() as u32);
                calls += 1;
            }
        }
        calls
    }
}

/// How far upstream of `fall`'s lip its curtain starts, where the water
/// begins to draw down over the brink (m along the course, its frame): the
/// river's surface above a fall ends here, where the curtain takes it.
pub(crate) fn brink_run(fall: &og_env::river::Fall) -> f32 {
    Jet::new(*fall).brink_run()
}

pub(crate) use jet::brink_level;

pub(super) fn key(fall: og_env::river::Fall) -> u64 {
    Jet::new(fall).hash
}

/// The falls' own modules for [`crate::shader_sources`]: none (no compute;
/// the curtain and the mist are parts of the surface's module, in
/// `super::pipelines`).
pub(crate) fn shader_sources(_add: &mut dyn FnMut(&str, String)) {}
