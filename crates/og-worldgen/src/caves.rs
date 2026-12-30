//! Natural caves: a mouth in a hillside, passages and rooms a person walks
//! through, and shafts where a roof fell in. One density gives a cave's rock,
//! its floor and the step in the hillside it opens in; what is finer than a
//! voxel (dripstone, fallen blocks) stands in it as meshes.

use crate::cliffs::CliffMesh;
use crate::graph::{self, Context, Layer, Reach, Stage};
use crate::region::{Field, Lattice, Region};
use crate::volume::{Density, Op, extract};
use og_core::glam::{Vec2, Vec3};
use og_core::hash::{StableHasher, mix64, unit24_of64};
use og_core::marching_tets::{smax, smin};
use og_core::math::{cos, exp, pow, sin, smoothstep};
use og_core::noise::perlin3;

/// A cave as asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub seed: u32,
    /// Where its mouth is (lattice metres; `None`: at the foot of the slope
    /// that suits one best) and the way in from there (rad; `None`: up the
    /// slope).
    pub mouth: Option<Vec2>,
    pub heading: Option<f32>,
    pub width: f32,
    pub height: f32,
    pub rooms: u32,
    /// The rooms' mean radius.
    pub room: f32,
    /// Metres the floor falls for each metre in.
    pub fall: f32,
    /// Metres between beds, and how far the hard ones stand out.
    pub bed: f32,
    pub relief: f32,
    /// How much of the roof bears dripstone, 0 to 1.
    pub drip: f32,
    /// Whether roofs have fallen in up to the surface.
    pub shafts: bool,
    /// The layers its rock and its floor are drawn with.
    pub rock: Option<u32>,
    pub floor: Option<u32>,
}

/// What a [`Spot`] is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Before the mouth, facing in.
    Entrance,
    /// A room on the way.
    Spawn,
    /// The last room.
    Treasure,
    /// On a wall a little over head height, facing into the cave: where a lamp
    /// would light what no shaft does.
    Light,
}

/// A place on a cave's floor or wall, and the way it faces: radians about +y
/// turning +z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub kind: Kind,
    pub at: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Cave {
    pub meshes: Vec<CliffMesh>,
    /// The ground with the level place before the mouth cut into it.
    pub heights: Vec<f32>,
    /// The slope of the rock at each sample where rock is what stands there
    /// (degrees), below 0 elsewhere: what the materials read for the field's.
    pub walls: Vec<f32>,
    pub holes: Vec<u8>,
    pub spots: Vec<Spot>,
}

/// A stretch of passage: its floor at both ends, half its width and its height.
struct Run {
    a: Vec3,
    b: Vec3,
    half: [f32; 2],
    high: [f32; 2],
}

struct Room {
    at: Vec3,
    size: Vec3,
    turn: f32,
}

struct Shape<'a> {
    p: Plan,
    /// The hill as it was.
    hill: crate::ground::Ground<'a>,
    runs: Vec<Run>,
    rooms: Vec<Room>,
    front: Front,
    shafts: Vec<Shaft>,
}

/// The step cut into the hillside that the mouth opens in: level ground from
/// its foot to a wall of the hill's own rock. The wall draws back towards the
/// foot on both sides, so the step runs out where it meets the slope.
#[derive(Clone, Copy, Default)]
struct Front {
    /// Where the ground before the mouth begins, on the hill's surface.
    foot: Vec3,
    /// How far in the wall stands at the mouth, and half the step's width.
    deep: f32,
    half: f32,
    heading: f32,
}

/// Where a room's roof fell in up to the hill's surface.
struct Shaft {
    at: Vec3,
    /// The surface over it.
    top: f32,
    radius: f32,
}

impl Shape<'_> {
    fn unit(&self, k: u64) -> f32 {
        unit24_of64(mix64(u64::from(self.p.seed) << 32 ^ k))
    }

    /// How high `q` lies among the beds, which dip a little and bend.
    fn level(&self, q: Vec3) -> f32 {
        q.y + 0.07 * q.x - 0.05 * q.z
            + 0.35 * perlin3(self.p.seed ^ 7, q.x / 9.0, q.y / 9.0, q.z / 9.0)
    }

    /// How far a bed at height `y` stands out, -1 to 1: beds of uneven
    /// thickness with a short step between them.
    fn beds(&self, q: Vec3) -> f32 {
        let t = self.level(q) / self.p.bed;
        let k = t.floor();
        let own = |k: f32| 2.0 * self.unit(0xbed0_0000 ^ (k as i64 as u64 & 0xffff)) - 1.0;
        let bed = own(k) + (own(k + 1.0) - own(k)) * smoothstep(0.8, 1.0, t - k);
        // Its blocks between two sets of joints stand each a little apart.
        let id = (k as i64 as u64 & 0xffff) << 32;
        let c = |v: f32, n: u64| {
            ((v / 1.7 + self.unit(0x10_0000 ^ id ^ n)).floor() as i64 as u64 & 0xffff) << (16 * n)
        };
        let block = self.unit(
            0x7_0000_0000_0000 ^ id ^ c(0.9 * q.x + 0.4 * q.z, 0) ^ c(0.9 * q.z - 0.4 * q.x, 1),
        );
        bed + 0.6 * (block - 0.5)
    }

    /// The height that decides whether the bed at `q` crops out there: near its
    /// middle's all through it, so it ends in an upright face under a level top.
    fn tread(&self, q: Vec3) -> f32 {
        let t = self.level(q) / self.p.bed;
        q.y + 0.85 * self.p.bed * (t.floor() + 0.5 - t)
    }

    /// How far a place is from the way through, level.
    fn aside(&self, q: Vec3) -> f32 {
        self.runs
            .iter()
            .map(|r| {
                let (a, ab, v) = (r.a, r.b - r.a, q - r.a);
                let (ab, _a) = (Vec2::new(ab.x, ab.z), a);
                let v = Vec2::new(v.x, v.z);
                v.distance(ab * (v.dot(ab) / ab.length_squared()).clamp(0.0, 1.0))
            })
            .fold(f32::MAX, f32::min)
    }

    /// Air is below 0. Also the floor there.
    fn air(&self, q: Vec3) -> (f32, f32) {
        let mut d = f64::MAX;
        let (mut floor, mut sum) = (0.0f32, 0.0f32);
        // What a person needs of every passage, whatever its rock does.
        let mut way = f32::MAX;
        let mut join = |near: f32| d = smin(d, f64::from(near), 1.6);
        for r in &self.runs {
            let ab = r.b - r.a;
            let flat = Vec2::new(ab.x, ab.z);
            let t = (Vec2::new(q.x - r.a.x, q.z - r.a.z).dot(flat) / flat.length_squared())
                .clamp(0.0, 1.0);
            let on = r.a + ab * t;
            let half = r.half[0] + (r.half[1] - r.half[0]) * t;
            let high = r.high[0] + (r.high[1] - r.high[0]) * t;
            let side = Vec2::new(q.x - on.x, q.z - on.z).length();
            way = way.min(side);
            // The way runs through every room, and all the floor goes with it.
            let w = pow(side + 0.8, -3.0);
            floor += w * on.y;
            sum += w;
            let side = side / half;
            let up = (q.y - on.y - 0.3 * high) / (0.7 * high);
            let up = if up < 0.0 { 0.5 * up } else { up };
            // A little squarer than an ellipse: roof on a bed, walls upright.
            let l = pow(pow(side, 2.6) + pow(up.abs(), 2.6), 1.0 / 2.6);
            join((l - 1.0) * half.min(0.7 * high));
        }
        for r in &self.rooms {
            let (s, c) = (sin(r.turn), cos(r.turn));
            let v = q - r.at;
            let v = Vec3::new(c * v.x + s * v.z, v.y - 0.22 * r.size.y, c * v.z - s * v.x);
            let up = v.y / (0.78 * r.size.y);
            let up = if up < 0.0 { 0.5 * up } else { up };
            let l = pow(
                pow((v.x / r.size.x).abs(), 2.3)
                    + pow(up.abs(), 2.3)
                    + pow((v.z / r.size.z).abs(), 2.3),
                1.0 / 2.3,
            );
            join((l - 1.0) * r.size.x.min(r.size.z).min(0.78 * r.size.y));
        }
        let mut d = d as f32;
        let floor = floor / sum;
        if d < 2.5 {
            let n = |m: f32, s: u32| perlin3(self.p.seed ^ s, q.x / m, q.y / m, q.z / m);
            d +=
                1.1 * n(5.5, 1) + 0.3 * n(2.1, 2) + 0.14 * n(0.8, 3) - self.p.relief * self.beds(q);
        }
        // A roof thinner than this would have fallen in: under a slope the rooms
        // draw in from it, all but the way through.
        let f = self.front;
        let v = q - f.foot;
        let along = sin(f.heading) * v.x + cos(f.heading) * v.z;
        let least = ROOF * smoothstep(1.0, 10.0, along - f.deep);
        if least > 0.0 && d < 1.0 {
            let top = self.hill.clamped(f64::from(q.x), f64::from(q.z));
            let over = (top.height - q.y) * top.normal()[1];
            // Its own beds and lumps, or it would be cut off flat.
            let lumps = 0.9 * perlin3(self.p.seed ^ 17, q.x / 4.5, q.y / 4.5, q.z / 4.5)
                + 0.3 * perlin3(self.p.seed ^ 18, q.x / 1.4, q.y / 1.4, q.z / 1.4)
                - self.p.relief * self.beds(q);
            d = smax(f64::from(d), f64::from(least - over + lumps), 0.8) as f32;
        }
        // Silt lies level in the middle and heaps against the walls.
        let heap = 0.5 * smoothstep(-1.8, 0.0, d) * smoothstep(0.6, 1.8, way)
            + 0.16 * perlin3(self.p.seed ^ 5, q.x / 2.6, 0.0, q.z / 2.6)
            + 0.05 * perlin3(self.p.seed ^ 6, q.x / 0.7, 0.0, q.z / 0.7);
        let floor = floor + heap;
        d = smin(
            f64::from(d),
            f64::from((way - 1.1).max(q.y - floor - 2.5)),
            0.5,
        ) as f32;
        (
            smax(f64::from(d), f64::from(floor - q.y), 0.25) as f32,
            floor,
        )
    }

    /// How far in from the hillside's step's foot `q` is, how far in its wall
    /// stands there, and how far aside of the mouth that is, 1 at its end.
    fn step(&self, q: Vec3) -> [f32; 3] {
        let f = self.front;
        let (s, c) = (sin(f.heading), cos(f.heading));
        let v = q - f.foot;
        let u = (c * v.x - s * v.z) / f.half
            + 0.3 * perlin3(self.p.seed ^ 13, q.x / 6.0, 0.0, q.z / 6.0);
        [s * v.x + c * v.z, f.deep * (1.0 - u * u), u]
    }

    /// How far the bed at `q` stands out of the hillside about the mouth: the
    /// hard ones, a stretch here and there, less the farther from it, until all
    /// lie under the soil.
    fn crops(&self, q: Vec3) -> f32 {
        let f = self.front;
        let up = (q.y - f.foot.y) / f.deep;
        let [along, back, u] = self.step(q);
        // Over the wall they would hang out past its brow, a slot under each; to
        // its sides they run on out of it.
        let behind = along - back - 0.38 * (q.y - f.foot.y);
        let over = smoothstep(3.0, 6.0, behind).max(smoothstep(0.35, 0.7, u.abs()));
        let near = (1.0 - smoothstep(0.7, FAR_CROPS, u.abs()))
            * (1.0 - smoothstep(1.0, 2.1, up))
            * smoothstep(-0.05, 0.1, up)
            * over;
        if near <= 0.0 || along < -2.0 {
            return 0.0;
        }
        let here = perlin3(self.p.seed ^ 15, q.x / 5.5, q.y / 2.2, q.z / 5.5)
            + 0.4 * perlin3(self.p.seed ^ 16, q.x / 1.6, q.y, q.z / 1.6);
        let bare = smoothstep(0.0, 0.3, here + 1.1 * near - 0.55);
        // What would hardly show lies under the soil.
        let out = 2.4 * self.p.relief * bare * near.sqrt() * (self.beds(q) + 0.1).max(0.0);
        1.25 * (out - 0.2).max(0.0)
    }

    /// How high the ground before the mouth lies at `q`: earth lies up against
    /// the wall's foot, and outwards it rises until it meets the hill's.
    fn apron(&self, q: Vec3) -> f32 {
        let [along, back, _] = self.step(q);
        self.front.foot.y
            + 0.05
            + 0.4 * (-along).max(0.0)
            + 0.5 * smoothstep(-2.5, 0.0, along - back)
            + 0.12 * perlin3(self.p.seed ^ 14, q.x / 2.2, 0.0, q.z / 2.2)
    }

    /// The air before the hillside's step, below 0, where the hill is `ground` high.
    fn open(&self, q: Vec3, ground: f32) -> f32 {
        let f = self.front;
        let v = q - f.foot;
        let [along, back, u] = self.step(q);
        let n = |m: f32, s: u32| perlin3(self.p.seed ^ s, q.x / m, q.y / m, q.z / m);
        // The wall leans back as the slope over it does, and its beds stand out
        // of it as ledges, more the higher it is.
        let high = smoothstep(0.0, 2.5, ground - f.foot.y - 0.3);
        // Soft ones draw back into it, but not up by its brow: cut in there they
        // would open the slope over it in slots.
        let deep = smoothstep(0.0, 3.0, ground - q.y);
        let rough = 1.1 * n(4.5, 11) + 0.35 * n(1.4, 12) + 2.6 * self.p.relief * self.beds(q);
        let rough = rough * (0.5 + 0.5 * deep) - 0.6 * (1.0 - deep);
        // Over the mouth itself nothing hangs out past the brow; to its sides the
        // wall keeps its ledges all the way up.
        let aside = smoothstep(0.3, 0.9, u.abs());
        let rough = rough.min(0.28 * (ground - q.y) - 0.45 + 3.0 * aside);
        let wall = along - back - 0.38 * v.y - high * rough;
        // Away from the wall the terrain is the ground there: clear of it.
        let clear = 0.8 * smoothstep(BY_WALL + 1.6, BY_WALL + 2.6, back - along);
        wall.max(self.apron(q) + clear - q.y)
    }

    /// The air of the shafts, below 0.
    fn shaft(&self, q: Vec3) -> f32 {
        let n = |m: f32, s: u32| perlin3(self.p.seed ^ s, q.x / m, q.y / m, q.z / m);
        let mut d = f32::MAX;
        for s in &self.shafts {
            let side = Vec2::new(q.x - s.at.x, q.z - s.at.z).length();
            // A funnel at the top and a bell where it breaks through the roof.
            let t = ((q.y - s.at.y) / (s.top - s.at.y)).clamp(0.0, 1.0);
            let r = s.radius * (1.0 + 0.7 * pow(1.0 - t, 4.0) + 0.6 * pow(t, 8.0));
            d = d.min((side - r).max(s.at.y - q.y));
        }
        if d < 2.5 {
            d += 0.7 * n(3.2, 21) + 0.25 * n(1.1, 22) - 0.8 * self.p.relief * self.beds(q);
        }
        d
    }
}

/// The first and last place of the ground.
fn corners(lattice: &Lattice, heights: &Field<f32>) -> [Vec2; 2] {
    let region = heights.region;
    [[0, 0], [region.columns() - 1, region.rows() - 1]]
        .map(|[c, r]| lattice.position(region.index(c, r)))
        .map(|q| Vec2::new(q[0] as f32, q[1] as f32))
}

/// Where the cave's mouth is and the way in from there. Of places by the foot of
/// a slope it takes the one with the most level ground before it and the
/// hill over its rooms high enough to hold them and no higher than a shaft
/// reaches through.
fn site(lattice: &Lattice, heights: &Field<f32>, p: &Plan) -> Result<(Vec2, f32), String> {
    let on = crate::ground::Ground::new(lattice, heights);
    let ground = |q: Vec2| on.clamped(f64::from(q.x), f64::from(q.y)).height;
    let uphill = |q: Vec2| {
        let e = 6.0;
        Vec2::new(
            ground(q + Vec2::X * e) - ground(q - Vec2::X * e),
            ground(q + Vec2::Y * e) - ground(q - Vec2::Y * e),
        ) / (2.0 * e)
    };
    let toward = |q: Vec2| {
        let up = uphill(q);
        og_core::math::atan2(up.x, up.y)
    };
    if let Some(at) = p.mouth {
        return Ok((at, p.heading.unwrap_or_else(|| toward(at))));
    }
    let [lo, hi] = corners(lattice, heights);
    // How far in its last room lies.
    let long = p.rooms as f32 * (14.0 + 0.7 * p.room);
    let tall = 1.7 * p.room;
    let stride = ((hi - lo).max_element() / 192.0).max(3.0);
    let across = ((hi - lo) / stride).floor();
    let mut best: Option<(f32, Vec2, f32)> = None;
    for j in 0..=across.y as usize {
        for i in 0..=across.x as usize {
            let q = lo + Vec2::new(i as f32, j as f32) * stride;
            let heading = p.heading.unwrap_or_else(|| toward(q));
            let way = Vec2::new(sin(heading), cos(heading));
            let end = q + way * (long + p.room);
            let before = q - way * 8.0;
            // Its rooms wind to either side.
            let side = way.perp() * 0.5 * long;
            if [end, before, end + side, end - side]
                .iter()
                .any(|v| v.cmplt(lo).any() || v.cmpgt(hi).any())
            {
                continue;
            }
            let y = ground(q);
            let level = (y - ground(before)).abs() / 8.0;
            let rises = ground(q + way * 12.0) - y;
            if level > 0.3 || rises < 1.25 * p.height + 1.8 {
                continue;
            }
            // Metres too little or too much rock over the way in.
            let off: f32 = (1..=8)
                .map(|k| {
                    let far = long * k as f32 / 8.0;
                    let over = ground(q + way * far) - (y - p.fall * far) - tall;
                    let least = if k < 3 { 0.0 } else { 3.0 };
                    2.0 * (least - over).max(0.0) + 0.5 * (over - 0.8 * MOST_OVER).max(0.0)
                })
                .sum();
            let score = off + 20.0 * level + 0.02 * q.distance(0.5 * (lo + hi));
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, q, heading));
            }
        }
    }
    best.map(|(_, q, heading)| (q, heading)).ok_or_else(|| {
        format!(
            "caves: no slope here rises {:.1} m within 12 m of level ground with {:.0} m of hill behind it; give the terrain a steeper hill, or the cave fewer `rooms` or a lower `height`",
            1.25 * p.height + 1.8,
            long
        )
    })
}

/// How far from the wall the ground before a mouth is its mesh's and not the
/// terrain's (m), whose samples are too far apart for the wall's foot.
const BY_WALL: f32 = 1.5;

/// How far aside of a mouth the hill's beds still show, in halves of its step.
const FAR_CROPS: f32 = 2.3;

/// The least rock between a room and the open hillside (m).
const ROOF: f32 = 4.5;

/// The most rock a roof falls in through (m): from farther down a shaft shows
/// too little of the sky to see by.
const MOST_OVER: f32 = 26.0;

pub fn cave(lattice: &Lattice, heights: &Field<f32>, p: Plan) -> Result<Cave, String> {
    let ground = |q: Vec2| {
        crate::ground::Ground::new(lattice, heights)
            .clamped(f64::from(q.x), f64::from(q.y))
            .height
    };
    let way = |a: f32| Vec2::new(sin(a), cos(a));
    let (mouth, heading) = site(lattice, heights, &p)?;
    let mut s = Shape {
        p,
        hill: crate::ground::Ground::new(lattice, heights),
        runs: vec![],
        rooms: vec![],
        front: Front::default(),
        shafts: vec![],
    };
    let lay = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
    // The hill is cut back to where its rock stands high enough over the way in.
    let y0 = ground(mouth);
    let deep = (4..=32)
        .map(|k| 0.5 * k as f32)
        .find(|&a| ground(mouth + way(heading) * a) > y0 + 1.25 * p.height + 1.8)
        .ok_or("the hill behind a cave's mouth stays too low for one: move it to the foot of a steeper slope, or turn its heading into the hill")?;
    s.front = Front {
        foot: lay(mouth, y0),
        deep,
        half: (1.35 * p.width).max(1.1 * deep),
        heading,
    };
    let mut spots = vec![Spot {
        kind: Kind::Entrance,
        at: lay(mouth, y0),
        yaw: heading,
    }];
    let mut from = lay(mouth + way(heading) * (deep + 1.5), y0 + 0.05);
    // From under the wall, so that it cuts no trench through the ground before it.
    s.runs.push(Run {
        a: lay(mouth + way(heading) * (deep - 2.0), y0 + 0.05),
        b: from,
        half: [0.62 * p.width, 0.55 * p.width],
        high: [1.15 * p.height, p.height],
    });
    let (first, mut heading) = (heading, heading);
    let corner = corners(lattice, heights);
    let mut wide = [0.6 * p.width, p.height];
    let mut k = 0u64;
    for n in 0..p.rooms {
        k += 100;
        let grow = [0.75, 1.0, 1.45, 0.9, 1.2][n as usize % 5] * (0.9 + 0.2 * s.unit(k));
        let size = Vec3::new(
            p.room * grow * 1.2,
            p.room * grow * 0.85,
            p.room * grow * 0.85,
        );
        // Two bends on the way.
        for bend in 0..2u64 {
            // It winds, and of the ways it could turn keeps to where the hill
            // over it is thin enough for a roof to have fallen in.
            let turn = (s.unit(k + 1 + bend) - 0.5) * 1.1;
            let over = |h: f32| {
                let at = Vec2::new(from.x, from.z) + way(h) * 11.0;
                let room = Vec2::new(from.x, from.z) + way(h) * (22.0 + 2.0 * p.room);
                let off = (corner[0] - room)
                    .max(room - corner[1])
                    .max_element()
                    .max(0.0);
                (ground(at) - from.y - 14.0).abs() + 10.0 * off
            };
            heading = (-3..=3)
                .map(|n| first + (heading + turn + 0.4 * n as f32 - first).clamp(-1.35, 1.35))
                .min_by(|&a, &b| {
                    let far = |h: f32| over(h) + 3.0 * (h - heading - turn).abs();
                    far(a).total_cmp(&far(b))
                })
                .unwrap_or(heading);
            let long =
                5.0 + 4.0 * s.unit(k + 5 + bend) + if bend == 1 { 0.7 * size.z } else { 0.0 };
            let flat = Vec2::new(from.x, from.z) + way(heading) * long;
            let to = lay(flat, from.y - p.fall * long);
            let next = [
                0.5 * p.width * (0.65 + 0.6 * s.unit(k + 9 + bend)),
                p.height * (0.7 + 0.4 * s.unit(k + 12 + bend)),
            ];
            s.runs.push(Run {
                a: from,
                b: to,
                half: [wide[0], next[0]],
                high: [wide[1], next[1]],
            });
            (from, wide) = (to, next);
        }
        s.rooms.push(Room {
            at: from,
            size,
            turn: s.unit(k + 20) * 3.0,
        });
        // The roof fell in beside the way, where that is not too far up.
        let aside =
            way(heading + if s.unit(k + 21) < 0.5 { 1.57 } else { -1.57 }) * (0.42 * size.z);
        let at = Vec2::new(from.x, from.z) + aside;
        let (low, top) = (from.y + 0.6 * size.y, ground(at));
        if p.shafts && (2.0..MOST_OVER).contains(&(top - low)) {
            let low = low.min(top - ROOF - 1.0);
            let radius = (0.1 * (top - from.y)).clamp(1.3, 2.8);
            s.shafts.push(Shaft {
                at: lay(at, low),
                top,
                radius,
            });
        }
        spots.push(Spot {
            kind: if n + 1 == p.rooms {
                Kind::Treasure
            } else {
                Kind::Spawn
            },
            at: from,
            yaw: heading + std::f32::consts::PI,
        });
    }
    // Its box.
    let reach = FAR_CROPS * s.front.half + 1.0;
    let (mut lo, mut hi) = (
        s.front.foot - Vec3::new(reach, 3.0, reach),
        s.front.foot + reach.max(s.front.deep + 4.0),
    );
    for t in &s.shafts {
        hi = hi.max(Vec3::new(t.at.x, t.top, t.at.z) + 6.0);
        lo = lo.min(t.at - 6.0);
    }
    for r in &s.runs {
        lo = lo.min(r.a.min(r.b) - 5.0);
        hi = hi.max(r.a.max(r.b) + 7.0);
    }
    for r in &s.rooms {
        lo = lo.min(r.at - r.size.max_element() - 2.0);
        hi = hi.max(r.at + r.size.max_element() + 2.0);
    }
    let cell =
        |axis: usize, m: f32, up: i64| (f64::from(m) / lattice.spacing[axis]).floor() as i64 + up;
    let last = |a: usize| heights.region.start[a] + i64::from(heights.region.size[a]) - 1;
    let start = [cell(0, lo.x, -1).max(0), cell(1, lo.z, -1).max(0)];
    let end = [cell(0, hi.x, 2).min(last(0)), cell(1, hi.z, 2).min(last(1))];
    let region = Region {
        start,
        size: [0, 1].map(|a| (end[a] - start[a] + 1) as u32),
        halo: 0,
    };
    // The ground before the mouth is the terrain's own: what grows on it and what
    // it is painted with go up to the wall.
    let mut cut = heights.clone();
    for (k, y) in cut.data.iter_mut().enumerate() {
        let columns = heights.region.columns();
        let at = lattice.position(heights.region.index(k % columns, k / columns));
        let q = Vec3::new(at[0] as f32, s.front.foot.y, at[1] as f32);
        if (q - s.front.foot).length_squared() > reach * reach {
            continue;
        }
        let low = s.apron(q);
        let [along, back, _] = s.step(q);
        if *y > low && back - along > BY_WALL + 0.2 && s.open(q.with_y(low + 1.2), *y) < -0.2 {
            *y = low;
        }
    }
    let laid = |q: Vec2| {
        crate::ground::Ground::new(lattice, &cut)
            .clamped(f64::from(q.x), f64::from(q.y))
            .height
    };
    let mut d = Density::new(
        *lattice,
        &cut,
        region,
        3,
        0.25,
        [f64::from(lo.y), f64::from(hi.y)],
    )?;
    let f = |q: [f64; 3]| Vec3::new(q[0] as f32, q[1] as f32, q[2] as f32);
    let box3 = |v: Vec3| [f64::from(v.x), f64::from(v.y), f64::from(v.z)];
    let high = Vec3::new(0.0, 1e3, 0.0);
    let about = [
        box3(s.front.foot - Vec3::new(reach, 3.0, reach)),
        box3(s.front.foot + reach + high),
    ];
    let into = way(first);
    d.combine(about[0], about[1], Op::Add, 0.05, |q| {
        let q = f(q);
        let out = s.crops(q);
        if out <= 0.0 {
            return 1.0;
        }
        f64::from(0.7 * (s.tread(q) - ground(Vec2::new(q.x, q.z) + into * out)))
    });
    d.combine(about[0], about[1], Op::Carve, 0.45, |q| {
        let q = f(q);
        f64::from(s.open(q, ground(Vec2::new(q.x, q.z))))
    });
    for t in &s.shafts {
        let r = 3.0 * t.radius + 1.0;
        d.combine(box3(t.at - r), box3(t.at + r + high), Op::Carve, 0.3, |q| {
            f64::from(s.shaft(f(q)))
        });
    }
    d.combine(box3(lo), box3(hi), Op::Carve, 0.12, |q| {
        f64::from(s.air(f(q)).0)
    });
    let surface = extract(&d, region);
    let (columns, rows) = (
        heights.region.size[0] as usize - 1,
        heights.region.size[1] as usize - 1,
    );
    let mut holes = vec![0u8; columns * rows];
    let h = surface.holes.region;
    for y in 0..h.rows() {
        for x in 0..h.columns() {
            if surface.holes.at(x, y) != 0 {
                let [c, r] = h.index(x, y);
                holes[r as usize * columns + c as usize] = 1;
            }
        }
    }
    let at: Vec<Vec3> = surface.positions.iter().map(|&q| f(q)).collect();
    let mut rock = CliffMesh {
        layer: p.rock,
        bed: 0.0,
        ..Default::default()
    };
    let mut earth = CliffMesh {
        layer: p.floor,
        ..Default::default()
    };
    let mut turf = CliffMesh {
        ground: true,
        ..Default::default()
    };
    let mut put = [
        vec![u32::MAX; at.len()],
        vec![u32::MAX; at.len()],
        vec![u32::MAX; at.len()],
    ];
    let uv = |q: Vec3| [std::f32::consts::FRAC_1_SQRT_2 * (q.x + q.z), q.y];
    let triangles = surface.indices.as_chunks::<3>().0;
    let kinds = og_lanes::map(og_lanes::Site::Worldgen, triangles, 2048, |t| {
        let q = t.map(|v| at[v as usize]);
        let mid = (q[0] + q[1] + q[2]) / 3.0;
        let up = t
            .iter()
            .map(|&v| surface.normals[v as usize][1])
            .sum::<f32>()
            / 3.0;
        let low = up > 0.72 && {
            let (air, floor) = s.air(mid);
            let before = s.open(mid, ground(Vec2::new(mid.x, mid.z))).abs() < 0.3
                && mid.y < s.front.foot.y + 0.9;
            before || mid.y < floor + 0.25 && air.abs() < 1.0
        };
        // The field's own steep way up to the hill beside the wall is rock.
        let hill = q.iter().all(|q| {
            let at = Vec2::new(q.x, q.z);
            let y = laid(at);
            (q.y - y).abs() < 0.08 && (up > 0.72 || (y - ground(at)).abs() < 0.03)
        });
        // What earth lies open to the sky before the wall is ground as well.
        let [along, back, _] = s.step(mid);
        let open = up > 0.72 && along < back - 0.35 && (mid.y - s.apron(mid)).abs() < 0.12;
        (low, hill || open)
    });
    // How much of each cell shows rock, not ground. A sample amid more of it is
    // rock: nothing grows there.
    let mut bare = vec![[0.0f32; 2]; holes.len()];
    for (t, &(_, hill)) in triangles.iter().zip(&kinds) {
        let q = t.map(|v| at[v as usize]);
        let mid = (q[0] + q[1] + q[2]) / 3.0;
        let c = (f64::from(mid.x) / lattice.spacing[0]) as usize - heights.region.start[0] as usize;
        let r = (f64::from(mid.z) / lattice.spacing[1]) as usize - heights.region.start[1] as usize;
        if c < columns && r < rows {
            let over = (q[1] - q[0]).cross(q[2] - q[0]).y.max(0.0);
            bare[r * columns + c][usize::from(hill)] += over;
        }
    }
    let mut walls = vec![-1.0f32; heights.data.len()];
    for (k, wall) in walls.iter_mut().enumerate() {
        let (c, r) = (k % (columns + 1), k / (columns + 1));
        let [mut rock, mut all] = [0.0f32; 2];
        for (c, r) in [(c, r), (c + 1, r), (c, r + 1), (c + 1, r + 1)] {
            if c == 0 || r == 0 || c > columns || r > rows {
                continue;
            }
            let i = (r - 1) * columns + c - 1;
            if holes[i] == 0 {
                all += 1.0;
                continue;
            }
            let [stone, soil] = bare[i];
            rock += stone / (stone + soil).max(1e-6);
            all += 1.0;
        }
        if rock > 0.6 * all {
            *wall = 80.0;
        }
    }
    for (t, &(low, hill)) in triangles.iter().zip(&kinds) {
        let (m, put) = if hill {
            (&mut turf, &mut put[2])
        } else if low {
            (&mut earth, &mut put[1])
        } else {
            (&mut rock, &mut put[0])
        };
        for &v in t {
            let new = &mut put[v as usize];
            if *new == u32::MAX {
                *new = m.positions.len() as u32;
                m.positions.push(at[v as usize].to_array());
                m.normals.push(surface.normals[v as usize]);
                m.uvs.push(uv(at[v as usize]));
            }
            m.indices.push(*new);
        }
    }
    rock.tint = vec![[128; 3]; rock.positions.len()];
    // Dripstone hangs in clusters along the roof's joints.
    let mut drip = CliffMesh {
        layer: p.rock,
        ..Default::default()
    };
    let cone = |m: &mut CliffMesh, tip: Vec3, root: Vec3, r: f32, blunt: f32, id: u64| {
        const SIDES: u32 = 16;
        let base = m.positions.len() as u32;
        let axis = tip - root;
        // The larger show more of their shape.
        let rows = (10.0 + 14.0 * axis.length()).min(40.0) as u32;
        for j in 0..=rows {
            let t = 1.0 - pow(1.0 - j as f32 / rows as f32, 1.6);
            // Its waist swells where it stood long.
            let ring = 1.0
                + 0.1 * sin(21.0 * t + 6.0 * unit24_of64(id))
                + 0.05 * sin(17.0 * axis.length() * t + 5.0 * unit24_of64(id ^ 1));
            let flare = 1.0 + 1.1 * exp(-9.0 * t);
            let w = r * flare * ring * pow(1.0 - t, blunt).max(0.02);
            for i in 0..=SIDES {
                let a = std::f32::consts::TAU * (i % SIDES) as f32 / SIDES as f32;
                let o = Vec3::new(cos(a), 0.0, sin(a));
                let q = root + axis * t;
                let bump = 1.0
                    + 0.3 * perlin3(id as u32, 1.1 * o.x, 1.1 * o.z, 2.5 * t)
                    + 0.1 * perlin3(id as u32 ^ 1, 2.4 * o.x, 2.4 * o.z, 9.0 * t);
                m.positions.push((q + o * w * bump).to_array());
                m.normals.push([0.0; 3]);
                m.uvs.push([a * r, q.y]);
                m.tint.push([150, 144, 132]);
            }
        }
        let whole = |v: u32| base + v / (SIDES + 1) * (SIDES + 1) + v % (SIDES + 1) % SIDES;
        for j in 0..rows {
            for i in 0..SIDES {
                let (a, b) = (base + j * (SIDES + 1) + i, base + j * (SIDES + 1) + i + 1);
                let (c, e) = (a + SIDES + 1, b + SIDES + 1);
                let two = if axis.y > 0.0 {
                    [[a, c, b], [b, c, e]]
                } else {
                    [[a, b, c], [b, e, c]]
                };
                for t in two {
                    let q = t.map(|v| Vec3::from(m.positions[v as usize]));
                    let n = (q[1] - q[0]).cross(q[2] - q[0]);
                    for v in t {
                        let held = &mut m.normals[whole(v - base) as usize];
                        *held = (Vec3::from(*held) + n).to_array();
                    }
                    m.indices.extend(t);
                }
            }
        }
        for v in 0..(rows + 1) * (SIDES + 1) {
            let n = Vec3::from(m.normals[whole(v) as usize]);
            // The first of a ring is made whole before its last reads it.
            m.normals[(base + v) as usize] = n.normalize_or(Vec3::Y * axis.y.signum()).to_array();
        }
    };
    let mut k = 0u64;
    for r in &s.rooms {
        let tries = (r.size.x * r.size.z * 9.0) as u64;
        for _ in 0..tries {
            k += 1;
            let u = |n: u64| s.unit(0xd1_0000_0000 ^ k << 4 ^ n);
            let q = r.at
                + Vec3::new(
                    (2.0 * u(0) - 1.0) * r.size.x,
                    0.0,
                    (2.0 * u(1) - 1.0) * r.size.x,
                );
            let wet = perlin3(p.seed ^ 77, q.x / 3.2, 0.0, q.z / 3.2)
                + 0.5 * perlin3(p.seed ^ 78, q.x / 1.1, 0.0, q.z / 1.1);
            if wet < 0.42 - 0.5 * p.drip {
                continue;
            }
            let (_, floor) = s.air(q);
            let mut y = floor + 1.0;
            if s.air(q.with_y(y)).0 > -0.2 {
                continue;
            }
            while s.air(q.with_y(y)).0 < 0.0 && y < floor + 20.0 {
                y += 0.1;
            }
            let gap = y - floor;
            if gap < 2.4 {
                continue;
            }
            let big = pow(u(2), 5.0);
            let long = (0.25 + 0.55 * big * gap).min(0.62 * gap);
            let r0 = 0.035 + 0.05 * long * (0.7 + 0.6 * u(3));
            cone(
                &mut drip,
                q.with_y(y - long),
                q.with_y(y + 0.35),
                r0,
                0.8,
                mix64(k),
            );
            if long > 0.7 && s.aside(q) > 1.5 && u(5) < 0.6 {
                let up = long * (0.25 + 0.4 * u(4));
                cone(
                    &mut drip,
                    q.with_y(floor + up),
                    q.with_y(floor - 0.3),
                    1.7 * r0,
                    0.33,
                    mix64(k ^ 99),
                );
            }
        }
    }
    // Blocks that fell from the roof, along the walls and at the mouth: a few
    // rocks, each laid many times its own way and size.
    let mut fallen = CliffMesh {
        layer: p.rock,
        ..Default::default()
    };
    let rocks: Vec<og_shape::generators::Mesh> = (0..16)
        .map(|n| {
            // The first eight are for those too small to show how they broke.
            let (k, large) = (n % 8, n >= 8);
            og_shape::generators::rock(&og_shape::generators::Rock {
                size: Vec3::new(
                    1.0,
                    0.5 + 0.35 * s.unit(0xb10c_0000 ^ k),
                    0.65 + 0.35 * s.unit(0xb10c_0100 ^ k),
                )
                .as_dvec3(),
                seed: p.seed ^ (k as u32) << 16,
                jointed: 0.6,
                ledges: (k % 3) as u32,
                relief: 0.05,
                detail: if large { 2 } else { 1 },
                ..Default::default()
            })
        })
        .collect::<Result<_, _>>()?;
    let mut block = |q: Vec3, size: f32, k: u64| {
        let u = |n: u64| s.unit(0xb10c_0000_0000 ^ k << 8 ^ n);
        let (turn, tip) = (0.5 * std::f32::consts::TAU * u(0), 0.35 * (u(1) - 0.5));
        let rot = og_core::glam::Quat::from_xyzw(0.0, sin(turn), 0.0, cos(turn))
            * og_core::glam::Quat::from_xyzw(sin(tip), 0.0, 0.0, cos(tip));
        let m = &rocks[(8.0 * u(2)) as usize % 8 + if size > 0.45 { 8 } else { 0 }];
        let first = fallen.positions.len() as u32;
        for (at, n) in m.positions.iter().zip(&m.normals) {
            let v = q + rot * (Vec3::from(*at) * size);
            fallen.positions.push(v.to_array());
            fallen.normals.push((rot * Vec3::from(*n)).to_array());
            fallen.uvs.push(uv(v));
            fallen.tint.push([124, 124, 124]);
        }
        fallen.indices.extend(m.indices.iter().map(|i| first + i));
    };
    let mut k = 0;
    let around: Vec<(Vec3, f32)> = s
        .rooms
        .iter()
        .map(|r| (r.at, 1.1 * r.size.x))
        .chain(s.runs.iter().skip(2).map(|r| (0.5 * (r.a + r.b), 3.5)))
        .collect();
    for (at, far) in around {
        for _ in 0..(far * far * 0.8) as u32 {
            k += 1;
            let u = |n: u64| s.unit(0xfa_0000_0000 ^ k << 4 ^ n);
            let q = at + Vec3::new(2.0 * u(0) - 1.0, 0.0, 2.0 * u(1) - 1.0) * far;
            let (_, floor) = s.air(q);
            let side = s.air(q.with_y(floor + 0.7)).0;
            // By the walls, so the middle stays a way through.
            if !(-0.7..0.1).contains(&side) || s.aside(q) < 1.3 {
                continue;
            }
            let size = 0.12 + 0.9 * pow(u(2), 4.0);
            block(q.with_y(floor - 0.15 * size), size, k);
        }
    }
    let f0 = s.front;
    for n in 0..(24.0 * f0.half) as u64 {
        let u = |k: u64| s.unit(0xfb_0000_0000 ^ n << 4 ^ k);
        // Most lies at the wall's foot; the larger, the farther some have rolled.
        let size = 0.1 + 1.3 * pow(u(2), 5.0);
        let side = (2.0 * u(0) - 1.0) * 1.05;
        let out = -(0.2 + (1.5 + 4.0 * size) * u(1) * u(3));
        let (sin_h, cos_h) = (sin(f0.heading), cos(f0.heading));
        let place = |along: f32| {
            f0.foot
                + Vec3::new(
                    cos_h * side * f0.half + sin_h * along,
                    0.0,
                    cos_h * along - sin_h * side * f0.half,
                )
        };
        let q = place(s.step(place(0.0))[1].max(0.0) + out);
        if s.aside(q) < 1.6 + 0.5 * size {
            continue;
        }
        let y = s.apron(q).min(ground(Vec2::new(q.x, q.z)));
        block(q.with_y(y - 0.15 * size), size, 0x1000 + n);
    }
    for m in [&mut drip, &mut fallen] {
        for t in m.indices.as_chunks_mut::<3>().0 {
            let q = t.map(|v| Vec3::from(m.positions[v as usize]));
            let n: Vec3 = t.iter().map(|&v| Vec3::from(m.normals[v as usize])).sum();
            if (q[1] - q[0]).cross(q[2] - q[0]).dot(n) < 0.0 {
                t.swap(1, 2);
            }
        }
    }
    for s0 in &mut spots {
        if s0.kind != Kind::Entrance {
            s0.at.y = s.air(s0.at).1;
        }
    }
    // Lamps hang on either wall of each room and on one of each passage.
    let rooms = s.rooms.iter().map(|r| (r.at, true));
    let passages = s.runs[1..].iter().map(|r| (0.5 * (r.a + r.b), false));
    for (k, (at, both)) in rooms.chain(passages).enumerate() {
        let turn = std::f32::consts::TAU * s.unit(0x1a_0000 + k as u64);
        for side in 0..=u32::from(both) {
            let out = way(turn + side as f32 * std::f32::consts::PI);
            let up = s.air(at).1 + 2.1;
            let on = |d: f32| Vec3::new(at.x + d * out.x, up, at.z + d * out.y);
            let wall = (1..160)
                .map(|k| 0.1 * k as f32)
                .find(|&d| s.air(on(d)).0 > -0.12);
            spots.extend(wall.filter(|&d| d > 0.8).map(|d| Spot {
                kind: Kind::Light,
                at: on(d),
                yaw: og_core::math::atan2(-out.x, -out.y),
            }));
        }
    }
    // In chunks: the traced light keeps 8192 triangles of a mesh, and a whole
    // cave's would leave its walls open.
    let meshes: Vec<CliffMesh> = [rock, earth, turf, drip, fallen]
        .iter()
        .flat_map(chunks)
        .collect();
    Ok(Cave {
        meshes,
        heights: cut.data,
        walls,
        holes,
        spots,
    })
}

/// `m` by the 8 m cube its triangles lie in.
fn chunks(m: &CliffMesh) -> Vec<CliffMesh> {
    let mut out: std::collections::BTreeMap<
        [i32; 3],
        (CliffMesh, std::collections::BTreeMap<u32, u32>),
    > = Default::default();
    for t in m.indices.as_chunks::<3>().0 {
        let mid = t
            .iter()
            .map(|&v| Vec3::from(m.positions[v as usize]))
            .sum::<Vec3>()
            / 3.0;
        let key = (mid / 8.0).floor().to_array().map(|v| v as i32);
        let (c, held) = out.entry(key).or_insert_with(|| {
            (
                CliffMesh {
                    layer: m.layer,
                    bed: m.bed,
                    stage: m.stage,
                    ground: m.ground,
                    ..Default::default()
                },
                Default::default(),
            )
        });
        for &v in t {
            let new = *held.entry(v).or_insert_with(|| {
                let v = v as usize;
                c.positions.push(m.positions[v]);
                c.normals.push(m.normals[v]);
                c.uvs.push(m.uvs[v]);
                c.tint.extend(m.tint.get(v));
                c.positions.len() as u32 - 1
            });
            c.indices.push(new);
        }
    }
    out.into_values().map(|c| c.0).collect()
}

const VERTEX_COLUMNS: [&str; 10] = ["mesh", "x", "y", "z", "nx", "ny", "nz", "u", "v", "tint"];
const TRIANGLE_COLUMNS: [&str; 4] = ["mesh", "a", "b", "c"];
const MESH_COLUMNS: [&str; 2] = ["layer", "ground"];
const SPOT_COLUMNS: [&str; 5] = ["kind", "x", "y", "z", "yaw"];

/// A cave as a stage: the cells its rock replaces, its meshes and its spots, in
/// the lattice's frame, and the ground with the place before its mouth.
pub(crate) struct CaveStage(pub Plan);

impl Stage for CaveStage {
    fn kind(&self) -> &'static str {
        "cave"
    }
    fn reads(&self) -> &'static [&'static str] {
        &["heights"]
    }
    fn writes(&self) -> &'static [&'static str] {
        &[
            "heights",
            "wall",
            "holes",
            "vertices",
            "triangles",
            "meshes",
            "spots",
        ]
    }
    fn reach(&self) -> Reach {
        Reach::Global
    }
    fn params(&self, h: &mut StableHasher) {
        let p = &self.0;
        h.write_u32(p.seed);
        for v in [p.mouth.map(|m| m.x), p.mouth.map(|m| m.y), p.heading] {
            h.write_u32(u32::from(v.is_some()));
            h.write_u32(v.unwrap_or(0.0).to_bits());
        }
        h.write_u32(u32::from(p.shafts));
        for v in [p.width, p.height, p.room, p.fall, p.bed, p.relief, p.drip] {
            h.write_u32(v.to_bits());
        }
        h.write_u32(p.rooms);
        h.write_u32(p.rock.unwrap_or(u32::MAX));
        h.write_u32(p.floor.unwrap_or(u32::MAX));
    }
    fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
        let made = cave(cx.lattice, i[0].f32()?, self.0)?;
        let table = |columns: &[&str], data: Vec<u32>| {
            Layer::Table(graph::Table {
                columns: columns.iter().map(|&c| c.into()).collect(),
                data,
            })
        };
        let (mut vertices, mut triangles, mut meshes) = (Vec::new(), Vec::new(), Vec::new());
        for (k, m) in made.meshes.iter().enumerate() {
            let k = k as u32;
            meshes.extend([m.layer.unwrap_or(u32::MAX), u32::from(m.ground)]);
            for v in 0..m.positions.len() {
                let ([x, y, z], [a, b, c], [s, t]) = (m.positions[v], m.normals[v], m.uvs[v]);
                vertices.push(k);
                vertices.extend([x, y, z, a, b, c, s, t].map(f32::to_bits));
                let [r, g, b] = m.tint.get(v).copied().unwrap_or([128; 3]);
                vertices.push(u32::from_le_bytes([r, g, b, 0]));
            }
            for t in m.indices.as_chunks::<3>().0 {
                triangles.extend([k, t[0], t[1], t[2]]);
            }
        }
        let spots = (made.spots.iter())
            .flat_map(|s| {
                let [x, y, z] = s.at.to_array().map(f32::to_bits);
                [s.kind as u32, x, y, z, s.yaw.to_bits()]
            })
            .collect();
        let cells = Region {
            size: cx.region.size.map(|n| n - 1),
            ..cx.region
        };
        Ok(vec![
            Layer::F32(Field {
                region: cx.region,
                data: made.heights,
            }),
            Layer::F32(Field {
                region: cx.region,
                data: made.walls,
            }),
            Layer::U8(Field {
                region: cells,
                data: made.holes,
            }),
            table(&VERTEX_COLUMNS, vertices),
            table(&TRIANGLE_COLUMNS, triangles),
            table(&MESH_COLUMNS, meshes),
            table(&SPOT_COLUMNS, spots),
        ])
    }
}

/// A cave stage's tables back as its meshes and spots.
pub(crate) fn decode(
    [vertices, triangles, meshes, spots]: [graph::Table; 4],
) -> (Vec<CliffMesh>, Vec<Spot>) {
    let f = f32::from_bits;
    let mut out: Vec<CliffMesh> = (meshes.data.as_chunks::<{ MESH_COLUMNS.len() }>().0.iter())
        .map(|&[layer, ground]| CliffMesh {
            layer: (layer != u32::MAX).then_some(layer),
            ground: ground != 0,
            ..CliffMesh::default()
        })
        .collect();
    for r in vertices.data.as_chunks::<{ VERTEX_COLUMNS.len() }>().0 {
        let m = &mut out[r[0] as usize];
        m.positions.push([f(r[1]), f(r[2]), f(r[3])]);
        m.normals.push([f(r[4]), f(r[5]), f(r[6])]);
        m.uvs.push([f(r[7]), f(r[8])]);
        if !m.ground {
            let [r, g, b, _] = r[9].to_le_bytes();
            m.tint.push([r, g, b]);
        }
    }
    for t in triangles.data.as_chunks::<{ TRIANGLE_COLUMNS.len() }>().0 {
        out[t[0] as usize].indices.extend(&t[1..]);
    }
    let kinds = [Kind::Entrance, Kind::Spawn, Kind::Treasure, Kind::Light];
    let spots = (spots.data.as_chunks::<{ SPOT_COLUMNS.len() }>().0.iter())
        .map(|&[kind, x, y, z, yaw]| Spot {
            kind: kinds[kind as usize],
            at: Vec3::new(f(x), f(y), f(z)),
            yaw: f(yaw),
        })
        .collect();
    (out, spots)
}
