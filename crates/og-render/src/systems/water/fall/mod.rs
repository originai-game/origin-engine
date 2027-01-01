//! A river's falls, drawn by the renderer from the river alone
//! ([`super::body::RiverForm`]: its course, `og_env::river::River::falls`,
//! and its mist): where the course drops steeper than it runs, the water
//! leaves its lip as a jet ([`jet`]) and the renderer draws
//!
//! - its **curtain** ([`curtain`], `water_curtain.wgsl`): the jet as a body
//!   with thickness, bending over the brink and falling in a parabola,
//!   thinned by continuity and opened by the air it takes; shaded as
//!   aerated water, clear and refracting over the brink, whitening as the
//!   air eats into it, torn into strands past its break-up length. The
//!   falls that look largest, high enough to break and near enough to show
//!   the cells of their water, are fluids ([`fluid`], the host drawing them
//!   with the scene's) where the device simulates them: such a one's
//!   curtain is only its brink, and not that where the river solves it
//!   ([`River::resolves`]). Water falls as what it left the lip as: a
//!   curtain that becomes a fluid falls away ahead of it, and one that
//!   takes a fluid's place comes down behind it, each breaking up
//!   among the fluid's water;
//! - its **mist** ([`mist`], `water_mist.wgsl`): soft clouds of droplets
//!   (round lumps of froth and drops under a toon style, which draws no spray)
//!   over its pool, on every quality, that the wind takes along
//!   ([`drift`]) and drives at a lens in it ([`FallsFrame::driven`]);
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
mod drift;
mod fluid;
mod jet;
pub(crate) mod mist;
mod spray;

use super::body::{WaterBody, WaterForm};
use super::foam::FoamImpact;
use super::quality::WaterQuality;
use crate::particles::InternalSystem;
use drift::Drift;
pub use fluid::FallFluids;
use glam::{Vec3, Vec3Swizzles};
use jet::{Jet, Solved};
use og_env::river::{Fall, River};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// The falls of one body this frame ([`Falls::draw`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FallDraw {
    /// The body's index in the frame's bodies.
    pub body: usize,
    /// Its course in [`Falls`]'s keeping.
    slot: usize,
    /// The indices of its curtains to draw, and which of the course's parts
    /// each draws ([`Curtains::parts`]).
    curtains: Vec<(Range<u32>, u32)>,
}

/// What a frame's falls draw and add: the bodies' curtains and mist, the
/// foam field's impacts, and the particle systems to run.
#[derive(Debug, Default)]
pub(crate) struct FallsFrame {
    pub draws: Vec<FallDraw>,
    pub impacts: Vec<FoamImpact>,
    pub spray: Vec<InternalSystem>,
    /// The water of their mist the wind drives through the eye's place: how
    /// much (m³ to each m² and second, less what goes round a lens) and
    /// which way.
    pub driven: Vec3,
    /// Each river body's index, and the lips no curtain hangs from.
    bare: Vec<(usize, Vec<usize>)>,
}

impl FallsFrame {
    /// The falls ([`og_env::river::Fall::point`]) of the frame's body `body`
    /// whose lips no curtain hangs from: a fluid's, or dry.
    pub fn bare(&self, body: usize) -> &[usize] {
        let of = self.bare.iter().find(|(b, _)| *b == body);
        of.map_or(&[], |(_, falls)| falls)
    }
}

/// How far over or under the `pool`'s level (m) `fall` still lands in its
/// water: nearer it than the water over the lip, which its radius reaches back
/// over, as far as two waters join (`FOAM_JOIN`) at the least and half a metre
/// at the most.
fn receives(fall: &Fall, pool: f32) -> f32 {
    (0.5 * (fall.lip.y - pool)).clamp(0.1, 0.5)
}

/// Whether the river is solved to `lip` and none of it runs over.
fn dry(course: &River, lip: usize) -> bool {
    let out = course.outflow(lip);
    out.is_some_and(|(flow, strips)| flow <= 0.0 || strips.iter().all(|v| *v <= 0.0))
}

/// Every curtain of a course.
#[derive(Clone)]
struct Curtains {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Which of its water each draws ([`curtain::PART_LAYOUT`]): all of it,
    /// then a part a fall.
    parts: wgpu::Buffer,
    /// Where each fall's lies in the vertices and the indices.
    sheets: Arc<[curtain::Sheet]>,
    /// How a solved river runs over each fall by now, and how it did when its
    /// vertices were made, as of `eased` (s).
    solved: Vec<[Option<Solved>; 2]>,
    eased: f64,
}

impl Curtains {
    /// The level of the pool the fall at `point` lands in by now (m, the
    /// course's frame), None where the river is not solved to its lip.
    fn pool(&self, point: usize) -> Option<f32> {
        let of = self.sheets.iter().position(|s| s.point == point)?;
        self.solved[of][0].map(|s| s.pool)
    }

    /// The `falls` (their sheets') as the river runs over them at `now` (s):
    /// the vertices made again of those drawn that show it no more.
    fn follow(
        &mut self,
        queue: &wgpu::Queue,
        course: &River,
        falls: &[(Jet, Option<[f32; 2]>)],
        now: f64,
    ) {
        let dt = (now - self.eased) as f32;
        self.eased = now;
        for (((jet, drawn), sheet), [eased, made]) in
            falls.iter().zip(self.sheets.iter()).zip(&mut self.solved)
        {
            let solved = Solved::of(course, jet);
            *eased = match (&eased, solved) {
                (Some(was), Some(solved)) if dt >= 0.0 => Some(was.eased(&solved, dt)),
                _ => solved,
            };
            let shown = match (&made, &eased) {
                (Some(made), Some(eased)) => made.shows(eased),
                (made, eased) => made.is_none() && eased.is_none(),
            };
            if shown || drawn.is_none() {
                continue;
            }
            *made = *eased;
            let jet = Jet {
                solved: *made,
                ..*jet
            };
            let (vertices, _) = curtain::vertices(&jet);
            let at = u64::from(sheet.base) * size_of::<curtain::CurtainVertex>() as u64;
            crate::traffic::write_buffer(
                queue,
                &self.vertices,
                at,
                bytemuck::cast_slice(&vertices),
            );
        }
    }
}

/// One course's falls as made for a body.
struct Course {
    course: Arc<River>,
    /// The river's mist and the quality's spray share it was made with,
    /// and the falls whose pools it leaves alone: the fluids'.
    mist: f32,
    spray: f32,
    left: Vec<usize>,
    /// Made for a toon style: lumps of froth in place of mist and spray.
    drawn: bool,
    curtain: Option<Curtains>,
    /// Its mist in the body's frame, each cloud with its fall's
    /// [`og_env::river::Fall::point`], and the buffer the frame's sorted
    /// copy is written to.
    blobs: Vec<(usize, mist::MistBlob)>,
    /// Curtain clouds precede the simulated impact clouds rebuilt each frame.
    fixed: usize,
    blob_buffer: Option<wgpu::Buffer>,
    /// Its impacts, each with its fall as it leaves the lip.
    impacts: Vec<(Fall, FoamImpact)>,
    /// Each fall emitter and the size of the fall (m) it adds detail to.
    sprays: Vec<(InternalSystem, f32)>,
    /// Drawn this frame.
    used: bool,
}

impl Course {
    fn fits(
        &self,
        course: &Arc<River>,
        (mist, spray): (f32, f32),
        left: &[usize],
        drawn: bool,
    ) -> bool {
        self.course.same_course(course)
            && self.mist == mist
            && self.spray == spray
            && self.left == left
            && self.drawn == drawn
    }

    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        course: &Arc<River>,
        (mist, spray): (f32, f32),
        left: &[usize],
        drawn: bool,
        before: Option<&Course>,
    ) -> Course {
        let mut jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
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
        let curtain = before.and_then(|c| c.curtain.clone()).or_else(|| {
            let (vertices, indices, sheets) = curtain::curtains(&jets);
            (!indices.is_empty()).then(|| Curtains {
                solved: vec![[None; 2]; sheets.len()],
                eased: f64::INFINITY,
                vertices: buffer(
                    "water curtain",
                    bytemuck::cast_slice(&vertices),
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                ),
                indices: buffer(
                    "water curtain",
                    bytemuck::cast_slice(&indices),
                    wgpu::BufferUsages::INDEX,
                ),
                parts: buffer(
                    "water curtain parts",
                    bytemuck::cast_slice(&vec![curtain::WHOLE; 1 + sheets.len()]),
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                ),
                sheets: sheets.into(),
            })
        });
        // Only curtains need predicted spray emitters and pressure.
        jets.retain(|j| !left.contains(&j.fall.point));
        let blobs: Vec<_> = jets
            .iter()
            .flat_map(|j| {
                let of = j.fall.point;
                let made = match drawn {
                    true => mist::lumps(j, mist),
                    false => mist::blobs(j, mist, false),
                };
                made.into_iter().map(move |b| (of, b))
            })
            .collect();
        let capacity = blobs.len() + left.len() * mist::IMPACTS;
        let blob_buffer = (mist > 0.0 && capacity > 0).then(|| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("water mist"),
                    size: (capacity * size_of::<mist::MistBlob>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        });
        let impacts = jets
            .iter()
            .map(|j| {
                let strike = j.impact();
                let impact = FoamImpact {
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
                    within: receives(&j.fall, j.fall.foot.y),
                    line: j.toward().xz().perp() * j.landing(),
                };
                (j.fall, impact)
            })
            .collect();
        let share = if drawn { 0.0 } else { spray * mist };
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
            left: left.to_vec(),
            drawn,
            curtain,
            fixed: blobs.len(),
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
    /// Where the air has gone over each fall drawn, by its [`super::body::FallAir::key`].
    drifts: HashMap<u64, Drift>,
}

impl Falls {
    pub fn new() -> Self {
        Falls::default()
    }

    /// This frame's falls of `bodies` (each river's: its curtains and mist,
    /// kept for its course), their impacts on their pools and
    /// their emitters at `quality`'s spray share, the mist sorted for `eye`
    /// (the frame's coordinates). What the host drew as a fluid
    /// ([`FallFluids`]) is left to it where the device simulates them
    /// (`fluids`). `drawn`: under a toon style. Courses no body draws any more
    /// are let go. `now`: the time drawn (s), which the wind has carried their
    /// mist until.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bodies: &[WaterBody],
        quality: &WaterQuality,
        (eye, focal, now): (Vec3, f32, f64),
        (fluids, drawn): (bool, bool),
    ) -> FallsFrame {
        for c in &mut self.courses {
            c.used = false;
        }
        let mut plumes: HashMap<u64, Drift> = HashMap::new();
        let mut driven = Vec3::ZERO;
        let mut slots = Vec::new();
        let mut every = Vec::new();
        for (i, body) in bodies.iter().enumerate() {
            let WaterForm::River(river) = &body.form else {
                continue;
            };
            let (mist, spray) = (river.mist.max(0.0), quality.spray.max(0.0));
            // Of each fall the water its curtain draws, by how many seconds
            // ago it left the lip: none of a dry one's.
            let falls: Vec<(Jet, Option<[f32; 2]>)> = (river.course.falls().into_iter())
                .map(|fall| {
                    let fluid = river.fluids.iter().find(|f| f.point == fall.point);
                    let mesh = match fluid.filter(|_| fluids) {
                        _ if dry(&river.course, fall.point) => None,
                        Some(fluid) => Some(fluid.mesh),
                        None => Some([0.0, f32::INFINITY]),
                    };
                    (Jet::new(fall), mesh)
                })
                .collect();
            let without = |of: &dyn Fn(&Jet, [f32; 2]) -> bool| -> Vec<usize> {
                let falls = falls.iter().filter(|(j, m)| !m.is_some_and(|m| of(j, m)));
                falls.map(|(jet, _)| jet.fall.point).collect()
            };
            let left = without(&|jet, [from, to]| from <= jet.time && jet.time <= to);
            let bare = without(&|_, [from, _]| from <= 0.0);
            let found = self
                .courses
                .iter()
                .position(|c| !c.used && c.fits(&river.course, (mist, spray), &left, drawn));
            let slot = found.unwrap_or_else(|| {
                let mut same = self.courses.iter();
                let before = same.find(|c| c.course.same_course(&river.course));
                let made = Course::new(
                    device,
                    queue,
                    &river.course,
                    (mist, spray),
                    &left,
                    drawn,
                    before,
                );
                self.courses.push(made);
                self.courses.len() - 1
            });
            self.courses[slot].used = true;
            if let Some(made) = &mut self.courses[slot].curtain {
                made.follow(queue, &river.course, &falls, now);
            }
            let course = &mut self.courses[slot];
            course.blobs.truncate(course.fixed);
            let mut carried = Vec::with_capacity(falls.len());
            for (k, &(mut jet, mesh)) in falls.iter().enumerate() {
                let point = jet.fall.point;
                let impact = mesh.is_some() && left.contains(&point);
                if impact {
                    jet.solved = course.curtain.as_ref().and_then(|c| c.solved[k][0]);
                }
                let clouds = impact.then(|| mist::blobs(&jet, mist, true));
                if let Some(blobs) = &clouds {
                    course.blobs.extend(blobs.iter().map(|&b| (point, b)));
                }
                let Some(air) = river.air.iter().find(|a| a.point == point) else {
                    continue;
                };
                let (wind, hang) = (air.wind, mist::hang(&jet));
                let mut drift =
                    (self.drifts.remove(&air.key)).unwrap_or_else(|| Drift::new(now, wind));
                drift.blow(now, wind, hang);
                let mut plume = drift.plume(hang);
                // The fluid carries its own spray away. Wind moves the
                // billows through the impact zone, not the zone itself.
                if impact {
                    plume.along = Vec3::ZERO;
                    plume.bend = Vec3::ZERO;
                }
                plumes.insert(air.key, drift);
                carried.push((point, plume));
                if wind != Vec3::ZERO && mesh.is_some() && !drawn {
                    let clouds = clouds.unwrap_or_else(|| mist::blobs(&jet, mist, false));
                    let water = mist::water(&clouds, &plume, eye);
                    driven += wind * (water * mist::strikes(wind.length()));
                }
            }
            let mut curtains: Vec<(Range<u32>, u32)> = Vec::new();
            if let Some(made) = &self.courses[slot].curtain {
                let mut parts = vec![curtain::WHOLE];
                for (k, (sheet, (_, mesh))) in made.sheets.iter().zip(&falls).enumerate() {
                    // A fall whose lip the curtain hangs from has no end there.
                    let part = mesh.map_or(curtain::WHOLE, |[from, to]| {
                        let hangs = from <= 0.0;
                        [
                            if hangs { curtain::WHOLE[0] } else { from },
                            to.min(curtain::WHOLE[1]),
                        ]
                    });
                    parts.push(part);
                    let Some(mesh) = mesh else { continue };
                    let instance = if part == curtain::WHOLE {
                        0
                    } else {
                        1 + k as u32
                    };
                    // The river's own surface runs to a lip it is solved to.
                    let brink = !river.course.resolves(sheet.point);
                    for part in sheet.of(*mesh, brink).into_iter().filter(|p| !p.is_empty()) {
                        match curtains.last_mut() {
                            Some((last, of)) if last.end == part.start && *of == instance => {
                                last.end = part.end;
                            }
                            _ => curtains.push((part, instance)),
                        }
                    }
                }
                if curtains.iter().any(|(_, of)| *of > 0) {
                    let parts = bytemuck::cast_slice(&parts);
                    crate::traffic::write_buffer(queue, &made.parts, 0, parts);
                }
            }
            slots.push((i, slot, curtains, carried));
            every.push((i, bare));
        }
        self.drifts = plumes;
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
            bare: every,
            driven,
            ..FallsFrame::default()
        };
        for (body, slot, curtains, carried) in slots {
            let Some(slot) = moved[slot] else {
                continue;
            };
            let c = &self.courses[slot];
            // On the pool where it stands: a solved one rises and sinks.
            frame.impacts.extend(c.impacts.iter().map(|(fall, impact)| {
                let pool = (c.curtain.as_ref()).and_then(|made| made.pool(fall.point));
                let pool = pool.unwrap_or(impact.centre.y);
                FoamImpact {
                    centre: impact.centre.with_y(pool),
                    within: receives(fall, pool),
                    ..*impact
                }
            }));
            for (s, size) in &c.sprays {
                let span = size * focal;
                let to_eye = eye - s.transform.w_axis.truncate();
                if to_eye.length_squared() * quality.spray_pixels.powi(2) <= span * span {
                    frame.spray.push(bodies[body].throws(s.clone()));
                }
            }
            if let Some(buffer) = &c.blob_buffer
                && !c.blobs.is_empty()
            {
                let plume = |point| {
                    let of = carried.iter().find(|(p, _)| *p == point);
                    of.map_or_else(Default::default, |(_, plume)| *plume)
                };
                let pool = |point| c.curtain.as_ref().and_then(|made| made.pool(point));
                let sorted = match c.drawn {
                    true => mist::afloat(&c.blobs, pool, eye),
                    false => mist::sorted(&c.blobs, plume, eye),
                };
                crate::traffic::write_buffer(queue, buffer, 0, bytemuck::cast_slice(&sorted));
            }
            if !curtains.is_empty() || !c.blobs.is_empty() {
                frame.draws.push(FallDraw {
                    body,
                    slot,
                    curtains,
                });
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
            if let Some(made) = &c.curtain
                && !d.curtains.is_empty()
            {
                pass.set_pipeline(curtain);
                pass.set_vertex_buffer(0, made.vertices.slice(..));
                pass.set_vertex_buffer(1, made.parts.slice(..));
                pass.set_index_buffer(made.indices.slice(..), wgpu::IndexFormat::Uint32);
                for (part, of) in &d.curtains {
                    pass.draw_indexed(part.clone(), 0, *of..*of + 1);
                    calls += 1;
                }
            }
            if let Some(blobs) = &c.blob_buffer
                && !c.blobs.is_empty()
            {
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
pub(crate) fn brink_run(fall: &Fall) -> f32 {
    Jet::new(*fall).brink_run()
}

pub(crate) use jet::brink_level;

/// The falls' own modules for [`crate::shader_sources`]: none (no compute;
/// the curtain and the mist are parts of the surface's module, in
/// `super::pipelines`).
pub(crate) fn shader_sources(_add: &mut dyn FnMut(&str, String)) {}
