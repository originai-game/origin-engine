//! A stone bridge under a road's deck: one wall as thick as the bridge is
//! wide, laid by [`masonry`], its arches the wall's openings and its piers
//! what stands between them, with a parapet along either side. Numbers, never
//! a style.
//!
//! It is laid level and then moved up and down with the deck, each point as
//! far as the deck's height there: courses and arches climb with a road that
//! climbs and bow with one that bows, and joints stay upright.
//!
//! Its frame: x along the bridge from the first bank, y up, z to its right.

use super::Mesh;
use super::masonry::{self, Cut, Face, Laid, Masonry};
use glam::DVec2;
use og_core::hash::{mix64, unit24_of64};
use std::collections::BTreeMap;

/// How a bridge is built, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    /// The widest an arch spans, and its rise as a share of its span: 0.5 is
    /// half a circle.
    pub span: f64,
    pub rise: f64,
    /// A pier's thickness, and how far an end wall stands out from its bank.
    pub pier: f64,
    /// The depth of an arch's wedges, and of the wall over them.
    pub ring: f64,
    pub cover: f64,
    /// How far its walls run on into the banks, and how deep they stand
    /// under the lowest ground.
    pub abutment: f64,
    pub footing: f64,
    /// The parapets' height and thickness; no height, no parapets.
    pub parapet: [f64; 2],
    pub laid: Masonry,
}

/// Where a bridge stands.
pub struct Site<'a> {
    /// Metres from bank to bank, and across its deck.
    pub length: f64,
    pub width: f64,
    /// Its walls' top, under the deck, at x.
    pub top: &'a dyn Fn(f64) -> f64,
    /// The ground at x and z.
    pub ground: &'a dyn Fn(f64, f64) -> f64,
    pub seed: u64,
}

/// The narrowest opening worth an arch.
const LEAST: f64 = 0.5;

impl Bridge {
    pub fn check(&self) -> Result<(), String> {
        self.laid.check()?;
        for (name, v, least) in [
            ("span", self.span, LEAST),
            ("pier", self.pier, 0.2),
            ("ring", self.ring, 0.05),
            ("cover", self.cover, 0.05),
            ("abutment", self.abutment, 0.0),
            ("footing", self.footing, 0.0),
            ("parapet", self.parapet[0], 0.0),
            ("parapetWidth", self.parapet[1], 0.05),
        ] {
            if !(v.is_finite() && v >= least) {
                return Err(format!("a bridge's {name} is {least} m or more, not {v}"));
            }
        }
        if !(self.rise > 0.0 && self.rise <= 0.5) {
            return Err(format!(
                "a bridge's rise is over 0 and at most 0.5 of its span, not {}",
                self.rise
            ));
        }
        Ok(())
    }

    /// Its openings from bank to bank over `length` metres, all as wide.
    fn openings(&self, length: f64) -> Vec<[f64; 2]> {
        let n = ((length - self.pier) / (self.span + self.pier))
            .ceil()
            .max(1.0);
        let wide = (length - (n + 1.0) * self.pier) / n;
        if wide < LEAST {
            return Vec::new();
        }
        (0..n as usize)
            .map(|i| self.pier + (wide + self.pier) * i as f64)
            .map(|s| [s, s + wide])
            .collect()
    }

    /// The middles of its piers over `length` metres: where it may be cut.
    pub fn piers(&self, length: f64) -> Vec<f64> {
        let openings = self.openings(length);
        openings
            .windows(2)
            .map(|w| (w[0][1] + w[1][0]) / 2.0)
            .collect()
    }

    /// Lays the stretch of it from `from` to `to` (0, `length` or a pier's
    /// middle).
    pub fn lay(&self, site: &Site, [from, to]: [f64; 2]) -> Result<Laid, String> {
        self.check()?;
        let ends = [
            if from <= 0.0 {
                from - self.abutment
            } else {
                from
            },
            if to >= site.length {
                to + self.abutment
            } else {
                to
            },
        ];
        let m = &self.laid;
        let half = site.width / 2.0 + self.parapet[1];
        // The lowest ground across it, metre by metre, and how deep under
        // its top that lets it stand.
        let cells = (ends[1] - ends[0]).ceil().max(1.0) as usize;
        let across = (2.0 * half).ceil() as usize;
        let low: Vec<f64> = (0..=cells)
            .map(|i| {
                let x = ends[0] + i as f64;
                let at = |k: usize| (site.ground)(x, 2.0 * half * k as f64 / across as f64 - half);
                (0..=across).map(at).fold(f64::INFINITY, f64::min)
            })
            .collect();
        let deep = |i: usize| low[i] - (site.top)(ends[0] + i as f64);
        let lowest = (0..=cells).map(deep).fold(f64::INFINITY, f64::min) - self.footing;
        let openings = self.openings(site.length);
        let crown = -(self.cover + self.ring);
        let spring = crown - openings.first().map_or(0.0, |s| self.rise * (s[1] - s[0]));
        // From the springing down course by course, however deep this stretch
        // goes, so its courses run on in the next.
        let mut down = vec![spring];
        while down[down.len() - 1] > lowest.min(spring - 0.5 * m.course) {
            let draw = f64::from(unit24_of64(mix64(site.seed ^ down.len() as u64)));
            let tall = m.course * (1.0 + m.vary * 0.6 * (draw - 0.5));
            down.push(down[down.len() - 1] - tall);
        }
        let bottom = down[down.len() - 1];

        let line = |z: f64, back: bool, cuts: Vec<Cut>| {
            let mut points = vec![DVec2::new(ends[0], -z), DVec2::new(ends[1], -z)];
            if back {
                points.reverse();
            }
            Face {
                points,
                closed: false,
                corners: [None; 2],
                cuts,
                broken: Vec::new(),
            }
        };
        let cuts = (openings.into_iter())
            .filter(|s| s[0] >= from && s[1] <= to)
            .map(|s| Cut {
                s: s.map(|v| v - ends[0]),
                y: [bottom, crown],
                rise: crown - spring,
                ring: self.ring,
            })
            .collect();
        let wall = line(half, false, cuts);
        let up = masonry::courses(std::slice::from_ref(&wall), [spring, 0.0], m, site.seed)?;
        let levels: Vec<f64> = down
            .into_iter()
            .rev()
            .chain(up.into_iter().skip(1))
            .collect();
        let mut out = masonry::lay(&wall, 2.0 * half, &levels, m, site.seed)?;
        // What stands deeper than its footing under the ground is never seen.
        let buried = |p: &[f32; 3]| {
            let x = f64::from(p[0]);
            let i = (x - ends[0]).clamp(0.0, cells as f64) as usize;
            let ground = low[i].min(low[(i + 1).min(cells)]);
            f64::from(p[1]) + (site.top)(x) < ground - self.footing.max(0.2)
        };
        for mesh in [&mut out.stones, &mut out.breaks, &mut out.core] {
            *mesh = without(mesh, &buried);
        }
        if self.parapet[0] > 0.0 {
            for (i, side) in [1.0, -1.0].into_iter().enumerate() {
                let seed = site.seed ^ (i as u64 + 1) << 56;
                let f = line(side * half, side < 0.0, Vec::new());
                let rows = [0.0, self.parapet[0]];
                let levels = masonry::courses(std::slice::from_ref(&f), rows, m, seed)?;
                out.append(&masonry::lay(&f, self.parapet[1], &levels, m, seed)?);
            }
        }
        // Long prisms bow with the deck only where they have corners.
        let bends = bends(site.top, ends);
        for mesh in [&mut out.core, &mut out.collision] {
            for &x in &bends {
                split(mesh, x as f32);
            }
        }
        for mesh in [
            &mut out.stones,
            &mut out.breaks,
            &mut out.core,
            &mut out.collision,
        ] {
            for (i, p) in mesh.positions.iter_mut().enumerate() {
                let x = f64::from(p[0]);
                p[1] = (f64::from(p[1]) + (site.top)(x)) as f32;
                if let Some(n) = mesh.normals.get_mut(i) {
                    let climb = ((site.top)(x + 0.1) - (site.top)(x - 0.1)) / 0.2;
                    let v = glam::Vec3::from(*n) - glam::Vec3::X * (n[1] * climb as f32);
                    *n = v.normalize_or_zero().to_array();
                }
            }
        }
        Ok(out)
    }
}

/// The most a wall's body strays from the deck's bow, in metres.
const BOW: f64 = 0.005;

/// Where a line from `a` to `b` bends to keep within [`BOW`] of `top`.
fn bends(top: &dyn Fn(f64) -> f64, [a, b]: [f64; 2]) -> Vec<f64> {
    let n = (2.0 * (b - a)).ceil().max(1.0) as usize;
    let at = |i: usize| a + (b - a) * i as f64 / n as f64;
    let ys: Vec<f64> = (0..=n).map(|i| top(at(i))).collect();
    let mut out = Vec::new();
    let mut from = 0;
    for to in 2..=n {
        let climb = (ys[to] - ys[from]) / (to - from) as f64;
        let strays = |i: usize| (ys[from] + climb * (i - from) as f64 - ys[i]).abs() > BOW;
        if (from + 1..to).any(strays) {
            from = to - 1;
            out.push(at(from));
        }
    }
    out
}

/// `m` without the triangles whose corners are all `gone`, and without the
/// vertices only they held.
fn without(m: &Mesh, gone: &dyn Fn(&[f32; 3]) -> bool) -> Mesh {
    let gone: Vec<bool> = m.positions.iter().map(gone).collect();
    let mut to = vec![u32::MAX; m.positions.len()];
    let mut out = Mesh::default();
    for t in m.indices.as_chunks::<3>().0 {
        if t.iter().all(|&i| gone[i as usize]) {
            continue;
        }
        for &i in t {
            let i = i as usize;
            if to[i] == u32::MAX {
                to[i] = out.positions.len() as u32;
                out.positions.push(m.positions[i]);
                out.normals.extend(m.normals.get(i));
                out.uvs.extend(m.uvs.get(i));
                out.colors.extend(m.colors.get(i));
            }
            out.indices.push(to[i]);
        }
    }
    out
}

/// Cuts every triangle that crosses the plane at `x` along it.
fn split(m: &mut Mesh, x: f32) {
    let mut cut: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut indices = Vec::with_capacity(m.indices.len());
    for t in std::mem::take(&mut m.indices).as_chunks::<3>().0 {
        let side = t.map(|i| m.positions[i as usize][0] - x);
        if side.iter().all(|&v| v >= 0.0) || side.iter().all(|&v| v <= 0.0) {
            indices.extend(t);
            continue;
        }
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            let (sa, sb) = (side[e], side[(e + 1) % 3]);
            if sa <= 0.0 {
                left.push(a);
            }
            if sa >= 0.0 {
                right.push(a);
            }
            if sa * sb < 0.0 {
                let (lo, hi) = (a.min(b) as usize, a.max(b) as usize);
                let at = *cut.entry((lo as u32, hi as u32)).or_insert_with(|| {
                    let k = (x - m.positions[lo][0]) / (m.positions[hi][0] - m.positions[lo][0]);
                    let mix = |a: f32, b: f32| a + (b - a) * k;
                    let (p, q) = (m.positions[lo], m.positions[hi]);
                    m.positions.push([x, mix(p[1], q[1]), mix(p[2], q[2])]);
                    if !m.normals.is_empty() {
                        let (p, q) = (m.normals[lo], m.normals[hi]);
                        m.normals.push([0, 1, 2].map(|i| mix(p[i], q[i])));
                    }
                    if !m.uvs.is_empty() {
                        let (p, q) = (m.uvs[lo], m.uvs[hi]);
                        m.uvs.push([0, 1].map(|i| mix(p[i], q[i])));
                    }
                    if !m.colors.is_empty() {
                        let (p, q) = (m.colors[lo], m.colors[hi]);
                        m.colors.push([0, 1, 2, 3].map(|i| mix(p[i], q[i])));
                    }
                    m.positions.len() as u32 - 1
                });
                left.push(at);
                right.push(at);
            }
        }
        for poly in [left, right] {
            for k in 1..poly.len().saturating_sub(1) {
                indices.extend([poly[0], poly[k], poly[k + 1]]);
            }
        }
    }
    m.indices = indices;
}
