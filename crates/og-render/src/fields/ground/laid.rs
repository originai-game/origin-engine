//! Ground laid over a terrain's field: the hill's own surface where the
//! field cannot hold it, over the step behind a cliff's crest
//! ([`crate::Strata::Ground`]). The field lies metres under it there, so
//! what grows on the ground stands on this instead.
//!
//! Kept at the field's samples, in blocks where there is any: how high it
//! lies and how far in from its edge the sample is (m, below 0 past it), at
//! every sample it covers and those next to them. On the GPU it follows the
//! field's halo in the heights buffer (terrain.wgsl `laid_height`): a word
//! for each block, where its samples start (0: it has none), then theirs.

use super::*;

/// Samples along a block's side: `LAID_BLOCK` in terrain.wgsl.
const BLOCK: u32 = 16;
/// The words of a block: a height and an inset for each sample.
const WORDS: usize = (2 * BLOCK * BLOCK) as usize;
/// The height of a sample nothing lies near.
const NONE: f32 = -1e9;

/// What lies over a terrain's field.
#[derive(Debug, PartialEq)]
pub struct LaidGround {
    size: Vec2,
    columns: u32,
    rows: u32,
    words: Vec<f32>,
    range: (f32, f32),
}

/// The height of triangle `t` over `p`, where it is.
fn over(t: &[Vec3; 3], p: Vec2) -> Option<f32> {
    let [a, b, c] = t.map(|v| v.xz());
    let whole = (b - a).perp_dot(c - a);
    if whole.abs() < 1e-9 {
        return None;
    }
    let v = (p - a).perp_dot(c - a) / whole;
    let w = (b - a).perp_dot(p - a) / whole;
    (v >= 0.0 && w >= 0.0 && v + w <= 1.0)
        .then(|| t[0].y + v * (t[1].y - t[0].y) + w * (t[2].y - t[0].y))
}

/// The nearest point to `p` on the way from `a` to `b`: how far, how high.
fn beside([a, b]: [Vec3; 2], p: Vec2) -> (f32, f32) {
    let run = b.xz() - a.xz();
    let t = ((p - a.xz()).dot(run) / run.length_squared().max(1e-12)).clamp(0.0, 1.0);
    let on = a.lerp(b, t);
    (on.xz().distance(p), on.y)
}

impl LaidGround {
    /// The `meshes` (positions about the field's centre, triangles) over a
    /// field of `columns` × `rows` samples spanning `size`; `None` where
    /// they lie over no sample.
    pub fn new<'a>(
        size: Vec2,
        [columns, rows]: [u32; 2],
        meshes: impl IntoIterator<Item = (&'a [[f32; 3]], &'a [u32])>,
    ) -> Option<LaidGround> {
        let last = Vec2::new((columns - 1) as f32, (rows - 1) as f32);
        let cell = size / last;
        // An edge further off than this is out of every cell it could cross.
        let reach = 2.0 * cell.length();
        let across = columns.div_ceil(BLOCK);
        let blocks = (across * rows.div_ceil(BLOCK)) as usize;
        let mut words = vec![0.0f32; blocks];
        let mut range = (f32::MAX, f32::MIN);
        let place = |c: i64, r: i64| Vec2::new(c as f32, r as f32) * cell - 0.5 * size;
        let near = |lo: Vec2, hi: Vec2, by: f32| {
            let a = ((lo + 0.5 * size - by) / cell).ceil().max(Vec2::ZERO);
            let b = ((hi + 0.5 * size + by) / cell).floor().min(last);
            (a.y as i64..=b.y as i64)
                .flat_map(move |r| (a.x as i64..=b.x as i64).map(move |c| (c, r)))
        };
        for (positions, indices) in meshes {
            let at = |i: u32| Vec3::from(positions[i as usize]);
            let mut on: std::collections::BTreeMap<(i64, i64), f32> = Default::default();
            // An edge of one triangle is the mesh's own, by where it lies.
            let key = |i: u32| positions[i as usize].map(f32::to_bits);
            let mut edges: std::collections::BTreeMap<_, (u32, [u32; 2])> = Default::default();
            for &[a, b, c] in indices.as_chunks::<3>().0 {
                let t = [a, b, c].map(at);
                let (lo, hi) = (t[0].min(t[1]).min(t[2]).xz(), t[0].max(t[1]).max(t[2]).xz());
                for (c, r) in near(lo, hi, 0.0) {
                    if let Some(y) = over(&t, place(c, r)) {
                        let held = on.entry((c, r)).or_insert(y);
                        *held = held.max(y);
                    }
                }
                for e in [[a, b], [b, c], [c, a]] {
                    let k = e.map(key);
                    let own = (k[0].min(k[1]), k[0].max(k[1]));
                    edges.entry(own).or_insert((0, e)).0 += 1;
                }
            }
            // Each sample next to one it covers, by the edge nearest to it.
            let mut inset: std::collections::BTreeMap<(i64, i64), (f32, f32)> = Default::default();
            for &(c, r) in on.keys() {
                for (c, r) in (-1..=1).flat_map(|z| (-1..=1).map(move |x| (c + x, r + z))) {
                    if (0..i64::from(columns)).contains(&c) && (0..i64::from(rows)).contains(&r) {
                        inset.insert((c, r), (reach, NONE));
                    }
                }
            }
            for (_, e) in edges.values().filter(|(n, _)| *n == 1) {
                let e = e.map(at);
                let (lo, hi) = (e[0].min(e[1]).xz(), e[0].max(e[1]).xz());
                for at in near(lo, hi, reach) {
                    if let Some(held) = inset.get_mut(&at) {
                        let (far, y) = beside(e, place(at.0, at.1));
                        if far < held.0 {
                            *held = (far, y);
                        }
                    }
                }
            }
            for ((c, r), (far, beside)) in inset {
                let own = match on.get(&(c, r)) {
                    Some(&y) => [y, far],
                    None => [beside, -far],
                };
                if own[0] == NONE {
                    continue;
                }
                let (c, r) = (c as u32, r as u32);
                let block = (r / BLOCK * across + c / BLOCK) as usize;
                if words[block] == 0.0 {
                    words[block] = words.len() as f32;
                    words.extend(std::iter::repeat_n([NONE, -1.0], WORDS / 2).flatten());
                }
                let k = words[block] as usize + 2 * (r % BLOCK * BLOCK + c % BLOCK) as usize;
                // Where two lie over one sample, the one that covers it, and
                // of two that do the upper.
                let held = [words[k], words[k + 1]];
                if (own[1] >= 0.0, own[0]) > (held[1] >= 0.0, held[0]) {
                    words[k..k + 2].copy_from_slice(&own);
                    range = (range.0.min(own[0]), range.1.max(own[0]));
                }
            }
        }
        (words.len() > blocks).then_some(LaidGround {
            size,
            columns,
            rows,
            words,
            range,
        })
    }

    /// Its words in the heights buffer.
    pub(crate) fn words(&self) -> &[f32] {
        &self.words
    }

    /// The lowest and the highest it lies.
    pub(crate) fn range(&self) -> (f32, f32) {
        self.range
    }

    /// How high it lies at sample (`c`, `r`) and how far in that is
    /// (terrain.wgsl `laid_sample`).
    pub(crate) fn sample(&self, c: u32, r: u32) -> Option<[f32; 2]> {
        if c >= self.columns || r >= self.rows {
            return None;
        }
        let across = self.columns.div_ceil(BLOCK);
        let first = self.words[(r / BLOCK * across + c / BLOCK) as usize] as usize;
        let k = first + 2 * (r % BLOCK * BLOCK + c % BLOCK) as usize;
        (first > 0 && self.words[k] > NONE).then(|| [self.words[k], self.words[k + 1]])
    }

    /// The height at `p` of what is laid over the field there, which is cut out
    /// there or not (terrain.wgsl `laid_over_cut`); `None` where nothing is.
    pub fn on(&self, p: Vec2, cut: bool) -> Option<f32> {
        let last = Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32);
        let s = (p + 0.5 * self.size) * last / self.size;
        let i = s.floor().clamp(Vec2::ZERO, last - 1.0);
        let f = (s - i).clamp(Vec2::ZERO, Vec2::ONE);
        let corner = |x: u32, z: u32| self.sample(i.x as u32 + x, i.y as u32 + z).map(Vec2::from);
        let [Some(a), Some(b), Some(c), Some(d)] =
            [corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)]
        else {
            return None;
        };
        let at = a.lerp(b, f.x).lerp(c.lerp(d, f.x), f.y);
        let past = if cut { 0.3 * self.size.x / last.x } else { 0.0 };
        (at.y > -past).then_some(at.x)
    }

    /// The ground's height at `p`, where the field's is `field`, cut out or not
    /// (terrain.wgsl `laid_height`).
    pub fn height(&self, p: Vec2, field: f32, cut: bool) -> f32 {
        self.on(p, cut).map_or(field, |y| field.max(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slab over a field of 33 × 33 samples a metre apart, off the samples
    /// and tilted, 4 m above it: from x -6.4 to 5.3 and z -3.7 to 8.2.
    fn slab() -> LaidGround {
        let y = |x: f32, z: f32| 4.0 + 0.2 * x - 0.1 * z;
        let corners = [[-6.4, -3.7], [5.3, -3.7], [5.3, 8.2], [-6.4, 8.2]];
        let positions = corners.map(|[x, z]| [x, y(x, z), z]);
        LaidGround::new(
            Vec2::splat(32.0),
            [33, 33],
            [(&positions[..], &[0u32, 2, 1, 0, 3, 2][..])],
        )
        .unwrap()
    }

    #[test]
    fn what_grows_stands_on_ground_laid_over_the_field_and_nowhere_past_its_edge() {
        let laid = slab();
        for k in 0..4000u32 {
            let p = Vec2::new((k % 80) as f32, (k / 80) as f32) * 0.31 - Vec2::new(12.0, 7.0);
            let inside = (p.x + 6.4).min(5.3 - p.x).min(p.y + 3.7).min(8.2 - p.y);
            let on = laid.height(p, 0.5, false);
            // The edge is as true as the samples let it be.
            if inside > 0.35 {
                let y = 4.0 + 0.2 * p.x - 0.1 * p.y;
                assert!((on - y).abs() < 0.16, "{p}: {on} for {y}");
            } else if inside < -0.35 {
                assert_eq!(on, 0.5, "{p} is {inside} from the slab");
            }
        }
        // Where the field has come up over it, that is the ground.
        assert_eq!(laid.height(Vec2::ZERO, 9.0, false), 9.0);
    }

    #[test]
    fn ground_past_every_sample_is_none() {
        let positions = [[0.2, 1.0, 0.2], [0.8, 1.0, 0.2], [0.2, 1.0, 0.8]];
        let one = [(&positions[..], &[0u32, 1, 2][..])];
        assert_eq!(LaidGround::new(Vec2::splat(32.0), [33, 33], one), None);
    }
}
