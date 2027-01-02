//! Cuts a garment out of the cloth laid over a body: its openings, the bands
//! at them and their turned edges. Its faces are seen from both sides.
use super::super::bend::{self, Bend, Shape};
use super::super::parts::{Expression, Part};
use super::super::suit::heaviest;
use super::crease::{Corner, Creases, Folds, Point, Uneven, bake, sunk};
use super::fit::{Body, Clad, Hang, mix, smooth};
use super::layer::Layer;
use super::{Bottom, Garment, GarmentKind, Top, Worn};
use crate::generators::{finish, normalize, vertex_normals};
use glam::{DMat3, DVec3};
use og_core::math::double::{atan2, cos, exp, ln, sin};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

mod fittings;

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
/// than the body's, and to both sides: a run brings its thighs inward, a
/// crouch swings them out.
const THIGHS: [(f64, f64); 18] = [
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
    (55.0, 22.0),
    (75.0, 22.0),
    (95.0, 22.0),
    (110.0, 5.0),
    (125.0, 10.0),
];

/// Texels a side of the map of a garment's creases, and the cloth kept free
/// round each piece of it, in metres.
const TEXELS: u32 = 1024;
const APART: f64 = 0.012;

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
        let middle = b.head("neck") + DVec3::Y * 0.05;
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
        let shoulder = b.head("leftUpperArm").distance(middle);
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
    let hem = mix(waist, b.crotch, t.length.min(1.0));
    let drop = (t.length - 1.0).max(0.0) * (b.crotch - b.head("leftLowerLeg").y);
    let shoulder = b.head("leftUpperArm").y;
    // A yoke lies on the shoulders.
    let below = |y: f64| 1.0 - smooth((y - armpit + 0.02) / (0.75 * (shoulder - armpit)));
    let trunk = |y: f64| below(y) * mix(t.hem, t.chest, smooth((y - hem) / (armpit - 0.06 - hem)));
    let from = b.head("leftUpperArm");
    let whole = b.head("leftHand").distance(from);
    let end = whole * t.sleeve;
    let arm = |along: f64| t.cuff * smooth((along + 0.02) / (0.5 * end).max(0.08));
    let collar = Collar::new(b, &t.neck);
    // The collar holds on to the neck.
    let held = |p: DVec3| {
        let loose = t.belt.map_or(1.0, |belt| {
            smooth(((p.y - waist - belt.height).abs() - 0.5 * belt.width) / 0.075)
        });
        1.0 - smooth(collar.inside(p) / 0.05).min(loose)
    };
    let mut at = b.lay(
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
    // Extend the same continuous sheet before solving its thigh bends.
    // Cutting lower on the body's legs would make two separate openings.
    if drop > 0.0 {
        let hips = b.head("hips");
        for (i, p) in at.iter_mut().enumerate() {
            let trunk = 1.0 - smooth((b.arms[0][i] + b.arms[1][i]) / 0.2);
            let down = ((waist - p.y) / (waist - hem)).clamp(0.0, 1.0);
            let extra = trunk * down * down * drop;
            let out = DVec3::new(p.x, 0.0, p.z - hips.z).normalize_or_zero();
            *p += (0.21 * out - DVec3::Y) * extra;
        }
    }
    let ways = ["left", "right"].map(|s| {
        let a = b.head(&format!("{s}UpperArm"));
        (a, (b.head(&format!("{s}Hand")) - a).normalize())
    });
    Pattern {
        at,
        legs: false,
        openings: Box::new(move |p, arm| {
            let (from, way) = ways[usize::from(p.x < 0.0)];
            let along = (p - from).dot(way);
            [
                if arm > 0.5 { FAR } else { p.y - (hem - drop) },
                if arm > 0.3 { end - along } else { FAR },
                collar.inside(p),
            ]
        }),
        bands: [t.hem_band, t.cuff_band, t.neck.band],
    }
}

fn bottom<'a>(b: &'a Body<'_>, t: &Bottom) -> Pattern<'a> {
    let t = *t;
    let hips = b.head("leftUpperLeg");
    let waist = mix(hips.y, b.waist, t.rise);
    let whole = b.head("leftFoot").distance(hips);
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
    fittings: BTreeMap<&'static str, Vec<[u32; 3]>>,
    legs: bool,
    vertices: Vec<Vertex>,
    /// The cloth without its folds under the first of the vertices: the rest
    /// are the turned edges'.
    laid: Vec<Smooth>,
    folds: Folds,
    /// Its cloth and its bands.
    faces: [Vec<[u32; 3]>; 2],
    /// The cylinders its cloth is unrolled from: a point, a direction and a
    /// radius for the trunk, the left limb and the right.
    rolls: [(DVec3, DVec3, f64); 3],
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    bends: Vec<Bend>,
    shapes: Vec<Shape>,
}

struct Vertex {
    rigid: Option<u16>,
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
    // Its folds, first where the finer cloth is pressed most.
    let limbs = if pattern.legs { &b.legs } else { &b.arms };
    let over = vertex_normals(&pattern.at, b.faces.as_flattened());
    let space: Vec<f64> = (0..n)
        .map(|i| (pattern.at[i] - b.over[i]).dot(over[i]).max(0.0))
        .collect();
    // As og.Garment takes it: from the lowest point, a share of the height.
    let (low, high) = (sheet.at.iter().zip(&edges))
        .filter(|(_, e)| least(e) >= 0.0)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (p, _)| {
            (a.min(p.y), b.max(p.y))
        });
    let swings = low + (0.4 * (high - low)).min(0.24);
    let press = Press::new(b, &pattern, swings, g.seed);
    let all: Vec<[u32; 3]> = sheet.faces.iter().chain(&trim).copied().collect();
    let normals = vertex_normals(&sheet.at, all.as_flattened());
    let pressed: Vec<Pressed> = (sheet.rows.iter().zip(&sheet.at).zip(&normals).zip(&edges))
        .map(|(((row, p), out), e)| {
            let of = |v: &[f64]| row.iter().map(|&(i, w)| v[i as usize] * w).sum::<f64>();
            press.at(*p, *out, [of(&limbs[0]), of(&limbs[1])], of(&space), e)
        })
        .collect();
    let points: Vec<Point> = (sheet.at.iter().zip(&normals).zip(&pressed))
        .map(|((at, out), p)| Point {
            at: *at,
            out: *out,
            excess: p.excess,
        })
        .collect();
    let folds = Folds::lay(&points, stiffness(g), g.seed);
    let folded = |p: DVec3, out: DVec3, own: &Pressed| {
        out * sunk(folds.wide(p, out) * (1.0 - own.held) * own.bent, own.deep)
    };
    let laid: Vec<Smooth> = (sheet.at.iter().zip(&normals).zip(&pressed))
        .map(|((at, out), p)| Smooth {
            at: *at,
            out: *out,
            deep: p.deep,
            held: p.held,
        })
        .collect();
    for (p, l) in sheet
        .at
        .iter_mut()
        .zip(&laid)
        .zip(&pressed)
        .map(|((p, l), o)| (p, (l, o)))
    {
        *p += folded(l.0.at, l.0.out, l.1);
    }
    let vertices = sew(&mut sheet, &mut trim, &edges, &pattern.bands, g.thickness);
    let limb = limbs;
    let roll = |from: DVec3, way: DVec3, share: &dyn Fn(usize) -> f64| {
        let (mut sum, mut all) = (0.0, 0.0);
        for i in (0..n).filter(|&i| inside[i] > 0.0 && share(i) > 0.5) {
            let o = b.rest[i] - from;
            sum += (o - way * o.dot(way)).length();
            all += 1.0;
        }
        (from, way, if all > 0.0 { sum / all } else { 0.1 })
    };
    let hips = b.head("hips");
    let along = |side: usize| {
        let ends = if pattern.legs {
            ["UpperLeg", "Foot"]
        } else {
            ["UpperArm", "Hand"]
        };
        let name = ["left", "right"][side];
        let [from, to] = ends.map(|e| b.head(&format!("{name}{e}")));
        roll(from, (from - to).normalize(), &|i| limb[side][i])
    };
    let middle = DVec3::new(0.0, 0.0, hips.z);
    let core = |i: usize| 1.0 - limb[0][i] - limb[1][i];
    let mut piece = Piece {
        name: g.name.clone(),
        fittings: BTreeMap::new(),
        legs: pattern.legs,
        vertices,
        laid,
        folds,
        faces: [sheet.faces, trim],
        rolls: [roll(middle, DVec3::Y, &core), along(0), along(1)],
        joints,
        weights,
        bends,
        shapes,
    };
    // What is worn over it lies on its folds.
    let folded_at: Vec<_> = (0..n)
        .map(|i| {
            let (p, out) = (pattern.at[i], over[i]);
            if inside[i] <= 0.0 {
                return p;
            }
            let e = (pattern.openings)(p, arm[i]);
            let own = press.at(p, out, [limbs[0][i], limbs[1][i]], space[i], &e);
            p + out
                * sunk(
                    piece.folds.wide(p, out) * (1.0 - own.held) * own.bent,
                    own.deep,
                )
        })
        .collect();
    if let GarmentKind::Top(t) = &g.kind
        && (t.belt.is_some() || t.armor.is_some())
    {
        piece.fit(b, t, &folded_at);
    }
    // Ahead a hem rides up to the crease of a folded thigh.
    let crease = b.head("leftUpperLeg").y;
    let rides = |i: usize| {
        let p = pattern.at[i];
        !pattern.legs && arm[i] < 0.5 && p.y < crease && p.z > hips.z
    };
    let hidden = (0..n).map(|i| inside[i] > HIDDEN && !rides(i)).collect();
    Ok(Laid {
        piece,
        hidden,
        covers: inside.iter().map(|d| *d > 0.0).collect(),
        at: folded_at,
    })
}

/// How stiff a garment's cloth is where its item does not say: twice as thick
/// folds near twice as wide, and what hangs straight holds its shape.
fn stiffness(g: &Garment) -> f64 {
    let hang = match &g.kind {
        GarmentKind::Top(t) => t.hang,
        GarmentKind::Bottom(t) => t.hang,
        GarmentKind::Shoes(_) => 1.0,
    };
    let usual = 0.27 + 0.45 * ln(g.thickness / 0.0009) + 0.2 * (hang - 0.85);
    g.stiffness.unwrap_or(usual).clamp(0.0, 1.0)
}

/// Where the body leaves cloth more than it needs, and what holds it.
struct Press<'a> {
    pattern: &'a Pattern<'a>,
    /// Each limb's top, bend and end, the left first.
    ends: [[DVec3; 3]; 2],
    crotch: f64,
    armpit: f64,
    waist: f64,
    /// Up to this height the cloth can swing (og.Garment).
    swings: f64,
    vary: Uneven,
    slant: Uneven,
}

/// What of it a point of the cloth has.
#[derive(Clone, Copy)]
struct Pressed {
    excess: DMat3,
    /// How far it can sink, in metres, and how firmly it is held, 0 to 1.
    deep: f64,
    held: f64,
    /// How much of its folds the mesh takes, 0 to 1: what can swing starts
    /// smooth, for the lengths it keeps are the mesh's. Light shows the rest.
    bent: f64,
}

impl<'a> Press<'a> {
    fn new(b: &Body<'_>, pattern: &'a Pattern<'a>, swings: f64, seed: u64) -> Self {
        let names = if pattern.legs {
            ["UpperLeg", "LowerLeg", "Foot"]
        } else {
            ["UpperArm", "LowerArm", "Hand"]
        };
        Self {
            pattern,
            ends: ["left", "right"].map(|s| names.map(|n| b.head(&format!("{s}{n}")))),
            crotch: b.crotch,
            armpit: b.armpit,
            waist: b.waist,
            swings,
            vary: Uneven::new(seed ^ 0xA5, 0.23),
            slant: Uneven::new(seed ^ 0x5A, 0.35),
        }
    }

    /// At `p`, which faces `n`, with these `shares` of the limbs, so much
    /// `space` over what is under it and so far from the openings.
    fn at(&self, p: DVec3, n: DVec3, shares: [f64; 2], space: f64, e: &Edges) -> Pressed {
        let near = |x: f64, wide: f64| exp(-(x / wide) * (x / wide));
        let mut sum = DMat3::ZERO;
        // Folds run across `way`; one that slants winds round a limb.
        let mut add = |way: DVec3, by: f64| {
            let d = normalize(way - n * way.dot(n));
            sum += DMat3::from_cols(d * d.x, d * d.y, d * d.z) * by.max(0.0);
        };
        // Folds that run out from a point where cloth is gathered or pulled.
        let from = |c: DVec3| normalize(n.cross(p - c));
        let side = usize::from(p.x < 0.0);
        let limb = smooth((shares[side] - 0.2) / 0.6);
        let trunk = 1.0 - limb;
        let [top, bend, end] = self.ends[side];
        let whole = (end - top).length();
        let way = (end - top) / whole;
        let along = (p - top).dot(way);
        let joint = (bend - top).length();
        let slant = self.slant.at(p);
        let turned = way + normalize(n.cross(way)) * (0.55 * slant);
        let wound = way + normalize(n.cross(way)) * (0.9 * slant);
        let round = DVec3::Y.cross(n);
        // An elbow folds ahead, a knee behind.
        let ahead = n.z * if self.pattern.legs { -1.0 } else { 1.0 };
        let inner = 0.35 + 0.65 * smooth(0.5 + 0.7 * ahead);
        if self.pattern.legs {
            // Down the shin it hangs; it gathers behind the knee and on the
            // foot, aslant and more on one side.
            let thigh = 1.0 - smooth((along - joint + 0.12) / 0.12);
            add(turned, limb * mix(0.0045, 0.018, thigh));
            add(
                wound,
                limb * 0.34 * near(along - joint, 0.055) * inner * inner,
            );
            // Cloth longer than the leg stacks on the foot.
            let low = smooth((along / whole - 0.7) / 0.2);
            let instep = 0.45 + 0.55 * smooth(0.5 + 0.7 * n.z);
            add(wound, limb * 0.38 * near(e[0], 0.06) * low * instep);
            let crotch = DVec3::new(0.0, self.crotch, p.z);
            let far = (p - crotch).length();
            add(from(crotch), 0.09 * near(far, 0.15));
            let beside = crotch + DVec3::new(p.x.signum() * 0.09, 0.02, 0.0);
            add(from(beside), 0.05 * near(far, 0.26));
            add(round, trunk * 0.035 * near(e[2], 0.12));
        } else {
            add(turned, limb * 0.024);
            add(way, limb * 0.15 * near(along - joint, 0.07) * inner);
            add(way, limb * 0.08 * near(e[1], 0.08));
            let pit = DVec3::new(top.x * 0.92, self.armpit + 0.015, top.z);
            let far = (p - pit).length();
            add(from(pit), 0.10 * near(far, 0.08) + 0.014 * near(far, 0.2));
            // The chest and the back hang from the shoulders' points.
            let point = DVec3::new(top.x * 0.8, top.y + 0.03, p.z);
            let far = (p - point).length();
            add(
                from(point),
                trunk * 0.011 * (near(far, 0.34) - near(far, 0.12)),
            );
            // It settles at the waist, more at the sides than ahead.
            let sides = 0.55 + 0.45 * n.x.abs();
            let low = near(p.y - self.waist, 0.09);
            add(DVec3::Y + round * (0.7 * slant), trunk * 0.05 * sides * low);
            // Below it falls in upright folds.
            add(
                round,
                trunk * 0.03 * smooth((self.waist + 0.05 - p.y) / 0.2),
            );
        }
        let some = (0.75 + 0.75 * self.vary.at(p)).max(0.1);
        // Cloth that lies close has nothing to fold.
        let loose = smooth((space - 0.003) / 0.014);
        let stitched = (0..3).map(|k| {
            let (band, neck) = (self.pattern.bands[k], k == 2);
            if band > 0.0 {
                (if neck { 1.0 } else { 0.8 }) * (1.0 - smooth((e[k] - band * 0.6) / 0.02))
            } else if neck {
                1.0 - smooth(e[k] / 0.03)
            } else {
                0.0
            }
        });
        let bent = smooth((p.y - self.swings) / 0.12);
        Pressed {
            excess: sum * (some * mix(0.06, 1.0, loose)),
            deep: (space - 0.002).max(0.0),
            held: stitched.fold(0.0, f64::max),
            bent: if self.pattern.legs {
                bent
            } else {
                mix(bent, 1.0, limb)
            },
        }
    }
}

/// The smooth cloth under a vertex.
#[derive(Clone, Copy)]
struct Smooth {
    at: DVec3,
    out: DVec3,
    deep: f64,
    held: f64,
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
            rigid: None,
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
                            rigid: None,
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

/// Where the pieces of unrolled cloth, by their rolls, go on one square, and
/// its side in metres: the limbs under the trunk or beside it.
fn spread(corners: impl Iterator<Item = (usize, [f64; 2])>) -> ([[f64; 2]; 3], f64) {
    let mut low = [[f64::INFINITY; 2]; 3];
    let mut high = [[f64::NEG_INFINITY; 2]; 3];
    for (roll, uv) in corners {
        for k in 0..2 {
            low[roll][k] = low[roll][k].min(uv[k]);
            high[roll][k] = high[roll][k].max(uv[k]);
        }
    }
    let size = [0, 1, 2].map(|r| [0, 1].map(|k| (high[r][k] - low[r][k]).max(0.0) + 2.0 * APART));
    let [t, l, r] = size;
    let under = [[0.0, 0.0], [0.0, t[1]], [l[0], t[1]]];
    let beside = [[0.0, 0.0], [t[0], 0.0], [t[0], l[1]]];
    let side = |at: &[[f64; 2]; 3]| {
        let ends = at.iter().zip([t, l, r]);
        ends.flat_map(|(a, s)| [a[0] + s[0], a[1] + s[1]])
            .fold(0.0, f64::max)
    };
    let at = if side(&under) <= side(&beside) {
        under
    } else {
        beside
    };
    let from = [0, 1, 2].map(|r| {
        [0, 1].map(|k| {
            if low[r][k].is_finite() {
                at[r][k] + APART - low[r][k]
            } else {
                0.0
            }
        })
    });
    (from, side(&at))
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
        (turn, [across, -o.dot(way)])
    }

    pub fn finish(self, b: &Body<'_>) -> Worn {
        let limbs = if self.legs { &b.legs } else { &b.arms };
        // Only the joints that move this garment weigh it.
        let used: BTreeSet<u32> = self
            .faces
            .iter()
            .chain(self.fittings.values())
            .flatten()
            .flatten()
            .copied()
            .collect();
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
        // Each part's corners on the unrolled cloth, in metres, by the roll.
        let corners = [0, 1].map(|k| {
            let mut corners: Vec<(u32, usize, [f64; 2])> = Vec::new();
            for t in &self.faces[k] {
                let own = |k| t.iter().map(|&i| limb(i, k)).sum::<f64>() / 3.0;
                let roll = (0..2).find(|&k| own(k) > 0.5).map_or(0, |k| k + 1);
                let (near, uv) = self.unrolled(t[0], roll, None);
                corners.push((t[0], roll, uv));
                let rest = t[1..].iter();
                corners.extend(rest.map(|&i| (i, roll, self.unrolled(i, roll, Some(near)).1)));
            }
            corners
        });
        let (from, span) = spread(corners.iter().flatten().map(|c| (c.1, c.2)));
        let corners = corners.map(|own| {
            own.into_iter()
                .map(|(i, roll, uv)| {
                    let to = from[roll];
                    (i, roll, [0, 1].map(|k| (uv[k] + to[k]) / span))
                })
                .collect::<Vec<_>>()
        });
        let creases = (!self.folds.none()).then(|| self.creases(&corners, span));
        let mut parts: Vec<_> = ["cloth", "trim"]
            .into_iter()
            .zip(&corners)
            .filter(|(_, c)| !c.is_empty())
            .map(|(name, c)| {
                let c: Vec<(u32, [f64; 2])> = c.iter().map(|c| (c.0, c.2)).collect();
                self.part(name, &c, &kept)
            })
            .collect();
        for (&name, faces) in &self.fittings {
            let mut c = Vec::new();
            for t in faces {
                let (turn, uv) = self.unrolled(t[0], 0, None);
                c.push((t[0], uv));
                c.extend(
                    t[1..]
                        .iter()
                        .map(|&i| (i, self.unrolled(i, 0, Some(turn)).1)),
                );
            }
            parts.push(self.part(name, &c, &kept));
        }
        Worn {
            name: self.name.clone(),
            parts,
            bends,
            span,
            creases,
        }
    }

    fn creases(&self, corners: &[Vec<(u32, usize, [f64; 2])>; 2], span: f64) -> Creases {
        let mut faces: Vec<[Corner; 3]> = Vec::new();
        for t in corners.iter().flat_map(|c| c.as_chunks::<3>().0) {
            // A turned edge takes its outer side's.
            if t.iter().any(|c| c.0 as usize >= self.laid.len()) {
                continue;
            }
            faces.push(t.map(|(i, roll, uv)| {
                let (l, v) = (&self.laid[i as usize], &self.vertices[i as usize]);
                let (from, way, _) = self.rolls[roll];
                Corner {
                    uv,
                    laid: l.at,
                    out: l.out,
                    deep: l.deep,
                    held: l.held,
                    normal: v.normal,
                    along: normalize(way.cross(l.at - from)),
                }
            }));
        }
        bake(&self.folds, &faces, TEXELS, span)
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
            if v.rigid.is_some() {
                return DVec3::ZERO;
            }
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
                if let Some(joint) = v.rigid {
                    return ([joint, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
                }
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
