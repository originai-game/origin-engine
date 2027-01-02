//! What a dungeon's plan ([`dungeon::plan`]) is built of: each chamber, each
//! passage and the stairs a space of its own, its floor, its ceiling and its
//! walls of stone faced inwards, all from the plan's cells. A chamber's walls
//! are cut through at its doors, an arch over each; a passage's stand behind
//! them. The land over it lies at 0 with a hole where the stairs come up.
use super::dungeon::{self, CELL, Chamber, Placed, Plan};
use super::gear;
use super::vault::{self, Place, Set, Vault};
use super::*;
use og_shape::generators::building::{Leaf, LeafMake};
use og_shape::generators::masonry::{self, Cut, Face, Masonry};
use std::collections::{BTreeMap, BTreeSet};

/// Metres from the land down to its floors.
pub(super) const DEPTH: f64 = 6.0;
/// The thickness of its walls, and of the land over the stairs' walls.
const WALL: f64 = 0.5;
const LAND: f64 = 0.4;
/// The thickness of a floor and a ceiling; the walls stand past both, so no
/// light comes in where a stone's edge is eased.
const SLAB: f64 = 0.3;
/// How far a passage's walls are let into its chambers' walls.
const LET: f64 = 0.06;
/// Metres of land about it.
const ROUND: f64 = 6.0;
/// A passage's height, and how many of its cells one torch lights.
const PASSAGE: f64 = 2.9;
const LIT: usize = 4;
/// How high the torches hang.
const TORCH: f64 = 2.0;
/// An archway's width and height, and the locked door's.
const ARCH: [f64; 2] = [1.5, 2.4];
const DOOR: [f64; 2] = [1.3, 2.25];
/// The chambers when nothing is said of their number, and the most.
const CHAMBERS: u32 = 9;
const MOST: u32 = 24;

/// Large squared blocks: flat faces, for a chamber has a great many.
const BLOCKS: Masonry = Masonry {
    course: 0.45,
    length: 0.9,
    vary: 0.5,
    bed: 0.25,
    joint: 0.009,
    recess: 0.012,
    ease: 0.014,
    rough: 0.006,
    relief: 0.0,
    chip: 0.12,
    chip_size: 0.035,
    snap: 0.0,
    bite: 0.0,
    tone: 0.42,
    hue: 0.16,
    turn: 6.0,
    form: Form::LIFE,
};

impl Chamber {
    pub(super) fn height(self) -> f64 {
        match self {
            Chamber::Cells | Chamber::Store => 3.0,
            Chamber::Crypt => 3.3,
            Chamber::Entry | Chamber::Guardroom => 3.7,
            Chamber::Shrine => 4.5,
            Chamber::Hall | Chamber::Lair => 5.2,
        }
    }

    /// Whether pillars carry a vault over it.
    fn vaulted(self) -> bool {
        matches!(self, Chamber::Hall | Chamber::Lair)
    }
}

type Cell = [i32; 2];

/// Its parts by label, and what is solid of it.
pub(super) struct Mass {
    /// The form its stones are drawn in.
    pub form: Form,
    pub parts: BTreeMap<&'static str, Mesh>,
    pub solid: Mesh,
}

pub(super) fn join(to: &mut Mesh, from: &Mesh) {
    let first = to.positions.len() as u32;
    to.positions.extend(&from.positions);
    to.normals.extend(&from.normals);
    to.uvs.extend(&from.uvs);
    to.colors.extend(&from.colors);
    to.indices.extend(from.indices.iter().map(|i| first + i));
}

/// A box between two corners, its uvs metres of the world, so that boxes side
/// by side go on alike.
pub(super) fn block(lo: DVec3, hi: DVec3) -> Mesh {
    let mut m = Mesh::default();
    kit::cuboid(&mut m, (lo + hi) / 2.0, (hi - lo) / 2.0);
    for ((p, n), uv) in m.positions.iter().zip(&m.normals).zip(&mut m.uvs) {
        *uv = match n.map(|v| v.abs() > 0.5) {
            [true, ..] => [p[2], -p[1]],
            [_, true, _] => [p[0], p[2]],
            _ => [p[0], -p[1]],
        };
    }
    m.colors = vec![[1.0; 4]; m.positions.len()];
    m
}

impl Mass {
    pub fn new(form: Form) -> Self {
        Mass {
            form,
            parts: BTreeMap::new(),
            solid: Mesh::default(),
        }
    }

    pub fn add(&mut self, label: &'static str, m: &Mesh, solid: bool) {
        join(self.parts.entry(label).or_default(), m);
        if solid {
            join(&mut self.solid, m);
        }
    }

    /// A wall as masonry laid it.
    pub fn laid(&mut self, wall: &masonry::Laid) {
        self.add("masonry", &wall.stones, false);
        self.add("break", &wall.breaks, false);
        self.add("mortar", &wall.core, false);
        join(&mut self.solid, &wall.collision);
    }

    /// Walls round `cells`, whose room they face, from under its floor up to
    /// `top`. `gap`: the cells beyond which it is open. `cut`: the way
    /// through the middle of the wall next to a cell.
    fn walls(
        &mut self,
        at: &Frame,
        cells: &BTreeSet<Cell>,
        top: f64,
        gap: &[Cell],
        cuts: &[(Cell, Cut)],
        seed: u64,
    ) -> Result<(), String> {
        // Edges of cells, the room on their right, in masonry's plane: x and
        // -z. Those in line are one wall.
        let mut edges: BTreeMap<Cell, (Cell, Vec<Cell>)> = BTreeMap::new();
        for &[x, z] in cells {
            for ([a, b], to) in [
                ([[x, -z], [x + 1, -z]], [x, z - 1]),
                ([[x + 1, -z - 1], [x, -z - 1]], [x, z + 1]),
                ([[x + 1, -z], [x + 1, -z - 1]], [x + 1, z]),
                ([[x, -z - 1], [x, -z]], [x - 1, z]),
            ] {
                if !cells.contains(&to) && !gap.contains(&to) {
                    edges.insert(a, (b, vec![to]));
                }
            }
        }
        let way = |a: Cell, b: Cell| [(b[0] - a[0]).signum(), (b[1] - a[1]).signum()];
        for a in edges.keys().copied().collect::<Vec<_>>() {
            while let Some((b, _)) = edges.get(&a).cloned()
                && b != a
                && (edges.get(&b)).is_some_and(|(c, _)| way(b, *c) == way(a, b))
            {
                let (c, beyond) = edges.remove(&b).expect("the next wall");
                let wall = edges.get_mut(&a).expect("this wall");
                wall.0 = c;
                wall.1.extend(beyond);
            }
        }
        let plain = |v: Cell| DVec2::new(f64::from(v[0]), f64::from(v[1]));
        let from: BTreeMap<Cell, Cell> = edges.iter().map(|(a, (b, _))| (*b, *a)).collect();
        // Right of a way along a wall: into the room.
        let into = |a: Cell, b: Cell| {
            let e = plain(way(a, b));
            DVec2::new(e.y, -e.x)
        };
        // Past the mortar of both, which a style lays deeper.
        let far = WALL - LET - 2.0 * vault::recess(self.form, 0.0);
        let mut faces = Vec::new();
        for (a, (b, beyond)) in &edges {
            let e = plain(way(*a, *b));
            let turn = |p: [Cell; 2], q: [Cell; 2]| {
                plain(way(p[0], p[1])).perp_dot(plain(way(q[0], q[1])))
            };
            let (mut start, mut end) = (at.plane(*a), at.plane(*b));
            let mut corners = [None, None];
            match from.get(a) {
                // The rock stands out into the room: mitred.
                Some(o) if turn([*o, *a], [*a, *b]) > 0.0 => corners[0] = Some(into(*o, *a)),
                Some(_) => {}
                None => start += e * far,
            }
            match edges.get(b) {
                Some((c, _)) if turn([*a, *b], [*b, *c]) > 0.0 => {
                    corners[1] = Some(into(*b, *c));
                }
                // It goes on behind the end of the next.
                Some(_) => end += e * WALL,
                None => end -= e * far,
            }
            let middle = (at.plane(*a).distance(at.plane(*b))) / 2.0;
            let cuts = (cuts.iter())
                .filter(|(to, _)| beyond.contains(to))
                .map(|(_, c)| Cut {
                    s: c.s.map(|s| middle + s),
                    ..*c
                })
                .collect();
            faces.push(Face {
                points: vec![start, end],
                closed: false,
                corners,
                cuts,
                broken: Vec::new(),
            });
        }
        let blocks = Masonry {
            form: self.form,
            ..BLOCKS
        };
        let levels = masonry::courses(&faces, [-DEPTH - SLAB, top], &blocks, seed)?;
        for (n, f) in faces.iter().enumerate() {
            let laid = masonry::lay(f, WALL, &levels, &blocks, seed ^ ((n as u64) << 40))?;
            self.laid(&laid);
        }
        Ok(())
    }
}

/// A chamber on the plane, and where its doors are in its walls.
pub(super) struct Room<'a> {
    pub middle: DVec2,
    pub size: DVec2,
    pub doors: &'a [DVec2],
}

/// Where the plan's cells lie: its middle at the scene's.
struct Frame {
    half: DVec2,
}

impl Frame {
    /// The corner `[x, -z]` of cells in masonry's plane.
    fn plane(&self, [x, y]: Cell) -> DVec2 {
        DVec2::new(
            f64::from(x) * CELL - self.half.x,
            f64::from(y) * CELL + self.half.y,
        )
    }

    /// The least corner of the cell on the plane x and z.
    fn low(&self, [x, z]: Cell) -> DVec2 {
        DVec2::new(f64::from(x), f64::from(z)) * CELL - self.half
    }

    fn middle(&self, c: Cell) -> DVec2 {
        self.low(c) + DVec2::splat(CELL / 2.0)
    }
}

fn cell(c: [u32; 2]) -> Cell {
    c.map(|v| v as i32)
}

fn cells(c: &Placed) -> BTreeSet<Cell> {
    let ([x, z], [w, d]) = (cell(c.at), cell(c.size));
    (0..w)
        .flat_map(|i| (0..d).map(move |j| [x + i, z + j]))
        .collect()
}

/// A cut through the middle of a wall, `size` wide and high.
fn way(size: [f64; 2], rise: f64) -> Cut {
    Cut {
        s: [-size[0] / 2.0, size[0] / 2.0],
        y: [-DEPTH - SLAB, size[1] - DEPTH],
        rise,
        ring: 0.32,
    }
}

/// The straight runs of a passage's cells, as least and greatest corners: no
/// cell in two.
fn runs(at: &Frame, cells: &[Cell]) -> Vec<[DVec2; 2]> {
    let mut out: Vec<Vec<Cell>> = Vec::new();
    for &c in cells {
        match out.last_mut() {
            Some(run) if run.len() < 2 || (0..2).any(|k| run.iter().all(|r| r[k] == c[k])) => {
                run.push(c);
            }
            _ => out.push(vec![c]),
        }
    }
    (out.iter())
        .map(|run| {
            let all = || run.iter().map(|c| at.low(*c));
            let lo = all().reduce(DVec2::min).expect("a cell");
            [
                lo,
                all().reduce(DVec2::max).expect("a cell") + DVec2::splat(CELL),
            ]
        })
        .collect()
}

/// `area`, whole cells, less what the walls of the chambers at its ends (`gap`
/// their cells) take of it: a ceiling let into them showed in their faces.
fn between_walls(at: &Frame, [mut lo, mut hi]: [DVec2; 2], gap: &[Cell]) -> [DVec2; 2] {
    let index = |p: DVec2| ((p + at.half) / CELL).round().as_ivec2().to_array();
    let (a, b) = (index(lo), index(hi));
    for k in 0..2 {
        let shut = |beyond: i32| {
            (a[1 - k]..b[1 - k])
                .all(|i| gap.contains(&if k == 0 { [beyond, i] } else { [i, beyond] }))
        };
        if shut(a[k] - 1) {
            lo[k] += WALL - LET;
        }
        if shut(b[k]) {
            hi[k] -= WALL - LET;
        }
    }
    [lo, hi]
}

/// A floor's flags and a ceiling's slabs.
pub(super) const FLAGS: Set = Set {
    joint: 0.01,
    ease: 0.008,
    deep: 0.03,
};
pub(super) const FLAG: [f64; 2] = [0.95, 0.66];
const SLABS: [f64; 2] = [1.5, 0.95];
/// How far beside the way between two doors a floor is trodden smooth.
const TRODDEN: f64 = 0.75;

/// What is under a space, over each of `areas`, and over it, over the other
/// half of each: a vault or flat slabs, `height` up. `ways`: where most have walked.
fn floors(
    mass: &mut Mass,
    areas: &[[[DVec2; 2]; 2]],
    height: f64,
    vault: Option<&Vault>,
    ways: &[[DVec2; 2]],
    seed: u64,
) {
    let form = mass.form;
    let behind = vault::recess(form, 0.012);
    let to3 = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    let own = |n: usize| og_core::hash::splitmix64(seed ^ (n as u64) << 32);
    let slab = |[lo, hi]: [DVec2; 2], y: [f64; 2]| block(to3(lo, y[0]), to3(hi, y[1]));
    for (a, &[floor, over]) in areas.iter().enumerate() {
        let [lo, hi] = floor;
        join(&mut mass.solid, &slab(floor, [-DEPTH - SLAB, -DEPTH]));
        mass.add(
            "mortar",
            &slab(floor, [-DEPTH - SLAB, -DEPTH - behind]),
            false,
        );
        for (n, q) in vault::slabs(lo, hi, FLAG, own(a)).into_iter().enumerate() {
            let middle = (q[0] + q[2]) / 2.0;
            let trodden = ways.iter().any(|[a, b]| {
                let along = (*b - *a).normalize_or_zero();
                let on = *a + along * (middle - *a).dot(along).clamp(0.0, a.distance(*b));
                on.distance(middle) < TRODDEN
            });
            let part = mass.parts.entry(if trodden { "trodden" } else { "flags" });
            let q = q.map(|p| to3(p, -DEPTH));
            vault::set(
                part.or_default(),
                q,
                DVec3::Y,
                FLAGS,
                form,
                own(a) ^ n as u64,
            );
        }
        let under = height - DEPTH;
        mass.add("mortar", &slab(over, [under + behind, under + SLAB]), true);
        if vault.is_none() {
            let part = mass.parts.entry("vaulting").or_default();
            let slabs = vault::slabs(over[0], over[1], SLABS, own(a + 100));
            for (n, q) in slabs.into_iter().enumerate() {
                let q = q.map(|p| to3(p, under));
                let key = own(a + 100) ^ n as u64;
                vault::set(part, q, DVec3::NEG_Y, FLAGS, form, key);
            }
        }
    }
    if let Some(v) = vault {
        let (mut stones, mut mortar) = (Mesh::default(), Mesh::default());
        v.lay(&mut stones, &mut mortar, form, own(200));
        for (n, (p, yaw)) in v.corbels().into_iter().enumerate() {
            vault::corbel(
                &mut stones,
                &Place::new(to3(p, v.spring), yaw),
                form,
                own(300 + n),
            );
        }
        mass.add("vaulting", &stones, false);
        mass.add("mortar", &mortar, false);
        for (n, p) in v.pillars().enumerate() {
            let part = mass.parts.entry("pillar").or_default();
            vault::pillar(part, to3(p, -DEPTH), v.spring + DEPTH, form, own(400 + n));
            for (wide, y) in [
                (vault::PILLAR[0], [0.0, 0.4]),
                (vault::PILLAR[1], [0.4, height]),
            ] {
                let corner = |s: f64, y: f64| to3(p, y - DEPTH) + DVec3::new(s, 0.0, s);
                join(
                    &mut mass.solid,
                    &block(corner(-wide / 2.0, y[0]), corner(wide / 2.0, y[1])),
                );
            }
        }
    }
}

/// The stairs' steps, the land round their hole and the bounds of the
/// rock under it.
fn stairs(plan: &Plan, at: &Frame, form: Form) -> Result<(Mass, DVec2, DVec2), String> {
    const RISER: f64 = 0.19;
    let own: Vec<Cell> = plan.stairs.iter().map(|c| cell(*c)).collect();
    let (first, last) = (at.middle(own[0]), at.middle(own[own.len() - 1]));
    let out = (last - first).normalize();
    let mut mass = Mass::new(form);
    let steps = (DEPTH / RISER).round();
    let tread = own.len() as f64 * CELL / steps;
    let foot = first - out * (CELL / 2.0);
    let side = out.perp().abs() * (CELL / 2.0);
    for n in 0..steps as usize {
        let (a, b) = (
            foot + out * tread * n as f64,
            foot + out * tread * (n + 1) as f64,
        );
        let (lo, hi) = (a.min(b) - side, a.max(b) + side);
        let top = -DEPTH + DEPTH * (n + 1) as f64 / steps;
        let (lo, hi) = (DVec3::new(lo.x, -DEPTH, lo.y), DVec3::new(hi.x, top, hi.y));
        join(&mut mass.solid, &block(lo, hi));
        let part = mass.parts.entry("flight").or_default();
        // One stone a step, its foot under the next.
        let lo = lo.with_y((top - 0.4).max(-DEPTH - 0.1));
        let here = Place::new(DVec3::ZERO, 0.0);
        vault::cut(part, &here, lo, hi, 0.018, form, n as u64);
    }
    // The land, in four about the hole.
    let end = foot + out * (own.len() as f64 * CELL);
    let (lo, hi) = (foot.min(end) - side, foot.max(end) + side);
    let far = at.half + DVec2::splat(ROUND);
    for (a, b) in [
        (-far, DVec2::new(far.x, lo.y)),
        (DVec2::new(-far.x, hi.y), far),
        (DVec2::new(-far.x, lo.y), DVec2::new(lo.x, hi.y)),
        (DVec2::new(hi.x, lo.y), DVec2::new(far.x, hi.y)),
    ] {
        let land = block(DVec3::new(a.x, -LAND, a.y), DVec3::new(b.x, 0.0, b.y));
        mass.add("ground", &land, true);
    }
    // The rock's four sides and its bottom: what a joint between two stones
    // lets through is dark, not the sky.
    const SIDE: f64 = 0.2;
    let (down, up) = (-DEPTH - 2.0, -LAND);
    let mut rock = |a: DVec2, b: DVec2, y: [f64; 2]| {
        let side = block(DVec3::new(a.x, y[0], a.y), DVec3::new(b.x, y[1], b.y));
        mass.add("rock", &side, false);
    };
    rock(-far, far, [down - SIDE, down]);
    rock(-far, DVec2::new(far.x, SIDE - far.y), [down, up]);
    rock(DVec2::new(-far.x, far.y - SIDE), far, [down, up]);
    rock(-far, DVec2::new(SIDE - far.x, far.y), [down, up]);
    rock(DVec2::new(far.x - SIDE, -far.y), far, [down, up]);
    Ok((mass, end, out))
}

impl Stand<'_> {
    /// What `mass` is, as entity `<rel>/<name>` about `origin`.
    pub(super) fn mass(
        &mut self,
        name: &str,
        mass: &Mass,
        origin: DVec3,
        seed: u64,
    ) -> Result<Value, String> {
        let mut acc = build::Acc::new();
        for (label, m) in &mass.parts {
            if !m.indices.is_empty() {
                let look = self.raiser.library.draw(label, seed, "it")?;
                build::add_mesh(&mut acc, &look, m, origin);
            }
        }
        let glb = model_glb(&acc, self.materials, self.rel.matches('/').count(), 0)?;
        let (model, solid) = (
            format!("{}#{name}", self.rel),
            format!("{}#{name}-collision", self.rel),
        );
        let mut own = mass.solid.clone();
        for p in &mut own.positions {
            *p = (Vec3::from_array(*p) - origin.as_vec3()).to_array();
        }
        self.raiser.models.push((model.clone(), glb));
        self.raiser
            .models
            .push((solid.clone(), collision_glb(&own)?));
        Ok(json!({
            "name": format!("{}/{name}", self.rel),
            "model": {"$ogRef": model},
            "static": true,
            "components": {
                "og.Transform": {"position": origin.as_vec3().to_array()},
                "og.Collider": {"shape": "trimesh", "mesh": {"$ogRef": solid}},
            },
        }))
    }
}

/// Builds a dungeon.
pub(super) fn build(
    rel: &str,
    d: &PlaceInput,
    materials: &[Material],
    form: Form,
) -> Result<Output, String> {
    let count = d.plan.as_ref().and_then(|p| p.count).unwrap_or(CHAMBERS);
    if !(3..=MOST).contains(&count) {
        return Err(format!(
            "plan.count: a dungeon has 3 to {MOST} chambers, not {count}"
        ));
    }
    let seed = d.seed.unwrap_or(0);
    let plan = dungeon::plan(seed, count as usize)?;
    let at = Frame {
        half: DVec2::new(f64::from(plan.size[0]), f64::from(plan.size[1])) * CELL / 2.0,
    };
    let own = |n: usize| og_core::hash::splitmix64(u64::from(seed) << 16 | n as u64);
    let kit = Kit::new(
        d.make.unwrap_or(Make::Rustic),
        seed,
        d.density.unwrap_or(0.8),
        true,
        "",
    )?;
    let mut stand = Stand::new(rel, d, materials);
    let mut entities = Vec::new();
    let mut hung: Vec<(&str, DVec3, f64)> = Vec::new();

    let (mut mass, mouth, out) = stairs(&plan, &at, form)?;
    let flight: BTreeSet<Cell> = plan.stairs.iter().map(|c| cell(*c)).collect();
    let top = cell(plan.stairs[plan.stairs.len() - 1]);
    let past = [top[0] + out.x as i32, top[1] + out.y as i32];
    let entry = cells(&plan.chambers[0]);
    let mut gap: Vec<Cell> = entry.iter().copied().collect();
    gap.push(past);
    mass.walls(&at, &flight, -LAND, &gap, &[], own(1000))?;
    entities.push(stand.mass("land", &mass, DVec3::ZERO, own(0))?);
    let start = mouth + out * 1.6;
    let mut spots = Spots {
        rows: vec![json!({"id": "start", "values": {
            "kind": "start", "position": [start.x, 0.0, start.y],
            "yaw": og_core::math::double::atan2(-out.x, -out.y), "capacity": 1,
        }})],
        reach: navmesh::Reach {
            start: DVec3::new(start.x, 0.0, start.y).as_vec3(),
            goals: Vec::new(),
        },
    };

    for (i, c) in plan.chambers.iter().enumerate() {
        let mut mass = Mass::new(form);
        let (inside, height) = (cells(c), c.of.height());
        let mut cuts: Vec<(Cell, Cut)> = Vec::new();
        for p in &plan.passages {
            let arch = way(ARCH, ARCH[0] / 2.0);
            if p.a == i {
                cuts.push((cell(p.cells[0]), arch));
            }
            if p.b == i {
                let to = cell(p.cells[p.cells.len() - 1]);
                cuts.push((to, if p.locked { way(DOOR, 0.0) } else { arch }));
            }
        }
        if i == 0 {
            cuts.push((cell(plan.stairs[0]), way(ARCH, ARCH[0] / 2.0)));
        }
        mass.walls(&at, &inside, height - DEPTH + SLAB, &[], &cuts, own(i + 1))?;
        let lo = at.low(cell(c.at));
        let size = DVec2::new(f64::from(c.size[0]), f64::from(c.size[1])) * CELL;
        let middle = lo + size / 2.0;
        let crown = height - DEPTH - 0.08;
        let vault = (c.of.vaulted()).then(|| Vault::over(lo, lo + size, crown));
        let doors: Vec<DVec2> = (cuts.iter())
            .map(|(to, _)| at.middle(*to).clamp(lo, lo + size))
            .collect();
        let ways: Vec<_> = doors.iter().map(|d| [*d, middle]).collect();
        let areas = [[[lo, lo + size]; 2]];
        floors(&mut mass, &areas, height, vault.as_ref(), &ways, own(i + 1));
        let room = Room {
            middle,
            size,
            doors: &doors,
        };
        let stands = gear::furnish(&mut mass, c, &room, own(i + 1));
        hung.extend(stands);
        let floor = DVec3::new(middle.x, -DEPTH, middle.y);
        if c.of.vaulted() {
            // It hangs from the crown, where one still walks under it.
            let top = DVec3::new(middle.x, crown, middle.y);
            let foot = crown - 1.1;
            vault::chain(mass.parts.entry("iron").or_default(), top, foot);
            hung.push(("chandelier", top.with_y(foot), 0.0));
        }
        let name = format!("chamber-{i}");
        let mut entity = stand.mass(&name, &mass, floor, own(i + 1))?;
        let mut children = vec![json!({
            "name": format!("{rel}/{name}/probe"),
            "components": {
                "og.Transform": {"position": [0.0, height / 2.0, 0.0]},
                "og.Volume": {"size": [size.x, height, size.y], "fade": 0.2},
                "og.ReflectionProbe": {"resolution": 128},
            },
        })];
        if let Some(p) = plan.passages.iter().find(|p| p.locked && p.b == i) {
            // It hangs just behind the wall's face, and opens into the lair.
            let to = at.middle(cell(p.cells[p.cells.len() - 1]));
            let near = at.middle(
                *(inside.iter())
                    .min_by(|a, b| {
                        at.middle(**a)
                            .distance(to)
                            .total_cmp(&at.middle(**b).distance(to))
                    })
                    .expect("a cell"),
            );
            let inwards = (near - to).normalize();
            let yaw = og_core::math::double::atan2(inwards.x, inwards.y);
            let across = DQuat::from_rotation_y(yaw) * DVec3::X;
            let face = (near + to) / 2.0 - inwards * 0.1;
            let hinge = DVec3::new(face.x, -DEPTH + 0.01, face.y) - across * (DOOR[0] / 2.0 - 0.02);
            let size = DVec3::new(DOOR[0] - 0.04, DOOR[1] - 0.03, 0.08);
            let leaf = Leaf::new(&LeafMake::default(), size, form, hinge - floor, yaw);
            let door = format!("{rel}/{name}/door");
            let mut door = (stand.raiser).door(
                &door,
                &leaf,
                -1.5,
                (own(i + 1), "a dungeon"),
                hinge - floor,
            )?;
            door["components"]["og.Interactable"]["disabled"] = json!(true);
            children.push(door);
        }
        entity["children"] = json!(children);
        entities.push(entity);
        // Lamps along its two longer walls, off the doors in their middles.
        let long = size.x >= size.y;
        for (k, side) in [(0.2, -1.0), (0.8, -1.0), (0.2, 1.0), (0.8, 1.0)] {
            let (p, yaw) = match long {
                true => (
                    DVec2::new(lo.x + size.x * k, middle.y + side * size.y / 2.0),
                    if side < 0.0 {
                        0.0
                    } else {
                        std::f64::consts::PI
                    },
                ),
                false => (
                    DVec2::new(middle.x + side * size.x / 2.0, lo.y + size.y * k),
                    -side * std::f64::consts::FRAC_PI_2,
                ),
            };
            hung.push(("torch", DVec3::new(p.x, TORCH - DEPTH, p.y), yaw));
        }
        if matches!(c.of, Chamber::Cells) {
            // And by the doors of the way between the cells.
            for s in [-1.0, 1.0] {
                let (p, yaw) = match long {
                    true => (
                        DVec2::new(size.x / 2.0 * s, 1.35 * s),
                        -s * std::f64::consts::FRAC_PI_2,
                    ),
                    false => (
                        DVec2::new(1.35 * s, size.y / 2.0 * s),
                        if s < 0.0 { 0.0 } else { std::f64::consts::PI },
                    ),
                };
                let p = middle + p;
                hung.push(("torch", DVec3::new(p.x, TORCH - DEPTH, p.y), yaw));
            }
        }
        let of = format!("{:?}", c.of).to_lowercase();
        let here = |kind: &str, capacity: u32| {
            json!({
                "kind": kind, "role": of, "position": floor.to_array(),
                "size": [size.x, height, size.y], "capacity": capacity, "sheltered": true,
            })
        };
        (spots.rows).push(json!({"id": format!("room-{i}"), "values": here("room", 1)}));
        if i > 0 {
            // One to every other cell.
            let bodies = (inside.len() / 2) as u32;
            (spots.rows).push(json!({"id": format!("spawn-{i}"), "values": here("spawn", bodies)}));
        }
        if c.key {
            (spots.rows).push(json!({"id": "key", "values": {
                "kind": "key", "role": of, "position": floor.to_array(), "sheltered": true,
            }}));
        }
        spots.reach.goals.push(navmesh::Goal {
            what: format!("the {of} (chamber {i})"),
            at: vec![floor.as_vec3()],
            slack: 0.25,
        });
    }

    for (n, p) in plan.passages.iter().enumerate() {
        let mut mass = Mass::new(form);
        let inside: BTreeSet<Cell> = p.cells.iter().map(|c| cell(*c)).collect();
        let gap: Vec<Cell> = [p.a, p.b]
            .iter()
            .flat_map(|i| cells(&plan.chambers[*i]))
            .collect();
        let seed = own(500 + n);
        mass.walls(&at, &inside, PASSAGE - DEPTH + SLAB, &gap, &[], seed)?;
        let areas: Vec<_> = runs(&at, &p.cells.iter().map(|c| cell(*c)).collect::<Vec<_>>())
            .into_iter()
            .map(|run| [run, between_walls(&at, run, &gap)])
            .collect();
        let ways: Vec<_> = p
            .cells
            .windows(2)
            .map(|w| [w[0], w[1]].map(|c| at.middle(cell(c))))
            .collect();
        floors(&mut mass, &areas, PASSAGE, None, &ways, seed);
        // A torch on a wall beside the middle of every few cells.
        let all: Vec<Cell> = p.cells.iter().map(|c| cell(*c)).collect();
        for few in all.chunks(LIT) {
            let c = few[few.len() / 2];
            let wall = [[0, -1], [0, 1], [-1, 0], [1, 0]].into_iter().find(|d| {
                let to = [c[0] + d[0], c[1] + d[1]];
                !inside.contains(&to) && !gap.contains(&to)
            });
            if let Some([x, z]) = wall {
                let d = DVec2::new(f64::from(x), f64::from(z));
                let p = at.middle(c) + d * (CELL / 2.0);
                let yaw = og_core::math::double::atan2(-d.x, -d.y);
                hung.push(("torch", DVec3::new(p.x, TORCH - DEPTH, p.y), yaw));
            }
        }
        let middle = at.middle(cell(p.cells[p.cells.len() / 2]));
        let floor = DVec3::new(middle.x, -DEPTH, middle.y);
        entities.push(stand.mass(&format!("passage-{n}"), &mass, floor, seed)?);
    }

    let lamps = hung.iter().map(|(name, p, yaw)| {
        let thing = kit.called(name).next().expect("a lamp of the kit").1;
        (thing, (*p, *yaw))
    });
    for (name, thing, (p, yaw)) in numbered(lamps) {
        entities.push(stand.thing(&format!("{rel}/{name}"), thing, p, yaw));
    }
    stand.finish(entities, spots, Vec::new())
}
