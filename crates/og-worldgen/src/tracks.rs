//! Where the wheels run on a terrain's roads, a texel a sample: what its
//! drawing needs to place a rut finer than the samples lie apart.
//!
//! A sample keeps its signed place across the section, not its distance to a
//! rut: the place runs straight on from one sample to the next, so a value
//! read between two of them is the place there. It comes from the same
//! [`crate::vary::Shape`] that grades, paints and sweeps the road, so a drawn
//! rut lies where the ground and the mesh have it.

use crate::pavement::{Pavement, Road};
use crate::region::{Lattice, Region};

/// A sample no wheels run by.
const NONE: [u8; 4] = [128, 0, 0, 0];

/// A sample's nearest road, and the place along it.
#[derive(Clone, Copy)]
struct Nearest {
    off: f64,
    road: usize,
    along: f64,
    texel: [u8; 4],
}

impl Road {
    /// The innermost rut of its section: its number among the parts on the
    /// ground, and metres from the wheels' line to its two edges.
    fn rut(&self) -> Option<(usize, [f64; 2])> {
        let bands = self.section.graded().map(|(_, band)| band);
        (bands.enumerate()).find(|&(k, _)| self.section.rim(k).is_some())
    }

    /// [`crate::vary::Shape::wheels`] `x` metres right of its line, `t` of
    /// the way from station `k` to the next.
    fn wheels(&self, k: usize, t: f64, x: f64, part: usize) -> (f64, f64, f64) {
        match &self.shape {
            Some(shape) => shape.wheels(&self.section, &shape.between(k, t), x, part),
            None => (x, 1.0, 0.0),
        }
    }
}

impl Pavement {
    /// The wheel tracks over `region`, RGBA8 a sample: the signed place
    /// across the section over the widest it holds (0.5 the wheels' line),
    /// the rut's inner and outer edge over the same, and how the rut lies
    /// there: to 0.5 how deep it is worn, past it how soft low ground is.
    /// `None` when no road here has a rut.
    ///
    /// A sample's texel depends on its own place and its neighbours' alone,
    /// so tiles agree along their edges.
    pub fn tracks(&self, lattice: &Lattice, region: Region) -> Option<Vec<[u8; 4]>> {
        // One sample more on every side: what a sample's neighbours are.
        let wide = region.with_halo(region.halo + 1);
        let (columns, rows) = (wide.columns(), wide.rows());
        let first = wide.index(0, 0);
        let [dx, dz] = lattice.spacing;
        let cell = (dx * dx + dz * dz).sqrt();
        let mut near: Vec<Option<Nearest>> = Vec::new();
        for (i, road) in self.roads().iter().enumerate() {
            let Some((part, [inner, outer])) = road.rut() else {
                continue;
            };
            // As wide past the rut as the loose ground thrown out of it, and
            // the samples a point between them reads.
            let reach = outer + 2.0 * (outer - inner) + 2.0 * cell;
            let ends = [0.0, road.line.length()];
            for (k, w) in road.line.stations.windows(2).enumerate() {
                let (a, b) = (&w[0], &w[1]);
                let (sx, sz) = (b.at[0] - a.at[0], b.at[2] - a.at[2]);
                let len2 = sx * sx + sz * sz;
                // The section may lie as far off the line again as it is wide.
                let band = reach + road.section.half();
                let axis = |axis: usize, n: usize| {
                    let (p, q) = (a.at[2 * axis], b.at[2 * axis]);
                    let at = |v: f64| v / lattice.spacing[axis];
                    let lo = at(p.min(q) - band).ceil() as i64 - first[axis];
                    let hi = at(p.max(q) + band).floor() as i64 - first[axis];
                    lo.max(0)..(hi + 1).min(n as i64)
                };
                for r in axis(1, rows) {
                    for c in axis(0, columns) {
                        let (c, r) = (c as usize, r as usize);
                        let [x, z] = lattice.position(wide.index(c, r));
                        let along = if len2 > 0.0 {
                            ((x - a.at[0]) * sx + (z - a.at[2]) * sz) / len2
                        } else {
                            0.0
                        };
                        let t = along.clamp(0.0, 1.0);
                        let (px, pz) = (x - a.at[0] - sx * t, z - a.at[2] - sz * t);
                        let off = (px * px + pz * pz).sqrt();
                        if near.is_empty() {
                            near = vec![None; columns * rows];
                        }
                        let slot = &mut near[r * columns + c];
                        if slot.is_some_and(|n| n.off <= off) {
                            continue;
                        }
                        let right = sx * pz - sz * px > 0.0;
                        let distance = a.distance + (b.distance - a.distance) * t;
                        // None over a bridge, nor past the road's ends, where
                        // the section runs straight on.
                        let past = (distance <= ends[0] && along < 0.0)
                            || (distance >= ends[1] && along > 1.0);
                        let aside = if past {
                            (sx * (z - a.at[2]) - sz * (x - a.at[0])).abs() / len2.sqrt()
                        } else {
                            off
                        };
                        let (place, worn, soft) =
                            road.wheels(k, t, if right { aside } else { -aside }, part);
                        if place.abs() > reach || off > band {
                            continue;
                        }
                        let bridge = road
                            .bridges
                            .iter()
                            .any(|b| distance > b[0].min(b[1]) && distance < b[0].max(b[1]));
                        let lies = if past || bridge {
                            0.0
                        } else {
                            0.5 * worn + 0.5 * soft
                        };
                        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                        *slot = Some(Nearest {
                            off,
                            road: i,
                            along: distance,
                            texel: [
                                byte(0.5 + 0.5 * place / reach),
                                byte(inner / reach),
                                byte(outer / reach),
                                byte(lies),
                            ],
                        });
                    }
                }
            }
        }
        if near.is_empty() {
            return None;
        }
        // Between two roads, or two legs of one, the place jumps: a point
        // read there would cross ruts that are not there.
        let apart =
            |a: &Nearest, b: &Nearest| a.road != b.road || (a.along - b.along).abs() > 6.0 * cell;
        let mut out = Vec::with_capacity(region.len());
        for r in 1..rows - 1 {
            for c in 1..columns - 1 {
                let at = r * columns + c;
                let Some(own) = &near[at] else {
                    out.push(NONE);
                    continue;
                };
                let torn = (r - 1..=r + 1)
                    .flat_map(|r| &near[r * columns + c - 1..=r * columns + c + 1])
                    .flatten()
                    .any(|n| apart(own, n));
                let [place, inner, outer, lies] = own.texel;
                out.push([place, inner, outer, if torn { 0 } else { lies }]);
            }
        }
        out.iter().any(|t| t[3] > 0).then_some(out)
    }
}
