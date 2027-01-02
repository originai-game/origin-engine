//! Probe global illumination: the irradiance
//! field's live entries (field.rs), relit while the game runs by dynamic
//! diffuse global illumination (Majercik et al., "Dynamic Diffuse Global
//! Illumination with Ray-Traced Irradiance Fields", JCGT 2019) in cascades
//! that scroll ahead of the camera and in the live regions fixed over
//! their boxes, traced in software against a simplified scene
//! (`gi_scene.rs`), the path Lumen takes where there is no hardware ray
//! tracing. A port of Wicked Engine's DDGI (MIT,
//! `third_party/wicked-ddgi`); NVIDIA's RTXGI is under the NVIDIA RTX SDK
//! licence, not ported.
//!
//! Until the field settles, before the lit passes ([`crate::post`]'s `gi-probes`):
//!
//! 1. **Trace** (`gi_trace.wgsl`): each probe of this frame's slice casts
//!    [`Trace::rays`] rays (a spherical Fibonacci set turned at random
//!    each frame) through the scene's two-level BVH. A ray leaving the
//!    scene takes the sky; a hit takes the sun and one local light (of all
//!    that reach the probes, in view or not: [`reaching`]) behind shadow rays, the field's own light there (so each frame adds a
//!    bounce) and the surface's emission.
//! 2. **Blend** (`gi_blend.wgsl`): each probe gathers its rays into a 6 × 6
//!    octahedral radiance map filtered in time by the multiscale mean
//!    estimator, projected onto first-order harmonics (irradiance over π,
//!    deringed) in its record, and an 8 × 8 map of the distance moments
//!    its visibility test reads, blended in time in a history of its own
//!    and written to its tile of the moments atlas (field_moments.rs); it
//!    moves off the surfaces nearest it, and one inside geometry is marked
//!    so the lit passes leave it out.
//!
//! The cascades are [`COUNTS`] probes each, the first
//! [`GlobalIllumination::spacing`] apart, each next one twice as far
//! apart, centred [`AHEAD`] of their extent ahead of the camera: on the
//! world's cells of their spacing, so a camera moving or turning through
//! a cell's width moves the grid by one plane of probes and the rest keep
//! what they hold. Cascade `c` updates a `2^c`-th of its probes a frame. In
//! the frame the light leaps ([`leapt`]: a lightning strike) every probe of
//! the cascades and the live regions is updated, twice
//! ([`LEAP_BOUNCES`]). The live regions need no cascades: a
//! scene with them and no [`crate::PostEffects::gi`] traces its regions
//! alone.

use crate::field::{Entry, Grid, IrradianceRegion, RECORD};
use crate::gi_colors::Colors;
use crate::gi_scene::{GiScene, Level, Map, Placed, Source};
use crate::gpu::copy::GpuCopy;
use crate::probes::RoomLight;
use crate::scene::{LightDesc, LightKind};
use glam::{IVec3, Mat3, Vec3};

/// Bounced light from the irradiance field's probes, traced round the
/// camera and in the live regions ([`crate::PostEffects::gi`]), and the
/// screen's near-field bounce over it where the quality draws it
/// (`RenderQuality::ssgi`, ssgi.rs). The cascades and rays are the
/// quality's (`RenderQuality::gi_cascades`, `gi_rays`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobalIllumination {
    /// The finest cascade's distance between probes, in metres (each next
    /// cascade's is twice its).
    pub spacing: f32,
    /// Scales the light surfaces bounce (1 physical); the sky's light and
    /// emission are not scaled.
    pub intensity: f32,
}

impl Default for GlobalIllumination {
    fn default() -> Self {
        GlobalIllumination {
            spacing: 1.0,
            intensity: 1.0,
        }
    }
}

/// What the probe GI traces this frame: its settings with the quality's
/// cascades (0: the live regions alone) and rays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trace {
    pub spacing: f32,
    pub cascades: u32,
    /// Rays a probe casts each time it is updated, 32 to 256.
    pub rays: u32,
    pub intensity: f32,
    /// For a reference capture, whose light stands still: every cascade is
    /// updated every frame, each update weighs in a mean of them all, and
    /// after [`capture_frames`] the probes are left as they are.
    pub capture: bool,
}

/// The most cascades.
pub const CASCADES: usize = 4;
/// The live region probes a frame updates, over every region: past it,
/// each region updates a share of its probes a frame (a power of two).
const REGION_BUDGET: u32 = 2048;
/// The probes a frame that updates them all traces with all their rays
/// ([`leap_rays`]): four cascades' and two large rooms' live regions.
const LEAP_PROBES: u64 = 16384;
/// How often such a frame updates them: what comes in at a window lights the
/// depth of a room off its floor and walls.
const LEAP_BOUNCES: u32 = 2;
/// How often a frame updates the probes a jump of the view brought in, which
/// start from no light at all: a room lit by its windows alone has most of its
/// light from its third bounce and on.
const JUMP_BOUNCES: u32 = 16;
/// The rays each of them casts a bounce, others every time.
const JUMP_RAYS: u32 = 32;
/// The bounces after the first each of which counts as much as all before it,
/// for their light to carry; those after them only average its noise out.
const JUMP_CARRIES: u32 = 6;
/// How far ahead of the camera a cascade's centre lies, as a share of its
/// extent along each axis ([`plan`]): looking along an axis, five of its
/// sixteen cells, so the camera sits three to four cells in from the face
/// behind it, clear of the fade over a cascade's outer two cells, and the
/// cascade reaches nine cells ahead at full weight.
const AHEAD: f32 = 0.3125;
/// Each cascade's probes along x, y and z.
pub const COUNTS: [u32; 3] = [16, 8, 16];
/// The radiance map's texels (`GI_RADIANCE`²) and the estimator's vec4 a
/// texel (`gi_blend.wgsl`), and the moments' texels a probe.
const RADIANCE_TEXELS: usize = 36;
const ESTIMATOR_WORDS: usize = 3;
const MOMENT_TEXELS: usize = crate::field_moments::MOMENTS * crate::field_moments::MOMENTS;
/// The radiance's short window blend (Wicked's blendSpeed) and the
/// distance maps' blend a frame.
const SHORT_BLEND: f32 = 0.08;
const DEPTH_BLEND: f32 = 0.05;

/// The updates a capture's probes take. Weighted by their number they are
/// worth three quarters as many of one weight, and the first, which light
/// had not yet bounced into, a two-thousandth of the mean.
const CAPTURE_UPDATES: u64 = 48;

/// The frames that settle a capture's probes ([`Trace::capture`]).
pub(crate) fn capture_frames(regions: &[IrradianceRegion]) -> u64 {
    CAPTURE_UPDATES * u64::from(region_period(regions))
}

/// The frames after which the probes of an entry updated one frame in
/// `period` keep less than a hundredth of what they first saw.
fn settle_frames(period: u32) -> u64 {
    let blend = (SHORT_BLEND * 0.5).min(DEPTH_BLEND);
    let updates = (0.01_f32.ln() / (1.0 - blend).ln()).ceil() as u64;
    // A probe's first sample lands within its entry's period of the start.
    (1 + updates) * u64::from(period)
}

/// The frames after which a room's light has settled, for its last capture: an
/// entry that shows its light updates a few of its probes a frame from then on
/// ([`due`]), so [`settle_frames`] alone ends before what bounces between the
/// walls is in them. As much again as the finest entry takes gives each
/// entry's probes 56 to 66 updates.
fn room_frames(period: u32) -> u64 {
    settle_frames(period) + settle_frames(1)
}

/// The updates after which a probe shows its light: its short mean holds
/// less than a tenth of its first sample. The refresh goes on from there.
const SHOWN: u64 = 32;
/// The settled probes of an entry one refresh updates: one in this many,
/// once it has held its light for [`REFRESH_AGE`] times as many frames.
const REFRESH_PERIOD: u32 = 16;
/// The same where an entry has only just shown its light. Its probes hold
/// the noise of a few updates then, neighbours each their own, which a wall
/// shows as stains.
const YOUNG_PERIOD: u32 = 4;
/// The frames an entry is refreshed one in `n` for, for each of the `n`.
const REFRESH_AGE: u64 = 128;
/// The frames the refresh goes on for under light that holds.
const REFRESH_FRAMES: u64 = 2048;

/// The most an update may weigh in a probe's mean for a light that changed
/// ([`Settling::follow`]): a probe has gone half way to it in three.
const SHARE: f32 = 0.25;
/// How fast that weight falls again: updates weigh as in a mean of all since
/// the change in which the `n`th counts `n^(FORGET - 1)` times, so the light
/// before it, and what of it the surfaces still bounce, is forgotten.
const FORGET: f32 = 7.0;

/// How far an entry's probes have settled.
#[derive(Clone, Debug, Default, PartialEq)]
struct Settling {
    /// Frames traced since the light or the scene last changed.
    age: u64,
    /// Those since its probes last had their light to settle again: small
    /// displacements, which hold `age` back, leave them what they know.
    known: u64,
    /// The first cells its grid left, and the frame it left each: the probes
    /// of the cells it took in since are younger than the rest.
    left: Vec<(u64, IVec3)>,
    /// The least an update weighs in its probes' means ([`SHARE`]).
    share: f32,
}

impl Settling {
    /// The light went `pace` of what it may without settling again
    /// ([`Illumination::pace`], [`stride`]), and its probes are updated one
    /// frame in `period`. A light that goes slowly is followed by as little
    /// as it goes, so a day passing never throws the means away. An object
    /// that moves is no change of the light: its probes settle as they do
    /// without one.
    fn follow(&mut self, pace: f32, period: u32) {
        self.share = self.share.max(SHARE * (pace * period as f32).min(1.0));
    }

    /// Its probes have their light to settle again.
    fn start(&mut self) {
        (self.age, self.known) = (0, 0);
    }

    /// One in `period` of its probes were updated.
    fn updated(&mut self, period: u32) {
        self.share /= 1.0 + self.share / (FORGET * period as f32);
    }

    /// The share of its probes a refresh at `frame` updates (one in this
    /// many): fewer the longer the youngest of them have held their light.
    fn refresh_period(&self, frame: u64) -> u32 {
        let taken_in = self.left.iter().map(|(at, _)| frame.saturating_sub(*at));
        let age = taken_in.fold(self.known, u64::min);
        let period = age.div_ceil(REFRESH_AGE).min(u64::from(REFRESH_PERIOD)) as u32;
        period.next_power_of_two().max(YOUNG_PERIOD)
    }

    /// What `slice` of `grid` has to trace at `frame`: all of it, all but the
    /// cells the grid has held long enough, or nothing.
    fn due(&self, slice: Slice, grid: &Grid, frame: u64) -> Option<Slice> {
        let window = SHOWN * u64::from(slice.period);
        if self.age < window {
            return Some(slice);
        }
        let mut young = (self.left.iter())
            .filter(|(at, _)| frame < at + window)
            .peekable();
        young.peek()?;
        let held = young.fold(
            (grid.start, grid.start + grid.counts),
            |(lo, hi), &(_, start)| (lo.max(start), hi.min(start + grid.counts)),
        );
        Some(Slice {
            held: Some(held),
            ..slice
        })
    }
}

/// The rays a probe casts in a frame that updates all `probes` of them
/// ([`leapt`]), `rays` in others: fewer where they are more than
/// [`LEAP_PROBES`], so that a house of live regions does not stall it.
fn leap_rays(rays: u32, probes: usize) -> u32 {
    let share = u64::from(rays) * LEAP_PROBES / (probes as u64).max(1);
    share.clamp(u64::from(rays.min(32)), u64::from(rays)) as u32
}

/// A jump of the view (a camera cut, a teleport) whose probes start from
/// nothing: lit in the frame that shows it and in those before it that no one
/// sees.
struct Jump {
    /// Where each entry's grid started before it.
    from: Vec<IVec3>,
    /// The bounces traced since.
    bounces: u32,
}

/// What a frame of a jump of the view traces of `slices`: of every entry the
/// cells its grid took in since it stood at `from`, all of them. The probes it
/// held stay as they are.
fn entered(entries: &[Entry], slices: &[Slice], from: &[IVec3], frame: u64) -> Vec<Slice> {
    let of = |s: &Slice| {
        let whole = Slice {
            period: 1,
            phase: 0,
            held: None,
            ..*s
        };
        if frame == 0 {
            return Some(whole);
        }
        let Grid { start, counts, .. } = entries[s.entry].grid;
        let was = *from.get(s.entry).filter(|was| **was != start)?;
        let (lo, hi) = (start.max(was), start.min(was) + counts);
        Some(Slice {
            held: lo.cmplt(hi).all().then_some((lo, hi)),
            ..whole
        })
    };
    slices.iter().filter_map(of).collect()
}

/// Keeps of `slices` what a frame has to trace: what each entry's probes
/// need to settle and, while any settles or the light stirs, a share of one
/// settled entry's, which take turns. Nothing once every entry has settled
/// under light that holds.
fn due(
    entries: &[Entry],
    slices: &mut Vec<Slice>,
    settling: &[Settling],
    stirred: bool,
    frame: u64,
) {
    let settled: Vec<Slice> = (slices.iter())
        .filter(|s| settling[s.entry].age >= SHOWN * u64::from(s.period))
        .copied()
        .collect();
    let stirred = stirred || settling.iter().any(|s| s.age < REFRESH_FRAMES);
    *slices = (slices.iter())
        .filter_map(|s| settling[s.entry].due(*s, &entries[s.entry].grid, frame))
        .collect();
    if !settled.is_empty() && (stirred || !slices.is_empty()) {
        let turns = settled.len() as u64;
        let s = settled[(frame % turns) as usize];
        let period = s.period.max(settling[s.entry].refresh_period(frame));
        let phase = ((frame / turns) % u64::from(period)) as u32;
        slices.push(Slice { period, phase, ..s });
    }
}

/// The probes `slices` update, one slice's after another's: each its slot,
/// its slice in the bits over 24. The GPU is handed these alone, for one
/// dispatch over every slice.
fn list(entries: &[Entry], slices: &[Slice]) -> Vec<u32> {
    let mut probes = Vec::new();
    for (k, s) in slices.iter().enumerate() {
        let Grid { start, counts, .. } = entries[s.entry].grid;
        let (first, _) = crate::field::slot_and_key(start, counts);
        let held = |slot: u32| {
            let slot = slot as i32;
            let at = IVec3::new(
                slot % counts.x,
                (slot / counts.x) % counts.y,
                slot / (counts.x * counts.y),
            );
            let w = start + (at - first + counts) % counts;
            s.held
                .is_some_and(|(from, to)| w.cmpge(from).all() && w.cmplt(to).all())
        };
        let slots = (s.phase..counts.element_product() as u32).step_by(s.period as usize);
        probes.extend(
            slots
                .filter(|&slot| !held(slot))
                .map(|slot| (k as u32) << 24 | slot),
        );
    }
    probes
}

/// The share of their probes the live regions update a frame (one in this
/// many): no more than [`REGION_BUDGET`] traced a frame over them all.
fn region_period(regions: &[IrradianceRegion]) -> u32 {
    let probes: usize = regions.iter().map(|r| r.grid().probes()).sum();
    (probes as u32).div_ceil(REGION_BUDGET).next_power_of_two()
}

/// The slices a frame can hold: one per region and per cascade,
/// and the settled probes' refresh (gi_common.wgsl `GI_SLICES`).
const MAX_SLICES: usize = crate::field::REGIONS + CASCADES + 1;
/// The slices' parameters for one bounce, and from one bounce's to the next's.
const PARAMS_BYTES: u64 = (MAX_SLICES * std::mem::size_of::<GiParams>()) as u64;
const PARAMS_STRIDE: u64 = PARAMS_BYTES.next_multiple_of(256);

/// The probes of one cascade.
const fn probes_per_cascade() -> usize {
    (COUNTS[0] * COUNTS[1] * COUNTS[2]) as usize
}

/// The probes of an entry one frame updates: those whose slot index is
/// `phase` mod `period`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slice {
    pub entry: usize,
    pub period: u32,
    pub phase: u32,
    /// The cells from the first to before the second whose probes have
    /// settled, and are left as they are.
    pub held: Option<(IVec3, IVec3)>,
}

/// The live entries for `regions` and `trace`'s cascades (none: the
/// regions alone) for the camera at `eye` looking along unit `forward`,
/// their probes from vec4 `live_at`, a visibility tile each, and the
/// slices frame `frame` updates. The regions' probes are stored in an
/// order of their boxes ([`stored`]), whatever order the scene lists
/// them in, so a region keeps its probes when the list is reordered;
/// the entries stay in the scene's order, which is their priority.
///
/// Each cascade is centred [`AHEAD`] of its extent ahead of the eye,
/// not on it: what the frame shows lies ahead, so a camera-centred grid
/// spends half its probes behind the camera and lights the surfaces it
/// looks at from the next, twice as coarse cascade. A camera 8 m from a
/// room's back wall lit it from 1.5 m probes instead of 0.75 m ones and
/// lost a third of the red wall's bleed on the floor and walls beside it.
/// The regions update a share of their probes a frame so that no more
/// than [`REGION_BUDGET`] of theirs are traced.
pub(crate) fn plan(
    trace: &Trace,
    regions: &[IrradianceRegion],
    eye: Vec3,
    forward: Vec3,
    live_at: usize,
    frame: u64,
) -> (Vec<Entry>, Vec<Slice>) {
    let n = trace.cascades.min(CASCADES as u32) as usize;
    let mut entries = Vec::with_capacity(regions.len() + n);
    let mut push = |grid: Grid, probe: usize, region: bool, bounce: f32| {
        entries.push(Entry {
            grid,
            first: live_at + probe * RECORD,
            tile: Some(probe),
            region,
            bounce,
        });
    };
    let mut probe = 0;
    let mut firsts = vec![0; regions.len()];
    for k in stored(regions) {
        firsts[k] = probe;
        probe += regions[k].grid().probes();
    }
    for (r, first) in regions.iter().zip(firsts) {
        push(r.grid(), first, true, r.intensity.max(0.0));
    }
    let counts = IVec3::from_array(COUNTS.map(|c| c as i32));
    for c in 0..n {
        let spacing = trace.spacing.max(0.05) * (1 << c) as f32;
        let ahead = forward * Vec3::from(COUNTS.map(|c| c as f32)) * (spacing * AHEAD);
        let centre = ((eye + ahead) / spacing).floor().as_ivec3();
        let grid = Grid {
            start: centre - counts / 2,
            spacing,
            counts,
        };
        push(grid, probe, false, trace.intensity.max(0.0));
        probe += grid.probes();
    }
    let region_period = region_period(regions);
    let mut slices = Vec::with_capacity(entries.len());
    for (k, e) in entries.iter().enumerate() {
        // After a restart too: a probe starts from its first update's
        // rays whenever that comes.
        let period = if e.region {
            region_period
        } else if trace.capture {
            1
        } else {
            1u32 << (k - regions.len())
        };
        slices.push(Slice {
            entry: k,
            period,
            phase: (frame % period as u64) as u32,
            held: None,
        });
    }
    (entries, slices)
}

fn rays(trace: &Trace) -> u32 {
    trace.rays.clamp(32, 256)
}

/// The regions' indices in the order their probes are stored: by their
/// boxes and spacing, which is all a region's probes depend on.
fn stored(regions: &[IrradianceRegion]) -> Vec<usize> {
    let key = |r: &IrradianceRegion| [r.min.to_array(), r.max.to_array(), [r.spacing; 3]];
    let mut order: Vec<usize> = (0..regions.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (key(&regions[a]), key(&regions[b]));
        (a.as_flattened().iter())
            .zip(b.as_flattened())
            .map(|(x, y)| x.total_cmp(y))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    order
}

/// Whether the probes traced for `a` hold for `b`: the same grids, rays
/// and storage. Their intensities scale a bounce as it is traced
/// ([`Entry::bounce`]) and the scene's order of the regions is their
/// priority, neither of which a probe's history depends on.
fn same_probes(a: (&Trace, &[IrradianceRegion]), b: (&Trace, &[IrradianceRegion])) -> bool {
    let grid = |r: &IrradianceRegion| (r.min, r.max, r.spacing);
    (a.0.spacing, a.0.cascades, a.0.rays) == (b.0.spacing, b.0.cascades, b.0.rays)
        && a.1.len() == b.1.len()
        && (stored(a.1).into_iter())
            .zip(stored(b.1))
            .all(|(x, y)| grid(&a.1[x]) == grid(&b.1[y]))
}

/// The live probes `trace` and `regions` hold.
pub(crate) fn live_probes(trace: &Trace, regions: &[IrradianceRegion]) -> usize {
    let regions: usize = regions.iter().map(|r| r.grid().probes()).sum();
    trace.cascades.min(CASCADES as u32) as usize * probes_per_cascade() + regions
}

/// A rotation drawn from frame `frame` alone (the rays turn every frame,
/// the same way on every run): a unit quaternion from a hash of it.
fn rotation(frame: u64) -> Mat3 {
    let mut s = frame.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xd1b5_4a32_d192_ed03;
    let mut next = || {
        s ^= s >> 33;
        s = s.wrapping_mul(0xff51_afd7_ed55_8ccd);
        s ^= s >> 33;
        (s >> 40) as f32 / (1u64 << 24) as f32
    };
    // Shoemake's uniform random rotation.
    let (u1, u2, u3) = (next(), next(), next());
    let (a, b) = ((1.0 - u1).sqrt(), u1.sqrt());
    let tau = std::f32::consts::TAU;
    let q = glam::Quat::from_xyzw(
        a * (tau * u2).sin(),
        a * (tau * u2).cos(),
        b * (tau * u3).sin(),
        b * (tau * u3).cos(),
    );
    Mat3::from_quat(q.normalize())
}

/// The side of the cells the eye is taken to when the nearest instances are
/// chosen: the choice stands while it moves within one.
const NEAR_CELL: f32 = 4.0;

/// The middle of `eye`'s cell.
fn near_cell(eye: Vec3) -> Vec3 {
    ((eye / NEAR_CELL).floor() + 0.5) * NEAR_CELL
}

/// The `most` of `all` nearest to `eye`, in the order they are in.
fn nearest(all: &[Placed], eye: Vec3, most: usize) -> Vec<Placed> {
    let mut order: Vec<(f32, u32)> = (all.iter().zip(0..))
        .map(|(p, i)| (p.transform.w_axis.truncate().distance_squared(eye), i))
        .collect();
    if most < order.len() {
        order.select_nth_unstable_by(most, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        order.truncate(most);
    }
    let mut kept = vec![false; all.len()];
    order.iter().for_each(|o| kept[o.1 as usize] = true);
    (all.iter().zip(kept))
        .filter_map(|(p, kept)| kept.then_some(*p))
        .collect()
}

/// Whether the GI traces less than the whole of mesh `i`.
fn simplified(scene: &crate::RenderScene, i: usize) -> bool {
    let most = match leaves(scene, i) {
        Some(_) => crate::gi_scene::MAX_LEAVES,
        None => crate::gi_scene::MAX_BLAS_TRIANGLES,
    };
    (scene.mesh_handle(i).and_then(|h| scene.mesh(h))).is_some_and(|m| m.indices.len() / 3 > most)
}

/// The share of its area mesh `i` covers, one of leaf cards.
fn leaves(scene: &crate::RenderScene, i: usize) -> Option<f32> {
    let foliage = scene.mesh_handle(i).and_then(|h| scene.mesh_foliage(h));
    foliage.filter(|f| f.leaves).map(|f| f.coverage)
}

/// What the level of a source is made from, apart from the scene: a level is
/// made on any thread.
enum Traced<'a> {
    /// A mesh, how finely one that is simplified is, and the share of its
    /// area it covers.
    Mesh(&'a crate::MeshData, Option<f32>, Option<f32>),
    /// A terrain's as it was handed over.
    Handed(&'a std::sync::Arc<Level>),
    /// A terrain's field, and its samples a side.
    Ground(&'a crate::TerrainData, u32),
    Nothing,
}

impl Traced<'_> {
    fn of(scene: &crate::RenderScene, s: Source) -> Traced<'_> {
        match s {
            Source::Mesh(i, _, detail) => (scene.mesh_handle(i))
                .and_then(|h| scene.mesh(h))
                .map_or(Traced::Nothing, |m| {
                    let cell = simplified(scene, i).then(|| crate::gi_scene::mesh_cell(detail));
                    Traced::Mesh(m, cell, leaves(scene, i))
                }),
            Source::Terrain(i, _, samples) => {
                let handed = (scene.traced_terrain(crate::TerrainHandle(i as u32)))
                    .and_then(|ground| ground.level(samples));
                if let Some(level) = handed {
                    return Traced::Handed(level);
                }
                (scene.world.terrains.iter())
                    .find(|t| t.terrain.index() == i)
                    .and_then(|t| scene.terrain(t.terrain))
                    .map_or(Traced::Nothing, |field| Traced::Ground(field, samples))
            }
        }
    }

    fn level(&self) -> std::sync::Arc<Level> {
        match *self {
            Traced::Mesh(m, cell, coverage) => {
                Level::textured(m, crate::gi_scene::MAX_BLAS_TRIANGLES, cell, coverage).into()
            }
            Traced::Handed(level) => level.clone(),
            Traced::Ground(field, samples) => {
                Level::new(crate::gi_scene::terrain_triangles(field, samples)).into()
            }
            Traced::Nothing => Level::new(Vec::new()).into(),
        }
    }
}

/// Whether the GPU holds a texture's colours ([`crate::gi_colors::Textures`]).
type Held<'a> = &'a dyn Fn(crate::TextureHandle) -> bool;

/// What the GI traces of mesh `handle` in `material`, at the identity:
/// nothing of a surface light passes through. `held` answers whether the GPU
/// has a texture to read colours off.
fn surface(
    scene: &crate::RenderScene,
    gi: &mut GiScene,
    handle: crate::MeshHandle,
    material: crate::MaterialHandle,
    tint: Vec3,
    held: Held<'_>,
) -> Option<Placed> {
    let mean = |gi: &mut GiScene, slot: u32| {
        crate::TextureHandle::from_slot(slot).map_or(Vec3::ONE, |t| {
            scene.texture_mean(t).unwrap_or_else(|| {
                gi.texture_mean(t.index(), scene.texture_revision(t.index()), || {
                    scene.texture(t)
                })
            })
        })
    };
    let m = scene.standard_material(material)?;
    if m.transparent != 0 && m.opacity < 0.5 || m.transmission > 0.5 {
        return None;
    }
    scene.mesh(handle).filter(|d| !d.indices.is_empty())?;
    let source = Source::Mesh(handle.index(), scene.mesh_revision(handle.index()), 0);
    // A map's blue is most of a material's metalness: 1 beside one that is none.
    let metal = m.metalness * mean(gi, m.metalnessMap).z;
    let plain = m.color * (1.0 - metal.clamp(0.0, 1.0)) * tint;
    let albedo = plain * mean(gi, m.map);
    let uv = m.uv_transforms()[crate::UvTransform::MAP];
    // A card's texels past its cut-out are no colour of it.
    let map = crate::TextureHandle::from_slot(m.map)
        .filter(|&t| m.foliage <= 0.0 && m.alphaTest <= 0.0 && gi.stands(material, uv) && held(t))
        .map(|texture| Map {
            texture,
            uv,
            albedo: plain.max(Vec3::ZERO),
        });
    let emissive = m.emissive * m.emissiveIntensity.max(0.0) * mean(gi, m.emissiveMap);
    Some(Placed {
        source,
        transform: glam::Mat4::IDENTITY,
        albedo: albedo.clamp(Vec3::ZERO, Vec3::ONE),
        map,
        foliage: m.foliage.clamp(0.0, 1.0),
        coverage: leaves(scene, handle.index()),
        emissive,
        two_sided: m.side != 0,
    })
}

/// The objects the GI traces: every opaque mesh instance that casts shadows,
/// at a level of detail the camera has no say in.
fn objects(scene: &crate::RenderScene, gi: &mut GiScene, held: Held<'_>) -> Vec<Placed> {
    let mut out = Vec::with_capacity(scene.objects.instances.len());
    // A surface drawn in its mesh's box (`shape_at`) is none of the box's
    // walls, which would shut the probes round it in the dark.
    let drawn: Vec<bool> = scene.shaders().iter().map(|s| s.draws_shape()).collect();
    let boxed = |m| (scene.material_shader(m)).is_some_and(|(s, _)| drawn[s.index()]);
    for inst in &scene.objects.instances {
        // Of two levels of detail that cross-fade, the one coming in.
        if !inst.cast_shadows || inst.fx.fade_out || boxed(inst.material) {
            continue;
        }
        let (mesh, material) = scene.traced(inst.mesh, inst.material);
        if let Some(hit) = surface(scene, gi, mesh, material, inst.fx.tint, held) {
            out.push(Placed {
                transform: inst.transform,
                ..hit
            });
        }
    }
    crate::gi_scene::set_details(&mut out, |i| simplified(scene, i));
    out
}

/// Whether something traced casts no shadow yet: it fades in, less than half
/// of it shown, and no level of detail going out casts in its place.
fn arriving(scene: &crate::RenderScene) -> bool {
    let instances = || scene.objects.instances.iter().filter(|i| i.cast_shadows);
    let place = |i: &crate::Instance| i.transform.to_cols_array().map(f32::to_bits);
    let mut early = instances()
        .filter(|i| i.fx.reveal < 0.51 && !i.fx.fade_out)
        .peekable();
    if early.peek().is_none() {
        return false;
    }
    let leaving: std::collections::HashSet<_> =
        instances().filter(|i| i.fx.fade_out).map(place).collect();
    early.any(|i| !leaving.contains(&place(i)))
}

/// How many of what stands are traced beside `objects` objects: the room
/// they leave, in steps, so that one more leaves the choice as it was.
fn beside(objects: usize) -> usize {
    let most = crate::gi_scene::MAX_INSTANCES;
    most.saturating_sub(objects.next_multiple_of(most / 64))
}

/// Resolve the resources once per part, before expanding any instance set.
/// An upload elsewhere in the scene can advance the resource generation
/// without changing a single surface the probes trace.
fn standing(
    scene: &crate::RenderScene,
    gi: &mut GiScene,
    held: Held<'_>,
) -> Vec<(Option<crate::ScatterInstances>, Placed)> {
    let mut parts = Vec::new();
    // Use the set, not the camera's culled list: the tree behind the
    // camera can shade a probe in front of it. Parts share one placement.
    let draws = &scene.world.scatters;
    for (i, draw) in draws.iter().enumerate() {
        let placed = &draws[crate::ScatterDraw::placed_by(draws, i)];
        let Some(inst) = placed.instances.filter(|_| placed.scatter.traced) else {
            continue;
        };
        if scene.absent(draw.mesh) {
            continue;
        }
        let (mesh, material) = scene.traced(draw.mesh, draw.material);
        let Some(hit) = surface(scene, gi, mesh, material, Vec3::ONE, held) else {
            continue;
        };
        parts.push((Some(inst), hit));
    }
    let mut out = Vec::new();
    let layer_albedo = |gi: &mut GiScene, l: &crate::TerrainLayer| {
        l.color
            * l.albedo.map_or(Vec3::ONE, |h| {
                scene.texture_mean(h).unwrap_or_else(|| {
                    gi.texture_mean(h.index(), scene.texture_revision(h.index()), || {
                        scene.texture(h)
                    })
                })
            })
    };
    let terrain_albedo = |gi: &mut GiScene, t: &crate::Terrain| {
        if t.layers.is_empty() {
            return Vec3::splat(0.5);
        }
        if t.layers.len() > 1 {
            let ground = scene.traced_terrain(t.terrain);
            let shares = match scene.terrain(t.terrain) {
                Some(field) => crate::gi_scene::layer_shares(field),
                None => ground.map_or_else(Vec::new, |g| g.shares.clone()),
            };
            let shares = &shares[..shares.len().min(t.layers.len())];
            let total: f64 = shares.iter().sum();
            if total > 0.0 {
                let mut weighted = Vec3::ZERO;
                for (layer, share) in t.layers.iter().zip(shares) {
                    if *share > 0.0 {
                        weighted += layer_albedo(gi, layer) * (share / total) as f32;
                    }
                }
                return weighted.clamp(Vec3::ZERO, Vec3::ONE);
            }
        }
        layer_albedo(gi, &t.layers[0]).clamp(Vec3::ZERO, Vec3::ONE)
    };
    // Each terrain's, once: a stamp takes its terrain's too.
    let grounds: Vec<Vec3> = (scene.world.terrains.iter())
        .map(|t| terrain_albedo(gi, t))
        .collect();
    for (t, &albedo) in scene.world.terrains.iter().zip(&grounds) {
        // A streamed one is traced as what it was handed.
        if !t.visible
            || scene.terrain(t.terrain).is_none() && scene.traced_terrain(t.terrain).is_none()
        {
            continue;
        }
        let index = t.terrain.index();
        out.push(Placed {
            source: Source::Terrain(
                index,
                scene.terrain_revision(index),
                crate::gi_scene::TERRAIN_SAMPLES,
            ),
            transform: t.transform,
            albedo,
            map: None,
            foliage: 0.0,
            coverage: None,
            emissive: Vec3::ZERO,
            two_sided: false,
        });
    }
    // A terrain's stamps are its ground where its holes are cut (a cave,
    // an arch, an overhang): without them the probes under the holes see
    // the heightfield's back faces and nothing of the light in the cave.
    for st in &scene.world.terrain_stamps {
        let Some(t) = scene.world.terrains.get(st.terrain) else {
            continue;
        };
        if !t.visible || scene.mesh(st.mesh).is_none_or(|d| d.indices.is_empty()) {
            continue;
        }
        // Its faces under the ground take the layers that are not the
        // surface's alone (a cave's rock, not the grass over it).
        let under: Vec<_> = t.layers.iter().filter(|l| !l.surface_only).collect();
        let albedo = if under.is_empty() {
            grounds[st.terrain]
        } else {
            let sum = under
                .iter()
                .fold(Vec3::ZERO, |a, l| a + layer_albedo(gi, l));
            (sum / under.len() as f32).clamp(Vec3::ZERO, Vec3::ONE)
        };
        out.push(Placed {
            source: Source::Mesh(st.mesh.index(), scene.mesh_revision(st.mesh.index()), 0),
            transform: st.transform,
            albedo,
            map: None,
            foliage: 0.0,
            coverage: None,
            emissive: Vec3::ZERO,
            two_sided: false,
        });
    }
    parts.extend(out.into_iter().map(|p| (None, p)));
    parts
}

/// [`standing`], collected again only when what it reads changes: a world of
/// many copies stands still through most frames.
#[derive(Default)]
struct Standing {
    /// The scene, the renderer's resources ([`GiProbes::prepare`]) and
    /// [`standing_hash`].
    key: Option<(u64, u64, u64)>,
    /// The instance sets it was collected from. A set is replaced, never
    /// written, and one held here keeps its address its own.
    sets: Vec<std::sync::Arc<og_render_data::instances::InstanceSet>>,
    parts: Vec<(Option<crate::ScatterInstances>, Placed)>,
    /// The copies, then the ground: terrains and what is laid over them.
    all: Vec<Placed>,
    /// How many of `all` are ground.
    ground: usize,
    /// The nearest of `all` to the middle of the eye's cell, as many as are
    /// traced, when they are more.
    near: Option<(Vec3, usize, Vec<Placed>)>,
}

impl Standing {
    /// Brings it to the scene's; whether it changed.
    fn update(
        &mut self,
        scene: &crate::RenderScene,
        gi: &mut GiScene,
        (id, assets): (u64, u64),
        held: Held<'_>,
    ) -> bool {
        let key = (id, assets, standing_hash(scene));
        let sets = &scene.world.instance_sets;
        let same = self.sets.len() == sets.len()
            && (self.sets.iter().zip(sets.values())).all(|(a, b)| std::sync::Arc::ptr_eq(a, b));
        if self.key == Some(key) && same {
            return false;
        }
        let parts = standing(scene, gi, held);
        let previous = self.key.replace(key);
        if same && previous.is_some_and(|k| (k.0, k.2) == (id, key.2)) && parts == self.parts {
            return false;
        }
        self.parts = parts;
        self.sets = sets.values().cloned().collect();
        self.all.clear();
        for &(inst, hit) in &self.parts {
            let Some(inst) = inst else {
                self.all.push(hit);
                continue;
            };
            let Some(set) = sets.get(&inst.set) else {
                continue;
            };
            let model = inst.transform
                * glam::Mat4::from_translation(Vec3::from_array(set.origin.map(|x| x as f32)));
            for copy in set.instances.iter().filter(|copy| copy.kind == inst.kind) {
                self.all.push(Placed {
                    transform: model * copy.transform(),
                    ..hit
                });
            }
        }
        self.ground = self.parts.iter().filter(|p| p.0.is_none()).count();
        crate::gi_scene::set_details(&mut self.all, |i| simplified(scene, i));
        self.near = None;
        true
    }

    /// The `most` of them the probes about the cell `cell` can trace: the
    /// ground, whose origin may lie far from where one stands on it, and the
    /// nearest copies.
    fn near(&mut self, cell: Vec3, most: usize) -> &[Placed] {
        if self.all.len() <= most {
            self.near = None;
            return &self.all;
        }
        if (self.near.as_ref()).is_none_or(|n| (n.0, n.1) != (cell, most)) {
            let (copies, ground) = self.all.split_at(self.all.len() - self.ground);
            let ground = &ground[..ground.len().min(most)];
            let mut near = nearest(copies, cell, most - ground.len());
            near.extend_from_slice(ground);
            self.near = Some((cell, most, near));
        }
        &self.near.as_ref().expect("chosen above").2
    }
}

#[test]
fn probe_hits_keep_leaf_pigment_and_track_mesh_revisions() {
    let mut scene = crate::RenderScene::new();
    let mut gi = GiScene::default();
    let traced = |scene: &crate::RenderScene, gi: &mut GiScene| {
        let mut placed = objects(scene, gi, &|_| false);
        let mut kept = Standing::default();
        kept.update(scene, gi, (1, 1), &|_| false);
        placed.extend(kept.all);
        placed
    };
    let leaf = |green| crate::MeshData {
        vertices: [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
            .map(|position| crate::Vertex {
                position,
                color: [0.25, green, 0.125, 1.0],
                ..Default::default()
            })
            .to_vec(),
        indices: vec![0, 1, 2],
    };
    let mesh = scene.add_mesh(leaf(0.5));
    let material = scene.add_standard_material(crate::StandardMaterial {
        foliage: 0.75,
        color: Vec3::ONE,
        ..Default::default()
    });
    scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
    scene.objects.instances[0].fx.tint = Vec3::new(0.5, 1.0, 0.25);
    let first = traced(&scene, &mut gi)[0];
    assert_eq!(first.albedo, Vec3::new(0.5, 1.0, 0.25));
    assert_eq!(first.foliage, 0.75);
    gi.update(&[first], |_| {
        Level::textured(scene.mesh(mesh).unwrap(), 1, Some(1.0), None).into()
    });
    assert_eq!(gi.words[2][3], 0x5ab480 as f32);
    assert!(scene.set_mesh(mesh, leaf(0.25)));
    let revised = traced(&scene, &mut gi)[0];
    gi.update(&[revised], |_| {
        Level::textured(scene.mesh(mesh).unwrap(), 1, Some(1.0), None).into()
    });
    assert_eq!(gi.words[2][3], 0x5a8080 as f32);

    use og_render_data::instances::{Instance, InstanceSet};
    scene.world.instance_sets.insert(
        0,
        InstanceSet::new(
            [5., 0., -2.],
            [0, 1]
                .map(|kind| Instance::new(Vec3::X, glam::Quat::IDENTITY, Vec3::ONE, kind, 0))
                .to_vec(),
        )
        .into(),
    );
    let draw = crate::ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: Default::default(),
        impostor: None,
        with: None,
        lods: Default::default(),
        lod_materials: Default::default(),
        instances: Some(crate::ScatterInstances {
            set: 0,
            kind: 1,
            transform: glam::Mat4::from_scale(Vec3::splat(2.)),
        }),
    };
    scene.world.scatters.extend([
        draw,
        crate::ScatterDraw {
            with: Some(0),
            instances: None,
            ..draw
        },
    ]);
    let hits = traced(&scene, &mut gi);
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[1], hits[2]);
    assert_eq!(hits[1].transform.w_axis.truncate(), Vec3::new(12., 0., -4.));
    assert_eq!(hits[1].albedo, Vec3::ONE);

    // The copies are collected again when their set is replaced by one as
    // long, or the entity that places them moves, and only then.
    let mut kept = Standing::default();
    assert!(kept.update(&scene, &mut gi, (1, 1), &|_| false));
    assert!(!kept.update(&scene, &mut gi, (1, 1), &|_| false));
    assert!(!kept.update(&scene, &mut gi, (1, 2), &|_| false));
    assert!(scene.set_mesh(mesh, leaf(0.75)));
    assert!(kept.update(&scene, &mut gi, (1, 3), &|_| false));
    assert_eq!(
        kept.all[0].source,
        Source::Mesh(mesh.index(), scene.mesh_revision(mesh.index()), 0)
    );
    let mut set = (*scene.world.instance_sets[&0]).clone();
    set.instances[1].position = [2., 0., 0.];
    scene.world.instance_sets.insert(0, set.into());
    assert!(kept.update(&scene, &mut gi, (1, 1), &|_| false));
    assert_eq!(kept.near(Vec3::ZERO, 9)[0].transform.w_axis.x, 14.);
    for draw in &mut scene.world.scatters {
        if let Some(inst) = &mut draw.instances {
            inst.transform.w_axis.x = 1.;
        }
    }
    assert!(kept.update(&scene, &mut gi, (1, 1), &|_| false));
    assert_eq!(kept.near(Vec3::ZERO, 9)[0].transform.w_axis.x, 15.);

    // Among more copies than are traced the ground one stands on is, however
    // far off its origin lies.
    let ground = scene.add_terrain(crate::TerrainData::flat(glam::Vec2::splat(9e3), 2, 2));
    scene.world.terrains.push(crate::Terrain {
        transform: glam::Mat4::from_translation(Vec3::X * 4e3),
        ..crate::Terrain::new(ground)
    });
    assert!(kept.update(&scene, &mut gi, (1, 1), &|_| false));
    let near = kept.near(Vec3::X * 15., 2);
    assert_eq!(near.len(), 2);
    assert!(matches!(near[1].source, Source::Terrain(..)));
    scene.world.terrains.clear();

    // A set the probes are to pass by, all its parts.
    scene.world.scatters[0].scatter.traced = false;
    assert!(kept.update(&scene, &mut gi, (1, 1), &|_| false));
    assert!(kept.all.is_empty());

    let bark = scene.add_standard_material(crate::StandardMaterial {
        color: Vec3::new(0.5, 0.25, 0.125),
        ..Default::default()
    });
    scene.objects.instances[0].material = bark;
    let trunk = traced(&scene, &mut gi)[0];
    assert_eq!(trunk.albedo, Vec3::new(0.25, 0.25, 0.03125));
    assert_eq!(trunk.foliage, 0.0);

    // A tree the camera nears turns to its finer level, both drawn for a
    // while: the light meets one tree, the same all along.
    let near = scene.add_mesh(leaf(1.));
    let far = scene.add_mesh(leaf(1.));
    let card = scene.add_standard_material(crate::StandardMaterial::default());
    scene.set_mesh_levels(&[(near, bark), (far, card)]);
    let drawn = |scene: &mut crate::RenderScene, levels: &[(_, _, f32)]| {
        scene.objects.instances.clear();
        for &(mesh, material, reveal) in levels {
            scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
            let fx = &mut scene.objects.instances.last_mut().unwrap().fx;
            (fx.reveal, fx.fade_out) = (reveal, mesh == far && levels.len() > 1);
        }
    };
    drawn(&mut scene, &[(far, card, 1.)]);
    let tree = traced(&scene, &mut gi);
    assert_eq!(tree[0].source, Source::Mesh(near.index(), 0, 0));
    // From its first frame, where the level going out still draws whole.
    for shown in [0., 0.25] {
        drawn(&mut scene, &[(near, bark, shown), (far, card, 1. - shown)]);
        assert_eq!(traced(&scene, &mut gi), tree);
        assert!(!arriving(&scene), "the other casts");
    }
    drawn(&mut scene, &[(near, bark, 1.)]);
    assert_eq!(traced(&scene, &mut gi), tree);
    // One that comes alone is traced before it casts.
    for (shown, early) in [(0., true), (0.25, true), (0.75, false), (1., false)] {
        drawn(&mut scene, &[(near, bark, shown)]);
        assert_eq!(traced(&scene, &mut gi), tree);
        assert_eq!(arriving(&scene), early, "{shown}");
    }

    // A stone whose metalness is 1 times a map that says it has none.
    let none = scene.add_texture(crate::TextureData {
        width: 1,
        height: 1,
        rgba: vec![255, 200, 0, 255],
        color_space: crate::ColorSpace::Linear,
        mips: crate::Mips::None,
    });
    let stone = scene.add_standard_material(crate::StandardMaterial {
        color: Vec3::splat(0.5),
        metalness: 1.0,
        metalnessMap: none.slot(),
        ..Default::default()
    });
    drawn(&mut scene, &[(mesh, stone, 1.)]);
    assert_eq!(traced(&scene, &mut gi)[0].albedo, Vec3::splat(0.5));
}

/// Where the scene puts what [`standing`] collects, and of what: all it
/// reads but the sets' own instances and the resources.
fn standing_hash(scene: &crate::RenderScene) -> u64 {
    let mut words = Vec::with_capacity(
        3 + scene.world.terrains.len() * 25
            + scene.world.terrain_stamps.len() * 18
            + scene.world.scatters.len() * 20,
    );
    let draws = &scene.world.scatters;
    for (i, draw) in draws.iter().enumerate() {
        let placed = &draws[crate::ScatterDraw::placed_by(draws, i)];
        let Some(inst) = placed.instances.filter(|_| placed.scatter.traced) else {
            continue;
        };
        words.push((inst.set as u64) << 16 | u64::from(inst.kind));
        words.push(draw.mesh.index() as u64);
        words.push(draw.material.index() as u64);
        words.extend((inst.transform.to_cols_array()).map(|f| u64::from(f.to_bits())));
    }
    words.push(u64::MAX);
    words.push(scene.world.terrains.len() as u64);
    for t in &scene.world.terrains {
        words.push(u64::from(t.visible));
        let idx = t.terrain.index();
        words.push(idx as u64);
        words.push(scene.terrain_revision(idx));
        // One made beside the frame may come to a light that is on.
        words.push(u64::from(scene.traced_terrain(t.terrain).is_some()));
        for f in t.transform.to_cols_array() {
            words.push(u64::from(f.to_bits()));
        }
        words.push(t.layers.len() as u64);
        for l in &t.layers {
            for f in l.color.to_array() {
                words.push(u64::from(f.to_bits()));
            }
            words.push(l.albedo.map_or(u64::MAX, |h| h.index() as u64));
            words.push(u64::from(l.surface_only));
        }
    }
    words.push(scene.world.terrain_stamps.len() as u64);
    for st in &scene.world.terrain_stamps {
        words.push(st.terrain as u64);
        words.push(st.mesh.index() as u64);
        for f in st.transform.to_cols_array() {
            words.push(u64::from(f.to_bits()));
        }
    }
    og_core::hash::hash_words(words)
}

/// `GiParams` (gi_trace.wgsl, gi_blend.wgsl), one per slice.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GiParams {
    rotation: [[f32; 4]; 3],
    grid0: [f32; 4],
    grid1: [f32; 4],
    slice: [u32; 4],
    trace: [f32; 4],
    blend: [f32; 4],
    misc: [u32; 4],
    tiles: [u32; 4],
}

/// The most bytes one storage buffer binds whole.
fn storage_limit(device: &wgpu::Device) -> u64 {
    let limits = device.limits();
    (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size) & !15
}

/// A storage buffer grown to fit (in bytes, to a power of two the device
/// binds).
pub(crate) struct Grown {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<wgpu::Buffer>,
    /// Bumped when the buffer is made again.
    generation: u64,
}

impl Grown {
    pub fn new(label: &'static str, extra_usage: wgpu::BufferUsages) -> Grown {
        Grown {
            label,
            usage: wgpu::BufferUsages::STORAGE | extra_usage,
            buffer: None,
            generation: 0,
        }
    }

    /// The buffer, at least `bytes` long; true when it was made again.
    pub fn fit(&mut self, device: &wgpu::Device, bytes: u64) -> bool {
        if self.buffer.as_ref().is_some_and(|b| b.size() >= bytes) {
            return false;
        }
        self.buffer = Some(crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(self.label),
                size: (bytes.max(256).next_power_of_two())
                    .min(storage_limit(device))
                    .max(bytes),
                usage: self.usage,
                mapped_at_creation: false,
            },
        ));
        self.generation += 1;
        true
    }

    pub fn get(&self) -> &wgpu::Buffer {
        self.buffer.as_ref().expect("fitted first")
    }

    pub fn bytes(&self) -> u64 {
        self.buffer.as_ref().map_or(0, wgpu::Buffer::size)
    }
}

/// The trace module (`crate::shaders` validates it): the frame group with
/// the probe sampling, the light tables, the trace.
pub(crate) fn trace_source() -> String {
    format!(
        "{}{}{}{}{}",
        crate::FRAME_WGSL,
        crate::SHADOW_SUN_WGSL,
        crate::clusters::wgsl(),
        wgsl!("foliage_bsdf.wgsl"),
        wgsl!("gi_trace.wgsl")
    )
}

/// The blend module.
pub(crate) fn blend_source() -> String {
    wgsl_library!("gi_common.wgsl", "gi_blend.wgsl").to_string()
}

/// Inputs to gi_trace beyond the grids, BVH and baked field. Compare the
/// actual light records, not just their count, and exclude TAA and clocks.
#[derive(Clone, PartialEq)]
struct Illumination {
    environment: Option<super::environment::EnvironmentKey>,
    scale: f32,
    sun: [f32; 4],
    color: [f32; 4],
    origin: [f32; 4],
    /// Without what drifts ([`crate::clouds::still`]).
    clouds: [[f32; 4]; crate::clouds::CLOUD_VEC4S],
}

/// The share of itself a light may change by and still hold.
const GAIN: f32 = 0.05;
/// The same for a local light that stays where it is: a flame's flicker.
const FLICKER: f32 = 0.35;
/// The angle a sun may turn by, in radians: half a degree.
const TURN: f32 = 0.008_7;

impl Illumination {
    /// How far the light went to `now`, 1 as far as [`Self::holds`] lets it.
    fn pace(&self, now: &Self) -> f32 {
        use super::environment::EnvironmentKey as Key;
        // The origin moved, not the light.
        if self.origin != now.origin {
            return 0.0;
        }
        let swapped = match (&self.environment, &now.environment) {
            (Some(Key::Sky(_)), Some(Key::Sky(_))) => false,
            (Some(Key::Map { map: a, .. }), Some(Key::Map { map: b, .. })) => a != b,
            (a, b) => a != b,
        };
        let v = |a: &[f32; 4]| Vec3::from_slice(a);
        let gain = |a: f32, b: f32| (a - b).abs() / (GAIN * a.abs().max(b.abs()).max(1e-12));
        let turn = v(&self.sun)
            .normalize_or_zero()
            .distance(v(&now.sun).normalize_or_zero());
        let color = v(&self.color).distance(v(&now.color))
            / (GAIN
                * v(&self.color)
                    .length()
                    .max(v(&now.color).length())
                    .max(1e-12));
        (turn / TURN)
            .max(color)
            .max(gain(self.scale, now.scale))
            .max(f32::from(u8::from(swapped)))
    }

    /// Whether probes settled under `self` need only keep up with `now`: a
    /// sun half a degree on, a light a twentieth brighter. Compared with
    /// the light they last settled under, so a day passing starts them
    /// again once it has gone that far.
    fn holds(&self, now: &Self) -> bool {
        let v = |a: &[f32; 4]| Vec3::from_slice(a);
        let near = |a: f32, b: f32| (a - b).abs() <= GAIN * a.abs().max(b.abs());
        self.environment == now.environment
            && self.origin == now.origin
            && self.clouds == now.clouds
            && near(self.scale, now.scale)
            && (0..4).all(|k| near(self.color[k], now.color[k]))
            && (self.sun == now.sun
                || (v(&self.sun).normalize_or_zero()).distance(v(&now.sun).normalize_or_zero())
                    <= TURN)
    }
}

/// The lights of `lights` that reach the probes of `entries`, the
/// [`crate::MAX_LIGHTS`] most important at `eye` of more: not those the
/// camera sees, which a turned head would switch on and off.
fn reaching(lights: &[LightDesc], entries: &[Entry], eye: Vec3) -> Vec<LightDesc> {
    let reach = |l: &LightDesc| {
        l.range > 0.0
            && entries.iter().any(|e| {
                let lo = e.grid.start.as_vec3() * e.grid.spacing;
                let hi = lo + (e.grid.counts - 1).as_vec3() * e.grid.spacing;
                l.position.distance_squared(l.position.clamp(lo, hi)) <= l.range * l.range
            })
    };
    let mut near: Vec<LightDesc> = lights.iter().filter(|l| reach(l)).copied().collect();
    if near.len() > crate::MAX_LIGHTS {
        let score = |l: &LightDesc| crate::clusters::importance(l, eye);
        let mut order: Vec<usize> = (0..near.len()).collect();
        order.sort_by(|&a, &b| score(&near[b]).total_cmp(&score(&near[a])).then(a.cmp(&b)));
        order.truncate(crate::MAX_LIGHTS);
        order.sort_unstable();
        near = order.into_iter().map(|i| near[i]).collect();
    }
    near
}

fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(0.0)
}

/// What the local lights lend a surface two metres off.
fn power(lights: &[LightDesc]) -> f32 {
    (lights.iter())
        .map(|l| 0.25 * luma(l.color) * l.intensity.max(0.0))
        .sum()
}

/// Whether the sun and the local lights rose fourfold in a frame: as far as
/// a probe starts again for (gi_blend.wgsl). The exposure answers at once, so
/// the planes of probes whose turn comes some frames later would stand in
/// the picture as black bands.
fn leapt(was: &[LightDesc], was_sun: Vec3, now: &[LightDesc], sun: Vec3) -> bool {
    power(now) + luma(sun) > 4.0 * (power(was) + luma(was_sun))
}

/// How far the local lights went from `was` to `now` under a sun of radiance
/// `sun`: 1 where half the light there is changed. A lamp in a dark room
/// goes that far when it is switched; one flash among many lamps, a flame's
/// flicker or a lantern carried past go a small part of it.
fn stride(was: &[LightDesc], now: &[LightDesc], sun: Vec3) -> f32 {
    let total = luma(sun) + power(was).max(power(now));
    let first = (was.iter().zip(now)).take_while(|(a, b)| a == b).count();
    let (was, now) = (&was[first..], &now[first..]);
    let last = (was.iter().rev().zip(now.iter().rev()))
        .take_while(|(a, b)| a == b)
        .count();
    let (was, now) = (&was[..was.len() - last], &now[..now.len() - last]);
    let changed = if was.len() == now.len() {
        (was.iter().zip(now))
            .map(|(a, b)| {
                let moved = a.position.distance(b.position) / (0.1 * a.range.max(b.range));
                let turned = match (a.kind, b.kind) {
                    (
                        LightKind::Spot { direction: a, .. },
                        LightKind::Spot { direction: b, .. },
                    ) => 5.0 * a.normalize_or_zero().distance(b.normalize_or_zero()),
                    (a, b) => f32::from(u8::from(a != b)),
                };
                let share = (moved + turned).min(1.0);
                let (a, b) = (power(&[*a]), power(&[*b]));
                (a - b).abs() + share * a.min(b)
            })
            .sum()
    } else {
        power(was) + power(now)
    };
    2.0 * changed / total.max(1e-12)
}

/// Whether `now` are the lights `was`, none of them brighter or dimmer by more
/// than a flame flickers.
fn flickered(was: &[LightDesc], now: &[LightDesc]) -> bool {
    was.len() == now.len()
        && was.iter().zip(now).all(|(a, b)| {
            let (x, y) = (a.intensity, b.intensity);
            (x - y).abs() <= FLICKER * x.abs().max(y.abs())
                && LightDesc { intensity: y, ..*a } == *b
        })
}

#[derive(Clone, Default)]
struct Convergence {
    /// By entry.
    entries: Vec<Settling>,
    /// The light at the last such change, and what this frame's is.
    light: Option<Illumination>,
    now: Option<Illumination>,
    /// The scene's local lights last frame, all of them.
    locals: Vec<LightDesc>,
    /// Those at the last change that had the probes settle again.
    under: Vec<LightDesc>,
    /// The camera brought other meshes among those traced this frame.
    chosen: bool,
}

impl Convergence {
    /// Every probe has its light to settle again.
    fn start(&mut self) {
        for e in &mut self.entries {
            e.start();
        }
    }
}

/// The compute pipeline of `entry` in `source`, asked for now.
pub(crate) fn pipeline(
    device: &wgpu::Device,
    label: &'static str,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    source: String,
    entry: &'static str,
) -> crate::deferred::Deferred<wgpu::ComputePipeline> {
    let module = crate::gpu::shader_module(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        },
    );
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    let pipeline = crate::deferred::Deferred::from_compute_desc(
        device,
        crate::deferred::OwnedComputePipelineDesc {
            label: label.into(),
            layout: Some(layout),
            module,
            entry_point: entry.into(),
            overrides: Vec::new(),
        },
    );
    crate::deferred::Start::start(&pipeline);
    pipeline
}

/// The probe GI's GPU side.
pub(crate) struct GiProbes {
    /// The frame group's bindings the trace reads (0 to 4, 6, 7, 8, 12),
    /// visible to compute.
    pub frame_layout: wgpu::BindGroupLayout,
    /// The lights the trace reads ([`reaching`]), laid out as the lit passes'
    /// tables, and their records.
    lights: wgpu::Buffer,
    lit: Vec<crate::frame::LightGpu>,
    trace_layout: wgpu::BindGroupLayout,
    blend_layout: wgpu::BindGroupLayout,
    trace: crate::deferred::Deferred<wgpu::ComputePipeline>,
    blend: crate::deferred::Deferred<wgpu::ComputePipeline>,
    params: wgpu::Buffer,
    bvh: Grown,
    rays: Grown,
    /// The probes this frame updates ([`list`]) and how many.
    slots: Grown,
    traced: u32,
    /// The rays each casts.
    cast: u32,
    /// How often they are updated, each from the light of the time before.
    bounces: u32,
    estimator: Grown,
    /// The live probes' distance moments in time (gi_blend.wgsl), the
    /// blend's alone: the lit passes read them from the moments atlas.
    history: Grown,
    scene: GiScene,
    colors: Colors,
    /// Whether it was said that the scene does not fit the device's buffer.
    warned: bool,
    /// Something traced is in no shadow map yet ([`arriving`]).
    arriving: bool,
    /// What the probes were traced with (another starts them again): the
    /// trace, the live regions and where their probes start.
    trace_desc: Option<Trace>,
    sky_light: Option<f32>,
    regions: Vec<IrradianceRegion>,
    live_at: usize,
    /// Frames traced since the last start.
    frame: u64,
    /// The scene's rooms (their reflection probes) and the frame each came at:
    /// until then the probes lit what stood there before.
    rooms: Vec<(u64, u64)>,
    /// This frame's live entries and slices.
    entries: Vec<Entry>,
    slices: Vec<Slice>,
    /// The view's jump clear of the finest cascade's last place, until a frame
    /// has shown it, and the bounces traced since before this frame, if it
    /// lights the probes that brought in from nothing ([`entered`]).
    jump: Option<Jump>,
    anew: Option<u32>,
    /// Whether the last frame was drawn out of sight.
    unseen: bool,
    convergence: Convergence,
    /// The checkpoint restores irradiance, not the scratch BVH. Compare
    /// the first frame after restore to the saved scene, not the scratch.
    restored: Option<Vec<Placed>>,
    standing: Standing,
    /// Whether what is traced is the same however its objects move: none was
    /// left out for want of room.
    follows: bool,
    /// Whether some surface had no room for its colours: another may have
    /// them where the camera goes.
    colors_over: bool,
    /// Key of the last BVH update:
    /// `(scene_id, kept_list, instance_count, asset_rev, over_limit, eye's cell)`.
    last_placed_key: Option<PlacedKey>,
    trace_bind: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<[wgpu::Buffer; 4]>>,
    blend_bind: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<GiBlendBindKey>>,
    frame_bind: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<GiFrameBindKey>>,
}

type PlacedKey = (u64, u64, usize, u64, bool, Vec3);

type GiFrameBindKey = (
    wgpu::Buffer,
    wgpu::TextureView,
    wgpu::Sampler,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::Buffer,
    wgpu::TextureView,
);

type GiBlendBindKey = (
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::TextureView,
    wgpu::Buffer,
);

/// Probe records, estimator, moments (their history and atlas) and
/// rotation phase kept across a capture or presentation checkpoint. The
/// trace's scratch rays are overwritten.
pub(crate) struct GiSave {
    trace: Trace,
    regions: Vec<IrradianceRegion>,
    sky_light: Option<f32>,
    convergence: Convergence,
    placed: Vec<Placed>,
    entries: Vec<Entry>,
    baked: Vec<crate::field::BakedRegion>,
    live_at: usize,
    frame: u64,
    gpu: GpuCopy,
}

impl GiSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.gpu.bytes()
    }
}

impl GiProbes {
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        field: &crate::field::Field,
    ) -> Option<GiSave> {
        Some(GiSave {
            trace: self.trace_desc?,
            regions: self.regions.clone(),
            sky_light: self.sky_light,
            convergence: self.convergence.clone(),
            placed: self
                .restored
                .as_ref()
                .unwrap_or(&self.scene.last_placed)
                .clone(),
            entries: self.entries.clone(),
            baked: field.baked.clone(),
            live_at: self.live_at,
            frame: self.frame,
            gpu: GpuCopy::of(
                device,
                encoder,
                &[&field.moments.texture],
                &[&field.buffer, self.estimator.get(), self.history.get()],
            ),
        })
    }

    pub(crate) fn restore(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        field: &mut crate::field::Field,
        saved: Option<&GiSave>,
    ) -> bool {
        self.restart();
        let Some(s) = saved else { return true };
        let (Some(estimator), Some(history)) = (&self.estimator.buffer, &self.history.buffer)
        else {
            return false;
        };
        if !s.gpu.back(
            encoder,
            &[&field.moments.texture],
            &[&field.buffer, estimator, history],
        ) {
            return false;
        }
        self.trace_desc = Some(s.trace);
        self.sky_light = s.sky_light;
        self.convergence.clone_from(&s.convergence);
        self.restored = Some(s.placed.clone());
        self.entries.clone_from(&s.entries);
        field.restore(&s.baked);
        self.regions = s.regions.clone();
        self.live_at = s.live_at;
        self.frame = s.frame;
        true
    }

    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[inline(never)]
    pub fn new(device: &wgpu::Device) -> GiProbes {
        let compute = wgpu::ShaderStages::COMPUTE;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty,
            count: None,
        };
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let params = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi probes frame"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                crate::shadow_atlas::atlas_layout_entry(1, compute),
                crate::shadow_atlas::compare_layout_entry(2, compute),
                // The reflection atlas (reflection_atlas.rs): the sky a ray
                // that hits nothing sees.
                crate::reflection_atlas::layout_entry(3, compute),
                // The field's moments (field_moments.rs): the bounce a hit
                // takes from the field is tested for visibility.
                crate::field_moments::layout_entry(4, compute),
                entry(
                    6,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(7, storage(true)),
                entry(8, storage(true)),
                crate::clouds::CloudShadow::layout_entry(12, compute),
            ],
        });
        let trace_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi probes trace"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(2, params),
                entry(3, storage(true)),
                entry(4, storage(true)),
            ],
        });
        let blend_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi probes blend"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(2, storage(false)),
                entry(3, params),
                entry(4, storage(false)),
                crate::field_moments::storage_layout_entry(5),
                entry(6, storage(true)),
            ],
        });
        let trace = pipeline(
            device,
            "gi probes trace",
            &[Some(&frame_layout), Some(&trace_layout)],
            trace_source(),
            "cs_trace",
        );
        let blend = pipeline(
            device,
            "gi probes blend",
            &[Some(&blend_layout)],
            blend_source(),
            "cs_blend",
        );
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("gi probes params"),
                size: PARAMS_STRIDE * u64::from(JUMP_BOUNCES),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        GiProbes {
            frame_layout,
            lights: crate::clusters::buffer(device),
            lit: Vec::new(),
            trace_layout,
            blend_layout,
            trace,
            blend,
            params,
            bvh: Grown::new("gi probes scene", wgpu::BufferUsages::COPY_DST),
            rays: Grown::new("gi probes rays", wgpu::BufferUsages::empty()),
            slots: Grown::new("gi probes slots", wgpu::BufferUsages::COPY_DST),
            traced: 0,
            cast: 0,
            bounces: 1,
            estimator: Grown::new(
                "gi probes estimator",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            ),
            history: Grown::new(
                "gi probes moments",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            ),
            scene: GiScene::default(),
            colors: Colors::new(device),
            warned: false,
            arriving: false,
            trace_desc: None,
            sky_light: None,
            regions: Vec::new(),
            live_at: 0,
            frame: 0,
            rooms: Vec::new(),
            entries: Vec::new(),
            slices: Vec::new(),
            jump: None,
            anew: None,
            unseen: false,
            convergence: Convergence::default(),
            restored: None,
            standing: Standing::default(),
            follows: false,
            colors_over: false,
            last_placed_key: None,
            trace_bind: Default::default(),
            blend_bind: Default::default(),
            frame_bind: Default::default(),
        }
    }

    /// Starts the probes again on the next frame (the buffer or atlas
    /// holding them was made again).
    pub fn restart(&mut self) {
        self.trace_desc = None;
        self.restored = None;
        self.last_placed_key = None;
    }

    /// Keep the estimator, visibility and rotation phase on ordinary edits.
    pub fn wake(&mut self) {
        self.scene.anchor();
        self.convergence.start();
    }

    /// Mesh, terrain and texture revisions are local to one scene.
    pub fn reset_scene(&mut self) {
        self.scene = GiScene::default();
        self.colors.clear();
        self.restart();
    }

    /// Turns the probes off: the lit passes stop reading them.
    pub fn disable(&mut self) {
        self.restart();
        self.entries.clear();
        self.slices.clear();
    }

    /// Whether every live entry shows its light: traced for [`SHOWN`] updates
    /// since the light or the scene last changed, or for `frames`.
    pub fn shown(&self, frames: u64) -> bool {
        (self.entries.iter().zip(&self.convergence.entries))
            .enumerate()
            .all(|(k, (e, s))| s.age.max(frames) >= SHOWN * u64::from(self.period(k, e)))
    }

    /// The frames in which entry `k`'s probes are each updated once.
    fn period(&self, k: usize, e: &Entry) -> u32 {
        if e.region {
            region_period(&self.regions)
        } else {
            1 << (k - self.regions.len())
        }
    }

    /// How much of `room` the field lights: `None` where no entry holds it,
    /// nor its capture point with the `eye` inside, else what the probes
    /// traced for long enough to show their light hold of it, and whether that
    /// was long enough to settle ([`room_frames`]). Counted in frames traced,
    /// not since the light last changed: a fire that flickers never lets that
    /// settle. And since the room came: a house that stands where another did
    /// is not lit as that was.
    pub(crate) fn lights(&self, room: &crate::ReflectionProbe, eye: Vec3) -> Option<RoomLight> {
        let half = 0.5 * room.size;
        let inside = (eye - room.position).abs().cmple(half).all();
        let came = (self.rooms.iter())
            .find(|(id, _)| *id == room.id)
            .map_or(0, |&(_, at)| at);
        let mut lit = None;
        for (k, (e, s)) in self
            .entries
            .iter()
            .zip(&self.convergence.entries)
            .enumerate()
        {
            let Grid {
                start,
                counts,
                spacing,
            } = e.grid;
            let period = self.period(k, e);
            // The last cascade fades into the open sky over its outermost cell
            // (gi_sample.wgsl `gi_entry`).
            let rim = IVec3::splat(i32::from(!e.region && k + 1 == self.entries.len()));
            for (half, shown, settled) in [
                (half, RoomLight::Whole, RoomLight::WholeSettled),
                (Vec3::ZERO, RoomLight::Point, RoomLight::PointSettled),
            ] {
                let lo = ((room.position - half) / spacing).floor().as_ivec3();
                let hi = ((room.position + half) / spacing).ceil().as_ivec3();
                let holds = |start: IVec3| {
                    lo.cmpge(start + rim).all() && hi.cmplt(start + counts - rim).all()
                };
                if !holds(start) || (shown == RoomLight::Point && !inside) {
                    continue;
                }
                let traced = |window: u64| {
                    self.frame >= came + window
                        && (s.left.iter()).all(|&(at, was)| self.frame >= at + window || holds(was))
                };
                let light = if traced(room_frames(period)) {
                    settled
                } else if traced(SHOWN * u64::from(period)) {
                    shown
                } else {
                    RoomLight::Dark
                };
                lit = lit.max(Some(light));
            }
        }
        lit
    }

    /// This frame's live entries, for the field's header.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Plan the field before the frame bindings are made. Only commit the
    /// slices once the light and shadow plans are known (`relight`).
    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        trace: Trace,
        regions: &[IrradianceRegion],
        live_at: usize,
        resource_key: (u64, u64),
        textures: crate::gi_colors::Textures<'_>,
    ) {
        let held = |t| textures(t).is_some();
        // A time jump must not bounce yesterday's irradiance back into the
        // field and then freeze it in a room capture. Gradual changes still blend.
        let sky_light = crate::sky_clear::live_light(scene);
        let mut kept = !crate::sky_clear::light_changed(self.sky_light, sky_light)
            && self.live_at == live_at
            && (self.trace_desc.as_ref())
                .is_some_and(|was| same_probes((was, &self.regions), (&trace, regions)));
        self.sky_light = sky_light;
        if !kept {
            self.frame = 0;
        }
        self.trace_desc = Some(trace);
        self.regions = regions.to_vec();
        self.live_at = live_at;
        let eye = scene.frame.camera.position;
        let forward = (scene.frame.camera.target - eye).normalize_or_zero();
        // A room that came to stand round the eye: all its probes know is what
        // stood there before, a day's light perhaps, and the eye sees no more
        // of that than after a cut.
        let indoors = |p: &crate::ReflectionProbe| {
            let at = p.rotation.inverse() * (eye - p.position);
            at.abs().cmple(0.5 * p.size).all() && self.rooms.iter().all(|(id, _)| *id != p.id)
        };
        let enclosed = self.frame > 0
            && !trace.capture
            && self.restored.is_none()
            && scene.lighting.reflection_probes.iter().any(indoors);
        if enclosed {
            (kept, self.frame) = (false, 0);
        }
        let cell = near_cell(eye);
        let stands = !self
            .standing
            .update(scene, &mut self.scene, resource_key, &held);
        let inst_n = scene.objects.instances.len();
        let kept_inst = scene.objects.kept;
        // The kept list tracks ordinary objects only; `standing`, the rest.
        let cacheable = kept_inst.list != 0;
        let steady_placed = self.restored.is_none()
            && self.bvh.buffer.is_some()
            && !self.scene.making()
            && cacheable
            && stands
            && scene.objects.dirty_instances.is_empty()
            && kept_inst.count >= inst_n
            && self.last_placed_key.is_some_and(
                |(prev_scene, prev_list, prev_n, prev_asset, prev_over, prev_cell)| {
                    (prev_scene, prev_n, prev_asset) == (resource_key.0, inst_n, resource_key.1)
                        && (prev_list == kept_inst.list
                            || (kept_inst.from != 0 && prev_list == kept_inst.from))
                        && (!prev_over || prev_cell == cell)
                },
            );
        // The nearest of a scene too large to trace whole are chosen again as
        // the camera goes: nothing in it moved.
        let chosen = !steady_placed
            && self.restored.is_none()
            && cacheable
            && stands
            && scene.objects.dirty_instances.is_empty()
            && self.last_placed_key.is_some_and(
                |(prev_scene, prev_list, prev_n, prev_asset, _, prev_cell)| {
                    (prev_scene, prev_n, prev_asset) == (resource_key.0, inst_n, resource_key.1)
                        && (prev_list == kept_inst.list
                            || (kept_inst.from != 0 && prev_list == kept_inst.from))
                        && prev_cell != cell
                },
            );
        let mut refresh = false;
        let moved = if steady_placed {
            if let Some((_, list, _, _, _, _)) = self.last_placed_key.as_mut() {
                *list = kept_inst.list;
            }
            self.scene.tlas_dirty = false;
            false
        } else {
            let mut objects = objects(scene, &mut self.scene, &held);
            self.arriving = arriving(scene);
            // Where they only moved, what stands is not gone over again.
            let known = self
                .last_placed_key
                .is_some_and(|(id, _, _, asset, over, at)| {
                    (id, asset) == resource_key && (!over || at == cell)
                });
            let follows = self.follows
                && known
                && stands
                && self.restored.is_none()
                && self.colors.holds(&objects, cell);
            let followed = follows
                .then(|| {
                    let spacing = regions
                        .iter()
                        .map(|r| r.grid().spacing)
                        .fold(trace.spacing.max(0.05), f32::min);
                    self.scene.follow(&objects, spacing * 0.05)
                })
                .flatten();
            let moved = if let Some(moved) = followed {
                refresh = self.scene.tlas_dirty;
                moved
            } else {
                let most = crate::gi_scene::MAX_INSTANCES;
                let cut = objects.len() > most;
                if cut {
                    objects = nearest(&objects, cell, most);
                }
                let near = self.standing.near(cell, beside(objects.len()));
                let mut placed = objects;
                placed.extend_from_slice(near);
                let level = |s| {
                    let traced = Traced::of(scene, s);
                    move || traced.level()
                };
                let limit = (storage_limit(device) / 16) as usize;
                self.scene.standing = near.len();
                let left_out = self.scene.fit(&mut placed, limit, cell, &level);
                if left_out && !self.warned {
                    self.warned = true;
                    log::warn!(
                        "og-render: the scene og.GlobalIllumination traces is larger than the \
                         {} MiB this device binds, so only what is nearest the camera is traced",
                        limit >> 16
                    );
                }
                // As many as `fit` left of them.
                let standing = self.scene.standing;
                let colors =
                    (self.colors).choose(device, &placed, standing, &self.scene.levels, cell);
                self.follows = !(cut || left_out);
                self.colors_over = colors.over;
                // Before there was anything to trace every probe saw open sky,
                // which a hall that then came kept in its reflections.
                if self.scene.last_placed.is_empty()
                    && !placed.is_empty()
                    && self.restored.is_none()
                {
                    (kept, self.frame) = (false, 0);
                }
                // Colours that find other room are the same light.
                let same = self.scene.last_placed == placed;
                self.scene.colors = colors.starts;
                self.scene.update(&placed, |s| level(s)());
                (self.restored.take()).map_or(!same, |saved| saved != placed)
            };
            let words = &self.scene.words;
            // A new buffer, or the bottom levels laid out again: all of it.
            // Else the slots written since, and the top level after them.
            if self.bvh.fit(device, (words.len() * 16) as u64) || self.scene.static_dirty {
                crate::traffic::write_buffer(queue, self.bvh.get(), 0, bytemuck::cast_slice(words));
            } else {
                let tail = self.scene.static_len..words.len();
                let top = Some(tail).filter(|t| self.scene.tlas_dirty && !t.is_empty());
                for span in self.scene.dirty_ranges.iter().cloned().chain(top) {
                    crate::traffic::write_buffer(
                        queue,
                        self.bvh.get(),
                        (span.start * 16) as u64,
                        bytemuck::cast_slice(&words[span]),
                    );
                }
            }
            self.scene.dirty_ranges.clear();
            self.scene.static_dirty = false;
            self.last_placed_key = Some((
                resource_key.0,
                kept_inst.list,
                inst_n,
                resource_key.1,
                !self.follows || self.colors_over || self.standing.near.is_some(),
                cell,
            ));
            self.scene.tlas_dirty = false;
            moved
        };
        let rooms = scene.lighting.reflection_probes.iter().map(|p| {
            let came = self.rooms.iter().find(|(id, _)| *id == p.id);
            (p.id, came.map_or(self.frame, |&(_, at)| at.min(self.frame)))
        });
        self.rooms = rooms.collect();
        let painted = (self.colors).bake(device, queue, &self.scene.levels, textures);
        let (entries, slices) = plan(&trace, regions, eye, forward, live_at, self.frame);
        // From where the last frame's was, whatever became of its light since.
        let jumped = enclosed
            || !trace.capture
                && (self.entries.iter().zip(&entries))
                    .find(|(_, now)| !now.region)
                    .is_some_and(|(was, now)| {
                        let went = (now.grid.start - was.grid.start).abs();
                        was.grid.counts == now.grid.counts && went.cmpge(now.grid.counts).any()
                    });
        if jumped {
            let from = self.entries.iter().map(|e| e.grid.start).collect();
            self.jump = Some(Jump { from, bounces: 0 });
        } else if !self.unseen {
            self.jump = None;
        } else if moved && let Some(jump) = &mut self.jump {
            // What was traced before its walls came is not its light.
            jump.bounces = 0;
        }
        self.unseen = scene.frame.unseen;
        let settling = &mut self.convergence.entries;
        if !kept || settling.len() != entries.len() {
            settling.clear();
            settling.resize(entries.len(), Settling::default());
        }
        for ((s, was), now) in settling.iter_mut().zip(&self.entries).zip(&entries) {
            let start = was.grid.start;
            if start != now.grid.start {
                s.left.push((self.frame, start));
            }
            let moved = Grid { start, ..now.grid };
            if (Entry {
                grid: moved,
                ..*now
            }) != *was
            {
                s.start();
            }
        }
        self.convergence.chosen = chosen;
        if moved && !chosen {
            self.wake();
        }
        // The refresh takes in small displacements and textures written in
        // place without restarting the whole field.
        if painted || refresh {
            for (s, slice) in self.convergence.entries.iter_mut().zip(&slices) {
                s.age = s.age.min(SHOWN * u64::from(slice.period));
            }
        }
        let rays = rays(&trace);
        let probes: usize = entries.iter().map(|e| e.grid.probes()).sum();
        // A frame's most rays: every entry's largest slice, its first.
        let most = |s: &Slice| entries[s.entry].grid.probes().div_ceil(s.period as usize);
        // And one more for the refresh, never past the slice of its entry.
        let refresh = slices.iter().map(most).max().unwrap_or(0);
        let usual = slices.iter().map(most).sum::<usize>() + refresh;
        // Or, where the light leaps, every probe.
        let whole = probes * leap_rays(rays, probes) as usize;
        (self.cast, self.bounces, self.anew) = (rays, 1, None);
        self.rays
            .fit(device, (whole.max(usual * rays as usize) * 16) as u64);
        self.slots.fit(device, (probes.max(usual) * 4) as u64);
        self.estimator.fit(
            device,
            (probes * RADIANCE_TEXELS * ESTIMATOR_WORDS * 16) as u64,
        );
        self.history
            .fit(device, (probes * MOMENT_TEXELS * 8) as u64);
        self.entries = entries;
        self.slices = slices;
    }

    /// Commits the frame's slices once its light is known. An entry is
    /// traced at its own rate until its probes have the history of a
    /// reference capture. The entries feed one another through gi_gather,
    /// so the settled ones follow the rest a share at a time ([`due`]), and
    /// both dispatches are omitted once all have settled under light that
    /// holds. `stirred`: shadows or the sky were drawn again round what
    /// stands still, as leaves in a wind, a cascade that followed the
    /// camera or clouds drifting do. The mean light stands or goes slowly,
    /// so the settled probes only keep up with it.
    pub fn relight(
        &mut self,
        queue: &wgpu::Queue,
        frame: &crate::frame::FrameUniform,
        lights: &[LightDesc],
        environment: Option<super::environment::EnvironmentKey>,
        sky_came_late: bool,
        stirred: bool,
    ) {
        let Some(trace) = self.trace_desc else { return };
        let trace_rays = rays(&trace);
        let eye = near_cell(Vec3::from_slice(&frame.view_pos));
        let near = reaching(lights, &self.entries, eye);
        self.lit = crate::frame::unshadowed(&near);
        if trace.capture {
            if self.frame < capture_frames(&self.regions) {
                self.write_params(queue);
            } else {
                self.slices.clear();
            }
            return;
        }
        let c = &mut self.convergence;
        let mut light = Illumination {
            environment,
            scale: frame.params[0],
            sun: frame.light_dir,
            color: frame.light_color,
            origin: frame.origin,
            clouds: frame.atmosphere.clouds,
        };
        crate::clouds::still(&mut light.clouds);
        // Those that reached these probes the frame before: a light the
        // probes left or came to did not change.
        let was = reaching(&c.locals, &self.entries, eye);
        let switched = was != near;
        let pace = match &c.now {
            Some(before) if self.frame > 0 => before.pace(&light).max(if switched {
                stride(&was, &near, Vec3::from_slice(&light.color))
            } else {
                0.0
            }),
            _ => 1.0,
        };
        let color = |l: &Illumination| Vec3::from_slice(&l.color);
        if (c.now.as_ref()).is_some_and(|before| leapt(&was, color(before), &near, color(&light))) {
            self.bounces = LEAP_BOUNCES;
            for s in &mut self.slices {
                (s.period, s.phase) = (1, 0);
            }
            let probes = self.entries.iter().map(|e| e.grid.probes()).sum();
            self.cast = leap_rays(self.cast, probes);
        }
        for (e, s) in c.entries.iter_mut().zip(&self.slices) {
            e.follow(pace, s.period);
        }
        let moved = c.now.as_ref() != Some(&light) || c.chosen;
        let flickered = switched && flickered(&reaching(&c.under, &self.entries, eye), &near);
        if (switched && !flickered) || !c.light.as_ref().is_some_and(|was| was.holds(&light)) {
            self.scene.anchor();
            c.start();
            c.light = Some(light.clone());
            c.under = lights.to_vec();
        } else if flickered {
            // A fire never stands still: once its room's light has settled the
            // probes keep up with it a share at a time, and for a while after
            // it has.
            for (e, s) in c.entries.iter_mut().zip(&self.slices) {
                e.age = if e.known < room_frames(s.period) {
                    0
                } else {
                    e.age.min(SHOWN * u64::from(s.period))
                };
            }
        }
        if sky_came_late {
            // They settled on the sky before it, a day's perhaps: what is
            // left of that after any mean outshines a night.
            c.start();
            for e in &mut c.entries {
                e.share = 1.0;
            }
        }
        if c.locals != lights {
            c.locals.clear();
            c.locals.extend_from_slice(lights);
        }
        c.now = Some(light);
        let new = self.jump.as_ref().map_or_else(Vec::new, |j| {
            entered(&self.entries, &self.slices, &j.from, self.frame)
        });
        if new.is_empty() {
            due(
                &self.entries,
                &mut self.slices,
                &c.entries,
                moved || stirred,
                self.frame,
            );
        } else {
            // The view has nothing else to show by: a probe a frame late
            // leaves its walls in the open sky's light.
            self.cast = leap_rays(trace_rays.min(JUMP_RAYS), list(&self.entries, &new).len());
            self.bounces = JUMP_BOUNCES;
            self.anew = self.jump.as_mut().map(|j| {
                j.bounces += JUMP_BOUNCES;
                j.bounces - JUMP_BOUNCES
            });
            self.slices = new;
        }
        if self.slices.is_empty() {
            return;
        }
        // The slowest entry's window: what was left before it is forgotten.
        let window = room_frames(self.slices.iter().map(|s| s.period).max().unwrap_or(1));
        for e in &mut c.entries {
            e.age += 1;
            e.known += 1;
            e.left.retain(|(at, _)| self.frame < at + window);
        }
        self.write_params(queue);
        for s in self.slices.iter().filter(|s| s.held.is_none()) {
            self.convergence.entries[s.entry].updated(s.period);
        }
    }

    pub fn write_params(&mut self, queue: &wgpu::Queue) {
        let trace = self.trace_desc.expect("a traced frame");
        let rays = self.cast;
        let entries = &self.entries;
        let slots = list(entries, &self.slices);
        self.traced = slots.len() as u32;
        crate::traffic::write_buffer(queue, self.slots.get(), 0, bytemuck::cast_slice(&slots));
        crate::clusters::write_records(queue, &self.lights, &self.lit);
        let reach = entries
            .iter()
            .map(|e| e.grid.spacing * e.grid.counts.max_element() as f32)
            .fold(0.0, f32::max);
        // A frame that lights probes from nothing casts other rays each bounce:
        // a probe has to know how far it sees before its light is worth anything,
        // or the walls let the day through.
        for turn in 0..if self.anew.is_some() { self.bounces } else { 1 } {
            // A bounce's weight against those before it, of its light and of
            // its distances: the first's is all there is.
            let weights = self.anew.map(|before| {
                let n = before + turn;
                let light = match n {
                    0 => 1.0,
                    _ => 1.0 / (2 + n.saturating_sub(JUMP_CARRIES)) as f32,
                };
                (light, 1.0 / (n + 1) as f32)
            });
            let seed = self.frame + (u64::from(turn) << 32);
            let r = rotation(seed);
            let params = self.slices.iter().map(|s| {
                let e = &entries[s.entry];
                let tile = e.tile.expect("a live entry has tiles");
                GiParams {
                    rotation: [
                        r.x_axis.extend(0.0).to_array(),
                        r.y_axis.extend(0.0).to_array(),
                        r.z_axis.extend(0.0).to_array(),
                    ],
                    grid0: e.grid.start.as_vec3().extend(e.grid.spacing).to_array(),
                    grid1: e.grid.counts.as_vec3().extend(e.first as f32).to_array(),
                    slice: [
                        self.traced,
                        rays,
                        (self.convergence.entries.get(s.entry))
                            .filter(|_| !trace.capture)
                            .map_or(0.0, |e| e.share)
                            .to_bits(),
                        weights.map_or(0, |w| w.0.to_bits()),
                    ],
                    trace: [
                        f32::from_bits(self.scene.root as u32),
                        self.scene.instances as f32,
                        e.bounce,
                        // Far enough to leave the largest entry.
                        2.0 * reach,
                    ],
                    blend: [
                        1.5 * e.grid.spacing,
                        SHORT_BLEND,
                        DEPTH_BLEND,
                        if let Some((_, distances)) = weights {
                            distances
                        } else if trace.capture {
                            2.0 / ((self.frame / u64::from(s.period)) as f32 + 2.0)
                        } else {
                            0.0
                        },
                    ],
                    misc: [
                        ((self.frame + u64::from(turn) * 7919) % (1 << 24)) as u32,
                        self.scene.glows as u32,
                        (tile * RADIANCE_TEXELS * ESTIMATOR_WORDS) as u32,
                        self.lit.len() as u32,
                    ],
                    tiles: [tile as u32, u32::from(self.arriving), 0, 0],
                }
            });
            let params: Vec<GiParams> = params.collect();
            crate::traffic::write_buffer(
                queue,
                &self.params,
                u64::from(turn) * PARAMS_STRIDE,
                bytemuck::cast_slice(&params),
            );
        }
        self.frame += 1;
    }

    pub(crate) fn ahead(&self) -> bool {
        self.trace.ahead() & self.blend.ahead() & self.colors.ahead()
    }

    /// Whether this frame traces.
    pub fn due(&self) -> bool {
        !self.slices.is_empty()
    }

    /// Records this frame's trace and blend, caching the frame bind group
    /// over the frame uniform, the shadow atlas, the reflection atlas, the
    /// field and the clouds' shadow.
    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame_buffer: &wgpu::Buffer,
        (atlas, compare): (&wgpu::TextureView, &wgpu::Sampler),
        (reflections, ibl_sampler): (&wgpu::TextureView, &wgpu::Sampler),
        field: &crate::field::Field,
        cloud_shadow: &wgpu::TextureView,
    ) {
        let probes = &field.buffer;
        let moments = &field.moments.view;
        let mut frame_cache = self.frame_bind.borrow_mut();
        let frame = frame_cache.get_or_insert_with(
            (
                frame_buffer.clone(),
                atlas.clone(),
                compare.clone(),
                reflections.clone(),
                moments.clone(),
                probes.clone(),
                cloud_shadow.clone(),
            ),
            || {
                crate::volumetric::bind_at(
                    device,
                    "gi probes frame",
                    &self.frame_layout,
                    &[
                        (0, frame_buffer.as_entire_binding()),
                        (1, wgpu::BindingResource::TextureView(atlas)),
                        (2, wgpu::BindingResource::Sampler(compare)),
                        (3, wgpu::BindingResource::TextureView(reflections)),
                        (4, wgpu::BindingResource::TextureView(moments)),
                        (6, wgpu::BindingResource::Sampler(ibl_sampler)),
                        (7, self.lights.as_entire_binding()),
                        (8, probes.as_entire_binding()),
                        (12, wgpu::BindingResource::TextureView(cloud_shadow)),
                    ],
                )
            },
        );
        let params = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.params,
            offset: 0,
            size: std::num::NonZeroU64::new(PARAMS_BYTES),
        });
        let bvh_buf = self.bvh.get();
        let rays_buf = self.rays.get();
        let slots = self.slots.get();
        let est_buf = self.estimator.get();
        let history_buf = self.history.get();
        let mut trace_cache = self.trace_bind.borrow_mut();
        let colors = self.colors.buffer();
        let trace_key = [bvh_buf, rays_buf, slots, colors].map(wgpu::Buffer::clone);
        let trace = trace_cache.get_or_insert_with(trace_key, || {
            crate::volumetric::bind_at(
                device,
                "gi probes trace",
                &self.trace_layout,
                &[
                    (0, bvh_buf.as_entire_binding()),
                    (1, rays_buf.as_entire_binding()),
                    (2, params.clone()),
                    (3, slots.as_entire_binding()),
                    (4, colors.as_entire_binding()),
                ],
            )
        });
        let mut blend_cache = self.blend_bind.borrow_mut();
        let blend = blend_cache.get_or_insert_with(
            (
                rays_buf.clone(),
                probes.clone(),
                est_buf.clone(),
                history_buf.clone(),
                moments.clone(),
                slots.clone(),
            ),
            || {
                crate::volumetric::bind_at(
                    device,
                    "gi probes blend",
                    &self.blend_layout,
                    &[
                        (0, rays_buf.as_entire_binding()),
                        (1, probes.as_entire_binding()),
                        (2, est_buf.as_entire_binding()),
                        (3, params),
                        (4, history_buf.as_entire_binding()),
                        (5, wgpu::BindingResource::TextureView(moments)),
                        (6, slots.as_entire_binding()),
                    ],
                )
            },
        );
        // A restart must not trace a first bounce through the previous
        // run's irradiance or carry over stale estimator/moments history:
        // the live probes start from zero (the baked regions before them stay).
        if self.frame == 1 {
            let live: usize = self.entries.iter().map(|e| e.grid.probes()).sum();
            encoder.clear_buffer(
                probes,
                (self.live_at * 16) as u64,
                Some((live * RECORD * 16) as u64),
            );
            encoder.clear_buffer(est_buf, 0, None);
            encoder.clear_buffer(history_buf, 0, None);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("gi probes"),
            timestamp_writes: None,
        });
        for bounce in 0..self.bounces {
            // The same rays again where no probe starts from nothing.
            let turn = if self.anew.is_some() { bounce } else { 0 };
            let params = [turn * PARAMS_STRIDE as u32];
            pass.set_pipeline(self.trace.wait());
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, trace, &params);
            pass.dispatch_workgroups(self.traced.div_ceil(64), self.cast, 1);
            pass.set_pipeline(self.blend.wait());
            pass.set_bind_group(0, blend, &params);
            pass.dispatch_workgroups(self.traced, 1, 1);
        }
    }

    /// The GPU memory it holds, in bytes.
    pub fn bytes(&self) -> u64 {
        self.bvh.bytes()
            + self.colors.bytes()
            + self.rays.bytes()
            + self.slots.bytes()
            + self.estimator.bytes()
            + self.history.bytes()
            + self.params.size()
            + self.lights.size()
    }
}

/// What a light that changes makes an update weigh: a lamp switched in the
/// dark, all it may; a sun on its way across the sky, a flame or a lamp
/// carried past, little, however long it goes on.
#[test]
fn probes_follow_a_light_by_as_much_as_it_changed() {
    let sun = |degrees: f32| {
        let a = degrees.to_radians();
        Illumination {
            environment: None,
            scale: 1.0,
            sun: [a.cos(), a.sin(), 0.0, 0.0],
            color: [4.0, 4.0, 4.0, 0.0],
            origin: [0.0; 4],
            clouds: [[0.0; 4]; crate::clouds::CLOUD_VEC4S],
        }
    };
    // A day in eight minutes at 60 frames a second.
    let mut entry = Settling::default();
    let mut most = 0.0_f32;
    for frame in 0..2000 {
        let at = frame as f32 * 360.0 / (8.0 * 60.0 * 60.0);
        entry.follow(sun(at).pace(&sun(at + 360.0 / 28800.0)), 1);
        most = most.max(entry.share);
        entry.updated(1);
    }
    assert!(most > 0.0 && most < 0.05 * SHARE, "{most}");
    assert!(sun(0.0).pace(&sun(1.0)) >= 1.0);

    let lamp = |x: f32, intensity: f32| LightDesc {
        position: Vec3::X * x,
        intensity,
        ..Default::default()
    };
    let dark = Vec3::ZERO;
    assert!(stride(&[], &[lamp(0.0, 10.0)], dark) >= 1.0);
    assert!(stride(&[lamp(0.0, 10.0)], &[lamp(0.0, 1.0)], dark) >= 1.0);
    // A flame's flicker, a lamp carried at a run, one of forty switched, and
    // one lit in full sun.
    assert!(stride(&[lamp(0.0, 10.0)], &[lamp(0.0, 9.5)], dark) < 0.15);
    assert!(stride(&[lamp(0.0, 10.0)], &[lamp(0.05, 10.0)], dark) < 0.15);
    let many: Vec<LightDesc> = (0..40).map(|i| lamp(i as f32, 10.0)).collect();
    assert!(stride(&many, &many[1..], dark) < 0.1);
    assert!(stride(&[], &[lamp(0.0, 10.0)], Vec3::splat(100.0)) < 0.1);

    // A fire between its least and its most is the same light; one lit, put
    // out, moved or turned down by half is another.
    let fire = |x: f32, intensity: f32| [lamp(5.0, 10.0), lamp(x, intensity)];
    assert!(flickered(&fire(0.0, 0.59), &fire(0.0, 0.89)));
    assert!(flickered(&fire(0.0, 0.89), &fire(0.0, 0.59)));
    assert!(!flickered(&fire(0.0, 10.0), &fire(0.0, 5.0)));
    assert!(!flickered(&fire(0.0, 10.0), &fire(0.05, 10.0)));
    assert!(!flickered(&fire(0.0, 10.0), &fire(0.0, 10.0)[..1]));
    assert!(!flickered(&fire(0.0, 0.0), &fire(0.0, 10.0)));

    // After a switch the weight falls back, so the light holds still again.
    let mut entry = Settling::default();
    entry.follow(1.0, 1);
    assert_eq!(entry.share, SHARE);
    (0..REFRESH_FRAMES).for_each(|_| entry.updated(1));
    assert!(entry.share < 0.01);
}

/// The lamps the probes are lit by are those that reach them, whichever way
/// the camera looks, and no more than the light tables hold.
#[test]
fn a_lamp_lights_the_probes_it_reaches() {
    let grid = Grid {
        start: IVec3::ZERO,
        spacing: 1.0,
        counts: IVec3::splat(9),
    };
    let entries = [Entry {
        grid,
        first: 0,
        tile: Some(0),
        region: true,
        bounce: 1.0,
    }];
    let lamp = |x: f32, range: f32| LightDesc {
        position: Vec3::new(x, 4.0, 4.0),
        range,
        ..Default::default()
    };
    let lights = [
        lamp(4.0, 1.0),
        lamp(-3.0, 4.0),
        lamp(-3.0, 2.0),
        lamp(14.0, 5.0),
    ];
    assert_eq!(reaching(&lights, &entries, Vec3::ZERO), lights[..2]);
    let crowd: Vec<LightDesc> = (0..crate::MAX_LIGHTS + 5)
        .map(|i| lamp(8.0 * i as f32 / 300.0, 3.0))
        .collect();
    let eye = Vec3::new(8.0, 4.0, 4.0);
    let kept = reaching(&crowd, &entries, eye);
    assert_eq!(kept.len(), crate::MAX_LIGHTS);
    // Within a metre all score alike, and the first stand; the far ones go.
    assert_eq!(kept[0], crowd[5]);
}

/// What a frame traces: everything until it has settled, then only what the
/// camera brought in, a small share of the rest in turn while the light
/// stirs, and nothing under light that holds.
#[test]
fn a_frame_traces_the_probes_that_have_their_light_to_settle() {
    let trace = Trace {
        spacing: 1.0,
        cascades: 4,
        rays: 96,
        intensity: 1.0,
        capture: false,
    };
    let mut settling = vec![Settling::default(); 4];
    let (entries, all) = plan(&trace, &[], Vec3::ZERO, Vec3::Z, 0, 0);
    let mut first = all.clone();
    due(&entries, &mut first, &settling, false, 0);
    assert_eq!(first, all);
    for s in &mut settling {
        (s.age, s.known) = (REFRESH_FRAMES, REFRESH_FRAMES);
    }
    let mut seen = vec![vec![false; probes_per_cascade()]; 4];
    for frame in 0..64 {
        let (entries, all) = plan(&trace, &[], Vec3::ZERO, Vec3::Z, 0, frame);
        let mut held = all.clone();
        due(&entries, &mut held, &settling, false, frame);
        assert!(held.is_empty());
        let mut stirred = all.clone();
        due(&entries, &mut stirred, &settling, true, frame);
        let probes = list(&entries, &stirred);
        assert!(probes.len() * 20 < list(&entries, &all).len());
        for p in probes {
            seen[stirred[p as usize >> 24].entry][p as usize & 0xff_ffff] = true;
        }
    }
    assert!(seen.iter().flatten().all(|&s| s));
    // One that has only just shown its light is refreshed more often, as is
    // one that took cells in since.
    let refreshed = |settling: &[Settling], frame: u64| {
        let mut slices = all.clone();
        due(&entries, &mut slices, settling, true, frame);
        slices.last().expect("a refresh").period
    };
    let late = 2 * REFRESH_FRAMES;
    assert_eq!(refreshed(&settling, late), REFRESH_PERIOD);
    let turn = (late % 4) as usize;
    settling[turn].left = vec![(late - SHOWN * 8, IVec3::ZERO)];
    assert!(refreshed(&settling, late) < REFRESH_PERIOD);
    settling[turn].left.clear();
    settling[turn].known = SHOWN * 8;
    assert!(refreshed(&settling, late) < REFRESH_PERIOD);
    settling[turn].known = REFRESH_FRAMES;
    // What moves in the scene keeps the refresh going, no more often.
    settling[turn].age = SHOWN * 8;
    assert_eq!(refreshed(&settling, late), REFRESH_PERIOD);
    settling[turn].age = REFRESH_FRAMES;
    // The first cascade took a step along x at frame 10, and one back along
    // z at 20: the cells it held through both are left alone.
    let start = entries[0].grid.start;
    settling[0].left = vec![(10, start - IVec3::X), (20, start + IVec3::Z)];
    let mut slices = all.clone();
    due(&entries, &mut slices, &settling, false, 21);
    let counts = entries[0].grid.counts;
    assert_eq!(
        slices[0].held,
        Some((start + IVec3::Z, start + counts - IVec3::X))
    );
    assert_eq!(slices.len(), 2);
    // The planes it took in are all it traces of that cascade.
    let mut taken = list(&entries, &slices);
    taken.retain(|p| p >> 24 == 0);
    let mut want = Vec::new();
    for z in 0..counts.z {
        for y in 0..counts.y {
            for x in 0..counts.x {
                if x == counts.x - 1 || z == 0 {
                    let w = start + IVec3::new(x, y, z);
                    let (slot, _) = crate::field::slot_and_key(w, counts);
                    want.push(((slot.z * counts.y + slot.y) * counts.x + slot.x) as u32);
                }
            }
        }
    }
    want.sort_unstable();
    assert_eq!(taken, want);
    let mut slices = all.clone();
    due(&entries, &mut slices, &settling, false, 20 + SHOWN);
    assert!(slices.is_empty());
}
