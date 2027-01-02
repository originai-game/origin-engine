//! What a castle's plan ([`castle::plan`]) is built of: each curtain wall
//! with its walk and parapet, each tower, the gatehouse and each flight of
//! steps a mass of its own, laid in courses; the [`keep`]; and the others in
//! the ward, buildings as a street's are ([`Settlement`]). The ward lies at
//! 0. The walk leads through every tower and over the gate, by doorways at
//! its own height. On a terrain ([`levels`]) the ground about the ring is
//! levelled, and all of it then stands there.
use super::castle::{self, Asked, Block, FLIGHT, GATE, Plan, STEP, WALK, WALL, WAY};
use super::hewn::{FLAG, FLAGS, Mass, block, join};
use super::keep::FLOOR;
use super::settlement::{Settlement, Stands};
use super::vault::{self, Place};
use super::*;
use crate::cook::systems::district::parse::{OnTerrain, on_terrain};
use crate::cook::systems::district::terrain::Relief;
use og_core::math::double::{atan2, sin_cos};
use og_shape::generators::building::{Leaf, LeafMake};
use og_shape::generators::layout::{Layout, Lot};
use og_shape::generators::masonry::{self, Cut, Face, Masonry};
use std::f64::consts::{PI, TAU};

/// How far the walls are let into the ground.
const FOOT: f64 = 1.0;
/// The thickness of a tower's and the gatehouse's walls, and how far a
/// curtain wall is let into them.
const SHELL: f64 = 1.0;
const LET: f64 = 0.5;
/// The height of the rooms the walk leads through, and of the floors.
const ROOM: f64 = 3.3;
const DECK: f64 = 0.3;
/// A parapet: its thickness, the height of its crenels' sills and of its
/// merlons, and how wide a crenel is and how far apart two are.
pub(super) const PARAPET: f64 = 0.5;
const SILL: f64 = 1.0;
pub(super) const MERLON: f64 = 1.9;
const CRENEL: [f64; 2] = [0.7, 1.8];
/// How much longer a merlon is that turns a corner: two walls' stones bond
/// there.
pub(super) const CORNER: f64 = 0.5;
/// The flags of the walk, on the wall.
const PAVED: f64 = 0.12;
/// A doorway and an arrow slit: width and height.
const DOORWAY: [f64; 2] = [1.1, 2.15];
pub(super) const SLIT: [f64; 2] = [0.16, 1.2];
/// The gate's height, and that of the ceiling over the way through.
const ARCH: f64 = 4.0;
const OVER: f64 = 4.8;
/// Sides of a tower.
const SIDES: usize = 32;
/// Metres of land about the ring.
const ROUND: f64 = 18.0;
/// Metres before the gatehouse one starts.
const BEFORE: f64 = 8.0;
/// Metres from the walls' middles the ground of a terrain is levelled, and
/// over how many it then comes back to what it was.
const LEVEL: f64 = GATE[1] / 2.0 + BEFORE + 2.0;
const BANK: f32 = 12.0;
/// The ring's towers when nothing is said of their number.
const TOWERS: u32 = 6;

/// Weathered blocks a mason squared by eye.
const BLOCKS: Masonry = Masonry {
    course: 0.38,
    length: 0.72,
    vary: 0.7,
    bed: 0.25,
    joint: 0.014,
    recess: 0.02,
    ease: 0.02,
    rough: 0.018,
    relief: 0.0,
    chip: 0.16,
    chip_size: 0.05,
    snap: 0.0,
    bite: 0.0,
    tone: 0.4,
    hue: 0.16,
    turn: 6.0,
    form: Form::LIFE,
};

/// The plane x and z as masonry has it: x and -z.
pub(super) fn plain(p: DVec2) -> DVec2 {
    DVec2::new(p.x, -p.y)
}

pub(super) fn up(p: DVec2, y: f64) -> DVec3 {
    DVec3::new(p.x, y, p.y)
}

/// An opening whose middle is at `s`, over `y`.
pub(super) fn cut(s: f64, [wide, high]: [f64; 2], y: f64, rise: f64) -> Cut {
    Cut {
        s: [s - wide / 2.0, s + wide / 2.0],
        y: [y, y + high],
        rise,
        ring: 0.3,
    }
}

/// The crenels of a parapet `long` metres long whose walk is at `y`: a
/// merlon stands at both its ends, `end` metres longer than half of one.
pub(super) fn crenels(long: f64, y: f64, end: f64) -> Vec<Cut> {
    let run = long - 2.0 * end;
    let n = (run / CRENEL[1]).round().max(1.0);
    (0..n as usize)
        .map(|i| end + (i as f64 + 0.5) * run / n)
        .map(|s| cut(s, [CRENEL[0], MERLON - SILL], y + SILL, 0.0))
        .collect()
}

fn straight(from: DVec2, to: DVec2, cuts: Vec<Cut>) -> Face {
    Face {
        points: vec![plain(from), plain(to)],
        closed: false,
        corners: [None, None],
        cuts,
        broken: Vec::new(),
    }
}

/// Lays `faces`, which meet at their corners, from `y[0]` up to `y[1]`.
pub(super) fn lay(
    mass: &mut Mass,
    faces: &[Face],
    thick: f64,
    y: [f64; 2],
    seed: u64,
) -> Result<(), String> {
    let blocks = Masonry {
        form: mass.form,
        ..BLOCKS
    };
    let levels = masonry::courses(faces, y, &blocks, seed)?;
    for (n, f) in faces.iter().enumerate() {
        let own = seed ^ ((n as u64) << 40);
        mass.laid(&masonry::lay(f, thick, &levels, &blocks, own)?);
    }
    Ok(())
}

/// A box between two corners in the frame of `at`.
pub(super) fn boxed(at: &Place, [lo, hi]: [DVec3; 2]) -> Mesh {
    let mut m = block(lo, hi);
    for p in &mut m.positions {
        *p = at.point(Vec3::from(*p).as_dvec3()).as_vec3().to_array();
    }
    for n in &mut m.normals {
        *n = (at.turn * Vec3::from(*n).as_dvec3()).as_vec3().to_array();
    }
    m
}

/// A floor of flags over a rectangle in the frame of `at`, its top at 0 there,
/// `deep` metres thick.
pub(super) fn deck(mass: &mut Mass, at: &Place, [lo, hi]: [DVec2; 2], deep: f64, seed: u64) {
    let form = mass.form;
    let bed = vault::recess(form, 0.012);
    mass.add("mortar", &boxed(at, [up(lo, -deep), up(hi, -bed)]), false);
    join(&mut mass.solid, &boxed(at, [up(lo, -deep), up(hi, 0.0)]));
    for (n, q) in vault::slabs(lo, hi, FLAG, seed).into_iter().enumerate() {
        let q = q.map(|p| at.point(up(p, 0.0)));
        let part = mass.parts.entry("flags").or_default();
        vault::set(part, q, DVec3::Y, FLAGS, form, seed ^ n as u64);
    }
}

/// A round floor about `at`, its top there and `deep` metres thick.
fn disc(mass: &mut Mass, at: DVec3, radius: f64, deep: f64) {
    let mut m = Mesh::default();
    let rim = |k: usize| {
        let (sin, cos) = sin_cos(TAU * k as f64 / SIDES as f64);
        DVec3::new(sin, 0.0, cos) * radius
    };
    for (top, y) in [(true, 0.0), (false, -deep)] {
        let first = m.positions.len() as u32;
        let middle = first + SIDES as u32;
        for k in 0..=SIDES {
            let p = at + DVec3::Y * y + if k == SIDES { DVec3::ZERO } else { rim(k) };
            m.positions.push(p.as_vec3().to_array());
            m.normals.push([0.0, if top { 1.0 } else { -1.0 }, 0.0]);
            m.uvs.push([p.x as f32, p.z as f32]);
            m.colors.push([1.0; 4]);
        }
        for k in 0..SIDES as u32 {
            let (a, b) = (first + k, first + (k + 1) % SIDES as u32);
            let (a, b) = if top { (a, b) } else { (b, a) };
            m.indices.extend([middle, a, b]);
        }
    }
    mass.add("flags", &m, true);
}

/// A curtain wall from one end to the other, counter-clockwise round the
/// ring, and its walk.
fn curtain([a, b]: [DVec2; 2], form: Form, seed: u64) -> Result<Mass, String> {
    let mut mass = Mass::new(form);
    let (e, long) = ((b - a).normalize(), a.distance(b));
    let out = castle::outwards(e) * (WALL / 2.0);
    let under = WALK - PAVED;
    let wall = straight(a + out, b + out, Vec::new());
    lay(&mut mass, &[wall], WALL, [-FOOT, under], seed)?;
    let parapet = straight(a + out, b + out, crenels(long, WALK, 0.0));
    let y = [under, WALK + MERLON];
    lay(&mut mass, &[parapet], PARAPET, y, seed ^ 1)?;
    // In a frame with the wall along z: from its inner side to the parapet.
    let at = Place::new(up((a + b) / 2.0, WALK), atan2(e.x, e.y));
    let inner = (at.turn.inverse() * up(-out, 0.0)).x;
    let outer = -inner + inner.signum() * PARAPET;
    let area = [
        DVec2::new(inner.min(outer), -long / 2.0),
        DVec2::new(inner.max(outer), long / 2.0),
    ];
    deck(&mut mass, &at, area, PAVED, seed ^ 2);
    Ok(mass)
}

/// Tower `i`: a room on the ground with its door to the ward, one the walk
/// leads through, and a platform.
fn tower(p: &Plan, i: usize, form: Form, seed: u64) -> Result<Mass, String> {
    let n = p.towers.len();
    let t = p.towers[i];
    let to = |k: usize| (p.towers[k % n].at - t.at).normalize();
    let (before, after) = (to(i + n - 1), to(i + 1));
    let inwards = (before + after).normalize();
    // Angles as masonry goes round: counter-clockwise from above.
    let angle = |d: DVec2| atan2(-d.y, d.x);
    let out = angle(-inwards);
    let doors = [angle(before), angle(after)];
    let slits = [out, out - 0.75, out + 0.75];
    let apart = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(TAU);
        d.min(TAU - d)
    };
    // Its seam where the openings leave most wall.
    let least = |a: f64| {
        (doors.iter().chain(&slits).chain(&[angle(inwards)]))
            .map(|o| apart(a, *o))
            .fold(PI, f64::min)
    };
    let seam = (0..64)
        .map(|k| TAU * f64::from(k) / 64.0)
        .max_by(|a, b| least(*a).total_cmp(&least(*b)))
        .expect("an angle");
    let points: Vec<DVec2> = (0..SIDES)
        .map(|k| {
            let (sin, cos) = sin_cos(seam + TAU * k as f64 / SIDES as f64);
            plain(t.at) + DVec2::new(cos, sin) * t.radius
        })
        .collect();
    let round = points[0].distance(points[1]) * SIDES as f64;
    let s = |a: f64| (a - seam).rem_euclid(TAU) / TAU * round;
    let top = WALK + ROOM + DECK;
    let slits = |y: f64| slits.map(|a| cut(s(a), SLIT, y, 0.0));
    let mut below = vec![cut(s(angle(inwards)), DOORWAY, 0.0, DOORWAY[0] / 2.0)];
    below.extend(slits(1.3));
    let mut above = doors
        .map(|a| cut(s(a), DOORWAY, WALK, DOORWAY[0] / 2.0))
        .to_vec();
    above.extend(slits(WALK + 0.9));
    // A ring to each storey: an opening goes straight through a round wall,
    // and takes room from all that stand beside it at any height.
    let mut mass = Mass::new(form);
    for (k, (cuts, thick, y)) in [
        (below, SHELL, [-FOOT, WALK]),
        (above, SHELL, [WALK, top]),
        (crenels(round, top, 0.0), PARAPET, [top, top + MERLON]),
    ]
    .into_iter()
    .enumerate()
    {
        let face = Face {
            points: points.clone(),
            closed: true,
            corners: [None, None],
            cuts,
            broken: Vec::new(),
        };
        lay(&mut mass, &[face], thick, y, seed ^ k as u64)?;
    }
    for y in [FLOOR, WALK, top] {
        disc(&mut mass, up(t.at, y), t.radius - SHELL + 0.1, DECK);
    }
    Ok(mass)
}

/// The gatehouse: the way through it between two walls, a room over that on
/// the walk, and a platform.
fn gatehouse(g: &Block, form: Form, seed: u64) -> Result<Mass, String> {
    let mut mass = Mass::new(form);
    let half = g.size / 2.0;
    let corners = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]]
        .map(|c| plain(g.at + half * DVec2::from(c)));
    let top = WALK + ROOM + DECK;
    let mut faces: Vec<Face> = masonry::faces(&corners, 0.7)
        .into_iter()
        .map(|(_, f)| f)
        .collect();
    for (k, f) in faces.iter_mut().enumerate() {
        let long = f.points[0].distance(f.points[1]);
        let mid = long / 2.0;
        // The front, the right, the back and the left.
        if k % 2 == 0 {
            f.cuts.push(cut(mid, [WAY, ARCH], 0.0, WAY / 2.0));
            for s in [-2.4, 0.0, 2.4] {
                f.cuts.push(cut(mid + s, SLIT, WALK + 0.9, 0.0));
            }
        } else {
            f.cuts.push(cut(mid, DOORWAY, WALK, DOORWAY[0] / 2.0));
        }
    }
    lay(&mut mass, &faces, SHELL, [-FOOT, top], seed)?;
    for f in &mut faces {
        f.cuts = crenels(f.points[0].distance(f.points[1]), top, CORNER);
    }
    let y = [top, top + MERLON];
    lay(&mut mass, &faces, PARAPET, y, seed ^ 1)?;
    // The way's own walls, each faced to it.
    let (front, back) = (g.at.y + half.y - SHELL, g.at.y - half.y + SHELL);
    for (k, (x, from, to)) in [(-WAY / 2.0, front, back), (WAY / 2.0, back, front)]
        .into_iter()
        .enumerate()
    {
        let [from, to] = [from, to].map(|z| DVec2::new(g.at.x + x, z));
        let side = straight(from, to, Vec::new());
        lay(
            &mut mass,
            &[side],
            0.5,
            [-FOOT, OVER],
            seed ^ (k as u64 + 7),
        )?;
    }
    let inside = half - DVec2::splat(SHELL - 0.1);
    let at = |y: f64| Place::new(up(g.at, y), 0.0);
    let ceiling = [up(-inside, OVER - WALK), up(inside, -DECK)];
    mass.add("vaulting", &boxed(&at(WALK), ceiling), true);
    for (k, y) in [WALK, top].into_iter().enumerate() {
        let own = seed ^ (k as u64 + 11);
        deck(&mut mass, &at(y), [-inside, inside], DECK, own);
    }
    let way = DVec2::new(WAY / 2.0, half.y);
    deck(&mut mass, &at(FLOOR), [-way, way], 0.1, seed ^ 13);
    Ok(mass)
}

/// A flight up to the walk and the landing it ends on: a course of blocks
/// under every two treads.
fn flight(f: &castle::Flight, form: Form, seed: u64) -> Mass {
    /// A block's length and its eased edge.
    const LONG: f64 = 0.75;
    const EASE: f64 = 0.014;
    let mut mass = Mass::new(form);
    let at = Place::new(up(f.foot, 0.0), atan2(f.way.x, f.way.y));
    let [rise, tread] = STEP;
    let steps = (WALK / rise).round() as usize;
    let end = castle::run() + FLIGHT;
    let x = FLIGHT / 2.0;
    let own = |n: usize| og_core::hash::splitmix64(seed ^ (n as u64) << 20);
    for k in 0..steps {
        let (z, top) = (k as f64 * tread, (k + 1) as f64 * rise);
        let last = k + 1 == steps;
        // Every other tread goes on under the next.
        let deep = if k % 2 == 0 { 2.0 * tread } else { tread };
        let to = if last { end } else { z + deep };
        let (lo, hi) = (DVec3::new(-x, top - rise, z), DVec3::new(x, top, to));
        let part = mass.parts.entry("flight").or_default();
        vault::cut(part, &at, lo, hi, EASE, form, own(k));
        let to = if last { end } else { z + tread };
        let body = [DVec3::new(-x, 0.0, z), DVec3::new(x, top, to)];
        join(&mut mass.solid, &boxed(&at, body));
    }
    for j in 0..steps / 2 {
        let from = (2 * j + 2) as f64 * tread;
        let low = 2.0 * rise * j as f64;
        // The topmost lies under the landing.
        let high = low + if 2 * j + 2 == steps { rise } else { 2.0 * rise };
        let n = ((end - from) / LONG).round().max(1.0);
        let long = (end - from) / n;
        let shift = if j % 2 == 0 { 0.0 } else { long / 2.0 };
        let mut ends = vec![from];
        ends.extend((1..=n as usize).map(|i| from + long * i as f64 - shift));
        ends.push(end);
        ends.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        for (i, z) in ends.windows(2).enumerate() {
            let (lo, hi) = (DVec3::new(-x, low, z[0]), DVec3::new(x, high, z[1]));
            let part = mass.parts.entry("masonry").or_default();
            vault::cut(part, &at, lo, hi, EASE, form, own(1000 + j * 64 + i));
        }
    }
    mass
}

/// A building of the ward: its name, what a street would have it be and its
/// size.
type Kind = (&'static str, Building, [f64; 2]);

/// What stands in the ward besides the keep.
fn ward() -> Result<Vec<Kind>, String> {
    let lodging = json!({"use": "house", "make": "rustic"});
    let kitchen = json!({"use": "house", "make": "rustic", "storeys": 1, "rooms": [
        {"purpose": "kitchen"}, {"purpose": "store"},
    ]});
    let store =
        json!({"use": "house", "make": "rustic", "storeys": 1, "rooms": [{"purpose": "store"}]});
    [
        ("lodging", lodging, [10.0, 8.0]),
        ("kitchen", kitchen, [9.0, 7.0]),
        ("store", store, [7.0, 6.0]),
    ]
    .into_iter()
    .map(|(name, of, size)| {
        let of = serde_json::from_value(of).map_err(|e| e.to_string())?;
        Ok((name, of, size))
    })
    .collect()
}

/// Where one starts, what one must reach, and where enemies come from.
fn spots(plan: &Plan) -> Spots {
    let start = up(plan.gate.at + DVec2::Y * (GATE[1] / 2.0 + BEFORE), 0.0);
    let goal = |what: String, p: DVec3, slack| navmesh::Goal {
        what,
        at: vec![p.as_vec3()],
        slack,
    };
    let mut rows = vec![json!({"id": "start", "values": {
        "kind": "start", "position": start.to_array(), "yaw": PI, "capacity": 1,
    }})];
    let mut goals = vec![goal(
        "the room over the gate".into(),
        up(plan.gate.at, WALK),
        0.25,
    )];
    for (i, t) in plan.towers.iter().enumerate() {
        let wide = (t.radius - SHELL) * std::f64::consts::SQRT_2;
        for (id, y) in [("guard", WALK), ("tower", FLOOR)] {
            goals.push(goal(format!("{id}-{i}"), up(t.at, y), 0.25));
            rows.push(json!({"id": format!("{id}-{i}"), "values": {
                "kind": "spawn", "role": id, "position": up(t.at, y).to_array(),
                "size": [wide, ROOM, wide], "capacity": 2, "sheltered": true,
            }}));
        }
        if i + 1 < plan.towers.len() {
            let [a, b] = plan.wall(i);
            let on = up((a + b) / 2.0, WALK);
            goals.push(goal(format!("the walk of wall {i}"), on, 0.5));
        }
    }
    Spots {
        rows,
        reach: navmesh::Reach {
            start: start.as_vec3(),
            goals,
        },
    }
}

/// The castle `d` asks for, about its own middle, and what else stands in its
/// ward.
fn drawn(d: &PlaceInput) -> Result<(Plan, Vec<Kind>), String> {
    if d.size.is_some() || d.storeys.is_some() || d.rooms.is_some() {
        return Err(
            "a castle has no size, storeys or rooms: its plan has towers and a ward".into(),
        );
    }
    let none = Default::default();
    let said = d.plan.as_ref().unwrap_or(&none);
    let kinds = ward()?;
    let towers = said.towers.unwrap_or(TOWERS);
    // More towers want a longer ring, or no flight fits along a wall.
    let more = 10.0 * f64::from(towers.max(TOWERS) - TOWERS);
    let plan = castle::plan(
        d.seed.unwrap_or(0),
        &Asked {
            towers: towers as usize,
            ward: said.ward.unwrap_or([62.0 + more, 56.0 + more]),
            keep: keep::SIZE,
            others: kinds.iter().map(|k| k.2).collect(),
        },
    )?;
    Ok((plan, kinds))
}

/// Where the middle of `d`'s ward is on its terrain.
fn middle(d: &PlaceInput) -> DVec2 {
    (d.plan.as_ref().and_then(|p| p.at)).map_or(DVec2::ZERO, DVec2::from_array)
}

/// The terrain `d` stands on and the ground it levels there, as a layout's one
/// lot; none when it brings its own ground.
pub(crate) fn levels(d: &mut PlaceInput) -> Result<Option<(OnTerrain, Layout)>, String> {
    let Some(mut t) = d.plan.as_mut().and_then(|p| p.terrain.take()) else {
        if d.plan.as_ref().is_some_and(|p| p.at.is_some()) {
            return Err("plan.at: where on its plan.terrain it stands, and it names none".into());
        }
        return Ok(None);
    };
    if t.section.is_some() || t.vary.is_some() || t.smooth.is_some() {
        return Err("plan.terrain: a castle lays no lanes: it takes only `bank`".into());
    }
    t.bank.get_or_insert(BANK);
    let at = middle(d);
    let (plan, _) = drawn(d)?;
    // Every wall moved outwards, and so a corner cut off at each tower:
    // counter-clockwise in x and z, as the ring is from above is not.
    let footprint = (0..plan.towers.len()).rev().flat_map(|i| {
        let [a, b] = plan.wall(i);
        let out = castle::outwards((b - a).normalize()) * LEVEL;
        [at + b + out, at + a + out]
    });
    let lot = Lot {
        block: 0,
        street: 0,
        footprint: footprint.collect(),
        sides: Vec::new(),
        joined: Vec::new(),
        frontage: 0.0,
        depth: 0.0,
        seed: 0,
    };
    let layout = Layout {
        lots: vec![lot],
        ..Layout::default()
    };
    Ok(Some((on_terrain(t)?, layout)))
}

/// Builds a castle, on `relief`, the ground its terrain leaves it, if it
/// names one.
pub(super) fn build(
    rel: &str,
    d: &PlaceInput,
    materials: &[Material],
    relief: Option<&Relief>,
    form: Form,
) -> Result<Output, String> {
    let seed = d.seed.unwrap_or(0);
    let (plan, kinds) = drawn(d)?;
    let own = |n: usize| og_core::hash::splitmix64(u64::from(seed) << 16 | n as u64);

    let (lo, hi) = (plan.towers.iter()).fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |a, t| {
        let r = DVec2::splat(t.radius + ROUND);
        (a.0.min(t.at - r), a.1.max(t.at + r))
    });
    let mut stand = Stand::new(rel, d, materials);
    let mut entities = Vec::new();
    // Where all of it then goes.
    let mut to = DVec3::ZERO;
    if let Some(relief) = relief {
        let at = middle(d);
        if !(relief.inside(at + lo) && relief.inside(at + hi)) {
            return Err(format!(
                "plan.at: the castle and its ground lie from ({:.0}, {:.0}) to ({:.0}, {:.0}) m, past the edge of its plan.terrain",
                at.x + lo.x,
                at.y + lo.y,
                at.x + hi.x,
                at.y + hi.y
            ));
        }
        to = up(at, relief.at(at));
    } else {
        let size = DVec3::new(hi.x - lo.x, 0.4, hi.y - lo.y);
        entities.push(stand.ground((up((lo + hi) / 2.0, 0.0), size), 0.0, seed.into())?);
    }
    let (n, gate) = (plan.towers.len(), plan.gate);
    // One stone for all of it.
    let stone = own(1);
    for (i, t) in plan.towers.iter().enumerate() {
        let [a, b] = plan.wall(i);
        let e = (b - a).normalize();
        let from = a + e * (t.radius - LET);
        let to = b - e * (plan.towers[(i + 1) % n].radius - LET);
        let gap = e * (GATE[0] / 2.0 - LET);
        let runs = if i + 1 == n {
            vec![[from, gate.at - gap], [gate.at + gap, to]]
        } else {
            vec![[from, to]]
        };
        for (k, ends) in runs.into_iter().enumerate() {
            let mass = curtain(ends, form, own(100 + 2 * i + k))?;
            let at = up((ends[0] + ends[1]) / 2.0, 0.0);
            entities.push(stand.mass(&format!("wall-{i}-{k}"), &mass, at, stone)?);
        }
        let mass = tower(&plan, i, form, own(200 + i))?;
        entities.push(stand.mass(&format!("tower-{i}"), &mass, up(t.at, 0.0), stone)?);
    }
    let mass = gatehouse(&gate, form, own(300))?;
    let mut entity = stand.mass("gatehouse", &mass, up(gate.at, 0.0), stone)?;
    // Two leaves behind the arch, each opening against the wall beside it.
    let mut leaves = Vec::new();
    for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
        let size = DVec3::new(WAY / 2.0 - 0.03, ARCH + 0.1, 0.12);
        let hinge = DVec3::new(
            side * (WAY / 2.0 - 0.02),
            FLOOR + 0.01,
            GATE[1] / 2.0 - SHELL - 0.1,
        );
        let yaw = if side < 0.0 { 0.0 } else { PI };
        let leaf = Leaf::new(&LeafMake::default(), size, form, hinge, yaw);
        let name = format!("{rel}/gatehouse/door-{k}");
        let mut door = (stand.raiser).door(&name, &leaf, -side * 1.5, (stone, "it"), hinge)?;
        door["components"]["og.Door"]["open"] = json!(true);
        leaves.push(door);
    }
    entity["children"] = json!(leaves);
    entities.push(entity);
    for (i, f) in plan.flights.iter().enumerate() {
        let mass = flight(f, form, own(400 + i));
        entities.push(stand.mass(&format!("steps-{i}"), &mass, up(f.foot, 0.0), stone)?);
    }

    // The land of a terrain may fall away past what is levelled.
    let low = if relief.is_some() { -12.0 } else { -2.0 };
    let corner = DVec3::new(lo.x, low, lo.y);
    let mut all = Settlement::new(rel, d, stand, corner, spots(&plan), form);
    all.entities = entities;
    all.to = to;
    if plan.flights.len() < 2 {
        all.warnings
            .push("plan.ward: one flight of steps leads up to the walk, not two: no second wall is long enough".into());
    }
    keep::raise(&mut all, &plan.keep, own(500))?;
    for (i, ((name, kind, size), b)) in kinds.iter().zip(&plan.others).enumerate() {
        let Some(b) = b else {
            all.warnings
                .push(format!("plan.ward: it has no room for its {name}"));
            continue;
        };
        let at = Stands {
            name: (*name).into(),
            street: "ward",
            seed: own(501 + i),
            to: Move {
                to: up(b.at, 0.0),
                yaw: b.yaw,
            },
            yard: [1.8, 1.8],
            look: Look::default(),
            about: Vec::new(),
        };
        all.raise(kind, *size, at)?;
    }
    lamps(&mut all, &plan)?;
    let mut out = all.finish("ward")?;
    if let Some(p) = d.plan.as_ref().and_then(|p| p.terrain.as_ref()) {
        out.nav["terrains"] = json!([{"terrain": {"$ogRef": p.terrain.id}}]);
        out.nav["bounds"] = json!({
            "min": (to + corner).to_array(),
            "max": (to + up(hi, keep::HIGH)).to_array(),
        });
    }
    Ok(out)
}

/// The well, and torches: by the gate without and within, in every tower's
/// two rooms, and on the walls about the ward.
fn lamps(all: &mut Settlement<'_>, plan: &Plan) -> Result<(), String> {
    let of = |name: &str| -> Result<usize, String> {
        let thing = all.first()?.called(name).next();
        Ok(thing.expect("a thing of the kit").0)
    };
    let (torch, well) = (of("torch")?, of("well")?);
    let mut put = |kind: usize, p: DVec3, yaw: f64| {
        all.outside.push((0, kind, Move { to: p, yaw }, DVec3::ONE));
    };
    put(well, up(plan.well, 0.0), 0.0);
    for x in [-1.0, 1.0] {
        for (z, yaw) in [(1.0, 0.0), (-1.0, PI)] {
            let by = DVec2::new(x * (WAY / 2.0 + 0.9), z * GATE[1] / 2.0);
            put(torch, up(plan.gate.at + by, 2.4), yaw);
        }
    }
    let n = plan.towers.len();
    for (i, t) in plan.towers.iter().enumerate() {
        let [a, b] = plan.wall(i);
        let to = |p: DVec2| (p - t.at).normalize();
        let after = to(b);
        let inwards = (after + to(plan.towers[(i + n - 1) % n].at)).normalize();
        // Between its door to the ward and the one to the next wall.
        let side = (inwards + after).normalize();
        let on = t.at + side * (t.radius - SHELL);
        for y in [1.9, WALK + 1.9] {
            put(torch, up(on, y), atan2(-side.x, -side.y));
        }
        if i + 1 < n && plan.flights.iter().all(|f| f.wall != i) {
            let inner = -castle::outwards((b - a).normalize());
            let on = (a + b) / 2.0 + inner * (WALL / 2.0);
            put(torch, up(on, 2.6), atan2(inner.x, inner.y));
        }
    }
    Ok(())
}
