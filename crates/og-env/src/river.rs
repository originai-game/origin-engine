//! A river, an og.River laid along a path or an og.TerrainWater's down a
//! terrain's generated course: its centreline (xz and the water's level y)
//! and along it its width, its speed and how white it breaks. The same
//! record floats bodies in the tick (og-physics'
//! `WaterBody`: the current carries them) and draws the river (the
//! renderer's ribbon and its flow), so a floater drifts with the water it
//! is drawn on, the same on every run.
//!
//! The inlet current runs along the centreline's tangent, fastest mid-stream and
//! slowing to nothing at the banks: across an open channel the surface's
//! speed falls off as the bed's friction holds the water back, a profile
//! close to a power law of the distance from the bank (Chow, *Open-Channel
//! Hydraulics*, 1959, §8-1), here (1 − a²)^¼ of the speed for `a` the share
//! of the half width from the centre.
//!
//! **Falls.** Where the course drops more than it runs between two points,
//! at least [`FALL_DROP`] and past the bed of its lip, the water leaves the
//! first as a jet and lands at the second ([`Fall`]): the worldgen's water
//! stage lays every fall as one such step, lip to where its jet lands. A
//! step the water below stands higher than is drowned: no air gets under the
//! water, which runs on down over it as one surface, solved and drawn as
//! any rapid's (Chow 1959, §14-2). A fall's heading is
//! the course's direction leaving the point it lands at: the way the channel
//! below it runs, and its mist and spray are carried.

use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::water::Breaking;

#[cfg(test)]
mod beds;
mod channel;
mod mesh;
mod shallow;

/// A river's centreline and, at every point of it, its width (m), its
/// mid-stream speed (m/s) and how white it breaks (0 to 1).
#[derive(Clone, Debug, PartialEq)]
pub struct River {
    /// The centreline's points (frame xz and the water's level y), at
    /// least two, none repeated.
    points: Vec<Vec3>,
    /// Per point: the width, the speed and the whiteness.
    widths: Vec<f32>,
    speeds: Vec<f32>,
    white: Vec<f32>,
    depths: Vec<f32>,
    flows: Vec<Option<f32>>,
    /// The arc length to each point (m, along xz).
    along: Vec<f64>,
    /// Segment AABBs expanded by half width, in canonical segment order.
    grid: BTreeMap<(i32, i32), Vec<usize>>,
    grid_origin: Vec2,
    cell: f32,
    /// Depth and discharge after hydraulic adjustment, in the frame of grid_origin.
    channels: Vec<channel::Channel>,
    beside: Option<Arc<Beside>>,
    /// Per point, where its water is read. Empty where nothing evolves.
    stands: Arc<[Option<Place>]>,
    /// Per point of those, how high its banks are wet, over the point (m):
    /// where the water stands or stood until they dry.
    soaked: Vec<f32>,
}

/// The ground along both edges of a river's channel, where its bed is known.
#[derive(Debug, PartialEq)]
struct Beside {
    /// The first of each segment's rows, a metre apart at most and one at
    /// either end.
    first: Vec<usize>,
    /// Over the first point's level (m), left and right looking downstream,
    /// at each of [`BESIDE`].
    rows: Vec<[[f32; BESIDE.len()]; 2]>,
}

/// How far from the middle the ground beside a channel is kept, over its half
/// width.
const BESIDE: [f32; 3] = [1.0, 1.15, 1.3];

/// One point of a river's course ([`River::stations`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// Frame xz and the water's level y.
    pub at: Vec3,
    /// The width across (m).
    pub width: f32,
    /// The current mid-stream (m/s).
    pub speed: f32,
    /// How white the water breaks there (0 to 1): rapids.
    pub white: f32,
    /// The water's depth mid-stream (m).
    pub depth: f32,
    /// The water it carries there (m³/s), None where nobody measured it.
    /// What a station has over the one before it came in between, down the
    /// banks and out of its tributaries.
    pub flow: Option<f32>,
}

/// The least drop a step of the course falls to be a fall (m), as the
/// worldgen's water stage lays them.
pub const FALL_DROP: f32 = 0.5;

/// A fall: the water leaving its lip as a jet and landing in its pool
/// ([`River::falls`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    /// The index of the lip's point; the foot is the next.
    pub point: usize,
    /// The lip's centre (frame xz, the water's level y) and where the jet
    /// lands (the pool's level).
    pub lip: Vec3,
    pub foot: Vec3,
    /// Which way the channel below runs (unit xz): the course's direction
    /// leaving the foot.
    pub heading: Vec2,
    /// The water's width and depth at the lip (m) and its speed there (m/s).
    pub width: f32,
    pub depth: f32,
    pub speed: f32,
}

impl Fall {
    /// The metres the water falls.
    pub fn drop(&self) -> f32 {
        self.lip.y - self.foot.y
    }

    /// The water going over it (m³/s).
    pub fn discharge(&self) -> f32 {
        self.width * self.depth * self.speed
    }

    /// The speed the jet strikes its pool at (m/s): its speed at the lip
    /// with what the fall adds, `√(v² + 2 g H)`.
    pub fn impact(&self) -> f32 {
        (self.speed * self.speed + 2.0 * 9.81 * self.drop().max(0.0)).sqrt()
    }
}

/// The river at a point ([`River::at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverPoint {
    /// The water's level there (m).
    pub level: f32,
    /// Depth above the channel bed (m).
    pub depth: f32,
    /// The ground's height where there is no water, None where there is.
    /// `level` is then the course's, no higher than the ground.
    pub dry: Option<f32>,
    /// Surface gradient along x and z, including the transverse slope in a bend.
    pub slope: Vec2,
    /// The current (m/s, xz).
    pub velocity: Vec2,
    /// The centreline's unit tangent there (xz, downstream).
    pub tangent: Vec2,
    /// How far across the river the point is: -1 at its left bank (facing
    /// downstream), 0 mid-stream, 1 at its right.
    pub across: f32,
    /// How far downstream (m along the centreline from its first point).
    pub along: f64,
}

/// A point of a river's course ([`River::place`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The river there as its course gives it.
    course: RiverPoint,
    /// The channel solved there, and its cells that read there with how each
    /// weighs in.
    cells: Option<(usize, Vec<channel::Share>)>,
}

/// A river's water as it was last looked at, to be read at many places: each
/// cell read once ([`River::surface`]), and again only when its water has
/// moved as far as an eye can see from where it is ([`Surface::follow`]).
pub struct Surface {
    channels: Vec<Looked>,
    last_tick: Option<u64>,
    /// Changed readings in channel order, indexed directly by ribbon rows.
    moved: Vec<bool>,
}

/// A channel as last looked at.
struct Looked {
    /// Its cells' water when each was last read, and what it read as.
    water: Vec<shallow::Cell>,
    cells: Vec<channel::Reading>,
    /// The first cell of this channel in the surface.
    first: usize,
    blocks: Vec<Span>,
}

struct Span {
    middle: Vec3,
    reach: f32,
    at_fall: bool,
}

/// Views sharing one ribbon and flow map. Each eye gives the distance
/// where half a millimetre spans one eighth of a pixel.
#[derive(Clone, Copy)]
pub struct SurfaceView<'a> {
    pub eyes: &'a [(Vec3, f32)],
    pub tick: u64,
    pub cut: bool,
    pub tick_seconds: f32,
    pub foam_texel: f32,
}

/// Cells sharing a distance threshold.
const BLOCK: usize = 8;

/// How far the water in a cell goes from what it was read as before it is read
/// again (m, and m/s of its current): too little to see close by.
const SEEN: [f32; 2] = [5e-4, 1e-2];

impl Surface {
    /// Compare against the last *displayed* water, so skipped changes add up.
    /// A reach sees its usual eighth-pixel tolerance every fourth tick,
    /// a quarter on the intervening even tick and half on the odd ones.
    pub fn follow(&mut self, river: &River, view: SurfaceView<'_>) -> bool {
        let mut any = false;
        let elapsed = view
            .tick
            .saturating_sub(self.last_tick.replace(view.tick).unwrap_or(0));
        self.moved.fill(false);
        for (i, (look, channel)) in self.channels.iter_mut().zip(&river.channels).enumerate() {
            let phase = view.tick.wrapping_add(i as u64);
            // Include deadlines between draws, even if only even ticks render.
            let cadence = if view.cut || elapsed == 0 || phase % 4 < elapsed {
                1.0
            } else if phase % 2 < elapsed {
                2.0
            } else {
                4.0
            };
            let cells = &channel.grid.cells;
            let mut moved = vec![false; cells.len()];
            let mut some = false;
            for (((was, cells), moved), span) in (look.water.chunks_mut(BLOCK))
                .zip(cells.chunks(BLOCK))
                .zip(moved.chunks_mut(BLOCK))
                .zip(&look.blocks)
            {
                let far = view
                    .eyes
                    .iter()
                    .map(|&(eye, near)| (span.middle.distance(eye) - span.reach) / near)
                    .fold(f32::INFINITY, f32::min)
                    .max(1.0);
                let defer = if span.at_fall || far <= 1.0 {
                    1.0
                } else {
                    cadence
                };
                let drift = (far * SEEN[0]).min(view.foam_texel / 8.0) / view.tick_seconds;
                for ((was, cell), moved) in was.iter_mut().zip(cells).zip(moved) {
                    // A film is a surface by how thick it is: told more finely.
                    let film = 0.05 * was.depth.max(cell.depth).max(1e-3);
                    let level = far * SEEN[0].min(film);
                    let flow = far * SEEN[1] * was.depth.max(0.05);
                    if (was.depth - cell.depth).abs() > level
                        || (was.momentum - cell.momentum).abs().max_element() > flow
                    {
                        // A thin advancing front or a change of current that
                        // would shift the foam visibly cannot wait for its turn.
                        if defer > 1.0
                            && was.depth > 0.0
                            && cell.depth > 0.0
                            && (was.depth - cell.depth).abs() <= defer * level
                            && (was.momentum - cell.momentum).abs().max_element() <= defer * flow
                            && (was.velocity() - cell.velocity()).length_squared() <= drift * drift
                        {
                            continue;
                        }
                        *was = *cell;
                        *moved = true;
                        some = true;
                    }
                }
            }
            if !some {
                continue;
            }
            any = true;
            for (i, cell) in look.cells.iter_mut().enumerate() {
                if moved[i] || channel.reads_beside(i).any(|j| moved[j]) {
                    let next = channel.reading(i);
                    self.moved[look.first + i] = next != *cell;
                    *cell = next;
                }
            }
        }
        any
    }

    /// The river at `place`, as [`River::on_reach`] gives it.
    #[inline]
    pub fn at(&self, river: &River, place: &Place) -> RiverPoint {
        river.read(place, |c, i| self.channels[c].cells[i])
    }

    /// The parts of the water read at `place`, put with those in `parts`.
    #[inline]
    pub fn parts(&self, place: &Place, parts: &mut Vec<u32>) {
        if let Some((c, among)) = &place.cells {
            let first = self.channels[*c].first;
            parts.extend(among.iter().map(|&(i, ..)| (first + i) as u32));
        }
    }

    /// Whether the last look read any of `parts` ([`Surface::parts`]) anew.
    pub fn moved(&self, parts: &[u32]) -> bool {
        parts.iter().any(|&part| self.moved[part as usize])
    }
}

/// How much of the mid-stream speed the current keeps at `across` (the
/// share of the half width from the centre).
pub fn bank_profile(across: f32) -> f32 {
    // The fourth root as two square roots: exact in IEEE arithmetic, the same on every host.
    (1.0 - across * across).max(0.0).sqrt().sqrt()
}

/// The mean over a lip's width of the water going over a metre of it, over
/// mid-stream's: as its depth to the power 1.5, the depth as [`bank_profile`].
const LIP_SHARE: f32 = 0.826;

/// A natural channel's width over its depth mid-stream: some 10 for small
/// rivers and streams, wider still for large lowland rivers (Leopold and
/// Maddock 1953's hydraulic geometry; Rosgen 1994's stream types).
pub const WIDTH_PER_DEPTH: f32 = 10.0;

impl River {
    /// A river along `points` (the centreline in order: frame xz and the
    /// water's level y; repeated points are dropped), `width` across (m)
    /// and `speed` mid-stream (m/s) all along, as deep mid-stream as a
    /// natural channel of that width ([`WIDTH_PER_DEPTH`]). None with fewer
    /// than two points or no width.
    ///
    /// The points may sample a drop finer than it is high (an og.River's
    /// path, a point every metre): each run of steps that all drop more
    /// than they run, [`FALL_DROP`] or more in all, is one fall from its
    /// first point to its last, the points between dropped. Left as they
    /// came, every sample of a 12 m drop was a fall of its own and the
    /// renderer drew twelve curtains one under another.
    pub fn new(points: &[Vec3], width: f32, speed: f32) -> Option<River> {
        let steep = |a: Vec3, b: Vec3| a.y > b.y && a.y - b.y >= a.xz().distance(b.xz());
        let mut course = Vec::with_capacity(points.len());
        let mut i = 0;
        while i < points.len() {
            course.push(points[i]);
            let mut foot = i;
            while foot + 1 < points.len() && steep(points[foot], points[foot + 1]) {
                foot += 1;
            }
            i = if foot > i + 1 && points[i].y - points[foot].y >= FALL_DROP {
                foot
            } else {
                i + 1
            };
        }
        let stations: Vec<Station> = course
            .iter()
            .map(|&at| Station {
                at,
                width,
                speed,
                white: 0.0,
                depth: width.max(0.0) / WIDTH_PER_DEPTH,
                flow: None,
            })
            .collect();
        River::stations(&stations)
    }

    /// A river through `stations` in order (repeated points are dropped).
    /// None with fewer than two points, or a width that is not above 0.
    pub fn stations(stations: &[Station]) -> Option<River> {
        Self::over_bed(stations, None)
    }

    /// A placed terrain supplies the elevation beneath each water sample.
    /// Without terrain the station depths define the entire cross-section.
    pub fn over_bed(stations: &[Station], bed: Option<&dyn Fn(Vec3) -> f32>) -> Option<River> {
        let mut kept: Vec<Station> = Vec::with_capacity(stations.len());
        for s in stations {
            if !s.at.is_finite()
                || !(s.width.is_finite() && s.width > 0.0)
                || !s.speed.is_finite()
                || !s.white.is_finite()
                || !s.depth.is_finite()
                || s.flow.is_some_and(|q| !q.is_finite())
            {
                return None;
            }
            if kept
                .last()
                .is_none_or(|q| q.at.xz().distance(s.at.xz()) > 1e-4)
            {
                kept.push(*s);
            }
        }
        if kept.len() < 2 {
            return None;
        }
        let mut along = vec![0.0f64];
        for w in kept.windows(2) {
            let d = f64::from(w[0].at.xz().distance(w[1].at.xz()));
            along.push(along.last().copied().unwrap_or(0.0) + d);
        }
        let cell = kept
            .windows(2)
            .map(|w| w[0].at.xz().distance(w[1].at.xz()))
            .chain(kept.iter().map(|s| s.width))
            .fold(0.0, f32::max);
        let grid_origin = kept[0].at.xz();
        let mut grid: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (i, w) in kept.windows(2).enumerate() {
            let half = Vec2::splat(w[0].width.max(w[1].width) * 0.5 * BESIDE[BESIDE.len() - 1]);
            let (a, b) = (w[0].at.xz(), w[1].at.xz());
            let lo = ((a.min(b) - half - grid_origin) / cell).floor().as_ivec2();
            let hi = ((a.max(b) + half - grid_origin) / cell).floor().as_ivec2();
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    grid.entry((x, z)).or_default().push(i);
                }
            }
        }
        let mut river = River {
            points: kept.iter().map(|s| s.at).collect(),
            widths: kept.iter().map(|s| s.width).collect(),
            speeds: kept.iter().map(|s| s.speed.max(0.0)).collect(),
            white: kept.iter().map(|s| s.white.clamp(0.0, 1.0)).collect(),
            depths: kept.iter().map(|s| s.depth.max(0.0)).collect(),
            flows: kept.iter().map(|s| s.flow).collect(),
            along,
            grid,
            grid_origin,
            cell,
            channels: Vec::new(),
            beside: None,
            stands: Arc::default(),
            soaked: Vec::new(),
        };
        // The water known to go over a lip goes over it at the critical
        // depth, however deep the channel behind stands: its head there is
        // half as much again (Chow 1959, §3-3).
        for fall in river.falls() {
            let i = fall.point;
            if let Some((head, q)) = river.head(i)
                && head < river.depths[i]
            {
                river.depths[i] = head;
                river.speeds[i] = q / head;
            }
        }
        river.channels = channel::solve(&river, bed);
        river.beside = bed.map(|bed| Arc::new(river.edges(bed)));
        if river.evolves() {
            // A lip's water is the reach's it ends, any other point's the one
            // it begins.
            let last = river.points.len() - 1;
            let lips: Vec<usize> = river.falls().iter().map(|f| f.point).collect();
            river.stands = (0..=last)
                .map(|i| {
                    let segment = if i > 0 && (i == last || lips.contains(&i)) {
                        i - 1
                    } else {
                        i
                    };
                    river.place(river.points[i].xz(), segment..segment + 1)
                })
                .collect();
            river.soaked = (0..=last).map(|i| river.stands_at(i)).collect();
        }
        Some(river)
    }

    fn edges(&self, bed: &dyn Fn(Vec3) -> f32) -> Beside {
        let lips: Vec<usize> = self.falls().iter().map(|f| f.point).collect();
        let mut first = Vec::with_capacity(self.points.len());
        let mut rows = Vec::new();
        for (i, w) in self.points.windows(2).enumerate() {
            first.push(rows.len());
            let run = w[0].xz().distance(w[1].xz());
            let right = (w[1].xz() - w[0].xz()).normalize().perp();
            let steps = run.ceil().max(1.0) as usize;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let p = w[0].lerp(w[1], t);
                let half = 0.5 * (self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t);
                // Ground sampled too coarsely for the edge of a cliff starts
                // down it before the lip (channel.rs). As steep as a fall to
                // there, it is the wall under the lip, not ground beside.
                let lip = lips.get(lips.partition_point(|&lip| lip <= i));
                let left = lip.map_or(f32::INFINITY, |&lip| {
                    (self.along[lip] - self.along[i]) as f32 - t * run
                });
                rows.push([-1.0, 1.0].map(|side| {
                    BESIDE.map(|out| {
                        let off = right * (side * out * half);
                        let ground = bed(p + Vec3::new(off.x, 0.0, off.y));
                        let wall = p.y - ground > left.max(FALL_DROP);
                        (if wall { p.y } else { ground }) - self.points[0].y
                    })
                }));
            }
        }
        first.push(rows.len());
        Beside { first, rows }
    }

    /// How high the ground stands at frame point `p` (xz) beside the channel
    /// of a known reach. None over no bed.
    pub fn ground_beside(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<f32> {
        let beside = self.beside.as_ref()?;
        let (i, t, d) = self.nearest(p, segments)?;
        let (a, b) = (self.points[i].xz(), self.points[i + 1].xz());
        let half = 0.5 * (self.widths[i] + (self.widths[i + 1] - self.widths[i]) * t);
        let side = usize::from((b - a).perp_dot(p - a) >= 0.0);
        let rows = &beside.rows[beside.first[i]..beside.first[i + 1]];
        let along = t * (rows.len() - 1) as f32;
        let row = (along as usize).min(rows.len() - 2);
        let out = (d / half).clamp(BESIDE[0], BESIDE[BESIDE.len() - 1]);
        let k = usize::from(out > BESIDE[1]);
        let across = (out - BESIDE[k]) / (BESIDE[k + 1] - BESIDE[k]);
        let [near, far] = [row, row + 1].map(|r| {
            let line = &rows[r][side];
            line[k] + (line[k + 1] - line[k]) * across
        });
        Some(self.points[0].y + near + (far - near) * (along - row as f32))
    }

    /// Does the placed bed match, independently of the water in it?
    pub fn same_course(&self, other: &Self) -> bool {
        self.points == other.points
            && self.widths == other.widths
            && self.depths == other.depths
            && self.speeds == other.speeds
            && self.white == other.white
            && self.flows == other.flows
            && match (&self.beside, &other.beside) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
                (a, b) => a.is_none() && b.is_none(),
            }
            && self.channels.len() == other.channels.len()
            && self
                .channels
                .iter()
                .zip(&other.channels)
                .all(|(a, b)| a.same_bed(b))
    }

    /// Uniform reaches have a prescribed analytic solution.
    pub fn evolves(&self) -> bool {
        !self.channels.is_empty()
    }

    /// Advance the discharge and stage in every resolved reach by one physics tick.
    pub fn advance(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        // A fall whose new water cannot arrive this tick separates two
        // independent solves. Only parcels already in flight can cross it.
        let mut incoming = shallow::Transfer::default();
        let mut runs = Vec::new();
        for run in self
            .channels
            .split_inclusive_mut(|c| c.flight_time == 0.0 || c.flight_time + 0.5 * dt > dt)
        {
            let landed = run.last_mut().unwrap().land(dt);
            runs.push((run, incoming));
            incoming = landed;
        }
        og_lanes::for_each_mut(og_lanes::Site::Water, &mut runs, 1, |(run, incoming)| {
            let mut water = *incoming;
            let (last, rest) = run.split_last_mut().unwrap();
            for channel in rest {
                let mut landed = channel.land(dt);
                channel.advance(dt, water, &mut landed);
                water = landed;
            }
            last.advance(dt, water, &mut shallow::Transfer::default());
        });
    }

    /// How high the water stands over point `i` of the course (m).
    fn stands_at(&self, i: usize) -> f32 {
        let place = self.stands.get(i).and_then(Option::as_ref);
        place.map_or(0.0, |place| {
            self.read(place, |c, i| self.channels[c].reading(i)).level - self.points[i].y
        })
    }

    /// How much of the height it wet a shore keeps `dt` seconds after the
    /// water left it: a twentieth after `dry_time`.
    pub fn keeps_wet(dt: f32, dry_time: f32) -> f32 {
        og_core::math::exp(-3.0 * dt / dry_time.max(0.1))
    }

    /// Wet the banks as high as the water stands, and dry what it has left
    /// for `dt` seconds: from the top down, all but a twentieth of it in
    /// `dry_time`.
    pub fn soak(&mut self, dt: f32, dry_time: f32) {
        let keep = Self::keeps_wet(dt, dry_time);
        for i in 0..self.soaked.len() {
            let level = self.stands_at(i);
            self.soaked[i] = level + (self.soaked[i] - level).max(0.0) * keep;
        }
    }

    /// Does its course run along the same line, at whatever level?
    pub fn same_line(&self, other: &River) -> bool {
        self.points.len() == other.points.len()
            && (self.points.iter().zip(&other.points)).all(|(a, b)| a.xz() == b.xz())
    }

    /// Keep the banks as wet as `before` left them: a course along the
    /// [same line](Self::same_line), its water at another level or over
    /// another bed.
    pub fn wetted_by(&mut self, before: &River) {
        let marks = before.points.iter().zip(&before.soaked);
        for ((wet, at), (was, mark)) in self.soaked.iter_mut().zip(&self.points).zip(marks) {
            *wet = wet.max(was.y + mark - at.y);
        }
    }

    /// How high the banks at point `i` of the course are still wet over the
    /// water beside them (m): it stood that much higher and has gone down.
    pub fn soaked(&self, i: usize) -> f32 {
        let soaked = self.soaked.get(i);
        soaked.map_or(0.0, |s| (s - self.stands_at(i)).max(0.0))
    }

    /// Add to `lost` the power its water loses within `radius` of `at`: to the
    /// bed of each solved reach, and over each fall, where it lands.
    pub(crate) fn breaking(&self, at: Vec3, radius: f32, lost: &mut Breaking) {
        let near = |lo: Vec2, hi: Vec2| at.xz().distance(at.xz().clamp(lo, hi)) < radius;
        let (lo, hi) = self.bounds_xz();
        if !near(lo, hi) {
            return;
        }
        for channel in &self.channels {
            let datum = self.points[channel.segments.start].y;
            channel.near(at.xz() - self.grid_origin, radius, &mut |i| {
                let cell = channel.grid.cells[i];
                let middle = channel.grid.middle(i) + self.grid_origin;
                if cell.depth > 0.0 && middle.distance_squared(at.xz()) < radius * radius {
                    let off = Vec3::new(middle.x, datum + cell.bed + cell.depth, middle.y) - at;
                    lost.add(Breaking::DENSITY * channel.grid.lost(i), off, radius);
                }
            });
        }
        for fall in self.falls() {
            if fall.foot.distance_squared(at) < radius * radius {
                let flow = self.outflow(fall.point).map(|(flow, _)| flow);
                let flow = flow.unwrap_or_else(|| fall.discharge()).max(0.0);
                let power = Breaking::DENSITY * 9.81 * flow * fall.drop();
                lost.add(power, fall.foot - at, radius);
            }
        }
    }

    /// How high this river's end stands where it runs into `other`: as far
    /// under or over that one's water as the courses have it, and at its own
    /// course's level while `other` is dry there. None where it ends clear of
    /// it.
    pub fn joins(&self, other: &River) -> Option<f32> {
        let end = *self.points.last()?;
        let water = other.at(end.xz())?;
        let (i, course) = other.project(end.xz(), 0..other.points.len() - 1)?;
        let under = end.y - course.level;
        (under.abs() < other.depths[i]).then_some(match water.dry {
            None => water.level + under,
            Some(_) => end.y,
        })
    }

    /// Hold the water at the river's end at `level`, as what it runs into
    /// stands there.
    pub fn end_at(&mut self, level: f32) {
        let last = self.points.len() - 1;
        if let Some(channel) = self.channels.last_mut()
            && channel.segments.end == last
        {
            channel.end_at(level - self.points[channel.segments.start].y);
        }
    }

    /// Discharge measured across the lip during the latest physics step
    /// (m³/s) and its volume (m³) in equal-width strips from left to right.
    /// Unpaired ends have only the prescribed boundary condition.
    pub fn outflow(&self, lip: usize) -> Option<(f32, &[f32])> {
        let c = self.channels.iter().find(|c| c.segments.end == lip)?;
        Some((c.discharge?, &c.grid.escaped))
    }

    /// Whether the water is solved over the channel's own bed up to `lip`,
    /// where it falls ([`River::outflow`]).
    pub fn resolves(&self, lip: usize) -> bool {
        self.channels
            .iter()
            .any(|c| c.segments.end == lip && c.flight_time > 0.0)
    }

    /// Conserved quantities in canonical reach and cell order: depth, what it
    /// has yet to be given and momentum. Bed geometry is rebuilt from the
    /// course and terrain on restore.
    pub fn columns(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.channels
            .iter()
            .flat_map(|c| c.grid.cells.iter().zip(&c.grid.owed))
            .map(|(c, owed)| [c.depth, *owed, c.momentum.x, c.momentum.y])
    }

    /// (Reach, remaining flight seconds, volume and horizontal momentum).
    pub fn airborne(&self) -> impl Iterator<Item = (usize, f32, [f32; 3])> + Clone + '_ {
        self.channels.iter().enumerate().flat_map(|(i, c)| {
            c.airborne
                .iter()
                .map(move |(t, p)| (i, *t, [p.volume, p.momentum.x, p.momentum.y]))
        })
    }

    /// Per point of the course, how high its banks are wet over it (m).
    pub fn wet_banks(&self) -> &[f32] {
        &self.soaked
    }

    /// A different grid cannot inherit this discharge.
    pub fn restore_columns(
        &mut self,
        columns: &[[f32; 4]],
        airborne: &[(usize, f32, [f32; 3])],
        banks: &[f32],
    ) -> bool {
        if self
            .channels
            .iter()
            .map(|c| c.grid.cells.len())
            .sum::<usize>()
            != columns.len()
            || self.soaked.len() != banks.len()
            || airborne.iter().any(|&(i, time, _)| {
                !self
                    .channels
                    .get(i)
                    .is_some_and(|c| time > 0.0 && time <= c.flight_time)
            })
        {
            return false;
        }
        for c in &mut self.channels {
            c.airborne.clear();
            c.grid.escaped.fill(0.0);
            c.discharge = None;
            c.still = None;
        }
        for &(i, t, [volume, x, z]) in airborne {
            self.channels[i].airborne.push((
                t,
                shallow::Transfer {
                    volume,
                    momentum: Vec2::new(x, z),
                },
            ));
        }
        for ((cell, held), &[depth, owed, x, z]) in self
            .channels
            .iter_mut()
            .flat_map(|c| c.grid.cells.iter_mut().zip(&mut c.grid.owed))
            .zip(columns)
        {
            *held = owed;
            cell.depth = depth;
            cell.momentum = Vec2::new(x, z);
        }
        self.soaked.copy_from_slice(banks);
        true
    }

    /// The width at each point of the centreline (m).
    pub fn widths(&self) -> &[f32] {
        &self.widths
    }

    /// The mid-stream speed at each point (m/s).
    pub fn speeds(&self) -> &[f32] {
        &self.speeds
    }

    /// How white the water breaks at each point (0 to 1).
    pub fn white(&self) -> &[f32] {
        &self.white
    }

    /// The depth mid-stream at each point (m).
    pub fn depths(&self) -> &[f32] {
        &self.depths
    }

    /// The head over point `i`'s bed that the water known to pass it goes
    /// over a lip at (m), and that water over a metre of its middle (m²/s).
    fn head(&self, i: usize) -> Option<(f32, f32)> {
        let flow = self.flows[i].filter(|&flow| flow > 0.0)?;
        let q = flow / (LIP_SHARE * self.widths[i]);
        Some((1.5 * og_core::math::pow(q * q / 9.81, 1.0 / 3.0), q))
    }

    /// Its falls, in order down the course.
    pub fn falls(&self) -> Vec<Fall> {
        let p = &self.points;
        (0..p.len().saturating_sub(1))
            .filter(|&i| {
                let drop = p[i].y - p[i + 1].y;
                let over = self.head(i).map_or(f32::INFINITY, |(head, _)| head);
                drop >= FALL_DROP.max(self.depths[i].min(over))
                    && drop >= p[i].xz().distance(p[i + 1].xz())
            })
            .map(|i| {
                let below = p.get(i + 2).copied().unwrap_or(p[i + 1]);
                let leaving = (below.xz() - p[i + 1].xz()).normalize_or_zero();
                let heading = if leaving == Vec2::ZERO {
                    (p[i + 1].xz() - p[i].xz()).normalize_or(Vec2::X)
                } else {
                    leaving
                };
                Fall {
                    point: i,
                    lip: p[i],
                    foot: p[i + 1],
                    heading,
                    width: self.widths[i],
                    depth: self.depths[i],
                    speed: self.speeds[i],
                }
            })
            .collect()
    }

    /// The fastest mid-stream speed anywhere along it (m/s).
    pub fn top_speed(&self) -> f32 {
        self.speeds.iter().copied().fold(0.0, f32::max)
    }

    /// The centreline's points (frame xz and level y).
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// This river shifted in world space by `delta` (for floating-origin rebase).
    pub fn translated(&self, delta: Vec3) -> River {
        River {
            points: self.points.iter().map(|&p| p + delta).collect(),
            grid_origin: self.grid_origin + delta.xz(),
            ..self.clone()
        }
    }

    /// The centreline's length (m, along xz).
    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// World-space xz bounding box `(min, max)` covering every station expanded by half its width.
    pub fn bounds_xz(&self) -> (Vec2, Vec2) {
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for (&p, &w) in self.points.iter().zip(&self.widths) {
            let half = Vec2::splat(w * 0.5);
            let xz = p.xz();
            lo = lo.min(xz - half);
            hi = hi.max(xz + half);
        }
        (lo, hi)
    }

    /// Mean water level (world y) along the centreline.
    pub fn mean_y(&self) -> f32 {
        if self.points.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.points.iter().map(|p| f64::from(p.y)).sum();
        (sum / self.points.len() as f64) as f32
    }

    /// The river at frame point `p` (xz): None outside it (further from the
    /// centreline than half its width, or past either end).
    pub fn at(&self, p: Vec2) -> Option<RiverPoint> {
        self.on_reach(p, 0..self.points.len() - 1)
    }

    /// How high the course itself runs over frame point `p` (xz), whatever
    /// water is in it: None outside it.
    pub fn course_level(&self, p: Vec2) -> Option<f32> {
        let (_, point) = self.project(p, 0..self.points.len() - 1)?;
        Some(point.level)
    }

    /// Deposit horizontal impulse divided by water density (m⁴/s) at frame
    /// xz. Analytic reaches, falls and prescribed boundaries cannot react.
    pub fn apply_impulse(&mut self, p: Vec2, impulse: Vec2) {
        if let Some((i, _)) = self.project(p, 0..self.points.len() - 1)
            && let Some(channel) = self.channels.iter_mut().find(|c| c.segments.contains(&i))
        {
            channel.apply_impulse(p - self.grid_origin, impulse);
        }
    }

    /// The channel's bed under frame point `p` (xz) of a known reach: its
    /// level less its depth, shallowing to the banks as [`bank_profile`]
    /// does. The station depths' cross-section, whatever water is in it.
    pub fn bed(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<f32> {
        let (_, point) = self.project(p, segments)?;
        Some(point.level - point.depth)
    }

    /// Sample a known reach. A waterfall can have several surfaces at the
    /// same xz, so a mesh must not simply take the closest centreline.
    pub fn on_reach(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<RiverPoint> {
        let place = self.place(p, segments)?;
        Some(self.read(&place, |c, i| self.channels[c].reading(i)))
    }

    /// Where frame point `p` (xz) lies on a known reach, whatever water is
    /// in it: the same as long as the course is ([`River::same_course`]).
    pub fn place(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<Place> {
        let (i, course) = self.project(p, segments)?;
        let cells = self
            .channels
            .iter()
            .position(|c| c.segments.contains(&i))
            .map(|c| (c, self.channels[c].among(p - self.grid_origin)));
        Some(Place { course, cells })
    }

    /// The edge (m) of the cell a known reach's water is solved on at frame
    /// point `p` (xz). None where it is not solved.
    pub fn resolution(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<f32> {
        let (i, _, _) = self.nearest(p, segments)?;
        let channel = self.channels.iter().find(|c| c.segments.contains(&i))?;
        channel.resolution(p - self.grid_origin)
    }

    /// The water as it stands, to be read at many places.
    pub fn surface(&self) -> Surface {
        let mut count = 0;
        let falls = self.falls();
        let look = |channel: &channel::Channel| {
            let water = channel.grid.cells.clone();
            let first = count;
            count += water.len();
            let y = self.points[channel.segments.start].y;
            let at = |i| (self.grid_origin + channel.grid.middle(i)).extend(y).xzy();
            let blocks = (0..water.len()).step_by(BLOCK).map(|from| {
                let cells = from..(from + BLOCK).min(water.len());
                let n = cells.len() as f32;
                let level = |i: usize| Vec3::Y * (water[i].bed + water[i].depth);
                let middle = cells.clone().map(|i| at(i) + level(i)).sum::<Vec3>() / n;
                let reach = cells
                    .map(|i| (at(i) + level(i)).distance(middle))
                    .fold(0.0, f32::max);
                let at_fall = falls.iter().any(|f| {
                    [f.lip, f.foot]
                        .iter()
                        .any(|p| p.xz().distance(middle.xz()) <= reach + f.width)
                });
                Span {
                    middle,
                    reach,
                    at_fall,
                }
            });
            let blocks = blocks.collect();
            Looked {
                water,
                cells: channel.readings(),
                first,
                blocks,
            }
        };
        Surface {
            channels: self.channels.iter().map(look).collect(),
            last_tick: None,
            moved: vec![true; count],
        }
    }

    #[inline]
    fn read(&self, place: &Place, read: impl Fn(usize, usize) -> channel::Reading) -> RiverPoint {
        let mut point = place.course;
        if let Some((c, among)) = &place.cells {
            let channel = &self.channels[*c];
            let datum = self.points[channel.segments.start].y;
            channel.sample(among, |i| read(*c, i), datum, &mut point);
        }
        point
    }

    /// The nearest point of the centreline: the segment it lies on, how far
    /// along it, and its distance (ties to the earlier segment).
    fn nearest(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<(usize, f32, f32)> {
        let key = ((p - self.grid_origin) / self.cell).floor().as_ivec2();
        let mut best: Option<(usize, f32, f32)> = None;
        for &i in self.grid.get(&(key.x, key.y))? {
            if !segments.contains(&i) {
                continue;
            }
            let a = self.points[i].xz();
            let b = self.points[i + 1].xz();
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            let d = p.distance(a + ab * t);
            if best.is_none_or(|(_, _, e)| d < e) {
                best = Some((i, t, d));
            }
        }
        best
    }

    fn project(&self, p: Vec2, segments: std::ops::Range<usize>) -> Option<(usize, RiverPoint)> {
        let (i, t, d) = self.nearest(p, segments.clone())?;
        let lerp = |v: &[f32]| v[i] + (v[i + 1] - v[i]) * t;
        let half = lerp(&self.widths) * 0.5;
        let a = self.points[i];
        let b = self.points[i + 1];
        let tangent = (b.xz() - a.xz()).normalize();
        let off = p - a.xz();
        let ab = b.xz() - a.xz();
        // Past either end of the river (off the end of its first or last segment).
        let s = off.dot(ab) / ab.length_squared();
        if (i == segments.start && s < 0.0) || (i + 1 == segments.end && s > 1.0) || d > half {
            return None;
        }
        // Right of the tangent (facing downstream) is +across.
        let side = tangent.x * off.y - tangent.y * off.x;
        let across = (d / half) * if side >= 0.0 { 1.0 } else { -1.0 };
        Some((
            i,
            RiverPoint {
                level: a.y + (b.y - a.y) * t,
                depth: lerp(&self.depths) * bank_profile(across),
                dry: None,
                slope: ab * ((b.y - a.y) / ab.length_squared()),
                velocity: tangent * (lerp(&self.speeds) * bank_profile(across)),
                tangent,
                across,
                along: self.along[i] + (self.along[i + 1] - self.along[i]) * f64::from(t),
            },
        ))
    }
}

#[test]
fn a_drop_sampled_finer_than_it_is_high_is_one_fall() {
    // An og.River's path as the runtime samples it, a point every metre: a
    // level reach, 12 m nearly straight down, a level reach below.
    let mut points = vec![Vec3::new(0.0, 12.0, -40.0), Vec3::new(0.0, 12.0, -30.0)];
    points.extend((1..=12).map(|k| Vec3::new(0.0, 12.0 - k as f32, -30.0 + 0.02 * k as f32)));
    points.push(Vec3::new(0.0, 0.0, -20.0));
    let falls = River::new(&points, 4.0, 1.5).unwrap().falls();
    assert_eq!(falls.len(), 1, "{falls:?}");
    assert_eq!(falls[0].lip, Vec3::new(0.0, 12.0, -30.0));
    assert_eq!(falls[0].foot, points[13]);
    // Two drops with a level terrace between them stay two falls.
    let mut stepped = points[..8].to_vec();
    stepped.extend([Vec3::new(0.0, 6.0, -24.0), Vec3::new(0.0, 0.0, -23.9)]);
    stepped.push(Vec3::new(0.0, 0.0, -10.0));
    let falls = River::new(&stepped, 4.0, 1.5).unwrap().falls();
    assert_eq!(falls.len(), 2, "{falls:?}");
    assert_eq!(falls[0].foot, points[7]);
    assert_eq!(falls[1].lip, Vec3::new(0.0, 6.0, -24.0));
    // A ledge under FALL_DROP in two steep steps, and a 30° slope, keep
    // every point and fall nowhere.
    let gentle = [
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(0.1, 2.85, 0.0),
        Vec3::new(0.2, 2.7, 0.0),
        Vec3::new(2.0, 1.7, 0.0),
        Vec3::new(3.8, 0.7, 0.0),
    ];
    let river = River::new(&gentle, 4.0, 1.5).unwrap();
    assert_eq!(river.points(), gentle);
    assert!(river.falls().is_empty());
}

#[test]
fn a_step_its_pool_drowns_is_no_fall() {
    // The same metre down, under water that stands 0.6 m over the lip and
    // under 1.5 m of it, which the pool below holds up.
    let over = |depth: f32, flow: Option<f32>| {
        let stations = [(0.0, 1.0), (30.0, 1.0), (30.5, 0.0), (60.0, 0.0)].map(|(x, y)| Station {
            at: Vec3::new(x, y, 0.0),
            width: 16.0,
            speed: 1.5,
            white: 0.0,
            depth,
            flow,
        });
        River::stations(&stations).unwrap()
    };
    assert_eq!(over(0.6, None).falls().len(), 1);
    let mut river = over(1.5, None);
    assert!(river.falls().is_empty());
    // A deep channel that little water runs down falls all the same.
    assert_eq!(over(1.5, Some(8.0)).falls().len(), 1);
    // The surface runs on down over the step and stands in the pool below.
    for _ in 0..1200 {
        river.advance(1.0 / 60.0);
    }
    let level = |x: f32| river.at(Vec2::new(x, 0.0)).unwrap().level;
    assert!(
        level(20.0) > level(32.0) + 0.3,
        "{} {}",
        level(20.0),
        level(32.0)
    );
    let steepest = (0..80).map(|k| 26.0 + 0.1 * k as f32);
    let steepest = steepest
        .map(|x| level(x) - level(x + 0.1))
        .fold(0.0, f32::max);
    assert!(steepest < 0.3, "{steepest}");
}

#[test]
fn a_distant_reading_waits_only_until_due_or_seen_up_close() {
    let stations = [0.0, 12.0, 24.0].map(|x| Station {
        at: Vec3::X * x,
        width: 4.0,
        speed: 0.0,
        white: 0.0,
        depth: 1.0,
        flow: None,
    });
    let mut river = River::over_bed(&stations, Some(&|_| -1.0)).unwrap();
    let far = (Vec3::Y * 100., 10.);
    let view = SurfaceView {
        eyes: &[far],
        tick: 1,
        cut: false,
        tick_seconds: 1. / 60.,
        foam_texel: 0.25,
    };
    let [mut due, mut mirror, mut cut, mut skipped, mut rising] =
        std::array::from_fn(|_| river.surface());
    let raise = |r: &mut River, height| {
        for c in &mut r.channels[0].grid.cells {
            c.depth += height;
        }
    };
    raise(&mut river, 0.007);
    assert!(!due.follow(&river, view));
    assert!(!due.follow(&river, SurfaceView { tick: 2, ..view }));
    assert!(due.follow(&river, SurfaceView { tick: 4, ..view }));
    assert!(!skipped.follow(&river, view));
    assert!(skipped.follow(&river, SurfaceView { tick: 5, ..view }));
    assert!(mirror.follow(
        &river,
        SurfaceView {
            eyes: &[far, (Vec3::ZERO, 10.)],
            ..view
        }
    ));
    assert!(cut.follow(&river, SurfaceView { cut: true, ..view }));
    assert!(!rising.follow(&river, view));
    raise(&mut river, 0.007);
    assert!(rising.follow(&river, SurfaceView { tick: 2, ..view }));
}

#[test]
fn a_bank_the_river_leaves_dries_from_the_top_down() {
    let stations = [0.0, 12.0, 24.0].map(|x| Station {
        at: Vec3::X * x,
        width: 4.0,
        speed: 1.0,
        white: 0.0,
        depth: 1.0,
        flow: None,
    });
    let mut river = River::over_bed(&stations, Some(&|_| -1.0)).unwrap();
    let mut run = |level: f32, seconds: f32| {
        for _ in 0..(seconds * 60.0) as usize {
            river.end_at(level);
            river.advance(1.0 / 60.0);
            river.soak(1.0 / 60.0, 12.0);
        }
        (river.stands_at(2), river.soaked(2))
    };
    let (rest, still) = run(0.0, 1.0);
    let (flood, wet) = run(0.4, 1.0);
    assert!(
        flood > rest + 0.3 && still < 0.01 && wet < 0.05,
        "{flood} over {rest}, wet {still} and {wet}"
    );
    let (ebb, wet) = run(0.0, 1.0);
    assert!(wet > 0.6 * (flood - ebb), "{wet} of {flood} over {ebb}");
    let (_, half) = run(0.0, 2.5);
    assert!(half < 0.6 * wet && half > 0.2 * wet, "{half} of {wet}");
    let (_, dry) = run(0.0, 10.0);
    assert!(dry < 0.1 * wet, "{dry} of {wet}");
}
