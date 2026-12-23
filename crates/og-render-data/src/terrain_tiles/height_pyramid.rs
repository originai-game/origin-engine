//! A height field's coarser levels, and the tile heights and horizons read from them.

use super::beside::{pack, unpack};
use super::*;

/// A field's coarser levels (1 up): each level's samples, the finer
/// level's under a centred tent filter, clamped at the last the finer one
/// knows; and beside them the highest field height under each sample's
/// footprint (the same 3 × 3 of the finer level), which the horizon reads.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightPyramid {
    /// Level k + 1.
    levels: Vec<Level>,
}

/// A horizon's march grows its steps by 1 / this of the distance.
pub(super) const GROWTH: f32 = 32.0;

/// The distance a horizon's march reads next after `d`, on a level whose
/// samples are `step` field cells apart.
pub(super) fn farther(d: f32, step: f32) -> f32 {
    (d * (1.0 + 1.0 / GROWTH)).max(d + step)
}

/// The directions a horizon is kept in, x and z (k · 45° from +x towards
/// +z), written out: along an axis the other coordinate is exactly 0, where
/// a cosine's rounding would read the next row of samples.
pub(super) const AZIMUTHS: [Vec2; HORIZON_AZIMUTHS] = {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    [
        Vec2::new(1.0, 0.0),
        Vec2::new(D, D),
        Vec2::new(0.0, 1.0),
        Vec2::new(-D, D),
        Vec2::new(-1.0, 0.0),
        Vec2::new(-D, -D),
        Vec2::new(0.0, -1.0),
        Vec2::new(D, -D),
    ]
};

/// A horizon angle's bits, from its tangent.
pub(super) fn angle_bits(tan: f32) -> u32 {
    let angle = tan.atan() / std::f32::consts::FRAC_PI_2;
    let top = ((1 << HORIZON_BITS) - 1) as f32;
    ((angle * 0.5 + 0.5) * top).round().clamp(0.0, top) as u32
}

/// The distances (field cells) at which the march of a level `k` tile's
/// horizon reads the field from `s` along `dir`, to its edge.
fn march(layout: &TerrainLayout, k: u32, s: Vec2, dir: Vec2) -> impl Iterator<Item = f32> {
    let step = layout.step(k) as f32;
    let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
    let reach = quads.length();
    std::iter::successors(Some(step), move |d| Some(farther(*d, step))).take_while(move |d| {
        let q = s + dir * *d;
        *d <= reach && q.cmpge(Vec2::ZERO).all() && q.cmple(quads).all()
    })
}

/// Between which distances a march from `s` along `dir` can read a sample
/// inside `r`: a read near `s` is made from the samples `about` it, one `d`
/// away from those d / 16 further about it (two samples of a level whose own
/// are at most d / 32 apart).
fn reads_of(r: &Dug, about: f32, s: Vec2, dir: Vec2) -> Option<(f32, f32)> {
    const WIDER: f32 = 2.0 / GROWTH;
    let (mut from, mut to) = (0.0f32, f32::INFINITY);
    let (lo, hi) = (r.lo - about - s, r.hi + about - s);
    for a in 0..2 {
        // lo - d WIDER <= d dir <= hi + d WIDER, each as k d <= most.
        for (k, most) in [(-dir[a] - WIDER, -lo[a]), (dir[a] - WIDER, hi[a])] {
            if k > 0.0 {
                to = to.min(most / k);
            } else {
                from = from.max(most / k);
            }
        }
    }
    // Rounding never leaves a read out.
    (from, to) = (from * 0.999 - 0.01, to * 1.001 + 0.01);
    (from <= to).then_some((from, to))
}

/// Where horizon texel (`i`, `j`) of tile (`tx`, `tz`) of level `k` lies, in
/// field cells: those past the field's edge all lie on it.
pub(super) fn horizon_place(
    layout: &TerrainLayout,
    (k, tx, tz): (u32, u32, u32),
    i: u32,
    j: u32,
) -> Vec2 {
    let (t, last) = (layout.tile as f32, (layout.horizon_side() - 1) as f32);
    let g = Vec2::new(
        tx as f32 * t + i as f32 * t / last,
        tz as f32 * t + j as f32 * t / last,
    );
    let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
    (g * layout.step(k) as f32).min(quads)
}

/// One coarser level.
#[derive(Clone, Debug, PartialEq)]
struct Level {
    /// Its samples along x and z, its halo not included.
    size: [i64; 2],
    /// Samples it knows beyond them ([`TerrainLayout::halo_at`]).
    halo: i64,
    /// Its heights and its halo's, row-major.
    heights: Vec<f32>,
    /// Its samples' maxima (never its halo's), row-major.
    maxima: Vec<f32>,
}

impl Level {
    /// The height at (`x`, `z`), clamped to its halo.
    fn at(&self, x: i64, z: i64) -> f32 {
        let [w, d] = self.size.map(|n| n + 2 * self.halo);
        let x = (x + self.halo).clamp(0, w - 1);
        let z = (z + self.halo).clamp(0, d - 1);
        self.heights[(z * w + x) as usize]
    }

    fn max(&self, x: i64, z: i64) -> f32 {
        let [w, d] = self.size;
        self.maxima[(z.clamp(0, d - 1) * w + x.clamp(0, w - 1)) as usize]
    }

    /// Filters the samples `lo`..=`hi` (its halo's too) again from the
    /// finer level, `field` when that is the field itself.
    fn filter(
        &mut self,
        layout: &TerrainLayout,
        field: &impl Fn(i64, i64) -> f32,
        finer: Option<&Level>,
        lo: [i64; 2],
        hi: [i64; 2],
    ) {
        let n = finer.map_or([layout.columns.into(), layout.rows.into()], |l| l.size);
        let halo = finer.map_or(layout.halo.into(), |l| l.halo);
        let height = |x: i64, z: i64| match finer {
            None => field(
                x.clamp(-halo, n[0] - 1 + halo),
                z.clamp(-halo, n[1] - 1 + halo),
            ),
            Some(l) => l.at(x, z),
        };
        let max = |x: i64, z: i64| match finer {
            None => field(x.clamp(0, n[0] - 1), z.clamp(0, n[1] - 1)),
            Some(l) => l.max(x, z),
        };
        // The finer sample under one of this level's: every second and the
        // last, and past an edge every second from it.
        let under = |x: i64, axis: usize| {
            let (end, last) = (n[axis] - 1, self.size[axis] - 1);
            if x > last {
                end + 2 * (x - last)
            } else {
                (2 * x).min(end)
            }
        };
        const W: [f32; 3] = [0.25, 0.5, 0.25];
        let [w, d] = self.size;
        for z in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                let (ci, cj) = (under(x, 0), under(z, 1));
                let mut v = 0.0;
                for (b, wz) in W.iter().enumerate() {
                    for (a, wx) in W.iter().enumerate() {
                        v += wx * wz * height(ci + a as i64 - 1, cj + b as i64 - 1);
                    }
                }
                let at = (z + self.halo) * (w + 2 * self.halo) + x + self.halo;
                self.heights[at as usize] = v;
                if (0..w).contains(&x) && (0..d).contains(&z) {
                    let mut v = f32::NEG_INFINITY;
                    for b in -1..=1 {
                        for a in -1..=1 {
                            v = v.max(max(ci + a, cj + b));
                        }
                    }
                    self.maxima[(z * w + x) as usize] = v;
                }
            }
        }
    }
}

impl HeightPyramid {
    /// The pyramid of a field read as `field(column, row)` (its halo's
    /// samples too, [`TerrainData::at`]), for `layout`.
    pub fn new(layout: &TerrainLayout, field: impl Fn(i64, i64) -> f32) -> HeightPyramid {
        let mut levels: Vec<Level> = Vec::new();
        for k in 1..layout.levels {
            let (sx, sz) = layout.samples(k);
            let (size, halo) = ([i64::from(sx), i64::from(sz)], layout.halo_at(k));
            let mut level = Level {
                size,
                halo,
                heights: vec![0.0; ((size[0] + 2 * halo) * (size[1] + 2 * halo)) as usize],
                maxima: vec![0.0; (size[0] * size[1]) as usize],
            };
            let hi = size.map(|n| n - 1 + halo);
            level.filter(layout, &field, levels.last(), [-halo; 2], hi);
            levels.push(level);
        }
        HeightPyramid { levels }
    }

    /// Filters again what field samples `lo`..=`hi` (column, row) reach on
    /// every level after an edit inside them (`field`: the edited one):
    /// the pyramid is then [`HeightPyramid::new`]'s of the edited field.
    pub fn update(
        &mut self,
        layout: &TerrainLayout,
        field: impl Fn(i64, i64) -> f32,
        lo: (i64, i64),
        hi: (i64, i64),
    ) {
        let (mut lo, mut hi) = ([lo.0, lo.1], [hi.0, hi.1]);
        for k in 0..self.levels.len() {
            let (done, rest) = self.levels.split_at_mut(k);
            let level = &mut rest[0];
            let within =
                |v: i64, axis: usize| v.clamp(-level.halo, level.size[axis] - 1 + level.halo);
            // The samples whose tent (one finer sample either side of
            // theirs, 2x, or up to one less from the last on) reads a
            // changed finer one.
            lo = std::array::from_fn(|a| within((lo[a] - 1).div_euclid(2), a));
            hi = std::array::from_fn(|a| within((hi[a] + 2).div_euclid(2), a));
            level.filter(layout, &field, done.last(), lo, hi);
        }
    }

    /// Level `k`'s height at its sample (`x`, `z`), clamped to the terrain
    /// (its halo is not drawn); level 0 is
    /// `field`'s.
    fn at(
        &self,
        field: &impl Fn(i64, i64) -> f32,
        layout: &TerrainLayout,
        k: u32,
        x: i64,
        z: i64,
    ) -> f32 {
        if k == 0 {
            return field(
                x.clamp(0, i64::from(layout.columns) - 1),
                z.clamp(0, i64::from(layout.rows) - 1),
            );
        }
        let level = &self.levels[k as usize - 1];
        let [sx, sz] = level.size;
        level.at(x.clamp(0, sx - 1), z.clamp(0, sz - 1))
    }

    /// Level `k`'s height under field coordinates `s` (in field cells from
    /// the -x, -z corner): bilinear between its samples (every 2^k-th and
    /// the last, whose cell may be shorter: `terrain.wgsl` `level_coord`).
    pub(super) fn height_at(
        &self,
        field: &impl Fn(i64, i64) -> f32,
        layout: &TerrainLayout,
        k: u32,
        s: Vec2,
    ) -> f32 {
        let step = layout.step(k) as f32;
        let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
        let (sx, sz) = layout.samples(k);
        let n = Vec2::new(sx as f32, sz as f32);
        let last = (n - 2.0) * step;
        let span = (quads - last).max(Vec2::splat(1e-6));
        let u = Vec2::select(s.cmpgt(last), n - 2.0 + (s - last) / span, s / step)
            .clamp(Vec2::ZERO, n - 1.0);
        let i = u.floor();
        let f = u - i;
        let (x, z) = (i.x as i64, i.y as i64);
        let h = |x: i64, z: i64| self.at(field, layout, k, x, z);
        let a = h(x, z) + (h(x + 1, z) - h(x, z)) * f.x;
        let b = h(x, z + 1) + (h(x + 1, z + 1) - h(x, z + 1)) * f.x;
        a + (b - a) * f.y
    }

    /// The highest ground near field coordinates `s` on level `k`: the
    /// largest of the four samples around `s` (past level 0, of their
    /// maxima: each the highest of the field a sample's spacing either
    /// side of it), so a peak between two reads is never lowered.
    fn max_at(
        &self,
        field: &impl Fn(i64, i64) -> f32,
        layout: &TerrainLayout,
        k: u32,
        s: Vec2,
    ) -> f32 {
        if k == 0 {
            let (x, z) = (s.x.floor() as i64, s.y.floor() as i64);
            let at = |x: i64, z: i64| self.at(field, layout, 0, x, z);
            return at(x, z)
                .max(at(x + 1, z))
                .max(at(x, z + 1))
                .max(at(x + 1, z + 1));
        }
        let step = layout.step(k) as f32;
        let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
        let (sx, sz) = layout.samples(k);
        let n = Vec2::new(sx as f32, sz as f32);
        let last = (n - 2.0) * step;
        let span = (quads - last).max(Vec2::splat(1e-6));
        let u = Vec2::select(s.cmpgt(last), n - 2.0 + (s - last) / span, s / step)
            .clamp(Vec2::ZERO, n - 1.0);
        let (x, z) = (u.x.floor() as i64, u.y.floor() as i64);
        let at = |x: i64, z: i64| self.levels[k as usize - 1].max(x, z);
        at(x, z)
            .max(at(x + 1, z))
            .max(at(x, z + 1))
            .max(at(x + 1, z + 1))
    }

    /// What this field gives [`Self::max_at`] of a larger one it is part of,
    /// at `s` (outside it too): the largest of the samples around `s` that
    /// are its own, a level past its last being one sample either side of
    /// it. `layout` has every level down to one quad.
    pub(super) fn max_of_part(
        &self,
        field: &impl Fn(i64, i64) -> f32,
        layout: &TerrainLayout,
        k: u32,
        s: Vec2,
    ) -> f32 {
        let top = layout.levels - 1;
        let (sx, sz) = layout.samples(k.min(top));
        let first = (s / 2.0f32.powi(k as i32)).floor();
        let mut most = f32::NEG_INFINITY;
        for z in [first.y as i64, first.y as i64 + 1] {
            for x in [first.x as i64, first.x as i64 + 1] {
                if (0..i64::from(sx)).contains(&x) && (0..i64::from(sz)).contains(&z) {
                    most = most.max(match k.min(top) {
                        0 => field(x, z),
                        k => self.levels[k as usize - 1].max(x, z),
                    });
                }
            }
        }
        most
    }

    /// A tile's horizon: at each of its `horizon_side()²` texels (every
    /// [`HORIZON_SPACING`]-th sample of its level and the last), the
    /// highest elevation of the terrain's ground seen from that point in each of
    /// [`HORIZON_AZIMUTHS`] directions (k · 45° from +x towards +z), out to
    /// the terrain's edge (what stands past it: [`BesideBuild`]): a horizon map (Max, "Horizon mapping", 1988),
    /// marched at distances growing by 1/32 per step, near the texel on
    /// its level's surface, past it on the pyramid's maxima at the level
    /// that covers the gap to the next (the far-field reads of Timonen and
    /// Westerholm, "Scalable Height Field Self-Shadowing", 2010, without
    /// their sweep's shared hull). Each
    /// angle is [`HORIZON_BITS`] over -90° to 90° (0 a horizon straight
    /// down, all ones straight up), two to a word from its low bits
    /// ([`HORIZON_WORDS`] words per texel), texel by texel row-major. Seen in the terrain's
    /// own space (its metres, before its transform).
    pub fn horizon(
        &self,
        layout: &TerrainLayout,
        index: u32,
        field: impl Fn(i64, i64) -> f32,
    ) -> Vec<u32> {
        let mut out = Vec::with_capacity(layout.horizon_words() as usize);
        for row in 0..layout.horizon_side() {
            self.horizon_row(layout, index, &field, row, &mut out);
        }
        out
    }

    /// How steeply a horizon's march from `s`, `h0` high, looks at what it
    /// reads `d` field cells along `dir`.
    fn slope(
        &self,
        field: &impl Fn(i64, i64) -> f32,
        layout: &TerrainLayout,
        k: u32,
        (s, h0): (Vec2, f32),
        dir: Vec2,
        d: f32,
    ) -> f32 {
        let step = layout.step(k) as f32;
        let q = s + dir * d;
        // Out to GROWTH samples, where the steps are one sample of the
        // tile's level, the surface it draws (its level's heights) at the
        // read's own point and distance. The maxima's footprint reaches a
        // sample or two past the read, as far as the read lies from the
        // texel there: taken as at the read's distance, a slope rising
        // towards the sun read up to four times as steep (a level-0 tile's
        // third step found the corner two cells on, at one cell), and a 40°
        // sun set behind every slope over 12° that faced away from it (a
        // 1025² island's west half, black from above: 41% of its land
        // texels against the 7% a ray march finds in shadow).
        let (h, near) = if d <= GROWTH * step {
            (self.height_at(field, layout, k, q), d)
        } else {
            // Past it, the finest level whose maxima (each a sample's
            // spacing either side) cover the gap to the next step: a peak is
            // never stepped over, and is taken at the nearest its read's
            // footprint may have found it, at most a sixteenth of `d` nearer
            // than it stands, so the horizon errs a little high.
            let lv = ((d / (2.0 * GROWTH)).log2().ceil().max(0.0) as u32).min(layout.levels - 1);
            (
                self.max_at(field, layout, lv, q),
                d - 2.0 * layout.step(lv) as f32,
            )
        };
        (h - h0) / (near * (dir * layout.cell()).length())
    }

    /// A tile's horizon after the field samples inside `dug` (in field cells)
    /// changed, from `was`, the one it had before them: every angle whose
    /// march reads one is found again, the others stay. The same bits as
    /// [`Self::horizon`]'s; `None` when none of them moved.
    pub(super) fn horizon_again(
        &self,
        layout: &TerrainLayout,
        index: u32,
        field: impl Fn(i64, i64) -> f32,
        was: &[u32],
        dug: &[Dug],
    ) -> Option<Vec<u32>> {
        let at = layout.locate(index)?;
        let (k, side) = (at.0, layout.horizon_side());
        // Reads past this are of maxima.
        let near = GROWTH * layout.step(k) as f32;
        let quads = Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
        // How far about a point a height read there is made from samples.
        let about = 2.0 * layout.step(k) as f32 + 1.0;
        let mut angles = unpack(was);
        let mut moved = false;
        let mut spans: Vec<(f32, f32)> = Vec::with_capacity(dug.len());
        for (t, angles) in angles.chunks_mut(HORIZON_AZIMUTHS).enumerate() {
            let s = horizon_place(layout, at, t as u32 % side, t as u32 / side);
            let stands =
                (dug.iter()).all(|r| s.cmplt(r.lo - about).any() || s.cmpgt(r.hi + about).any());
            let mut h0 = None;
            for (angle, dir) in angles.iter_mut().zip(AZIMUTHS) {
                let mut height = || *h0.get_or_insert_with(|| self.height_at(&field, layout, k, s));
                spans.clear();
                for r in dug {
                    let Some((from, to)) = reads_of(r, about, s, dir) else {
                        continue;
                    };
                    // A maximum shows the changed ground or ground that
                    // stayed. What cannot have reached the old angle, nor
                    // can now, neither held it nor raises it.
                    if stands && from > near {
                        let over = r.top - height();
                        let d = if over > 0.0 {
                            from * (1.0 - 2.0 / GROWTH)
                        } else {
                            to.min(quads.length())
                        };
                        if angle_bits(over / (d * (dir * layout.cell()).length())) < *angle {
                            continue;
                        }
                    }
                    spans.push((from, to));
                }
                if stands && spans.is_empty() {
                    continue;
                }
                let h0 = height();
                let changed = |d: &f32| spans.iter().any(|r| r.0 <= *d && *d <= r.1);
                let slope = |d: f32| self.slope(&field, layout, k, (s, h0), dir, d);
                // The changed ground first. No other read looks higher than
                // the old angle, so the rest matter only below it.
                let mut best = f32::NEG_INFINITY;
                let first = |d: &f32| !stands || changed(d);
                for d in march(layout, k, s, dir).filter(first) {
                    best = best.max(slope(d));
                }
                let mut now = angle_bits(best);
                if stands && now < *angle {
                    for d in march(layout, k, s, dir).filter(|d| !changed(d)) {
                        let v = slope(d);
                        if v > best {
                            (best, now) = (v, angle_bits(v));
                            if now >= *angle {
                                break;
                            }
                        }
                    }
                }
                moved |= now != *angle;
                *angle = now;
            }
        }
        moved.then(|| pack(&angles))
    }

    /// Adds row `j` of a tile's horizon to those before it.
    pub(super) fn horizon_row(
        &self,
        layout: &TerrainLayout,
        index: u32,
        field: impl Fn(i64, i64) -> f32,
        j: u32,
        out: &mut Vec<u32>,
    ) {
        let at = layout.locate(index).unwrap_or((0, 0, 0));
        let k = at.0;
        let side = layout.horizon_side();
        let place = |i: u32, j: u32| horizon_place(layout, at, i, j);
        // Texels past the field's edge all lie on it: each repeats the one
        // before it.
        let row = (side * HORIZON_WORDS) as usize;
        if j > 0 && place(0, j).y == place(0, j - 1).y {
            out.extend_from_within(out.len() - row..);
            return;
        }
        for i in 0..side {
            let s = place(i, j);
            if i > 0 && s.x == place(i - 1, j).x {
                out.extend_from_within(out.len() - HORIZON_WORDS as usize..);
                continue;
            }
            let h0 = self.height_at(&field, layout, k, s);
            let mut bytes = [0u32; HORIZON_AZIMUTHS];
            for (byte, dir) in bytes.iter_mut().zip(AZIMUTHS) {
                let best = march(layout, k, s, dir)
                    .map(|d| self.slope(&field, layout, k, (s, h0), dir, d))
                    .fold(f32::NEG_INFINITY, f32::max);
                *byte = angle_bits(best);
            }
            for word in bytes.chunks(2) {
                out.push(word.iter().rev().fold(0, |w, b| w << HORIZON_BITS | b));
            }
        }
    }

    /// A tile's `(tile + 3)²` heights: its level's samples (the field's at
    /// level 0), the border its halo's past the terrain's edge, clamped
    /// there without one.
    pub fn tile_heights(
        &self,
        layout: &TerrainLayout,
        index: u32,
        field: impl Fn(i64, i64) -> f32,
    ) -> Vec<f32> {
        let (k, tx, tz) = layout.locate(index).unwrap_or((0, 0, 0));
        let t = layout.tile as i64;
        let side = layout.heights_side() as i64;
        let (sx, sz) = layout.samples(k);
        let past = layout.halo_at(k).min(1);
        let mut out = Vec::with_capacity((side * side) as usize);
        for j in 0..side {
            for i in 0..side {
                let (gx, gz) = (tx as i64 * t + i - 1, tz as i64 * t + j - 1);
                let gx = gx.clamp(-past, i64::from(sx) - 1 + past);
                let gz = gz.clamp(-past, i64::from(sz) - 1 + past);
                out.push(match k {
                    0 => field(gx, gz),
                    _ => self.levels[k as usize - 1].at(gx, gz),
                });
            }
        }
        out
    }
}
