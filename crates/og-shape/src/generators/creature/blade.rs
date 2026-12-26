//! Blades: thin solid pieces rooted in a row along a limb, a fin's rays with
//! the web between them or a wing's feathers. They are laid out as described
//! rather than sampled, so no cell is too coarse for them.

use super::body::{Joint, Ring, Strand, along};
use super::desc::{Blade, Blades, Creature};
use super::skin::{bones, four};
use super::{Coat, Part};
use crate::generators::{finish, vertex_normals};
use glam::DVec3;
use og_core::math::double::{cos, sin};

/// The stretches a blade is cut into along its length, and where a loose
/// one is: closer at its root and its round tip.
const STRETCHES: usize = 8;
const LOOSE: [f64; STRETCHES + 1] = [0.0, 0.08, 0.25, 0.45, 0.65, 0.8, 0.9, 0.965, 1.0];
/// How deep its root stands in the limb's flesh, a share of the way to the
/// limb's middle.
const SUNK: f64 = 0.2;
/// Where a loose blade is cut across, a share of half its width from its
/// shaft, and how thick it is there over the shaft: a stiff quill between two
/// thin vanes that close at their edges.
const VANES: [(f64, f64); 7] = [
    (-1.0, 0.0),
    (-0.55, 0.16),
    (-0.14, 0.24),
    (0.0, 1.0),
    (0.14, 0.24),
    (0.55, 0.16),
    (1.0, 0.0),
];
/// How far along it a loose blade has come up out of the flesh it is rooted
/// in (a share of its length): past that it lies over it.
const UNDER: f64 = 0.3;
/// How thick the web is midway between two blades, and a blade at its tip,
/// over the blade's root.
const WEB: f64 = 0.35;
const TIP: f64 = 0.2;

/// How wide a loose blade is `t` of the way along, a share of its width: a
/// quill at its root, round at its tip.
fn wide(t: f64) -> f64 {
    let quill = (0.2 + 3.2 * t).min(1.0);
    let round = ((t - 0.7) / 0.3).max(0.0);
    quill * (1.0 - 0.96 * round * round).sqrt()
}

/// Where blade `k` of a row is rooted, in bones along its limb.
fn root(row: &Blades, k: usize) -> f64 {
    let (first, last) = (row.blades[0].at, row.blades[row.blades.len() - 1].at);
    first + (last - first) * k as f64 / (row.count.max(2) - 1) as f64
}

/// The bones a row on `strand` asks for, each hung from the one its blade is
/// rooted on.
pub(super) fn quills(strand: &Strand, row: &Blades, side: &str) -> Vec<Joint> {
    let turn = core::f64::consts::PI;
    (0..row.count)
        .map(|k| {
            let p = Placed::of(strand, row, k);
            let held = p.bones.iter().max_by(|a, b| a.1.total_cmp(&b.1));
            Joint {
                name: format!("{}{}{side}", row.bones, k + 1),
                parent: held.map(|b| b.0.into()),
                head: p.root,
                tail: p.middle(1.0),
                hinge: p.face,
                min: -turn,
                max: turn,
                swing: turn,
            }
        })
        .collect()
}

/// One of a limb's rows of blades placed, each on the bones it moves with.
fn placed(strand: &Strand, rows: &[Blades], r: usize) -> Vec<Placed> {
    let row = &rows[r];
    let led = |o: &Blades| !o.bones.is_empty() && o.bones == row.follows;
    let leader = rows[..r].iter().position(led);
    let mut all: Vec<Placed> = (0..row.count).map(|k| Placed::of(strand, row, k)).collect();
    for (k, p) in all.iter_mut().enumerate() {
        if let Some(first) = strand.quills[r] {
            p.bones = vec![((first + k) as u16, 1.0)];
        } else if let Some(o) = leader
            && let Some(first) = strand.quills[o]
        {
            // Between the two of the other row it is rooted between.
            let (from, to) = (root(&rows[o], 0), root(&rows[o], rows[o].count - 1));
            let last = (rows[o].count - 1) as f64;
            let x = ((root(row, k) - from) / (to - from).max(1e-9) * last).clamp(0.0, last);
            let (j, t) = (x as usize, x.fract());
            p.bones = vec![((first + j) as u16, 1.0 - t)];
            if t > 0.0 {
                p.bones.push(((first + j + 1) as u16, t));
            }
        }
    }
    all
}

/// One blade placed: its root, the way it runs, the way its row does and out
/// of its face.
struct Placed {
    root: DVec3,
    run: DVec3,
    across: DVec3,
    face: DVec3,
    length: f64,
    width: f64,
    /// How far it turns by its tip (radians): along its row, out of its face.
    bend: f64,
    bow: f64,
    /// How far it turns from one edge to the other (radians), out of its face.
    cup: f64,
    bones: Vec<(u16, f64)>,
}

impl Placed {
    /// On its limb's own bones.
    fn of(strand: &Strand, row: &Blades, k: usize) -> Placed {
        let key = |f: fn(&Blade) -> f64, at: f64| {
            along(
                &row.blades.iter().map(|b| (b.at, f(b))).collect::<Vec<_>>(),
                at,
            )
        };
        let at = root(row, k);
        let ring: Ring = strand.ring(at);
        let (s, c) = (sin(key(|b| b.around, at)), cos(key(|b| b.around, at)));
        // Straight out of the skin at the angle it points to.
        let to = key(|b| b.around, at) + key(|b| b.lean, at);
        let out = ring.side * (sin(to) / ring.width) + ring.up * (cos(to) / ring.height);
        let out = out.normalize();
        let sweep = key(|b| b.sweep, at);
        let run = out * cos(sweep) + ring.tangent * sin(sweep);
        let across = ring.tangent * cos(sweep) - out * sin(sweep);
        let face = across.cross(run);
        // A reflected limb's frame is left-handed: its blades turn the other
        // way about their faces to mirror the left's.
        let hand = if strand.reflected { -1.0 } else { 1.0 };
        let roll = hand * key(|b| b.roll, at);
        let (across, face) = (
            across * cos(roll) + face * sin(roll),
            face * cos(roll) - across * sin(roll),
        );
        let skin = ring.side * (s * ring.width) + ring.up * (c * ring.height);
        let mut held = Vec::new();
        bones(strand, ring.arc, 1.0, &mut held);
        Placed {
            root: ring.at + skin * (1.0 - SUNK),
            run,
            across,
            face,
            length: key(|b| b.length, at) * strand.girth,
            width: key(|b| b.width, at) * strand.girth,
            bend: key(|b| b.bend, at),
            bow: hand * key(|b| b.bow, at),
            cup: hand * key(|b| b.cup, at),
            bones: held,
        }
    }

    /// Its middle line, an even arc.
    fn middle(&self, t: f64) -> DVec3 {
        // The mean of a turning heading over the way so far.
        let arc = |turn: f64| {
            let a = turn * t;
            if a.abs() < 1e-6 {
                (1.0, 0.5 * a)
            } else {
                (sin(a) / a, (1.0 - cos(a)) / a)
            }
        };
        let ((on, over), (flat, out)) = (arc(self.bend), arc(self.bow));
        self.root
            + (self.run * (on * flat) + self.across * over + self.face * out) * (self.length * t)
    }

    /// Across it and out of its face, `t` of the way along.
    fn frame(&self, t: f64) -> (DVec3, DVec3) {
        let (a, b) = (self.bend * t, self.bow * t);
        let run = self.run * cos(a) + self.across * sin(a);
        let across = self.across * cos(a) - self.run * sin(a);
        (across, self.face * cos(b) - run * sin(b))
    }

    /// `x` of the way from its shaft to an edge (-1..1), `t` along it, and
    /// out of its face there: an even arc across.
    fn vane(&self, x: f64, t: f64) -> (DVec3, DVec3) {
        let (across, face) = self.frame(t);
        let (off, turn) = (0.5 * self.width * wide(t) * x, 0.5 * self.cup * x);
        let (on, down) = if turn.abs() < 1e-6 {
            (1.0, 0.5 * turn)
        } else {
            (sin(turn) / turn, (1.0 - cos(turn)) / turn)
        };
        let at = self.middle(t) + (across * on - face * down) * off;
        (at, face * cos(turn) + across * sin(turn))
    }
}

/// How far `line` is to move `out` until each of it stands `clear` of the
/// flesh of `strand`: all of it together, so that it keeps its shape.
fn lift(strand: &Strand, line: &[DVec3], out: DVec3, clear: f64) -> f64 {
    let mut up = 0.0;
    for _ in 0..12 {
        let short = line
            .iter()
            .map(|&p| clear - strand.hit(p + out * up).distance)
            .fold(0.0, f64::max);
        if short <= 1e-5 * strand.girth {
            break;
        }
        up += short;
    }
    up
}

/// A part as it is laid, each point with a front and a back.
#[derive(Default)]
struct Sheet {
    points: Vec<DVec3>,
    uvs: Vec<[f64; 2]>,
    bones: Vec<Vec<(u16, f64)>>,
    indices: Vec<u32>,
}

impl Sheet {
    fn point(&mut self, at: DVec3, off: DVec3, uv: [f64; 2], bones: &[(u16, f64)]) -> u32 {
        for p in [at + off, at - off] {
            self.points.push(p);
            self.uvs.push(uv);
            self.bones.push(bones.to_vec());
        }
        self.points.len() as u32 - 2
    }

    /// The front and the back between the points `a`, `b` and, farther along
    /// the blade, `c`, `d`, each cut from `a` to `d` or (`turned`) `b` to `c`.
    fn quad(&mut self, [a, b, c, d]: [u32; 4], turned: bool) {
        let [p, q, r, s] = if turned { [b, d, c, a] } else { [a, b, d, c] };
        self.indices.extend([p, q, r, p, r, s]);
        self.indices.extend([q, p, r, r, p, s].map(|i: u32| i + 1));
    }

    /// Loose blades: each its own, cupped across, over the flesh of the limb
    /// they are rooted on.
    fn loose(&mut self, strand: &Strand, placed: &[Placed], row: &Blades, band: [f64; 2]) {
        const N: usize = VANES.len();
        let thick = 0.5 * row.thick * strand.girth;
        for (k, p) in placed.iter().enumerate() {
            // Out of the flesh on the side it is rooted on.
            let ring = strand.ring(root(row, k));
            let out = p.face
                * if p.face.dot(p.root - ring.at) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
            let deep = strand.hit(p.root).distance.min(0.0);
            let mut last: Option<[u32; N]> = None;
            for (j, &t) in LOOSE.iter().enumerate() {
                let up = (t / UNDER).min(1.0);
                let laid = VANES.map(|(x, _)| p.vane(x, t));
                let clear = deep * (1.0 - up) + 2.0 * thick * up;
                let rise = out * lift(strand, &laid.map(|l| l.0), out, clear);
                let line = core::array::from_fn(|i| {
                    let ((x, share), (at, face)) = (VANES[i], laid[i]);
                    let at = at + rise;
                    let closed = t == 0.0 || t == 1.0;
                    let half = if closed {
                        0.0
                    } else {
                        share * thick * (1.0 - (1.0 - TIP) * t)
                    };
                    let u = (k as f64 + 0.5 + 0.5 * x) / row.count as f64;
                    self.point(
                        at,
                        face * half,
                        [u, band[0] + (band[1] - band[0]) * t],
                        &p.bones,
                    )
                });
                if let Some(before) = last {
                    for i in 0..N - 1 {
                        // Not cut between two points where it is closed, or
                        // its front and its back would share the cut.
                        let shut = |i: usize, t: f64| t == 0.0 || t == 1.0 || VANES[i].1 == 0.0;
                        let turned = shut(i, LOOSE[j - 1]) && shut(i + 1, t);
                        self.quad([before[i], before[i + 1], line[i], line[i + 1]], turned);
                    }
                }
                last = Some(line);
            }
        }
    }

    fn row(&mut self, strand: &Strand, placed: &[Placed], row: &Blades, band: [f64; 2]) {
        if row.web == 0.0 {
            return self.loose(strand, placed, row, band);
        }
        let girth = strand.girth;
        // Where along a blade: evenly, and where its web ends.
        let mut ts = LOOSE;
        if row.web > 0.0 {
            ts = core::array::from_fn(|j| j as f64 / STRETCHES as f64);
        }
        let near = (row.web * STRETCHES as f64).round() as usize;
        if row.web > 0.0 {
            ts[near.max(1)] = row.web;
            if near >= STRETCHES && row.web < 1.0 {
                ts[STRETCHES - 1] = row.web;
                ts[STRETCHES] = 1.0;
            }
        }
        // Flat at both ends, so its two faces close there.
        let thick = |t: f64| {
            if t == 0.0 || t == 1.0 {
                0.0
            } else {
                0.5 * row.thick * girth * (1.0 - (1.0 - TIP) * t)
            }
        };
        let u = |k: usize, x: f64| (k as f64 + x) / row.count as f64;
        let v = |t: f64| band[0] + (band[1] - band[0]) * t;
        // The points two blades share while the web joins them.
        let joined = ts.iter().take_while(|&&t| row.web > 0.0 && t <= row.web);
        let joined = joined.count();
        let mut shared: Vec<Vec<u32>> = Vec::with_capacity(row.count);
        for k in 1..row.count {
            let (a, b) = (&placed[k - 1], &placed[k]);
            let held: Vec<(u16, f64)> = (a.bones.iter().chain(&b.bones))
                .map(|&(j, w)| (j, 0.5 * w))
                .collect();
            let ends = |j: usize| j + 1 == joined;
            shared.push(
                (0..joined)
                    .map(|j| {
                        let t = ts[j];
                        let off = if ends(j) { 0.0 } else { WEB * thick(t) };
                        let at = (a.middle(t) + b.middle(t)) * 0.5;
                        let face = (a.frame(t).1 + b.frame(t).1).normalize_or(a.face);
                        self.point(at, face * off, [u(k, 0.0), v(t)], &held)
                    })
                    .collect(),
            );
        }
        for (k, p) in placed.iter().enumerate() {
            let mut last: Option<[u32; 3]> = None;
            for (j, &t) in ts.iter().enumerate() {
                let (across, face) = p.frame(t);
                let edge = |sheet: &mut Sheet, side: f64, gap: Option<usize>| {
                    let own = p.middle(t) + across * (side * 0.5 * p.width * wide(t));
                    let x = 0.5 + 0.5 * side;
                    let Some(gap) = gap.filter(|_| joined > 0) else {
                        return sheet.point(own, DVec3::ZERO, [u(k, x), v(t)], &p.bones);
                    };
                    if j < joined {
                        return shared[gap][j];
                    }
                    let free = (t - row.web) / (1.0 - row.web);
                    let mid = (placed[gap].middle(t) + placed[gap + 1].middle(t)) * 0.5;
                    let at = mid.lerp(own, free * (2.0 - free));
                    sheet.point(at, DVec3::ZERO, [u(k, x), v(t)], &p.bones)
                };
                let left = edge(self, -1.0, k.checked_sub(1));
                let right = edge(self, 1.0, Some(k).filter(|k| k + 1 < row.count));
                let middle = self.point(p.middle(t), face * thick(t), [u(k, 0.5), v(t)], &p.bones);
                if let Some([l, m, r]) = last {
                    // Cut through the thick one of its two middles, or the
                    // front and the back would share the cut.
                    let root = j == 1;
                    self.quad([l, m, left, middle], !root);
                    self.quad([m, r, middle, right], root);
                }
                last = Some([left, middle, right]);
            }
        }
    }
}

/// A row laid out, for its paint: what one texel across and along it is.
pub(super) struct Laid<'a> {
    pub row: &'a Blades,
    pub limb: usize,
    /// Which of the limb's rows it is.
    pub at: usize,
    pub girth: f64,
    /// The part of the image it has, down v.
    pub band: [f64; 2],
    /// Each blade's length and width, and how far from its middle to the
    /// next one's at its root and its tip (m).
    pub sizes: Vec<[f64; 4]>,
}

impl Laid<'_> {
    /// How wide blade `k`'s share of the row is, `t` of the way along (m).
    pub fn span(&self, k: usize, t: f64) -> f64 {
        let [_, width, root, tip] = self.sizes[k];
        if self.row.web > 0.0 {
            root + (tip - root) * t
        } else {
            width * wide(t)
        }
    }
}

/// The blades' parts, in the order they are described, and how each one's
/// rows are laid out. Both sides of a mirrored row share one image.
pub(super) fn parts<'a>(c: &'a Creature, strands: &[Strand]) -> Vec<(Part, Vec<Laid<'a>>)> {
    let mut sheets: Vec<(&str, Vec<Laid<'a>>)> = Vec::new();
    for (i, l) in c.limbs.iter().enumerate() {
        let Some(strand) = strands.iter().find(|s| s.limb == i) else {
            continue;
        };
        for (at, row) in l.blades.iter().enumerate() {
            let k = sheets.iter().position(|p| p.0 == row.part);
            let k = k.unwrap_or_else(|| {
                sheets.push((&row.part, Vec::new()));
                sheets.len() - 1
            });
            let placed = placed(strand, &l.blades, at);
            let sizes = (0..row.count)
                .map(|k| {
                    let p = &placed[k];
                    let (a, b) = (
                        &placed[k.saturating_sub(1)],
                        &placed[(k + 1).min(row.count - 1)],
                    );
                    let apart = |t: f64| {
                        let n = ((k + 1).min(row.count - 1) - k.saturating_sub(1)).max(1);
                        ((b.middle(t) - a.middle(t)).length() / n as f64).max(p.width * 0.3)
                    };
                    [p.length, p.width, apart(0.0), apart(1.0)]
                })
                .collect();
            sheets[k].1.push(Laid {
                row,
                limb: i,
                at,
                girth: strand.girth,
                band: [0.0, 1.0],
                sizes,
            });
        }
    }
    sheets
        .into_iter()
        .map(|(name, mut rows)| {
            // As much of the image as each is long.
            let longest = |r: &Laid| r.sizes.iter().map(|s| s[0]).fold(0.0, f64::max);
            let total: f64 = rows.iter().map(longest).sum();
            let mut pen = 0.0;
            for r in &mut rows {
                let next = pen + longest(r) / total;
                r.band = [pen, next];
                pen = next;
            }
            let mut s = Sheet::default();
            for r in &rows {
                for strand in strands.iter().filter(|s| s.limb == r.limb) {
                    let placed = placed(strand, &c.limbs[r.limb].blades, r.at);
                    // A hair in from its neighbours' bands.
                    let inset = 0.004 * (r.band[1] - r.band[0]);
                    let band = [r.band[0] + inset, r.band[1] - inset];
                    s.row(strand, &placed, r.row, band);
                }
            }
            let normals = vertex_normals(&s.points, &s.indices);
            let n = s.points.len();
            let (joints, weights) = s.bones.into_iter().map(four).unzip();
            let part = Part {
                name: name.to_string(),
                mesh: finish(&s.points, &normals, &s.uvs, s.indices),
                joints,
                weights,
                coat: Coat {
                    flow: vec![[0.0; 3]; n],
                    length: vec![0.0; n],
                    density: vec![0.0; n],
                    roots: Vec::new(),
                },
                maps: None,
            };
            (part, rows)
        })
        .collect()
}
