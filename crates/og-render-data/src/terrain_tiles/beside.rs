//! The ground beside a terrain in its tiles' horizons: a world cut into
//! terrains is shaded across their borders as one terrain is.
//!
//! A horizon is a maximum, so what each terrain beside this one adds is
//! found alone and the order they come in does not matter. It is kept apart
//! from the tile's own horizon, which an edit makes again without it.

use super::height_pyramid::{GROWTH, angle_bits, azimuths, farther, horizon_place};
use super::*;
use glam::Mat4;

/// Another terrain as the horizons of one see it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside {
    /// Its first sample from this terrain's, in this one's field cells.
    corner: Vec2,
    /// Its field's extent in this one's field cells.
    quads: Vec2,
    /// Its field cells to one of this terrain's.
    ratio: Vec2,
    /// Its heights' zero above this one's.
    rise: f32,
    /// Its highest ground over this terrain's zero.
    top: f32,
}

impl Beside {
    /// The least a terrain must be able to raise a horizon to be read: the
    /// tangent of 1°.
    const LEAST: f32 = 0.017_455;

    /// `other` seen from `own`, each a layout, its transform and its
    /// height range; `None` for one turned or scaled otherwise (its cells
    /// lie on other lines), or too low and far to raise a horizon by 1°.
    pub fn new(
        own: (&TerrainLayout, Mat4, (f32, f32)),
        other: (&TerrainLayout, Mat4, (f32, f32)),
    ) -> Option<Beside> {
        let axes = |m: Mat4| [m.x_axis, m.y_axis, m.z_axis];
        if axes(own.1) != axes(other.1) {
            return None;
        }
        let to = own
            .1
            .inverse()
            .transform_vector3(other.1.w_axis.truncate() - own.1.w_axis.truncate());
        let (a, b) = (own.0, other.0);
        let cell = a.cell();
        // A transform's last bits change with the world's origin; where a
        // terrain lies does not.
        let corner = (Vec2::new(to.x, to.z) + (a.size - b.size) * 0.5) / cell;
        let corner = (corner * 64.0).round() / 64.0;
        let rise = (to.y * 256.0).round() / 256.0;
        let quads = b.size / cell;
        let own_quads = Vec2::new((a.columns - 1) as f32, (a.rows - 1) as f32);
        let gap = (corner - own_quads).max(-corner - quads).max(Vec2::ZERO) * cell;
        let top = other.2.1 + rise;
        (top - own.2.0 > Self::LEAST * gap.length()).then_some(Beside {
            corner,
            quads,
            ratio: cell / b.cell(),
            rise,
            top,
        })
    }

    /// How far along `dir` from `s` a march up to `far` cells may read it:
    /// a read's footprint reaches past its edge.
    fn crossed(&self, s: Vec2, dir: Vec2, far: f32) -> Option<(f32, f32)> {
        let pad = Vec2::splat(2.0 * far / GROWTH + 1.0) + 2.0 / self.ratio;
        let (lo, hi) = (self.corner - pad - s, self.corner + self.quads + pad - s);
        let (mut from, mut to) = (0.0f32, far);
        for a in 0..2 {
            if dir[a] == 0.0 {
                if lo[a] > 0.0 || hi[a] < 0.0 {
                    return None;
                }
            } else {
                let (p, q) = (lo[a] / dir[a], hi[a] / dir[a]);
                (from, to) = (from.max(p.min(q)), to.min(p.max(q)));
            }
        }
        (from <= to).then_some((from, to))
    }

    /// Farther than any of its ground from any of a field of `quads`.
    fn far(&self, quads: Vec2) -> f32 {
        let span = (self.corner + self.quads).max(quads) - self.corner.min(Vec2::ZERO);
        span.length()
    }
}

/// What the terrains beside one add to a tile's horizon, part way made:
/// [`FieldTiles::begin_beside`], [`FieldTiles::add_beside`] for each and
/// [`FieldTiles::finish_beside`].
#[derive(Clone, Debug)]
pub struct BesideBuild {
    index: u32,
    /// The angles it starts from, a texel's azimuths together.
    angles: Vec<u32>,
    /// Each texel's azimuths a terrain that went lay along (a bit each):
    /// what stays is read there again.
    again: Vec<u8>,
    /// The steepest found since, as `angles`.
    slopes: Vec<f32>,
}

/// The azimuths, those along an axis exactly so: on a small field a cosine
/// that is not quite 0 reads the next column, where a large one's
/// coordinates round it away.
fn straight() -> [Vec2; HORIZON_AZIMUTHS] {
    azimuths().map(|d| Vec2::select(d.abs().cmplt(Vec2::splat(1e-6)), Vec2::ZERO, d))
}

fn unpack(words: &[u32]) -> Vec<u32> {
    let mask = (1 << HORIZON_BITS) - 1;
    let two = |w: &u32| [w & mask, w >> HORIZON_BITS & mask];
    words.iter().flat_map(two).collect()
}

fn pack(angles: &[u32]) -> Vec<u32> {
    let word = |b: &[u32]| b.iter().rev().fold(0, |w, b| w << HORIZON_BITS | b);
    angles.chunks(2).map(word).collect()
}

impl TerrainTile {
    /// This tile with what stands beside its terrain
    /// ([`FieldTiles::finish_beside`]) in its horizon; the rest is shared.
    pub fn with_beside(&self, beside: &[u32]) -> TerrainTile {
        let (own, other) = (unpack(&self.horizon), unpack(beside));
        let highest: Vec<u32> = own.iter().zip(&other).map(|(a, b)| *a.max(b)).collect();
        TerrainTile {
            horizon: pack(&highest).into(),
            ..self.clone()
        }
    }
}

impl FieldTiles {
    /// Starts what the terrains beside this one add to tile `index`: from
    /// nothing, or from `made` (an earlier [`Self::finish_beside`]) less
    /// what `gone` of its terrains added.
    pub fn begin_beside(&self, index: u32, made: Option<&[u32]>, gone: &[Beside]) -> BesideBuild {
        let layout = self.layout();
        let side = layout.horizon_side();
        let texels = (side * side) as usize;
        let mut build = BesideBuild {
            index,
            angles: made.map_or_else(|| vec![0; texels * HORIZON_AZIMUTHS], unpack),
            again: vec![0; texels],
            slopes: vec![f32::NEG_INFINITY; texels * HORIZON_AZIMUTHS],
        };
        let at = layout.locate(index).unwrap_or((0, 0, 0));
        let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
        for b in gone {
            let far = b.far(quads);
            for t in 0..texels {
                let s = horizon_place(layout, at, t as u32 % side, t as u32 / side);
                for (a, dir) in straight().iter().enumerate() {
                    if b.crossed(s, *dir, far).is_some() {
                        build.again[t] |= 1 << a;
                        build.angles[t * HORIZON_AZIMUTHS + a] = 0;
                    }
                }
            }
        }
        build
    }

    /// Adds `other`, which lies `b` from this terrain; one already in what
    /// the build started from (`stays`) only where one that went lay.
    ///
    /// Read where one terrain's march would read it
    /// ([`HeightPyramid::horizon`]): at the same distances, as fine near the
    /// texel and as coarse far from it.
    pub fn add_beside(&self, build: &mut BesideBuild, other: &FieldTiles, b: &Beside, stays: bool) {
        if stays && build.again.iter().all(|&a| a == 0) {
            return;
        }
        let layout = self.layout();
        let at = layout.locate(build.index).unwrap_or((0, 0, 0));
        let (side, k) = (layout.horizon_side(), at.0);
        let step = layout.step(k) as f32;
        let cell = layout.cell();
        let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
        let ((d, heights), (od, others)) = (self.ground(), other.ground());
        let (own, olay) = (Self::deep(layout), Self::deep(other.layout()));
        let field = |c: i64, r: i64| d.at(c, r);
        let ofield = |c: i64, r: i64| od.at(c, r);
        let oquads = Vec2::new((od.columns - 1) as f32, (od.rows - 1) as f32);
        let ratio = b.ratio.max_element();
        // The level of `other` whose samples lie as far apart as this one's.
        let near_level = ((step * ratio).log2().round().max(0.0) as u32).min(olay.levels - 1);
        let far = b.far(quads);
        let mut reads = vec![step];
        while reads[reads.len() - 1] <= far {
            reads.push(farther(reads[reads.len() - 1], step));
        }
        let dirs = straight();
        for j in 0..side {
            if j > 0 && horizon_place(layout, at, 0, j).y == horizon_place(layout, at, 0, j - 1).y {
                break;
            }
            for i in 0..side {
                let s = horizon_place(layout, at, i, j);
                if i > 0 && s.x == horizon_place(layout, at, i - 1, j).x {
                    break;
                }
                let t = (j * side + i) as usize;
                if stays && build.again[t] == 0 {
                    continue;
                }
                let h0 = heights.height_at(&field, &own, k, s);
                for (a, dir) in dirs.iter().enumerate() {
                    if stays && build.again[t] >> a & 1 == 0 {
                        continue;
                    }
                    let Some((from, to)) = b.crossed(s, *dir, far) else {
                        continue;
                    };
                    let reads = &reads[reads.partition_point(|d| *d < from)..];
                    let Some(&first) = reads.first() else {
                        continue;
                    };
                    let metres = (*dir * cell).length();
                    let c = t * HORIZON_AZIMUTHS + a;
                    // Its highest ground at the nearest read: no march that
                    // cannot raise what is there.
                    let over = b.top - h0;
                    let most = over
                        / (if over > 0.0 {
                            first * 0.9
                        } else {
                            to.max(first)
                        } * metres);
                    if most <= build.slopes[c] || angle_bits(most) <= build.angles[c] {
                        continue;
                    }
                    let mut best = build.slopes[c];
                    for &d in reads.iter().take_while(|d| **d <= to) {
                        let q = s + *dir * d;
                        let p = (q - b.corner) * b.ratio;
                        let inside = p.cmpge(Vec2::ZERO).all() && p.cmple(oquads).all();
                        // Where they overlap this terrain's own ground counts.
                        if inside && q.cmpgt(Vec2::ZERO).all() && q.cmplt(quads).all() {
                            continue;
                        }
                        let (h, near) = if d <= GROWTH * step {
                            if !inside {
                                continue;
                            }
                            (others.height_at(&ofield, &olay, near_level, p), d)
                        } else {
                            let lv = (d * ratio / (2.0 * GROWTH)).log2().ceil().max(0.0) as u32;
                            let spacing = 2.0f32.powi(lv as i32) / ratio;
                            (others.max_of_part(&ofield, &olay, lv, p), d - 2.0 * spacing)
                        };
                        best = best.max((h + b.rise - h0) / (near * metres));
                    }
                    build.slopes[c] = best;
                }
            }
        }
    }

    /// What the terrains added give the tile's horizon: `horizon_words()`,
    /// the same whatever order they came in.
    pub fn finish_beside(&self, build: BesideBuild) -> Vec<u32> {
        let layout = self.layout();
        let at = layout.locate(build.index).unwrap_or((0, 0, 0));
        let side = layout.horizon_side();
        let mut angles = build.angles;
        for (a, s) in angles.iter_mut().zip(&build.slopes) {
            *a = (*a).max(angle_bits(*s));
        }
        // Texels past the field's edge repeat the last on it.
        let place = |i: u32, j: u32| horizon_place(layout, at, i, j);
        let row = side as usize * HORIZON_AZIMUTHS;
        for j in 0..side {
            let r = j as usize * row;
            if j > 0 && place(0, j).y == place(0, j - 1).y {
                angles.copy_within(r - row..r, r);
                continue;
            }
            for i in 1..side {
                if place(i, j).x == place(i - 1, j).x {
                    let c = r + i as usize * HORIZON_AZIMUTHS;
                    angles.copy_within(c - HORIZON_AZIMUTHS..c, c);
                }
            }
        }
        pack(&angles)
    }
}
