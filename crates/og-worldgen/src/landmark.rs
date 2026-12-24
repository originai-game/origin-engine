//! Ground a game keeps for what it builds itself: a castle, a temple, a
//! mine's mouth. Roads are routed round a landmark's footprint and come in
//! at its entrances, sites and plots stand off it, and the ground inside it
//! stays as the stages before the roads left it. The generator never makes
//! or moves the landmark: it stays the game's.
//!
//! Every test is on the outline itself, never on the samples inside it, so
//! a footprint smaller than a world's macro spacing still holds.

use crate::region::{Field, Lattice};

/// The ground one landmark takes, in the lattice's metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Landmark {
    /// Its outline, x and z, either way round; it may be concave.
    pub footprint: Vec<[f64; 2]>,
    /// Metres round the outline that stay clear of a road's section, of
    /// sites and of plots.
    pub clearance: f32,
    pub entrances: Vec<Entrance>,
}

/// Where a road reaches a landmark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrance {
    /// On the outline or just off it, x and z.
    pub at: [f64; 2],
    /// Out of the landmark, x and z, of any length: a road's last stretch
    /// runs straight against it.
    pub facing: [f64; 2],
}

impl Landmark {
    pub fn check(&self) -> Result<(), String> {
        let q = &self.footprint;
        if q.len() < 3 || q.iter().flatten().any(|v| !v.is_finite()) {
            return Err("a footprint needs three or more finite points".into());
        }
        let area: f64 = edges(q).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum();
        if area.abs() < 1e-6 {
            return Err("a footprint encloses no ground".into());
        }
        if !(self.clearance.is_finite() && self.clearance >= 0.0) {
            return Err(format!(
                "clearance must be at least 0, got {}",
                self.clearance
            ));
        }
        for (k, e) in self.entrances.iter().enumerate() {
            let [x, z] = e.facing;
            if e.at.iter().chain(&e.facing).any(|v| !v.is_finite()) || x * x + z * z < 1e-12 {
                return Err(format!(
                    "entrances[{k}] needs a finite position and a facing that is not zero"
                ));
            }
        }
        Ok(())
    }

    /// Metres from `p` to the footprint (0 inside).
    pub fn distance(&self, p: [f64; 2]) -> f64 {
        self.along(p, p)
    }

    /// Metres from the segment `a`–`b` to the footprint (0 where they
    /// touch).
    pub fn along(&self, a: [f64; 2], b: [f64; 2]) -> f64 {
        if inside(&self.footprint, a) || inside(&self.footprint, b) {
            return 0.0;
        }
        edges(&self.footprint)
            .map(|(p, q)| between([a, b], [p, q]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Metres from the polygon `q` to the footprint (0 where they overlap).
    pub fn apart(&self, q: &[[f64; 2]]) -> f64 {
        if inside(q, self.footprint[0]) {
            return 0.0;
        }
        edges(q)
            .map(|(a, b)| self.along(a, b))
            .fold(f64::INFINITY, f64::min)
    }

    /// Every parameter that changes what it keeps clear.
    pub fn params(&self, h: &mut og_core::hash::StableHasher) {
        let Landmark {
            footprint,
            clearance,
            entrances,
        } = self;
        h.write_u64(footprint.len() as u64);
        h.write_u32(clearance.to_bits());
        h.write_u64(entrances.len() as u64);
        let doors = entrances.iter().flat_map(|e| [&e.at, &e.facing]);
        for v in footprint.iter().chain(doors).flatten() {
            h.write_u64(v.to_bits());
        }
    }

    /// It, moved by `by`.
    pub fn shifted(&self, by: [f64; 2]) -> Landmark {
        let to = |p: [f64; 2]| [p[0] + by[0], p[1] + by[1]];
        Landmark {
            footprint: self.footprint.iter().copied().map(to).collect(),
            clearance: self.clearance,
            entrances: self
                .entrances
                .iter()
                .map(|e| Entrance { at: to(e.at), ..*e })
                .collect(),
        }
    }
}

/// How much of the ground at each sample `marks` keep from what is graded
/// beside them: 1 inside a footprint, easing to 0 across its clearance.
pub fn held(lattice: &Lattice, region: crate::region::Region, marks: &[Landmark]) -> Field<f32> {
    let columns = region.columns();
    let data = (0..region.len())
        .map(|i| {
            let p = lattice.position(region.index(i % columns, i / columns));
            let keep = |m: &Landmark| {
                let d = m.distance(p);
                let t = 1.0 - d / f64::from(m.clearance).max(1e-9);
                let t = if d == 0.0 { 1.0 } else { t.max(0.0) };
                t * t * (3.0 - 2.0 * t)
            };
            marks.iter().map(keep).fold(0.0, f64::max) as f32
        })
        .collect();
    Field { region, data }
}

fn edges(q: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    (0..q.len()).map(|i| (q[i], q[(i + 1) % q.len()]))
}

/// Whether `p` lies inside the polygon `q` (even-odd).
fn inside(q: &[[f64; 2]], [x, z]: [f64; 2]) -> bool {
    edges(q)
        .filter(|(a, b)| {
            (a[1] > z) != (b[1] > z) && x < a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        })
        .count()
        % 2
        == 1
}

/// Metres from `p` to the segment `a`–`b`.
fn to_segment(p: [f64; 2], [a, b]: [[f64; 2]; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, z) = (a[0] + dx * t - p[0], a[1] + dz * t - p[1]);
    (x * x + z * z).sqrt()
}

/// Metres between two segments (0 where they cross).
fn between(s: [[f64; 2]; 2], t: [[f64; 2]; 2]) -> f64 {
    let side = |[a, b]: [[f64; 2]; 2], p: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    if side(s, t[0]) * side(s, t[1]) < 0.0 && side(t, s[0]) * side(t, s[1]) < 0.0 {
        return 0.0;
    }
    to_segment(s[0], t)
        .min(to_segment(s[1], t))
        .min(to_segment(t[0], s))
        .min(to_segment(t[1], s))
}
