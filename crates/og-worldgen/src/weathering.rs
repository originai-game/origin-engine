//! How a surface ages in the open: what sun and rain reach each place of a
//! mesh, where the water it catches runs and drips, and how far that has
//! faded, rusted, stained and overgrown it after so many years.
//!
//! Weather reaches a place along rays: the sun's over the year at its
//! latitude, the rain's as the wind slants it and the open sky's. Caught
//! water runs down the mesh from vertex to vertex, by priority flood
//! (Barnes et al. 2014) so a level top sheds over its rim, and falls from
//! what hangs over to what lies below. Each change then draws near its end
//! by halves, at a pace set by what it feeds on.

use crate::solid::Solid;
use og_core::glam::{Vec2, Vec3};
use og_core::math::{exp, pow, smoothstep};
use og_core::noise::perlin3;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// A surface: vertices of the caller's own, split where it is creased.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub triangles: Vec<[u32; 3]>,
    /// Years ago each vertex came into the open.
    pub bared: Vec<f32>,
    /// The water that comes out of the surface at each vertex, by how many
    /// square metres in the rain would catch it; empty: none does.
    pub springs: Vec<f32>,
}

/// What sheltered the surface until `gone` years ago (0: it still does).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelter {
    pub corners: Vec<[Vec3; 3]>,
    pub gone: f32,
}

/// The place's climate, how long it has worked and how fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weathering {
    pub seed: u32,
    pub years: f32,
    /// Degrees north, and the heading the sun rises at (og.DayNight's).
    pub latitude: f32,
    pub azimuth: f32,
    /// How wet the climate is, 0 to 1.
    pub rain: f32,
    /// How far rain drifts along x and z for each metre it falls.
    pub slant: Vec2,
    /// The ground's height and how far up from it rain splashes.
    pub ground: f32,
    pub splash: f32,
    /// Years until each is half done where it goes fastest; 0: never.
    pub fade: f32,
    pub rust: f32,
    pub stain: f32,
    pub moss: f32,
    /// How much of it moss covers in the end where it is dampest, lit and out
    /// of the sun, 0 to 1; less elsewhere, however long it stands.
    pub moss_cover: f32,
    /// How large its patches are and how far they part, 0 to 1.
    pub patch: f32,
    pub patchiness: f32,
}

/// What reaches each vertex today and what it has done, all 0 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weathered {
    pub sun: Vec<f32>,
    pub rain: Vec<f32>,
    pub runoff: Vec<f32>,
    /// What runs from its springs alone, rain or none.
    pub wet: Vec<f32>,
    pub damp: Vec<f32>,
    pub fade: Vec<f32>,
    pub rust: Vec<f32>,
    pub stain: Vec<f32>,
    pub moss: Vec<f32>,
}

/// The most vertices of a surface, split or not.
pub const VERTICES: usize = 1 << 22;
/// The most of its places [`weather`] looks out from, some eighty rays each.
pub const VIEWS: usize = 1 << 20;
/// How far off the surface a ray starts (m).
const OFF: f32 = 0.004;
/// How well a place suits moss, of the best there is, for half the cover it
/// has there.
const SUITS: f32 = 0.25;
/// Vertices a task takes.
const GRAIN: usize = 256;
/// A face looking down further than this sheds no water along it.
const UNDER: f32 = -0.5;

impl Surface {
    /// Cuts its faces along the planes of a grid `step` wide from the
    /// world's zero. Where an edge is cut depends on its ends alone, so the
    /// two sides of a crease are cut alike and no seam opens. `None` past
    /// [`VERTICES`].
    pub fn split(mut self, step: f32) -> Option<Surface> {
        let area = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|v| self.positions[v as usize]);
            0.5 * f64::from((b - a).cross(c - a).length())
        };
        // A cell of the grid holds at most 1.3 of its sides' area of a plane.
        let cells = self.triangles.iter().map(area).sum::<f64>()
            / (1.3 * f64::from(step) * f64::from(step));
        if cells > VERTICES as f64 {
            return None;
        }
        let mut faces: Vec<Vec<u32>> = self.triangles.iter().map(|t| t.to_vec()).collect();
        for axis in 0..3 {
            let mut cuts: BTreeMap<[u32; 2], u32> = BTreeMap::new();
            let mut all = Vec::with_capacity(faces.len());
            for mut face in faces {
                let along = |s: &Surface, v: u32| s.positions[v as usize][axis];
                let ends = |s: &Surface| {
                    let along = face.iter().map(|&v| along(s, v));
                    along.fold([f32::MAX, f32::MIN], |[lo, hi], v| [lo.min(v), hi.max(v)])
                };
                let [lo, hi] = ends(&self);
                let mut n = (f64::from(lo) / f64::from(step)).floor() + 1.0;
                while n * f64::from(step) < f64::from(hi) {
                    let plane = (n * f64::from(step)) as f32;
                    n += 1.0;
                    // A corner next to the plane is on it, or a sliver is
                    // left between them.
                    let side = |s: &Surface, v: u32| {
                        let off = along(s, v) - plane;
                        if off.abs() < 0.1 * step { 0.0 } else { off }
                    };
                    let has = |want: fn(&f32) -> bool, s: &Surface| {
                        face.iter().map(|&v| side(s, v)).any(|d| want(&d))
                    };
                    if !has(|d| *d > 0.0, &self) {
                        break;
                    }
                    if !has(|d| *d < 0.0, &self) {
                        continue;
                    }
                    let (mut under, mut over) = (Vec::new(), Vec::new());
                    for (k, &a) in face.iter().enumerate() {
                        let b = face[(k + 1) % face.len()];
                        let (from, to) = (side(&self, a), side(&self, b));
                        if from <= 0.0 {
                            under.push(a);
                        }
                        if from >= 0.0 {
                            over.push(a);
                        }
                        if from * to < 0.0 {
                            let cut = *(cuts.entry([a.min(b), a.max(b)]))
                                .or_insert_with(|| self.cut(a, b, axis, plane));
                            under.push(cut);
                            over.push(cut);
                        }
                    }
                    if self.positions.len() > VERTICES {
                        return None;
                    }
                    all.push(under);
                    face = over;
                }
                all.push(face);
            }
            faces = all;
        }
        self.triangles = faces.iter().flat_map(|f| self.fill(f)).collect();
        Some(self)
    }

    /// A new vertex where the edge between two crosses a plane.
    fn cut(&mut self, a: u32, b: u32, axis: usize, plane: f32) -> u32 {
        let at = |v: u32| self.positions[v as usize].to_array();
        // Reckoned the same way round from either side.
        let (a, b) = if at(a).map(f32::to_bits) < at(b).map(f32::to_bits) {
            (a as usize, b as usize)
        } else {
            (b as usize, a as usize)
        };
        let (p, q) = (self.positions[a], self.positions[b]);
        let t = (plane - p[axis]) / (q[axis] - p[axis]);
        let mut at = p.lerp(q, t);
        at[axis] = plane;
        self.positions.push(at);
        let normal = self.normals[a].lerp(self.normals[b], t);
        self.normals.push(normal.normalize_or(self.normals[a]));
        self.uvs.push(self.uvs[a].lerp(self.uvs[b], t));
        (self.bared).push(self.bared[a] + (self.bared[b] - self.bared[a]) * t);
        self.positions.len() as u32 - 1
    }

    /// The triangles of a convex face whose thinnest is the fullest: some of
    /// its corners lie on a line, so a fan would leave empty ones.
    fn fill(&self, face: &[u32]) -> Vec<[u32; 3]> {
        let n = face.len();
        let full = |i: usize, j: usize, k: usize| {
            let [a, b, c] = [i, j, k].map(|k| self.positions[face[k] as usize]);
            let long = (a.distance_squared(b))
                .max(b.distance_squared(c))
                .max(c.distance_squared(a));
            (b - a).cross(c - a).length() / long.max(f32::MIN_POSITIVE)
        };
        // For each run of corners, its thinnest at best and the corner that
        // splits it.
        let mut best = vec![(f32::MAX, 0); n * n];
        for run in 2..n {
            for i in 0..n - run {
                let k = i + run;
                best[i * n + k] = (i + 1..k)
                    .map(|j| {
                        let sides = best[i * n + j].0.min(best[j * n + k].0);
                        (sides.min(full(i, j, k)), j)
                    })
                    .fold((-1.0, 0), |a, b| if b.0 > a.0 { b } else { a });
            }
        }
        let mut all = Vec::with_capacity(n.saturating_sub(2));
        let mut left = vec![(0, n - 1)];
        while let Some((i, k)) = left.pop() {
            if k - i >= 2 {
                let j = best[i * n + k].1;
                all.push([face[i], face[j], face[k]]);
                left.extend([(j, k), (i, j)]);
            }
        }
        all
    }
}

/// The sun's places over a year and what each weighs: its light after the
/// air it has come through, at every hour of four days a season apart.
fn suns(w: &Weathering) -> Vec<(Vec3, f32)> {
    let turn = og_core::math::quat_from_axis_angle(Vec3::Y, (w.azimuth - 90.0).to_radians());
    let mut all = Vec::new();
    for day in [79.0, 172.0, 265.0, 355.0] {
        let declination = og_env::season::declination(day);
        for hour in 0..24 {
            let [east, up, south] = og_env::season::sun(w.latitude, declination, hour as f32 + 0.5);
            if up > 0.02 {
                let way = turn * Vec3::new(east, up, -south);
                all.push((way.normalize_or(Vec3::Y), exp(-0.14 / up)));
            }
        }
    }
    all
}

/// The rain's ways up from the ground: as the wind slants it, and gusts to
/// every side of that.
fn rains(w: &Weathering) -> [Vec3; 5] {
    [[0.0, 0.0], [0.2, 0.0], [-0.2, 0.0], [0.0, 0.2], [0.0, -0.2]]
        .map(|[x, z]| Vec3::new(x - w.slant.x, 1.0, z - w.slant.y).normalize())
}

/// Twelve ways spread evenly over the sky.
fn skies() -> [Vec3; 12] {
    std::array::from_fn(|k| {
        let up = (k as f32 + 0.5) / 12.0;
        let (s, c) = og_core::math::sin_cos(2.399_963_2 * k as f32);
        let out = (1.0 - up * up).sqrt();
        Vec3::new(out * c, up, out * s)
    })
}

/// Members of `keys` that are alike: each one's group, and the first member
/// of each group, both in the order they first appear.
fn alike<K: Ord>(keys: &[K]) -> (Vec<usize>, Vec<usize>) {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_unstable_by(|&a, &b| keys[a].cmp(&keys[b]).then(a.cmp(&b)));
    // The first of its group, until the groups are numbered.
    let mut group = vec![0; keys.len()];
    for run in order.chunk_by(|&a, &b| keys[a] == keys[b]) {
        for &k in run {
            group[k] = run[0];
        }
    }
    let mut first = Vec::new();
    for k in 0..keys.len() {
        group[k] = if group[k] == k {
            first.push(k);
            first.len() - 1
        } else {
            group[group[k]]
        };
    }
    (group, first)
}

fn place(p: Vec3) -> [u32; 3] {
    p.to_array().map(|v| (v + 0.0).to_bits())
}

/// What the surface looks out from. Vertices at one place that face within
/// two degrees of each other, as those of faces that meet there do, share a
/// view: they see the same.
struct Views {
    of: Vec<usize>,
    /// A vertex of each.
    from: Vec<usize>,
}

fn views(s: &Surface) -> Views {
    let keys: Vec<_> = (s.positions.iter().zip(&s.normals))
        .map(|(&p, n)| (place(p), n.to_array().map(|v| (32.0 * v).round() as i8)))
        .collect();
    let (of, from) = alike(&keys);
    Views { of, from }
}

/// The mesh as water sees it: one node a place, whatever its vertices.
struct Slopes {
    node: Vec<usize>,
    at: Vec<Vec3>,
    /// The nodes water can run to from each.
    next: Vec<Vec<u32>>,
    /// Nodes from the lowest up, each after all it runs to.
    order: Vec<u32>,
    /// Where each sheds, and how much of it there; none: it drips.
    to: Vec<Vec<(u32, f32)>>,
    /// The way out of the surface, level, for what drips.
    out: Vec<Vec3>,
    area: Vec<f32>,
    /// How far it stands out as an arris, 0 to 1.
    arris: Vec<f32>,
    /// Whether water leaves it for what stands against the surface here.
    dams: Vec<bool>,
}

/// Where a drop starts its fall: clear of the surface, `up` from its edge.
fn beside(at: Vec3, out: Vec3, up: f32) -> Vec3 {
    at + 0.02 * out + Vec3::Y * up
}

/// Whether `from` lies inside a solid, as a wall does behind the slab set
/// against it: the ways out about `normal` all meet a face from behind.
fn buried(own: &Solid, s: &Surface, from: Vec3, normal: Vec3) -> bool {
    let side = normal.any_orthonormal_vector();
    [normal, normal + 0.7 * side, normal - 0.7 * side]
        .iter()
        .all(|&way| {
            own.hit(from, way, false).is_some_and(|(_, t, _)| {
                let [a, b, c] = s.triangles[t as usize].map(|v| s.positions[v as usize]);
                (b - a).cross(c - a).dot(way) > 0.0
            })
        })
}

/// What meets at an edge: each face's way out and its corner off the edge,
/// and whether water runs along one of them.
#[derive(Default)]
struct Sides {
    faces: Vec<(Vec3, Vec3)>,
    runs: bool,
}

fn slopes(s: &Surface, views: &Views) -> Slopes {
    let own = Solid::new(
        (s.triangles.iter())
            .map(|t| t.map(|v| s.positions[v as usize]))
            .collect(),
    );
    let inside = og_lanes::map(og_lanes::Site::Worldgen, &views.from, GRAIN, |&v| {
        buried(&own, s, s.positions[v] + OFF * s.normals[v], s.normals[v])
    });
    let places: Vec<_> = s.positions.iter().map(|&p| place(p)).collect();
    let (node, first) = alike(&places);
    let at: Vec<Vec3> = first.iter().map(|&v| s.positions[v]).collect();
    let count = at.len();
    let mut covered = vec![true; count];
    for (&v, &inside) in views.from.iter().zip(&inside) {
        covered[node[v]] &= inside;
    }
    let mut dams = vec![false; count];
    let mut area = vec![0.0f32; count];
    let mut out = vec![Vec3::ZERO; count];
    let mut edges: BTreeMap<[u32; 2], Sides> = BTreeMap::new();
    for t in &s.triangles {
        let n = t.map(|v| node[v as usize]);
        let [a, b, c] = n.map(|k| at[k]);
        let cross = (b - a).cross(c - a);
        let (size, normal) = (0.5 * cross.length(), cross.normalize_or_zero());
        for k in 0..3 {
            area[n[k]] += size / 3.0;
            out[n[k]] += cross.with_y(0.0);
            let (i, j) = (n[k] as u32, n[(k + 1) % 3] as u32);
            if i != j {
                let on = edges.entry([i.min(j), i.max(j)]).or_default();
                on.faces.push((normal, at[n[(k + 2) % 3]]));
                on.runs |= normal.y > UNDER;
            }
        }
    }
    let mut next = vec![Vec::new(); count];
    // Water leaves the surface where it ends or turns under.
    let mut lip = vec![false; count];
    let mut arris = vec![0.0f32; count];
    for (&[i, j], Sides { faces, runs }) in &edges {
        let ends = [i as usize, j as usize];
        // What stands against the surface takes its water.
        if covered[ends[0]] != covered[ends[1]] {
            let (dry, wet) = if covered[ends[0]] { (0, 1) } else { (1, 0) };
            let (dry, wet) = (ends[dry], ends[wet]);
            let out = out[wet].normalize_or_zero();
            let from = beside(at[wet], out, OFF);
            // Not where the surface is itself set against something, nor
            // where it goes on beside it, as a slope does round a post.
            let lands = |(_, t, _): (f32, u32, [f32; 2])| {
                !s.triangles[t as usize]
                    .iter()
                    .any(|&v| node[v as usize] == wet)
            };
            if at[dry].y < at[wet].y
                && !buried(&own, s, from, out)
                && own.hit(from, Vec3::NEG_Y, false).is_none_or(lands)
            {
                dams[wet] = true;
                lip[wet] = true;
            }
        } else if *runs {
            next[ends[0]].push(j);
            next[ends[1]].push(i);
        }
        if !*runs || faces.len() == 1 {
            for k in ends {
                lip[k] = true;
            }
        }
        if let [(a, _), (b, off)] = faces[..] {
            // It stands out where the other face falls away behind this one.
            if a.dot(off - at[ends[0]]) < 0.0 {
                let sharp = (1.0 - a.dot(b)).clamp(0.0, 1.0);
                for k in ends {
                    arris[k] = arris[k].max(sharp);
                }
            }
        }
    }
    // The flood rises from wherever water leaves the surface or can go no
    // lower; what it reaches runs back the way it came.
    let mut group: Vec<u32> = (0..count as u32).collect();
    fn root(group: &mut [u32], mut k: u32) -> u32 {
        while group[k as usize] != k {
            group[k as usize] = group[group[k as usize] as usize];
            k = group[k as usize];
        }
        k
    }
    for (i, on) in next.iter().enumerate() {
        for &j in on {
            let (a, b) = (root(&mut group, i as u32), root(&mut group, j));
            group[a.max(b) as usize] = a.min(b);
        }
    }
    let mut lowest: BTreeMap<u32, u32> = BTreeMap::new();
    for k in 0..count as u32 {
        let of = root(&mut group, k);
        let low = lowest.entry(of).or_insert(k);
        if at[k as usize].y < at[*low as usize].y {
            *low = k;
        }
    }
    let falls = |i: usize| next[i].iter().any(|&j| at[j as usize].y < at[i].y - 1e-5);
    let mut heap = BinaryHeap::new();
    let mut level = vec![f32::MAX; count];
    let mut back: Vec<Option<u32>> = vec![None; count];
    let mut seen = vec![false; count];
    let mut turn = 0u32;
    // Heights in a heap: floats ordered as `total_cmp` orders them.
    let bits = |y: f32| {
        let b = y.to_bits() as i32;
        b ^ (((b >> 31) as u32) >> 1) as i32
    };
    for k in 0..count {
        if lip[k] && !falls(k) {
            seen[k] = true;
        }
    }
    for &k in lowest.values() {
        seen[k as usize] = true;
    }
    for k in 0..count {
        if seen[k] {
            level[k] = at[k].y;
            heap.push(Reverse((bits(level[k]), turn, k as u32)));
            turn += 1;
        }
    }
    let mut order = Vec::with_capacity(count);
    while let Some(Reverse((_, _, k))) = heap.pop() {
        order.push(k);
        for &j in &next[k as usize] {
            let j = j as usize;
            if !seen[j] {
                seen[j] = true;
                level[j] = at[j].y.max(level[k as usize]);
                back[j] = Some(k);
                heap.push(Reverse((bits(level[j]), turn, j as u32)));
                turn += 1;
            }
        }
    }
    let to = (0..count)
        .map(|i| {
            // Most of it takes the steepest way.
            let mut ways: Vec<(u32, f32)> = (next[i].iter())
                .filter_map(|&j| {
                    let drop = level[i] - level[j as usize];
                    let steep = drop / at[i].distance(at[j as usize]).max(1e-6);
                    (steep > 1e-4).then_some((j, steep * steep * steep * steep))
                })
                .collect();
            let sum: f32 = ways.iter().map(|w| w.1).sum();
            if sum > 0.0 {
                for way in &mut ways {
                    way.1 /= sum;
                }
                ways
            } else {
                back[i].map(|j| (j, 1.0)).into_iter().collect()
            }
        })
        .collect();
    Slopes {
        node,
        at,
        next,
        order,
        to,
        out: out.into_iter().map(Vec3::normalize_or_zero).collect(),
        area,
        arris,
        dams,
    }
}

/// What reaches each vertex while the same things stand round it.
struct Reach {
    sun: Vec<f32>,
    rain: Vec<f32>,
    sky: Vec<f32>,
    runoff: Vec<f32>,
    wet: Vec<f32>,
}

fn reach(
    s: &Surface,
    views: &Views,
    slopes: &Slopes,
    w: &Weathering,
    shelters: &[&Shelter],
) -> Reach {
    let own = |t: &[u32; 3]| t.map(|v| s.positions[v as usize]);
    let mut corners: Vec<[Vec3; 3]> = s.triangles.iter().map(own).collect();
    corners.extend(shelters.iter().flat_map(|s| &s.corners));
    let blocks = Solid::new(corners);
    let (suns, rains, skies) = (suns(w), rains(w), skies());
    // The year's sun on open level ground.
    let full: f32 = suns.iter().map(|(way, light)| way.y * light).sum();
    let felt = og_lanes::map(og_lanes::Site::Worldgen, &views.from, GRAIN, |&v| {
        let normal = s.normals[v];
        let from = s.positions[v] + OFF * normal;
        let lit = |way: Vec3| {
            let facing = normal.dot(way);
            if facing > 1e-3 && blocks.open(from, way) {
                facing
            } else {
                0.0
            }
        };
        let sun: f32 = suns.iter().map(|&(way, light)| light * lit(way)).sum();
        let rain: f32 = rains.iter().map(|&way| lit(way)).sum();
        let sky = skies.iter().filter(|&&way| lit(way) > 0.0).count();
        [
            (sun / full.max(1e-6)).min(1.0),
            rain / rains.len() as f32,
            sky as f32 / skies.len() as f32,
        ]
    });
    let mut caught = vec![0.0f32; slopes.at.len()];
    for t in &s.triangles {
        let [a, b, c] = own(t);
        let size = 0.5 * (b - a).cross(c - a).length() / 3.0;
        for &v in t {
            caught[slopes.node[v as usize]] += size * felt[views.of[v as usize]][1];
        }
    }
    // By how many metres of wet slope drain through each metre across it.
    let ran = |caught: Vec<f32>| -> Vec<f32> {
        let flow = drain(s, slopes, &blocks, caught);
        let ran: Vec<f32> = (0..slopes.at.len())
            .map(|k| 1.0 - exp(-flow[k] / slopes.area[k].max(1e-8).sqrt()))
            .collect();
        // What runs a vertex wide spreads as it goes.
        let spread = |k: usize| {
            let near = &slopes.next[k];
            let sum: f32 = near.iter().map(|&j| ran[j as usize]).sum();
            0.5 * ran[k] + 0.5 * sum / near.len().max(1) as f32
        };
        let spread: Vec<f32> = (0..slopes.at.len()).map(spread).collect();
        slopes.node.iter().map(|&k| spread[k]).collect()
    };
    let mut springs = vec![0.0f32; slopes.at.len()];
    for (&k, water) in slopes.node.iter().zip(&s.springs) {
        springs[k] += water;
        caught[k] += water;
    }
    Reach {
        sun: views.of.iter().map(|&k| felt[k][0]).collect(),
        rain: views.of.iter().map(|&k| felt[k][1]).collect(),
        sky: views.of.iter().map(|&k| felt[k][2]).collect(),
        runoff: ran(caught),
        wet: if s.springs.is_empty() {
            vec![0.0; s.positions.len()]
        } else {
            ran(springs)
        },
    }
}

/// The water that runs over each node of what they have `caught`: downhill,
/// and then again for what has dripped from there.
fn drain(s: &Surface, slopes: &Slopes, blocks: &Solid, mut caught: Vec<f32>) -> Vec<f32> {
    let mut flow = vec![0.0f32; slopes.at.len()];
    for _ in 0..4 {
        let mut fell = vec![0.0f32; slopes.at.len()];
        for &k in slopes.order.iter().rev() {
            let k = k as usize;
            let here = caught[k];
            if here <= 0.0 {
                continue;
            }
            flow[k] += here;
            for &(j, share) in &slopes.to[k] {
                caught[j as usize] += share * here;
            }
            if slopes.to[k].is_empty() {
                let off = if slopes.dams[k] { OFF } else { -OFF };
                let from = beside(slopes.at[k], slopes.out[k], off);
                let under = blocks.hit(from, Vec3::NEG_Y, false);
                if let Some((_, t, [u, v])) = under
                    && let Some(t) = s.triangles.get(t as usize)
                {
                    for (&on, share) in t.iter().zip([1.0 - u - v, u, v]) {
                        fell[slopes.node[on as usize]] += share * here;
                    }
                }
            }
        }
        if fell.iter().all(|&v| v <= 0.0) {
            break;
        }
        caught = fell;
    }
    flow
}

/// Ages `s` among `shelters` as `w` says. `Err` is how many places it would
/// look out from, past [`VIEWS`].
pub fn weather(s: &Surface, shelters: &[Shelter], w: &Weathering) -> Result<Weathered, usize> {
    let views = views(s);
    if views.from.len() > VIEWS {
        return Err(views.from.len());
    }
    let slopes = slopes(s, &views);
    let count = s.positions.len();
    // From the present back, a stretch between each two losses of shelter.
    let mut turns: Vec<f32> = (shelters.iter().map(|s| s.gone))
        .filter(|&gone| gone > 0.0 && gone < w.years)
        .chain([0.0, w.years])
        .collect();
    turns.sort_by(f32::total_cmp);
    turns.dedup();
    let mut out = Weathered::default();
    // Years at full pace that each has had.
    let mut dose = vec![[0.0f32; 3]; count];
    // What moss has covered, and how much of what grew earlier is left.
    let mut mossed = vec![(0.0f32, 1.0f32); count];
    for (n, &since) in turns.iter().enumerate() {
        let until = turns.get(n + 1).copied();
        if until.is_none() && n > 0 {
            break;
        }
        let stood: Vec<&Shelter> = shelters.iter().filter(|s| s.gone <= since).collect();
        let felt = reach(s, &views, &slopes, w, &stood);
        let damp: Vec<f32> = (0..count)
            .map(|v| {
                let above = (s.positions[v].y - w.ground).max(0.0);
                let splash = if w.splash > 0.0 {
                    felt.sky[v].max(0.25) * exp(-2.0 * above / w.splash)
                } else {
                    0.0
                };
                let wet = 0.5 * felt.rain[v] + 0.6 * felt.runoff[v] + 0.6 * splash;
                // Humid air, which only a wet climate has, damps what neither
                // the sun nor the wind off the open sky dries. Under a roof
                // there is no such air.
                let shade = 1.0 - felt.sun[v];
                let open = smoothstep(0.0, 0.25, felt.sky[v]) * (1.0 - 0.5 * felt.sky[v]);
                let air = w.rain * w.rain * shade * shade * open;
                // A spring runs whatever the climate.
                let wet = (w.rain * wet).max(0.6 * felt.wet[v]);
                (wet * (1.4 - felt.sun[v]) + air).clamp(0.0, 1.0)
            })
            .collect();
        for v in 0..count {
            let years = (until.unwrap_or(since).min(s.bared[v]) - since).max(0.0);
            let k = slopes.node[v];
            // Moss needs light, but not the sun's, and a hold: a level face,
            // or an upright one that never dries.
            let hold = 0.35 + 0.65 * s.normals[v].y.max(damp[v] * damp[v]);
            let shade = felt.sky[v] * (1.0 - 0.8 * felt.sun[v]);
            let run = |water: f32| water * (0.3 + 0.7 * water);
            let pace = [
                felt.sun[v],
                // Even dry air rusts a little; coats fail at an edge first.
                (0.05 * w.rain + damp[v]) * (0.7 + 0.6 * slopes.arris[k]),
                (w.rain * run(felt.runoff[v])).max(run(felt.wet[v])),
            ];
            for (dose, pace) in dose[v].iter_mut().zip(pace) {
                *dose += years * pace.min(1.0);
            }
            // The place sets how far moss gets, the years only how near.
            if w.moss > 0.0 {
                let suits = (1.6 * damp[v] * shade.sqrt() * hold).min(1.0);
                let most = w.moss_cover * (1.0 - pow(0.5, suits / SUITS));
                let old = pow(0.5, years / w.moss);
                let (covered, left) = &mut mossed[v];
                *covered += most * (1.0 - old) * *left;
                *left *= old;
            }
        }
        if n == 0 {
            (out.sun, out.rain) = (felt.sun, felt.rain);
            (out.runoff, out.wet) = (felt.runoff, felt.wet);
            out.damp = damp;
        }
    }
    let halves = [w.fade, w.rust, w.stain];
    let done = |v: usize, what: usize| {
        let done = match halves.get(what) {
            None => mossed[v].0,
            Some(&half) if half > 0.0 => 1.0 - pow(0.5, dose[v][what] / half),
            Some(_) => 0.0,
        };
        // It takes in patches that grow and meet, each change its own.
        let q = s.positions[v] / w.patch;
        let seed = w.seed ^ [0x6a09, 0xbb67, 0x3c6e, 0xa54f][what];
        let noise = perlin3(seed, q.x, q.y, q.z)
            + 0.5 * perlin3(seed ^ 0x51, 2.3 * q.x, 2.3 * q.y, 2.3 * q.z);
        let takes = (0.5 + 0.55 * noise).clamp(0.02, 0.98);
        let patch = smoothstep(takes - 0.2, takes + 0.2, done) * smoothstep(0.0, 0.05, done);
        done + (patch - done) * w.patchiness
    };
    let vertices: Vec<usize> = (0..count).collect();
    let all = |what: usize| {
        og_lanes::map(og_lanes::Site::Worldgen, &vertices, GRAIN, |&v| {
            done(v, what)
        })
    };
    [out.fade, out.rust, out.stain, out.moss] = [all(0), all(1), all(2), all(3)];
    Ok(out)
}
