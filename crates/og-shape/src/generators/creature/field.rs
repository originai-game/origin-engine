//! The flesh of one part as a signed field: every strand a tube of
//! elliptic sections, run into its parent over its blend, with its masses
//! added and its hollows taken away. Below 0 is inside.

use super::body::{Blob, Ring, STEPS, Strand};
use super::desc::MassKind;
use glam::DVec3;
use og_core::marching_tets::{smax, smin};
use std::collections::BTreeMap;

/// Where a point falls on a strand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    /// The distance to its flesh, near it.
    pub distance: f64,
    /// Along it, in bones and in metres.
    pub at: f64,
    pub ring: Ring,
    /// Off the centreline in the section's axes, and past an end.
    pub across: f64,
    pub through: f64,
    pub past: f64,
}

/// An ellipsoid's (or, with no third axis, an ellipse's) distance, exact on
/// its surface and close near it.
fn ellipsoid(p: DVec3, r: DVec3) -> f64 {
    let k0 = (p / r).length();
    let k1 = (p / (r * r)).length();
    if k1 < 1e-12 {
        -r.min_element()
    } else {
        k0 * (k0 - 1.0) / k1
    }
}

/// The distance to a limb's end, `p` across, through and past its last
/// ring: [`ellipsoid`]'s, whose square falls off along it evenly by as much
/// as it tapers.
fn cap(p: DVec3, ring: &Ring) -> f64 {
    let r = DVec3::new(ring.width, ring.height, ring.end);
    if ring.taper == 0.0 {
        return ellipsoid(p, r);
    }
    let q = p / r;
    // Past its tip it goes on as steeply as there, or one that tapers fast
    // would turn back in.
    let (past, over) = (q.z.abs().min(1.0), (q.z.abs() - 1.0).max(0.0));
    let along = 0.5 * ring.taper + (1.0 - ring.taper) * past + over;
    let fall = past * (ring.taper + (1.0 - ring.taper) * past);
    let fall = fall + over * ((2.0 - ring.taper).max(0.0) + over);
    let k0 = (q.x * q.x + q.y * q.y + fall).max(0.0).sqrt();
    let k1 = (DVec3::new(q.x, q.y, along) / r).length();
    if k1 < 1e-12 {
        -r.min_element()
    } else {
        k0 * (k0 - 1.0) / k1
    }
}

pub(super) fn blob(b: &Blob, p: DVec3) -> f64 {
    let v = p - b.at;
    ellipsoid(DVec3::from(b.axes.map(|a| v.dot(a))), b.radius)
}

impl Strand {
    /// Where `p` falls on it.
    pub fn hit(&self, p: DVec3) -> Hit {
        self.hit_in(p, (0, self.rings.len() - 1))
    }

    /// Where `p` falls on the rings `low..=high`; infinitely far when it is
    /// beside none of them.
    fn hit_in(&self, p: DVec3, (low, high): (usize, usize)) -> Hit {
        // The section plane a point lies in turns evenly from ring to ring
        // (the tangents interpolated), so the place it answers moves
        // smoothly round a bend. A point ahead of one ring and behind the
        // next lies between them; or it is beside an end's cap.
        let ahead = |r: &Ring| (p - r.at).dot(r.tangent);
        let last = self.rings.len() - 1;
        let first = ahead(&self.rings[low]);
        let mut best: Option<Hit> = None;
        // Of two places on a bend, the one whose flesh is nearer.
        let mut take = |k: usize, t: f64, short: f64| {
            let mut h = self.place(p, k, t);
            h.distance += short;
            if best.is_none_or(|b| h.distance < b.distance) {
                best = Some(h);
            }
        };
        if low == 0 && first < 0.0 {
            take(0, 0.0, 0.0);
        }
        let (mut g0, mut before) = (first, first);
        for (i, w) in self.rings[low..=high].windows(2).enumerate() {
            let g1 = ahead(&w[1]);
            // Inside a tight bend planes ahead cross those behind, and a
            // point comes to lie in two more at once. The nearest it is to
            // that counts for what it falls short, or the flesh would jump.
            if i > 0 && before * g0 > 0.0 && g0 * g1 > 0.0 {
                let short = g0.abs();
                if short <= before.abs() && short < g1.abs() && short < w[0].width.max(w[0].height)
                {
                    take(low + i, 0.0, short);
                }
            }
            if g0 >= 0.0 && g1 < 0.0 {
                let place = |t: f64| p - w[0].at.lerp(w[1].at, t);
                let (mut from, mut to, mut a, mut b) = (0.0, 1.0, g0, g1);
                let mut t = a / (a - b);
                for _ in 0..3 {
                    let g = place(t).dot(w[0].tangent.lerp(w[1].tangent, t));
                    if g >= 0.0 {
                        (from, a) = (t, g);
                    } else {
                        (to, b) = (t, g);
                    }
                    t = from + (to - from) * a / (a - b);
                }
                take(low + i, t, 0.0);
            }
            (before, g0) = (g0, g1);
        }
        if high == last && g0 >= 0.0 {
            take(last - 1, 1.0, 0.0);
        }
        best.unwrap_or_else(|| Hit {
            distance: f64::INFINITY,
            ..self.place(p, low, 0.0)
        })
    }

    /// `p` against the section `t` of the way from ring `k` to the next.
    fn place(&self, p: DVec3, k: usize, t: f64) -> Hit {
        let last = self.rings.len() - 1;
        let ring = self.between(k, t);
        let v = p - ring.at;
        let end = (k == 0 && t == 0.0) || (k + 1 == last && t == 1.0);
        let local = DVec3::new(
            v.dot(ring.side),
            v.dot(ring.up),
            if end { v.dot(ring.tangent) } else { 0.0 },
        );
        let distance = if end {
            cap(local, &ring)
        } else {
            ellipsoid(local, DVec3::new(ring.width, ring.height, 1.0))
        };
        Hit {
            distance,
            at: (k as f64 + t) / STEPS as f64,
            ring,
            across: local.x,
            through: local.y,
            past: local.z,
        }
    }

    /// How far it runs into its parent round `p`: every ring's share by how
    /// near it is, so it changes evenly where the nearest place on a bent
    /// limb jumps from one bone to the next.
    pub fn blend_at(&self, p: DVec3) -> f64 {
        if self.blend <= 0.0 {
            return 0.0;
        }
        let (mut sum, mut total) = (0.0, 0.0);
        for r in &self.rings {
            let near = 1.0 / ((p - r.at).length_squared() + r.width * r.height);
            let w = near * near * near;
            sum += w * r.blend;
            total += w;
        }
        sum / total
    }

    /// The rings whose flesh, with this limb's own ellipsoids, comes within
    /// `reach` of `p`.
    fn span(&self, p: DVec3, reach: f64) -> Option<(usize, usize)> {
        let mut span: Option<(usize, usize)> = None;
        let mut take = |low: usize, high: usize| {
            span = Some(span.map_or((low, high), |s| (s.0.min(low), s.1.max(high))));
        };
        for (i, w) in self.rings.windows(2).enumerate() {
            let d = w[1].at - w[0].at;
            let t = ((p - w[0].at).dot(d) / d.length_squared().max(1e-18)).clamp(0.0, 1.0);
            let r = w
                .iter()
                .map(|r| r.width.max(r.height).max(r.end))
                .fold(0.0, f64::max);
            if (p - w[0].at - d * t).length() - r <= reach {
                take(i, i + 1);
            }
        }
        for b in self.blobs.iter().filter(|b| b.mass.part == self.part) {
            if (p - b.at).length() - b.radius.max_element() <= reach {
                let k = ((b.mass.at * STEPS as f64) as usize).min(self.rings.len() - 2);
                take(k, k + 1);
            }
        }
        span
    }
}

/// One part's flesh.
pub(super) struct Field<'a> {
    pub strands: Vec<&'a Strand>,
    /// The rings of each that matter here.
    spans: Vec<(usize, usize)>,
    /// Each strand's place in the whole part's field.
    pub ids: Vec<usize>,
    /// Each one's own flesh ellipsoids that reach here.
    flesh: Vec<Vec<&'a Blob>>,
    pub hollows: Vec<&'a Blob>,
    /// Ellipsoids of this part on limbs of another.
    pub loose: Vec<&'a Blob>,
    /// Past this from everything, only the bound is answered.
    pub band: f64,
}

impl<'a> Field<'a> {
    pub fn of(part: &str, strands: &'a [Strand], cell: f64) -> Field<'a> {
        let own: Vec<&Strand> = strands.iter().filter(|s| s.part == part).collect();
        let loose: Vec<&Blob> = strands
            .iter()
            .filter(|s| s.part != part)
            .flat_map(|s| &s.blobs)
            .filter(|b| b.mass.part == part)
            .collect();
        let blend = own
            .iter()
            .flat_map(|s| s.blobs.iter().map(|b| b.mass.blend).chain([s.blend]))
            .fold(0.0, f64::max);
        let is = |b: &&Blob, kind: MassKind| b.mass.kind == kind && b.mass.part == part;
        Field {
            flesh: own
                .iter()
                .map(|s| s.blobs.iter().filter(|b| is(b, MassKind::Flesh)).collect())
                .collect(),
            hollows: own
                .iter()
                .flat_map(|s| &s.blobs)
                .filter(|b| is(b, MassKind::Hollow))
                .collect(),
            ids: (0..own.len()).collect(),
            spans: own.iter().map(|s| (0, s.rings.len() - 1)).collect(),
            strands: own,
            loose,
            band: blend + 3.0 * cell,
        }
    }

    /// The cell to sample at: `cell`, or what the thinnest flesh needs of a
    /// part that is not the `body`, whose cell the description chose.
    pub fn finest(&self, cell: f64, body: bool) -> f64 {
        let loose = self.loose.iter().map(|b| b.radius.min_element() / 3.0);
        let limbs = self
            .strands
            .iter()
            .filter(|_| !body)
            .flat_map(|s| &s.rings)
            .map(|r| r.width.min(r.height) / 1.5);
        loose.chain(limbs).fold(cell, f64::min)
    }

    pub fn bounds(&self) -> (DVec3, DVec3) {
        let mut low = DVec3::splat(f64::INFINITY);
        let mut high = DVec3::splat(f64::NEG_INFINITY);
        for s in &self.strands {
            low = low.min(s.low);
            high = high.max(s.high);
        }
        for b in &self.loose {
            let e = DVec3::splat(b.radius.max_element());
            low = low.min(b.at - e);
            high = high.max(b.at + e);
        }
        (low, high)
    }

    /// This field where only what reaches within `radius` of `middle` is
    /// asked: the same answer there, sooner.
    pub fn within(&self, middle: DVec3, radius: f64) -> Field<'a> {
        let reach = radius + self.band;
        // An ellipsoid past its own blend from here changes nothing here.
        let touch = |b: &&'a Blob| {
            (middle - b.at).length() - b.radius.max_element() <= radius + b.mass.blend
        };
        let some = |list: &[&'a Blob]| list.iter().copied().filter(touch).collect::<Vec<_>>();
        let mut near = Field {
            strands: Vec::new(),
            spans: Vec::new(),
            ids: Vec::new(),
            flesh: Vec::new(),
            hollows: some(&self.hollows),
            loose: some(&self.loose),
            band: self.band,
        };
        for (i, &s) in self.strands.iter().enumerate() {
            if let Some(span) = s.span(middle, reach) {
                near.strands.push(s);
                near.spans.push(span);
                near.ids.push(self.ids[i]);
                near.flesh.push(some(&self.flesh[i]));
            }
        }
        near
    }

    pub fn is_empty(&self) -> bool {
        self.strands.is_empty() && self.loose.is_empty()
    }

    /// Where `p` falls on each of its strands, and that one's ellipsoids.
    pub fn hits(&self, p: DVec3) -> impl Iterator<Item = (usize, Hit, &[&'a Blob])> {
        (0..self.strands.len()).map(move |i| {
            let hit = self.strands[i].hit_in(p, self.spans[i]);
            (i, hit, self.flesh[i].as_slice())
        })
    }

    pub fn at(&self, p: DVec3) -> f64 {
        let mut f = f64::INFINITY;
        for (i, h, flesh) in self.hits(p) {
            f = if f.is_finite() {
                let s = self.strands[i];
                let near = (f - h.distance).abs() < s.blend;
                smin(f, h.distance, if near { s.blend_at(p) } else { 0.0 })
            } else {
                h.distance
            };
            for b in flesh {
                f = smin(f, blob(b, p), b.mass.blend);
            }
        }
        for b in &self.loose {
            f = f.min(blob(b, p));
        }
        for b in &self.hollows {
            f = smax(f, -blob(b, p), b.mass.blend);
        }
        f
    }

    /// The field and its slope (four samples, `h` apart).
    pub fn slope(&self, p: DVec3, h: f64) -> (f64, DVec3) {
        const E: [DVec3; 4] = [
            DVec3::new(1.0, -1.0, -1.0),
            DVec3::new(-1.0, -1.0, 1.0),
            DVec3::new(-1.0, 1.0, -1.0),
            DVec3::new(1.0, 1.0, 1.0),
        ];
        let mut mean = 0.0;
        let mut g = DVec3::ZERO;
        for e in E {
            let f = self.at(p + e * h);
            mean += f * 0.25;
            g += e * f;
        }
        (mean, g / (4.0 * h))
    }
}

/// A field cut into cubes, each asking only what reaches it.
pub(super) struct Tiles<'a> {
    side: f64,
    tiles: BTreeMap<[i64; 3], Field<'a>>,
}

impl<'a> Tiles<'a> {
    /// The cubes of `side` holding `points`, good to `margin` round each.
    pub fn of(field: &Field<'a>, points: &[DVec3], side: f64, margin: f64) -> Tiles<'a> {
        let mut tiles = BTreeMap::new();
        for p in points {
            let key = (*p / side).floor().as_i64vec3();
            tiles.entry(key.to_array()).or_insert_with(|| {
                let middle = (key.as_dvec3() + DVec3::splat(0.5)) * side;
                // Half a cube's diagonal.
                field.within(middle, 0.867 * side + margin)
            });
        }
        Tiles { side, tiles }
    }

    /// The field round one of the points the tiles were made of.
    pub fn at(&self, p: DVec3) -> &Field<'a> {
        &self.tiles[&(p / self.side).floor().as_i64vec3().to_array()]
    }
}
