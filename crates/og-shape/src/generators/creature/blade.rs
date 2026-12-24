//! Blades: thin solid pieces rooted in a row along a limb, a fin's rays with
//! the web between them or a wing's feathers. They are laid out as described
//! rather than sampled, so no cell is too coarse for them.

use super::body::{Ring, Strand, along};
use super::desc::{Blade, Blades, Creature};
use super::skin::{bones, four};
use super::{Coat, Part};
use crate::generators::{finish, vertex_normals};
use glam::DVec3;
use og_core::math::double::{cos, sin};

/// The stretches a blade is cut into along its length.
const STRETCHES: usize = 8;
/// How deep its root stands in the limb's flesh, a share of the way to the
/// limb's middle.
const SUNK: f64 = 0.2;
/// How thick the web is midway between two blades, and a blade at its tip,
/// over the blade's root.
const WEB: f64 = 0.35;
const TIP: f64 = 0.2;

/// One blade placed: its root, the way it runs, the way its row does and out
/// of its face.
struct Placed {
    root: DVec3,
    run: DVec3,
    across: DVec3,
    face: DVec3,
    length: f64,
    width: f64,
    bones: Vec<(u16, f64)>,
}

impl Placed {
    fn of(strand: &Strand, row: &Blades, k: usize) -> Placed {
        let key = |f: fn(&Blade) -> f64, at: f64| {
            along(
                &row.blades.iter().map(|b| (b.at, f(b))).collect::<Vec<_>>(),
                at,
            )
        };
        let (first, last) = (row.blades[0].at, row.blades[row.blades.len() - 1].at);
        let at = first + (last - first) * k as f64 / (row.count.max(2) - 1) as f64;
        let ring: Ring = strand.ring(at);
        let (s, c) = (sin(key(|b| b.around, at)), cos(key(|b| b.around, at)));
        let out = (ring.side * (s / ring.width) + ring.up * (c / ring.height)).normalize();
        let sweep = key(|b| b.sweep, at);
        let run = out * cos(sweep) + ring.tangent * sin(sweep);
        let across = ring.tangent * cos(sweep) - out * sin(sweep);
        let skin = ring.side * (s * ring.width) + ring.up * (c * ring.height);
        let mut held = Vec::new();
        bones(strand, ring.arc, 1.0, &mut held);
        Placed {
            root: ring.at + skin * (1.0 - SUNK),
            run,
            across,
            face: across.cross(run),
            length: key(|b| b.length, at) * strand.girth,
            width: key(|b| b.width, at) * strand.girth,
            bones: held,
        }
    }

    fn middle(&self, t: f64) -> DVec3 {
        self.root + self.run * (self.length * t)
    }

    /// Half its own width: a quill at its root, round at its tip.
    fn half(&self, t: f64) -> f64 {
        let quill = (0.3 + 7.0 * t).min(1.0);
        let round = ((t - 0.7) / 0.3).max(0.0);
        0.5 * self.width * quill * (1.0 - 0.96 * round * round).sqrt()
    }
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

    fn row(&mut self, strand: &Strand, row: &Blades) {
        let placed: Vec<Placed> = (0..row.count).map(|k| Placed::of(strand, row, k)).collect();
        // Where along a blade: evenly, and where its web ends.
        let mut ts: Vec<f64> = (0..=STRETCHES)
            .map(|j| j as f64 / STRETCHES as f64)
            .collect();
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
                0.5 * row.thick * strand.girth * (1.0 - (1.0 - TIP) * t)
            }
        };
        let u = |k: usize, x: f64| (k as f64 + x) / row.count as f64;
        // The points two blades share while the web joins them.
        let joined = ts.iter().take_while(|&&t| row.web > 0.0 && t <= row.web);
        let joined = joined.count();
        let mut shared: Vec<Vec<u32>> = Vec::with_capacity(row.count);
        for k in 1..row.count {
            let (a, b) = (&placed[k - 1], &placed[k]);
            let held: Vec<(u16, f64)> = (a.bones.iter().chain(&b.bones))
                .map(|&(j, w)| (j, 0.5 * w))
                .collect();
            let face = (a.face + b.face).normalize_or(a.face);
            let ends = |j: usize| j + 1 == joined;
            shared.push(
                (0..joined)
                    .map(|j| {
                        let t = ts[j];
                        let off = if ends(j) { 0.0 } else { WEB * thick(t) };
                        let at = (a.middle(t) + b.middle(t)) * 0.5;
                        self.point(at, face * off, [u(k, 0.0), t], &held)
                    })
                    .collect(),
            );
        }
        for (k, p) in placed.iter().enumerate() {
            let mut last: Option<[u32; 3]> = None;
            for (j, &t) in ts.iter().enumerate() {
                let edge = |sheet: &mut Sheet, side: f64, gap: Option<usize>| {
                    let own = p.middle(t) + p.across * (side * p.half(t));
                    let x = 0.5 + 0.5 * side;
                    let Some(gap) = gap.filter(|_| joined > 0) else {
                        return sheet.point(own, DVec3::ZERO, [u(k, x), t], &p.bones);
                    };
                    if j < joined {
                        return shared[gap][j];
                    }
                    let free = (t - row.web) / (1.0 - row.web);
                    let mid = (placed[gap].middle(t) + placed[gap + 1].middle(t)) * 0.5;
                    let at = mid.lerp(own, free * (2.0 - free));
                    sheet.point(at, DVec3::ZERO, [u(k, x), t], &p.bones)
                };
                let left = edge(self, -1.0, k.checked_sub(1));
                let right = edge(self, 1.0, Some(k).filter(|k| k + 1 < row.count));
                let middle = self.point(p.middle(t), p.face * thick(t), [u(k, 0.5), t], &p.bones);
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

/// The blades' parts, in the order they are described.
pub(super) fn parts(c: &Creature, strands: &[Strand]) -> Vec<Part> {
    let mut sheets: Vec<(&str, Sheet)> = Vec::new();
    for s in strands {
        for row in &c.limbs[s.limb].blades {
            let k = sheets.iter().position(|p| p.0 == row.part);
            let k = k.unwrap_or_else(|| {
                sheets.push((&row.part, Sheet::default()));
                sheets.len() - 1
            });
            sheets[k].1.row(s, row);
        }
    }
    sheets
        .into_iter()
        .map(|(name, s)| {
            let normals = vertex_normals(&s.points, &s.indices);
            let n = s.points.len();
            let (joints, weights) = s.bones.into_iter().map(four).unzip();
            Part {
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
            }
        })
        .collect()
}
