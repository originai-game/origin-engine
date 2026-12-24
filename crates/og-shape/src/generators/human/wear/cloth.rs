//! Cuts a garment out of the cloth laid over a body: its openings, the bands
//! at them and their turned edges. Its faces are seen from both sides.
use super::super::bend::{self, Bend, Shape};
use super::super::parts::{Expression, Part};
use super::super::suit::heaviest;
use super::fit::{Body, Clad, Hang, mix, smooth};
use super::layer::Layer;
use super::{Bottom, Garment, GarmentKind, Top, Worn};
use crate::generators::{finish, normalize, vertex_normals};
use glam::DVec3;
use og_core::math::double::{atan2, cos, exp, ln, sin};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

/// What is under cloth further than this from an opening is never seen.
const HIDDEN: f64 = 0.07;
/// Cloth bends as if it went on this far past its edges.
const BEYOND: f64 = 0.06;
/// Longer edges of the body's surface are halved.
const EDGE: f64 = 0.013;
/// How far a band stands out, in thicknesses of the cloth.
const BAND: f64 = 0.8;

/// Where cloth's shapes for a thigh are sampled: degrees forward and out. A
/// hem that a thigh lifts does not turn with it, so these lie closer together
/// than the body's, and to both sides: a run brings its thighs inward.
const THIGHS: [(f64, f64); 15] = [
    (25.0, 0.0),
    (45.0, 0.0),
    (60.0, 0.0),
    (72.0, 0.0),
    (84.0, 0.0),
    (96.0, 0.0),
    (66.0, -9.0),
    (78.0, -9.0),
    (90.0, -9.0),
    (-25.0, 0.0),
    (0.0, 45.0),
    (80.0, 45.0),
    (90.0, 9.0),
    (110.0, 5.0),
    (125.0, 10.0),
];

/// A vertex as shares of the body's.
type Row = Vec<(u32, f64)>;

/// How far a point is inside each of three openings, in metres, and each
/// one's band.
type Edges = [f64; 3];
const FAR: f64 = 1.0;

fn least(e: &Edges) -> f64 {
    e[0].min(e[1]).min(e[2])
}

/// A cut-out surface over the body's vertices.
struct Sheet {
    rows: Vec<Row>,
    at: Vec<DVec3>,
    faces: Vec<[u32; 3]>,
}

fn blend(a: &Row, b: &Row, t: f64) -> Row {
    let mut sum: BTreeMap<u32, f64> = BTreeMap::new();
    for (row, share) in [(a, 1.0 - t), (b, t)] {
        for &(i, w) in row {
            *sum.entry(i).or_default() += w * share;
        }
    }
    sum.into_iter().collect()
}

fn edges(t: &[u32; 3]) -> [(u32, u32); 3] {
    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
}

impl Sheet {
    /// `faces` of `at`, every edge longer than `EDGE` halved: a middle lies
    /// where Loop's subdivision puts it, so the finer surface stays round.
    fn finer(at: &[DVec3], faces: &[[u32; 3]]) -> Self {
        let mut own: BTreeMap<u32, u32> = BTreeMap::new();
        let mut across: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for t in faces {
            for k in 0..3 {
                let next = own.len() as u32;
                own.entry(t[k]).or_insert(next);
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let ends = (a.min(b), a.max(b));
                across.entry(ends).or_default().push(t[(k + 2) % 3]);
            }
        }
        let mut rows: Vec<Row> = vec![Vec::new(); own.len()];
        for (&i, &k) in &own {
            rows[k as usize] = vec![(i, 1.0)];
        }
        let mut middle: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for (&(a, b), far) in &across {
            if at[a as usize].distance(at[b as usize]) > EDGE {
                middle.insert((a, b), rows.len() as u32);
                // The corners across it lift it off the chord.
                rows.push(match far[..] {
                    [c, d] if c != d => vec![(a, 0.375), (b, 0.375), (c, 0.125), (d, 0.125)],
                    _ => vec![(a, 0.5), (b, 0.5)],
                });
            }
        }
        let mut finer = Vec::with_capacity(faces.len() * 2);
        for t in faces {
            let mid = |k: usize| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                middle.get(&(a.min(b), a.max(b))).copied()
            };
            // Turned so the halved edges lead.
            let halved = [mid(0), mid(1), mid(2)];
            let count = halved.iter().flatten().count();
            let lead = match count {
                1 => (0..3).find(|&k| halved[k].is_some()),
                2 => (0..3).find(|&k| halved[(k + 2) % 3].is_none()),
                _ => None,
            }
            .unwrap_or(0);
            let c = [0, 1, 2].map(|k| own[&t[(lead + k) % 3]]);
            match [0, 1, 2].map(|k| halved[(lead + k) % 3]) {
                [None, ..] => finer.push(c),
                [Some(x), None, _] => finer.extend([[c[0], x, c[2]], [x, c[1], c[2]]]),
                [Some(x), Some(y), None] => {
                    finer.extend([[x, c[1], y], [c[0], x, y], [c[0], y, c[2]]]);
                }
                [Some(x), Some(y), Some(z)] => {
                    finer.extend([[c[0], x, z], [x, c[1], y], [z, y, c[2]], [x, y, z]]);
                }
            }
        }
        let sum = |r: &Row| r.iter().map(|&(i, w)| at[i as usize] * w).sum();
        Self {
            at: rows.iter().map(sum).collect(),
            rows,
            faces: finer,
        }
    }

    /// Splits the faces along the line where `field` is 0: those above it
    /// are kept in order and the others answered. A vertex near the line
    /// slides onto it, so no sliver is left.
    fn split(&mut self, field: &mut Vec<f64>) -> Vec<[u32; 3]> {
        let mut slid: BTreeMap<u32, (u32, f64)> = BTreeMap::new();
        for (a, b) in self.faces.iter().flat_map(edges) {
            for (a, b) in [(a, b), (b, a)] {
                let (fa, fb) = (field[a as usize], field[b as usize]);
                if (fa > 0.0) != (fb > 0.0) {
                    let t = fa / (fa - fb);
                    let held = slid.entry(a).or_insert((b, t));
                    if t < held.1 {
                        *held = (b, t);
                    }
                }
            }
        }
        let moved: Vec<(u32, Row, DVec3)> = slid
            .iter()
            .filter(|(_, (_, t))| *t < 0.3)
            .map(|(&a, &(b, t))| {
                let (p, q) = (self.at[a as usize], self.at[b as usize]);
                let row = blend(&self.rows[a as usize], &self.rows[b as usize], t);
                (a, row, p.lerp(q, t))
            })
            .collect();
        for (a, row, p) in moved {
            self.rows[a as usize] = row;
            self.at[a as usize] = p;
            field[a as usize] = 0.0;
        }
        let mut cut: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        let (mut kept, mut rest) = (Vec::new(), Vec::new());
        for t in std::mem::take(&mut self.faces) {
            let side = t.map(|i| {
                let f = field[i as usize];
                if f == 0.0 { 0 } else { f.signum() as i32 }
            });
            if side.iter().all(|s| *s >= 0) {
                kept.push(t);
                continue;
            }
            if side.iter().all(|s| *s <= 0) {
                rest.push(t);
                continue;
            }
            // Its corners and crossings in order, each on one side or both.
            let mut round: Vec<(u32, i32)> = Vec::with_capacity(5);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                round.push((a, side[k]));
                if side[k] * side[(k + 1) % 3] < 0 {
                    let at = *cut.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let (a, b) = (a.min(b) as usize, a.max(b) as usize);
                        let t = field[a] / (field[a] - field[b]);
                        self.rows.push(blend(&self.rows[a], &self.rows[b], t));
                        self.at.push(self.at[a].lerp(self.at[b], t));
                        field.push(0.0);
                        self.at.len() as u32 - 1
                    });
                    round.push((at, 0));
                }
            }
            for (sign, to) in [(1, &mut kept), (-1, &mut rest)] {
                let p: Vec<u32> = round
                    .iter()
                    .filter(|r| r.1 * sign >= 0)
                    .map(|r| r.0)
                    .collect();
                for k in 1..p.len().saturating_sub(1) {
                    to.push([p[0], p[k], p[k + 1]]);
                }
            }
        }
        self.faces = kept;
        rest
    }
}

/// Where the openings are, for a point of the cloth and the body's shares of
/// arm there.
type Openings<'a> = Box<dyn Fn(DVec3, f64) -> Edges + 'a>;

/// The curve round the neck: how far out a point is, and the opening's edge.
struct Collar {
    middle: DVec3,
    side: f64,
    front: f64,
    back: f64,
    shape: f64,
    /// The suit's own neckline, as angles and distances: a collar comes no
    /// nearer to the neck.
    least: Vec<(f64, f64)>,
}

fn power(x: f64, p: f64) -> f64 {
    if x <= 1e-9 { 0.0 } else { exp(ln(x) * p) }
}

impl Collar {
    fn new(b: &Body<'_>, n: &super::Neck) -> Self {
        let middle = b.head("Neck") + DVec3::Y * 0.05;
        let mut c = Self {
            middle,
            side: 0.0,
            front: 0.0,
            back: 0.0,
            shape: n.shape,
            least: Vec::new(),
        };
        let (mut side, mut front, mut back) = (0.0f64, 0.0f64, 0.0f64);
        for &i in &b.suit.neckline {
            let (a, r) = c.polar(b.suit.positions[i]);
            let to = if cos(a).abs() < 0.5 {
                &mut side
            } else if cos(a) > 0.0 {
                &mut front
            } else {
                &mut back
            };
            *to = to.max(r);
            c.least.push((a, r));
        }
        let shoulder = b.head("LeftArm").distance(middle);
        let down = middle.y - b.armpit;
        c.side = mix(side, shoulder, n.width);
        c.front = mix(front, down.max(front), n.front);
        c.back = mix(back, down.max(back), n.back);
        c
    }

    fn polar(&self, p: DVec3) -> (f64, f64) {
        let o = p - self.middle;
        let r = DVec3::new(o.x, o.y.min(0.0), o.z).length();
        (atan2(o.x, o.z), r)
    }

    fn inside(&self, p: DVec3) -> f64 {
        let (a, r) = self.polar(p);
        let (s, c) = (sin(a).abs(), cos(a));
        let ahead = if c > 0.0 { self.front } else { self.back };
        let sum = power(c.abs() / ahead, self.shape) + power(s / self.side, self.shape);
        let near = self.least.iter().filter(|l| cos(l.0 - a) > 0.99);
        let least = near.map(|l| l.1).fold(0.0, f64::max);
        r - power(sum, -1.0 / self.shape).max(least + 0.004)
    }
}

/// How the cloth of `g` lies, where it is cut and its edges' bands.
struct Pattern<'a> {
    at: Vec<DVec3>,
    legs: bool,
    openings: Openings<'a>,
    bands: Edges,
}

fn top<'a>(b: &'a Body<'_>, t: &Top) -> Pattern<'a> {
    let (t, waist, armpit) = (*t, b.waist, b.armpit);
    let hem = mix(waist, b.crotch, t.length);
    let shoulder = b.head("LeftArm").y;
    // A yoke lies on the shoulders.
    let below = |y: f64| 1.0 - smooth((y - armpit + 0.02) / (0.75 * (shoulder - armpit)));
    let trunk = |y: f64| below(y) * mix(t.hem, t.chest, smooth((y - hem) / (armpit - 0.06 - hem)));
    let from = b.head("LeftArm");
    let whole = b.head("LeftHand").distance(from);
    let end = whole * t.sleeve;
    let arm = |along: f64| t.cuff * smooth((along + 0.02) / (0.5 * end).max(0.08));
    let collar = Collar::new(b, &t.neck);
    // The collar holds on to the neck.
    let held = |p: DVec3| 1.0 - smooth(collar.inside(p) / 0.05);
    let at = b.lay(
        &held,
        &Hang {
            ease: &trunk,
            bridge: &below,
            hang: t.hang,
        },
        Some(&Hang {
            ease: &arm,
            bridge: &|_| 1.0,
            hang: t.hang * 0.8,
        }),
        None,
    );
    let ways = ["Left", "Right"].map(|s| {
        let a = b.head(&format!("{s}Arm"));
        (a, (b.head(&format!("{s}Hand")) - a).normalize())
    });
    Pattern {
        at,
        legs: false,
        openings: Box::new(move |p, arm| {
            let (from, way) = ways[usize::from(p.x < 0.0)];
            let along = (p - from).dot(way);
            [
                if arm > 0.5 { FAR } else { p.y - hem },
                if arm > 0.3 { end - along } else { FAR },
                collar.inside(p),
            ]
        }),
        bands: [t.hem_band, t.cuff_band, t.neck.band],
    }
}

fn bottom<'a>(b: &'a Body<'_>, t: &Bottom) -> Pattern<'a> {
    let t = *t;
    let hips = b.head("LeftUpLeg");
    let waist = mix(hips.y, b.waist, t.rise);
    let whole = b.head("LeftFoot").distance(hips);
    let trunk = |y: f64| {
        // The waist holds on to the body.
        t.hip * (1.0 - smooth((y - hips.y) / (waist - hips.y).max(0.03)))
    };
    let leg = |along: f64| {
        let x = along / whole;
        let keys = [(0.0, t.hip), (0.25, t.thigh), (0.5, t.knee), (1.0, t.hem)];
        let k = keys
            .windows(2)
            .find(|k| x < k[1].0)
            .map_or(2, |k| keys.iter().position(|q| q.0 == k[0].0).unwrap_or(0));
        let ((a, ea), (c, ec)) = (keys[k], keys[k + 1]);
        mix(ea, ec, ((x - a) / (c - a)).clamp(0.0, 1.0))
    };
    let held = |p: DVec3| smooth((p.y - waist + 0.07) / 0.05);
    let mut at = b.lay(
        &held,
        &Hang {
            ease: &trunk,
            bridge: &|_| 1.0,
            hang: 0.0,
        },
        None,
        Some(&Hang {
            ease: &leg,
            bridge: &|_| 1.0,
            hang: t.hang,
        }),
    );
    let ground = b.rest.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let hem = mix(b.crotch, 0.004, t.length);
    // The body gives no cloth lower than the instep: what is above it is
    // drawn down to a longer hem.
    let (instep, shin) = (ground + 0.075, ground + 0.24);
    if hem < instep {
        for p in &mut at {
            if p.y < shin {
                p.y = shin - (shin - p.y) * (shin - hem) / (shin - instep);
            }
        }
        b.over_shoes(&mut at);
    }
    Pattern {
        at,
        legs: true,
        openings: Box::new(move |p, arm| {
            [
                if arm > 0.3 { -FAR } else { p.y - hem },
                FAR,
                if arm > 0.3 { -FAR } else { waist - p.y },
            ]
        }),
        bands: [t.hem_band, 0.0, t.waist_band],
    }
}

/// A garment cut out, over the body's vertices.
pub(super) struct Piece {
    name: String,
    legs: bool,
    vertices: Vec<Vertex>,
    /// Its cloth and its bands.
    faces: [Vec<[u32; 3]>; 2],
    /// The cylinders its cloth is unrolled from: a point, a direction and a
    /// radius for the trunk, the left limb and the right.
    rolls: [(DVec3, DVec3, f64); 3],
    tile: f64,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    bends: Vec<Bend>,
    shapes: Vec<Shape>,
}

struct Vertex {
    row: Row,
    at: DVec3,
    normal: DVec3,
}

/// A garment cut out, how it lies and which of the body's vertices it hides.
pub(super) struct Laid {
    pub piece: Piece,
    pub hidden: Vec<bool>,
    at: Vec<DVec3>,
    /// The body's vertices it lies over.
    covers: Vec<bool>,
}

impl Laid {
    /// Makes it the outside that the next garment lies over.
    pub fn worn_by(self, b: &mut Body<'_>) -> Piece {
        let p = &self.piece;
        for i in (0..self.at.len()).filter(|&i| self.covers[i]) {
            b.over[i] = self.at[i];
            b.clad[i] = Some(Clad {
                joints: p.joints[i],
                weights: p.weights[i],
                bent: p.shapes.iter().map(|s| s.positions[i]).collect(),
            });
        }
        self.piece
    }
}

/// Lays `g` over the body and cuts it out.
pub(super) fn garment(b: &Body<'_>, g: &Garment) -> Result<Laid, String> {
    let pattern = match &g.kind {
        GarmentKind::Top(t) => top(b, t),
        GarmentKind::Bottom(t) => bottom(b, t),
        GarmentKind::Shoes(_) => return Err(format!("{} is not cut of cloth", g.name)),
    };
    let n = pattern.at.len();
    let arm: Vec<f64> = (0..n).map(|i| b.arms[0][i] + b.arms[1][i]).collect();
    let inside: Vec<f64> = (0..n)
        .map(|i| least(&(pattern.openings)(pattern.at[i], arm[i])))
        .collect();
    let (joints, weights) = b.carried(pattern.legs.then_some(&pattern.at));
    let open: &[usize] = if pattern.legs { &[] } else { &b.suit.neckline };
    let within = |deep: f64| -> Vec<[u32; 3]> {
        let near = |t: &&[u32; 3]| t.iter().any(|&i| inside[i as usize] > deep);
        b.faces.iter().filter(near).copied().collect()
    };
    let under = Layer::new(b, &pattern.at, !pattern.legs, |i| inside[i] > -BEYOND);
    let (bends, shapes) = bend::bends(
        &b.shaped.bones,
        (&pattern.at, &within(-BEYOND)),
        (&joints, &weights),
        open,
        &THIGHS,
        &|k, pose, cloth| under.clear(k, pose, cloth),
    )?;
    // Finer cloth than the body, for its edges.
    let mut sheet = Sheet::finer(&pattern.at, &within(-0.01));
    let openings = |s: &Sheet| -> Vec<Edges> {
        let each = s.rows.iter().zip(&s.at).map(|(r, p)| {
            let arm = r.iter().map(|&(i, w)| arm[i as usize] * w).sum();
            (pattern.openings)(*p, arm)
        });
        each.collect()
    };
    for k in 0..3 {
        let mut field: Vec<f64> = openings(&sheet).iter().map(|e| e[k]).collect();
        sheet.split(&mut field);
    }
    let mut trim: Vec<[u32; 3]> = Vec::new();
    for k in (0..3).filter(|&k| pattern.bands[k] > 0.0) {
        let far = openings(&sheet);
        let mut field = far.iter().map(|e| e[k] - pattern.bands[k]).collect();
        trim.extend(sheet.split(&mut field));
    }
    let edges = openings(&sheet);
    let vertices = sew(&mut sheet, &mut trim, &edges, &pattern.bands, g.thickness);
    let limb = if pattern.legs { &b.legs } else { &b.arms };
    let roll = |from: DVec3, way: DVec3, share: &dyn Fn(usize) -> f64| {
        let (mut sum, mut all) = (0.0, 0.0);
        for i in (0..n).filter(|&i| inside[i] > 0.0 && share(i) > 0.5) {
            let o = b.rest[i] - from;
            sum += (o - way * o.dot(way)).length();
            all += 1.0;
        }
        (from, way, if all > 0.0 { sum / all } else { 0.1 })
    };
    let hips = b.head("Hips");
    let along = |side: usize| {
        let ends = if pattern.legs {
            ["UpLeg", "Foot"]
        } else {
            ["Arm", "Hand"]
        };
        let name = ["Left", "Right"][side];
        let [from, to] = ends.map(|e| b.head(&format!("{name}{e}")));
        roll(from, (from - to).normalize(), &|i| limb[side][i])
    };
    let middle = DVec3::new(0.0, 0.0, hips.z);
    let core = |i: usize| 1.0 - limb[0][i] - limb[1][i];
    let piece = Piece {
        name: g.name.clone(),
        legs: pattern.legs,
        vertices,
        faces: [sheet.faces, trim],
        rolls: [roll(middle, DVec3::Y, &core), along(0), along(1)],
        tile: g.tile,
        joints,
        weights,
        bends,
        shapes,
    };
    // Ahead a hem rides up to the crease of a folded thigh.
    let crease = b.head("LeftUpLeg").y;
    let rides = |i: usize| {
        let p = pattern.at[i];
        !pattern.legs && arm[i] < 0.5 && p.y < crease && p.z > hips.z
    };
    let hidden = (0..n).map(|i| inside[i] > HIDDEN && !rides(i)).collect();
    Ok(Laid {
        piece,
        hidden,
        covers: inside.iter().map(|d| *d > 0.0).collect(),
        at: pattern.at,
    })
}

/// The sheet's vertices with their normals, its bands raised and its edges
/// turned in, so the cloth has a thickness.
fn sew(
    sheet: &mut Sheet,
    trim: &mut Vec<[u32; 3]>,
    edges_at: &[Edges],
    bands: &Edges,
    thickness: f64,
) -> Vec<Vertex> {
    let all: Vec<[u32; 3]> = sheet.faces.iter().chain(&*trim).copied().collect();
    let normals = vertex_normals(&sheet.at, all.as_flattened());
    for ((p, n), e) in sheet.at.iter_mut().zip(&normals).zip(edges_at) {
        for k in 0..3 {
            let in_band = bands[k] - e[k];
            if in_band > 0.0 {
                *p += *n * (thickness * BAND * (in_band / 0.004).min(1.0));
            }
        }
    }
    let normals = vertex_normals(&sheet.at, all.as_flattened());
    let mut out: Vec<Vertex> = sheet
        .rows
        .iter()
        .zip(&sheet.at)
        .zip(&normals)
        .map(|((r, p), n)| Vertex {
            row: r.clone(),
            at: *p,
            normal: *n,
        })
        .collect();
    let directed: BTreeSet<(u32, u32)> = all.iter().flat_map(edges).collect();
    let open = |t: &[u32; 3]| -> Vec<(u32, u32)> {
        edges(t)
            .into_iter()
            .filter(|(a, b)| !directed.contains(&(*b, *a)))
            .collect()
    };
    // The turned edge's two copies of a vertex.
    let mut turned: BTreeMap<u32, u32> = BTreeMap::new();
    for faces in [&mut sheet.faces, trim] {
        let mut rim = Vec::new();
        for (a, b) in faces.iter().flat_map(open) {
            let [a, b] = [a, b].map(|i| {
                *turned.entry(i).or_insert_with(|| {
                    let i = i as usize;
                    for depth in [0.0, 2.0 * thickness] {
                        out.push(Vertex {
                            row: sheet.rows[i].clone(),
                            at: sheet.at[i] - normals[i] * depth,
                            normal: DVec3::ZERO,
                        });
                    }
                    out.len() as u32 - 2
                })
            });
            rim.extend([[b, a, a + 1], [b, a + 1, b + 1]]);
        }
        for t in &rim {
            let [a, b, c] = t.map(|i| out[i as usize].at);
            for &i in t {
                out[i as usize].normal += (b - a).cross(c - a);
            }
        }
        faces.extend(rim);
    }
    for v in &mut out {
        v.normal = normalize(v.normal);
    }
    out
}

impl Piece {
    /// Leaves out what lies wholly under later cloth.
    pub fn hide(&mut self, hidden: &[bool]) {
        let under: Vec<bool> = self
            .vertices
            .iter()
            .map(|v| v.row.iter().all(|&(i, _)| hidden[i as usize]))
            .collect();
        for faces in &mut self.faces {
            faces.retain(|t| !t.iter().all(|&i| under[i as usize]));
        }
    }

    /// Where a corner is on the unrolled cloth, `near` the angle of its
    /// face's first.
    fn unrolled(&self, i: u32, roll: usize, near: Option<f64>) -> (f64, [f64; 2]) {
        let (from, way, radius) = self.rolls[roll];
        let o = self.vertices[i as usize].at - from;
        let front = normalize(DVec3::Z - way * way.z);
        let mut turn = atan2(o.dot(way.cross(front)), o.dot(front)) / TAU;
        if let Some(near) = near {
            turn -= (turn - near).round();
        }
        let across = turn * TAU * radius;
        (turn, [across / self.tile, -o.dot(way) / self.tile])
    }

    pub fn finish(self, b: &Body<'_>) -> Worn {
        let limbs = if self.legs { &b.legs } else { &b.arms };
        // Only the joints that move this garment weigh it.
        let used: BTreeSet<u32> = self.faces.iter().flatten().flatten().copied().collect();
        let near: BTreeSet<u32> = used
            .iter()
            .flat_map(|&i| self.vertices[i as usize].row.iter().map(|r| r.0))
            .collect();
        let moves = |s: &Shape| near.iter().any(|&i| s.positions[i as usize] != DVec3::ZERO);
        let mut bends = Vec::new();
        let mut kept: Vec<&Shape> = Vec::new();
        let mut last = self.shapes.len();
        for b in self.bends.iter().rev() {
            let own = &self.shapes[b.first..last];
            last = b.first;
            if own.iter().any(moves) {
                bends.push((b.clone(), own));
            }
        }
        bends.reverse();
        let bends = bends
            .into_iter()
            .map(|(mut b, own)| {
                b.first = kept.len();
                kept.extend(own);
                b
            })
            .collect();
        let limb = |i: u32, k: usize| -> f64 {
            let row = &self.vertices[i as usize].row;
            row.iter().map(|&(i, w)| limbs[k][i as usize] * w).sum()
        };
        let parts = [("cloth", &self.faces[0]), ("trim", &self.faces[1])]
            .into_iter()
            .filter(|(_, f)| !f.is_empty())
            .map(|(name, faces)| {
                let mut corners = Vec::with_capacity(faces.len() * 3);
                for t in faces {
                    let own = |k| t.iter().map(|&i| limb(i, k)).sum::<f64>() / 3.0;
                    let roll = (0..2).find(|&k| own(k) > 0.5).map_or(0, |k| k + 1);
                    let (near, uv) = self.unrolled(t[0], roll, None);
                    corners.push((t[0], uv));
                    corners.extend(
                        t[1..]
                            .iter()
                            .map(|&i| (i, self.unrolled(i, roll, Some(near)).1)),
                    );
                }
                self.part(name, &corners, &kept)
            })
            .collect();
        Worn {
            name: self.name.clone(),
            parts,
            bends,
        }
    }

    fn part(&self, name: &'static str, corners: &[(u32, [f64; 2])], shapes: &[&Shape]) -> Part {
        let mut seen: BTreeMap<(u32, [i64; 2]), u32> = BTreeMap::new();
        let (mut from, mut uvs) = (Vec::new(), Vec::new());
        let indices = corners
            .iter()
            .map(|&(i, uv)| {
                let key = (i, uv.map(|x| (x * 4096.0).round() as i64));
                *seen.entry(key).or_insert_with(|| {
                    from.push(&self.vertices[i as usize]);
                    uvs.push(uv);
                    from.len() as u32 - 1
                })
            })
            .collect();
        let sum = |v: &Vertex, of: &[DVec3]| -> DVec3 {
            v.row.iter().map(|&(i, w)| of[i as usize] * w).sum()
        };
        let narrow = |p: DVec3| p.as_vec3().to_array();
        let expressions = shapes
            .iter()
            .map(|s| Expression {
                positions: from.iter().map(|v| narrow(sum(v, &s.positions))).collect(),
                normals: from.iter().map(|v| narrow(sum(v, &s.normals))).collect(),
            })
            .collect();
        let (joints, weights) = from
            .iter()
            .map(|v| {
                let mut sum: BTreeMap<u16, f64> = BTreeMap::new();
                for &(i, w) in &v.row {
                    let i = i as usize;
                    for (j, s) in self.joints[i].iter().zip(self.weights[i]) {
                        *sum.entry(*j).or_default() += f64::from(s) * w;
                    }
                }
                heaviest(&sum)
            })
            .unzip();
        let at: Vec<DVec3> = from.iter().map(|v| v.at).collect();
        let normals: Vec<DVec3> = from.iter().map(|v| v.normal).collect();
        Part {
            name,
            mesh: finish(&at, &normals, &uvs, indices),
            joints,
            weights,
            expressions,
        }
    }
}
