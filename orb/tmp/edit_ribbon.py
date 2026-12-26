import re
# --- og-env channel
p='crates/og-env/src/river/channel.rs'; s=open(p).read()
s=s.replace('''    fn stencil(&self, p: Vec2) -> [(usize, f32, Vec2); 4] {
        let g = (p - self.first) / self.spacing;
        let base = g.floor();
        let f = g - base;
        std::array::from_fn(|k| {
            let (x, y) = (k % 2, k / 2);
            let wx = [1.0 - f.x, f.x][x];
            let wy = [1.0 - f.y, f.y][y];
            let i = (base.y as usize + y) * self.columns + base.x as usize + x;
''','''    /// The first of the four cells about `p` and how far `p` is past its
    /// middle, in cells.
    pub(super) fn among(&self, p: Vec2) -> (usize, Vec2) {
        let g = (p - self.first) / self.spacing;
        let base = g.floor();
        (base.y as usize * self.columns + base.x as usize, g - base)
    }

    fn stencil(&self, (first, f): (usize, Vec2)) -> [(usize, f32, Vec2); 4] {
        std::array::from_fn(|k| {
            let (x, y) = (k % 2, k / 2);
            let wx = [1.0 - f.x, f.x][x];
            let wy = [1.0 - f.y, f.y][y];
            let i = first + y * self.columns + x;
''')
s=s.replace("let mut stencil = self.stencil(p);","let mut stencil = self.stencil(self.among(p));")
s=s.replace('''    pub fn sample(&self, p: Vec2, datum: f32, water: &mut RiverPoint) {''','''    /// What cell `i` reads as, None outside the channel.
    pub(super) fn reading(&self, i: usize) -> Option<Reading> {
        let &Some(depth) = self.initial_depth.get(i)? else {
            return None;
        };
        let cell = self.water(i);
        Some(Reading {
            bed: cell.bed,
            depth: cell.depth,
            velocity: cell.velocity(),
            // Terrain channels solve the entire stage. Adding only a
            // depth correction to the analytic centreline reintroduces
            // its straight steps between cells, even in a level pool.
            rise: if self.terrain {
                self.stage(i)
            } else {
                Some(cell.depth - depth)
            },
        })
    }

    /// What every cell reads as.
    pub(super) fn readings(&self) -> Vec<Option<Reading>> {
        (0..self.grid.cells.len()).map(|i| self.reading(i)).collect()
    }

    /// The solved water at `among` ([`Channel::among`]) put into `water`,
    /// the course's there, the cells read by `read`.
    pub(super) fn sample(
        &self,
        among: (usize, Vec2),
        read: impl Fn(usize) -> Option<Reading>,
        datum: f32,
        water: &mut RiverPoint,
    ) {''')
a=s.index("        for (i, w, grad) in self.stencil(p) {\n            if let Some(&Some(depth))"); b=s.index("        if self.terrain && weight == 0.0 {")
s=s[:a]+'''        for (i, w, grad) in self.stencil(among) {
            let Some(cell) = read(i) else { continue };
            total += w;
            ground += w * cell.bed;
            column += w * cell.depth;
            velocity += w * cell.velocity;
            let Some(dh) = cell.rise else { continue };
            grad_weight += grad;
            grad_rise += grad * dh;
            weight += w;
            rise += w * dh;
        }
'''+s[b:]
s=s.replace('''pub(super) fn solve(river: &River''','''/// One cell as the water over it is read.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reading {
    bed: f32,
    depth: f32,
    velocity: Vec2,
    /// The surface over the reach's datum on terrain, elsewhere over the
    /// course's own. None on ground with no water near.
    rise: Option<f32>,
}

pub(super) fn solve(river: &River''',1)
open(p,'w').write(s)
# --- og-env river
p='crates/og-env/src/river.rs'; s=open(p).read()
a=s.index("    /// Sample a known reach. A waterfall can have"); b=s.index("    fn project(&self, p: Vec2")
s=s[:a]+'''    /// Sample a known reach. A waterfall can have several surfaces at the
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

    /// The water as it stands, to be read at many places.
    pub fn surface(&self) -> Surface<'_> {
        Surface {
            river: self,
            cells: self.channels.iter().map(|c| c.readings()).collect(),
        }
    }

    fn read(
        &self,
        place: &Place,
        read: impl Fn(usize, usize) -> Option<channel::Reading>,
    ) -> RiverPoint {
        let mut point = place.course;
        if let Some((c, among)) = place.cells {
            let channel = &self.channels[c];
            let datum = self.points[channel.segments.start].y;
            channel.sample(among, |i| read(c, i), datum, &mut point);
        }
        point
    }

'''+s[b:]
s=s.replace('''/// How much of the mid-stream speed the current keeps''','''/// A point of a river's course ([`River::place`]).
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// The river there as its course gives it.
    course: RiverPoint,
    /// The channel solved there and where among its cells.
    cells: Option<(usize, (usize, Vec2))>,
}

/// A river's water at one tick, each cell of it read once
/// ([`River::surface`]).
pub struct Surface<'a> {
    river: &'a River,
    cells: Vec<Vec<Option<channel::Reading>>>,
}

impl Surface<'_> {
    /// The river at `place`, as [`River::on_reach`] gives it.
    pub fn at(&self, place: &Place) -> RiverPoint {
        self.river
            .read(place, |c, i| self.cells[c].get(i).copied().flatten())
    }
}

/// How much of the mid-stream speed the current keeps''',1)
open(p,'w').write(s)
# --- render
p='crates/og-render/src/systems/water/river.rs'; s=open(p).read()
s=s.replace("use og_env::river::River;","use og_env::river::{Place, River};")
s=s.replace('''struct Ribbon {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    flow: Vec<[u16; 4]>,
}
''','''/// The ribbon along a course before any water is in it: what a tick leaves
/// as it is.
struct Sweep {
    course: Course,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    /// Where each vertex reads the water: None on the skirts and off the
    /// channel.
    places: Vec<Option<Place>>,
    reaches: Vec<Reach>,
}

/// A reach's first vertex and row, the last row's end and the river's
/// segments it lies on.
struct Reach {
    base: usize,
    rows: Range<usize>,
    segments: Range<usize>,
}

struct Ribbon {
    vertices: Vec<Vertex>,
    flow: Vec<[u16; 4]>,
}
''')
s=s.replace("use std::sync::Arc;\n","use std::ops::Range;\nuse std::sync::Arc;\n",1)
a=s.index("/// The surface of `course` on `river`: per reach"); b=s.index("// The sweep can extend past the hydraulic section")
body=s[a:b]
i=body.index("        let line = Line::from_stations("); j=body.index("        let base = vertices.len() as u32;")
sweepmid=body[i:j].replace("course.station[to - 1].1 < 1.0","course.station[to - 1].1 < 1.0")
new='''/// `course` swept over `river`: per reach a level section the river's
/// waterline across (u 0 at the left bank, 1 at the right), its v each
/// point's flow-map row over the last row, and a skirt either side sloping
/// down under the bank, so the water's edge is where the bank rises through
/// it and never a line lying on ground at the water's height. A reach ending
/// where a curtain takes it narrows over its last width until its skirt
/// meets the curtain's edges: there is no bank there to hide it.
fn sweep(river: &River, course: Course) -> Sweep {
    let n = course.points.len();
    let last_row = (n.max(2) - 1) as f64;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut places = Vec::new();
    let mut reaches = Vec::new();
    let u: Vec<_> = std::iter::once(-0.15)
        .chain((0..ACROSS).map(|k| k as f32 / (ACROSS - 1) as f32))
        .chain([1.15])
        .collect();
    let ends: Vec<usize> = course.reaches.iter().skip(1).copied().chain([n]).collect();
    for (&from, &to) in course.reaches.iter().zip(&ends) {
'''+sweepmid+'''        let base = vertices.len();
        let (seg, t) = course.station[from];
        let segments = (seg + usize::from(t == 1.0))..course.station[to - 1].0 + 1;
        // Sample the actual section after the sweep has clipped its inner
        // bank. Coincident vertices at a bend must carry the same current.
        for (j, p) in mesh.positions.as_chunks::<3>().0.iter().enumerate() {
            let p = Vec3::from(*p);
            let (row, k) = (from + j / SECTION, j % SECTION);
            // At a lip it runs to, a hair short of it, so on the reach.
            let at = p.xz()
                - if course.ends_at_lip(row, to) {
                    0.001 * course.forward(row)
                } else {
                    Vec2::ZERO
                };
            places.push(
                (1..=ACROSS as usize)
                    .contains(&k)
                    .then(|| river.place(at, segments.clone()))
                    .flatten(),
            );
            vertices.push(vertex(
                p,
                Vec3::from_slice(&mesh.normals[3 * j..]),
                Vec2::from_slice(&mesh.uvs[2 * j..]),
            ));
        }
        indices.extend(mesh.indices.iter().map(|i| i + base as u32));
        reaches.push(Reach {
            base,
            rows: from..to,
            segments,
        });
    }
    Sweep {
        course,
        vertices,
        indices,
        places,
        reaches,
    }
}

/// `sweep` with the water of `river` in it: at the water's height, and what
/// the surface reads of its flow.
fn ribbon(river: &River, sweep: &Sweep) -> Ribbon {
    let course = &sweep.course;
    let mut vertices = sweep.vertices.clone();
    let mut flow = vec![[0; 4]; ACROSS as usize * course.points.len().max(1)];
    let top = river.top_speed().max(1.0);
    let depth = deepest(river);
    let surface = river.surface();
    let ends = sweep.reaches.iter().skip(1).map(|r| r.base);
    for (reach, end) in sweep.reaches.iter().zip(ends.chain([vertices.len()])) {
        let Range { start: from, end: to } = reach.rows;
        let beside = |p| {
            river
                .place(p, reach.segments.clone())
                .map(|place| surface.at(&place))
                .filter(|water| water.dry.is_none())
        };
        let places = sweep.places[reach.base..end].chunks_exact(SECTION);
        let rows = vertices[reach.base..end].chunks_exact_mut(SECTION);
        for (i, (row, places)) in (from..).zip(rows.zip(places)) {
            let mut sampled = [false; SECTION];
            let mut ground = [None; SECTION];
            // At a lip it runs to, it draws down onto the water that leaves.
            let lip = course.ends_at_lip(i, to);
            for (k, (vertex, place)) in row.iter_mut().zip(places).enumerate() {
                let water = place.as_ref().map(|place| surface.at(place));
                ground[k] = water.and_then(|water| water.dry);
                if let Some(water) = water.filter(|water| water.dry.is_none()) {
                    sampled[k] = true;
                    vertex.position[1] = if lip {
                        super::fall::brink_level(&water)
                    } else {
                        water.level
                    };
                    // A station on a pool lip inherits whichever segment won
                    // the projection tie. Average the longitudinal grade over
                    // a water depth instead, keeping the bend's transverse tilt.
                    let run = (water.depth * 0.5).clamp(0.12, 0.6);
                    let offset = water.tangent * run;
                    let mut slope = water.slope;
                    let p = Vec3::from(vertex.position).xz();
                    if let (Some(before), Some(after)) = (beside(p - offset), beside(p + offset)) {
                        let grade = (after.level - before.level) / (2. * run);
                        slope += water.tangent * (grade - slope.dot(water.tangent));
                    }
                    vertex.normal = Vec3::new(-slope.x, 1.0, -slope.y).normalize().to_array();
                    let v = water.velocity / top;
                    // Head lost across a chute feeds the same whitewater field
                    // as supercritical flow, even when both pools run slowly.
                    // Over one depth, the lost potential energy adds twice
                    // the downhill grade to the squared Froude number.
                    let grade = -slope.dot(water.velocity.normalize_or_zero());
                    let breaking = ((grade - 0.04).max(0.) * 2.).sqrt().min(1.);
                    let white = course.at(river.white(), i).max(breaking)
                        * (1.0 - water.across * water.across);
                    flow[i * ACROSS as usize + k - 1] =
                        [v.x, v.y, white, water.depth / depth].map(og_core::half::f32_to_f16);
                } else if let Some(ground) = ground[k] {
                    vertex.position[1] = ground - SKIRT_DEPTH;
                }
            }
            extend_banks(row, &sampled, &ground, lip);
        }
        // Behind a fall's foot the pool stands as it does there, still.
        if course.station[from].1 == 1.0 {
            let (behind, rest) = vertices[reach.base..].split_at_mut(SECTION);
            for (v, foot) in behind.iter_mut().zip(rest) {
                v.position[1] = foot.position[1];
                v.normal = foot.normal;
            }
            let across = ACROSS as usize;
            for k in from * across..(from + 1) * across {
                let [_, _, white, depth] = flow[k + across];
                flow[k] = [0, 0, white, depth];
            }
        }
    }
    Ribbon { vertices, flow }
}

'''
s=s[:a]+new+s[b:]
s=s.replace('''    /// The course's direction (xz, unit) at point''','''    /// Whether point `i` is the lip a reach ending before point `to` runs to.
    fn ends_at_lip(&self, i: usize, to: usize) -> bool {
        to < self.points.len() && i == to - 1 && self.station[i].1 == 1.0
    }

    /// The course's direction (xz, unit) at point''',1)
s=s.replace('''pub(crate) const ACROSS: u32 = 16;
''','''pub(crate) const ACROSS: u32 = 16;
/// The vertices across it: one a texel and a skirt's edge either side.
const SECTION: usize = ACROSS as usize + 2;
''',1)
# RiverMesh
s=s.replace('''        let sampled = Course::of(&course, fluid);
        let Ribbon {
            vertices,
            indices,
            flow,
        } = ribbon(&course, &sampled);
        let rows = sampled.points.len().max(1) as u32;
''','''        let sweep = sweep(&course, Course::of(&course, fluid));
        let Ribbon { vertices, flow } = ribbon(&course, &sweep);
        let rows = sweep.course.points.len().max(1) as u32;
''')
s=s.replace("buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX)","buffer(\n                bytemuck::cast_slice(&sweep.indices),\n                wgpu::BufferUsages::INDEX,\n            )").replace("count: indices.len() as u32","count: sweep.indices.len() as u32")
s=s.replace('''            flow_size: [ACROSS, rows],
            course,
''','''            flow_size: [ACROSS, rows],
            sweep,
            course,
''')
s=s.replace('''    pub course: Arc<River>,
    /// Whether its falls''','''    pub course: Arc<River>,
    sweep: Sweep,
    /// Whether its falls''')
s=s.replace("let data = ribbon(course, &Course::of(course, self.fluid));","let data = ribbon(course, &self.sweep);")
# tests
s=s.replace('''    let course = Course::of(&river, false);
    assert_eq!(course.reaches.len(), 2);
    let mesh = ribbon(&river, &course);
''','''    let sweep = sweep(&river, Course::of(&river, false));
    let course = &sweep.course;
    assert_eq!(course.reaches.len(), 2);
    let mesh = ribbon(&river, &sweep);
''')
s=s.replace('''    let course = Course::of(&river, false);
    let mesh = ribbon(&river, &course);
    let row''','''    let sweep = sweep(&river, Course::of(&river, false));
    let course = &sweep.course;
    let mesh = ribbon(&river, &sweep);
    let row''')
s=s.replace("ribbon(&river, &Course::of(&river, false))","ribbon(&river, &sweep(&river, Course::of(&river, false)))")
# probe
s=s.replace("let out = bytes(&ribbon(&river, &Course::of(&river, fluid)));","let sw = SW.with_borrow_mut(|m| m.take().unwrap_or_else(|| sweep(&river, Course::of(&river, fluid)))); let out = bytes(&ribbon(&river, &sw), &sw); SW.set(Some(sw));")
s=s.replace("for fluid in [false, true] {\n","for fluid in [false, true] { SW.set(None);\n",1)
s=s.replace("    fn bytes(r: &Ribbon)","    thread_local!(static SW: std::cell::RefCell<Option<Sweep>> = const { std::cell::RefCell::new(None) });\n    fn bytes(r: &Ribbon, sw: &Sweep)").replace("cast_slice(&r.indices)","cast_slice(&sw.indices)")
s=s.replace("let course = Course::of(&river, true);\n            let n","let course = sweep(&river, Course::of(&river, true));\n            let n")
s=s.replace("black_box(Course::of(&river, true)); });","black_box(sweep(&river, Course::of(&river, true))); });")
open(p,'w').write(s)
