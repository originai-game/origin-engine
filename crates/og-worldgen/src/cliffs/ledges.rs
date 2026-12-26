//! Ledges: a hillside too gentle for one face, stepped by the beds that run
//! through it.
//!
//! Where hard rock lies near the surface of a slope, each bed ends in a low
//! riser and the next one stands back on it, so a layer can be followed along
//! the hill while the hill climbs over the layers (Selby, *Hillslope Materials
//! and Processes*, 1993, ch. 13). The beds are the cliffs' own ([`Beds`]), so
//! one that stands out of a wall runs on over the slope beside it.
//!
//! A few beds at a time make a riser. Its line is where the ground, its
//! roughness smoothed, crosses the riser's foot: a contour of the height in
//! the pile, so beds that dip cut across the hill as they should. The line is
//! parted at joints into panels, and each bed of a panel into blocks, a plane
//! face each. Along it the riser loses its upper beds and is lost under the
//! soil for a stretch, so no one step runs all along the hill. Every block's top runs back along the fall line until the hill
//! has climbed to it and on under the next riser, so the rock is closed
//! however far a block has weathered back. The ground is laid just under the
//! treads.
//!
//! What falls from the risers lies in the gullies and at the foot: there the
//! rock is hidden and the ground counts as talus.

use super::{Beds, Built, CliffMesh, Cliffs, contours, smooth, value};
use crate::{Field, Lattice};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use og_core::hash::{hash_words, mix64, unit24_of64};
use std::collections::BTreeMap;

/// How a cliffs stage steps the slopes that are no cliff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledges {
    /// The slope (degrees) from which the rock shows.
    pub slope: f32,
    /// The mean height of a riser (m).
    pub rise: f32,
    /// How many of its blocks have fallen, 0 to 1.
    pub fallen: f32,
    /// How far down the slope the fallen ones lie (m), and how full the
    /// gullies are with them (0 to 1).
    pub reach: f32,
    pub fill: f32,
}

/// Metres of a mesh's side: what is out of sight is not drawn.
const PART: f32 = 16.0;
/// How far under the rock the ground lies (m).
const UNDER: f32 = 0.08;
/// Metres from one break in a block's face to the next.
const FACET: f32 = 0.5;
/// Metres a riser's foot reaches under its line, into the uneven ground.
const FOOT: f32 = 0.35;

/// The hill the rock is cut from: its ground smoothed, and where rock shows.
struct Hill<'a> {
    p: &'a Cliffs,
    l: &'a Ledges,
    /// Where the first sample stands in the world, and metres to the next.
    first: [f64; 2],
    spacing: Vec2,
    /// The hill without its roughness, and its height in the pile.
    smooth: Field<f32>,
    pile: Field<f32>,
    /// How far each sample is on the slope, and how far its rock lies bare.
    slope: Vec<f32>,
    bare: Field<f32>,
}

impl<'a> Hill<'a> {
    fn new(
        lattice: &Lattice,
        field: &Field<f32>,
        open: &[bool],
        p: &'a Cliffs,
        l: &'a Ledges,
    ) -> Hill<'a> {
        let region = field.region;
        let (w, h) = (region.columns(), region.rows());
        let spacing = Vec2::new(lattice.spacing[0] as f32, lattice.spacing[1] as f32);
        let wide = l.rise.max(spacing.max_element());
        let mut hill = Hill {
            p,
            l,
            first: lattice.position(region.index(0, 0)),
            spacing,
            smooth: Field {
                region,
                data: blur(field, open, 0.7 * wide, spacing),
            },
            pile: field.clone(),
            slope: vec![0.0; w * h],
            bare: field.clone(),
        };
        hill.pile = Field::from_fn(region, |c, r| {
            hill.smooth.at(c, r) + hill.sunk(Vec2::new(c as f32, r as f32) * spacing)
        });
        let tan = {
            let (s, c) = og_core::math::sin_cos(l.slope.to_radians());
            s / c
        };
        // The way up spreads out along a gully, by so much for each metre.
        let broad = 1.5 * wide;
        let up = [0, 1].map(|k| {
            let up = Field::from_fn(region, |c, r| {
                gradient(&hill.smooth, spacing, c, r).normalize_or_zero()[k]
            });
            let data = blur(&up, &vec![true; w * h], broad, spacing);
            Field { region, data }
        });
        let mut bare = vec![0.0f32; w * h];
        for i in (0..w * h).filter(|&i| open[i]) {
            let (c, r) = (i % w, i / w);
            let spreads = [0, 1].map(|k| gradient(&up[k], spacing, c, r)[k]);
            let gully = smooth(0.25, 0.6, (spreads[0] + spreads[1]) * broad);
            // Nothing loose lies on ground much over the angle of repose.
            let climbs = gradient(&hill.smooth, spacing, c, r).length();
            let gully = gully * (1.0 - smooth(0.8, 1.1, climbs));
            hill.slope[i] = smooth(0.4, 0.8, climbs / tan);
            bare[i] = smooth(0.85, 1.15, climbs / tan) * (1.0 - l.fill * gully);
        }
        hill.drop_banks(&mut bare);
        // Rock shows in stretches, not in specks.
        let bare = Field { region, data: bare };
        hill.bare.data = blur(&bare, open, 0.5 * l.rise, spacing);
        hill
    }

    /// What climbs less than a few risers is a bank of soil, not rock.
    fn drop_banks(&self, bare: &mut [f32]) {
        let (w, h) = (self.bare.region.columns(), self.bare.region.rows());
        let mut seen = vec![false; w * h];
        for i in 0..w * h {
            if seen[i] || bare[i] < 0.5 {
                continue;
            }
            let mut patch = vec![i];
            seen[i] = true;
            let mut k = 0;
            while k < patch.len() {
                let (c, r) = (patch[k] % w, patch[k] / w);
                k += 1;
                for z in r.saturating_sub(1)..(r + 2).min(h) {
                    for n in z * w + c.saturating_sub(1)..z * w + (c + 2).min(w) {
                        if !seen[n] && bare[n] >= 0.5 {
                            seen[n] = true;
                            patch.push(n);
                        }
                    }
                }
            }
            let heights = || patch.iter().map(|&i| self.smooth.data[i]);
            let climbs = heights().fold(f32::MIN, f32::max) - heights().fold(f32::MAX, f32::min);
            if climbs < 2.5 * self.l.rise {
                patch.iter().for_each(|&i| bare[i] = 0.0);
            }
        }
    }

    fn world(&self, at: Vec2) -> [f64; 2] {
        [
            self.first[0] + f64::from(at.x),
            self.first[1] + f64::from(at.y),
        ]
    }

    /// How far the pile lies under where it lies at the world's zero.
    fn sunk(&self, at: Vec2) -> f32 {
        let [x, z] = self.world(at);
        let strata = &self.p.strata;
        strata.bend(x, z) as f32 + strata.sunk(strata.block(x, z))
    }

    /// `at` within the ground, in samples.
    fn within(&self, at: Vec2) -> Vec2 {
        let region = self.pile.region;
        let most = Vec2::new(region.columns() as f32, region.rows() as f32) - 1.0;
        (at / self.spacing).clamp(Vec2::ZERO, most)
    }

    fn read(&self, f: &Field<f32>, at: Vec2) -> f32 {
        let size = Vec2::new(f.region.columns() as f32, f.region.rows() as f32);
        let q = self.within(at).min(size - 1.001);
        let (c, r) = (q.x as usize, q.y as usize);
        let t = q - Vec2::new(c as f32, r as f32);
        let row = |r: usize| f.at(c, r) + (f.at(c + 1, r) - f.at(c, r)) * t.x;
        row(r) + (row(r + 1) - row(r)) * t.y
    }

    /// How steeply it climbs along x and z.
    fn slopes(&self, at: Vec2) -> Vec2 {
        let e = 0.75 * self.spacing.max_element();
        let climbs =
            |to: Vec2| self.read(&self.smooth, at + to * e) - self.read(&self.smooth, at - to * e);
        Vec2::new(climbs(Vec2::X), climbs(Vec2::Y)) / (2.0 * e)
    }

    fn uphill(&self, at: Vec2) -> Vec2 {
        self.slopes(at).normalize_or_zero()
    }

    /// Where the hill stands as high in the pile as `crest`, up the fall line
    /// from `at`, and `on` further; or its brow, where that is lower, and how
    /// high that is.
    fn climb(&self, at: Vec2, crest: f32, on: f32) -> (Vec2, f32) {
        let step = 0.5 * self.spacing.max_element();
        let (mut q, mut gone, mut up) = (at, 0.0, self.uphill(at));
        let mut stands = self.read(&self.pile, q);
        while stands < crest && gone < 5.0 * self.l.rise {
            let next = q + up * step;
            let height = self.read(&self.pile, next);
            if height <= stands {
                return (q, stands);
            }
            (q, stands) = (next, height);
            gone += step;
            up = (up + self.uphill(q)).normalize_or(up);
        }
        (q + up * on, stands)
    }
}

/// How steeply `f` climbs at a sample along x and z.
fn gradient(f: &Field<f32>, spacing: Vec2, c: usize, r: usize) -> Vec2 {
    let (w, h) = (f.region.columns(), f.region.rows());
    let (a, b) = (c.saturating_sub(1), (c + 1).min(w - 1));
    let (d, e) = (r.saturating_sub(1), (r + 1).min(h - 1));
    Vec2::new(
        (f.at(b, r) - f.at(a, r)) / ((b - a) as f32 * spacing.x),
        (f.at(c, e) - f.at(c, d)) / ((e - d) as f32 * spacing.y),
    )
}

/// Steps the slopes of `field` that no cliff has taken (`open`), off the water
/// and the roads (`owned`), adding rock to what is `built`, its slope to the
/// walls and what has fallen to the aprons.
pub(super) fn ledges(
    lattice: &Lattice,
    field: &mut Field<f32>,
    open: &[bool],
    owned: &[bool],
    built: &mut Built,
    p: &Cliffs,
    l: &Ledges,
) {
    let (w, h) = (field.region.columns(), field.region.rows());
    let hill = Hill::new(lattice, field, open, p, l);
    let spacing = hill.spacing;
    let cell = spacing.max_element();
    let salt = mix64(u64::from(p.seed) ^ 0x1ed9e);
    let unit = |words: [u64; 4]| unit24_of64(mix64(hash_words(words) ^ salt));
    // The lowest riser may begin in the soil below what shows.
    let about = blur(&hill.bare, &vec![true; w * h], 1.5 * l.rise, spacing);
    let seen = |i: usize| about[i] > 0.03;
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for i in (0..w * h).filter(|&i| seen(i)) {
        low = low.min(hill.pile.data[i]);
        high = high.max(hill.pile.data[i]);
    }
    if low >= high {
        return;
    }
    let beds = Beds::new(p, low - 4.0 * l.rise, high + 4.0 * l.rise);
    let mut parts: BTreeMap<[i32; 2], CliffMesh> = BTreeMap::new();
    let mut top = vec![f32::MIN; w * h];
    let mut feet = vec![f32::MAX; w * h];
    let begins = risers(&beds, p, l, salt);
    for pair in begins.windows(2) {
        // The beds of one riser.
        let (from, to) = (pair[0], pair[1]);
        let riser = beds.first + from as i64;
        let stack = leaves(&beds, from..to, p, &unit);
        let foot = beds.beds[from].0;
        let crest = beds.beds[to - 1].0 + beds.beds[to - 1].1;
        let near = |c: usize, r: usize| [0, 1, w, w + 1].iter().any(|k| seen(r * w + c + k));
        // The deepest a block of the riser over this one can lie back.
        let deepest = 0.7 * l.rise + 1.2 * p.relief;
        for (k, line) in contours(&hill.pile, w, h, foot, &near)
            .into_iter()
            .enumerate()
        {
            let line: Vec<Vec2> = line
                .iter()
                .map(|&(c, r)| Vec2::new(c, r) * spacing)
                .collect();
            let key = |j: usize, what: u64| [what, riser as u64, k as u64, j as u64];
            let joints = part(&line, p.joint, 0.25 * l.rise + 0.5 * cell, |j| {
                unit(key(j, 2))
            });
            // Where each joint runs back to: up the fall line until the hill
            // stands as high as the crest, and on under the next riser.
            let on = deepest + 1.5 * cell;
            let back: Vec<(Vec2, f32)> = (joints.iter())
                .map(|&(at, _)| hill.climb(at, crest, on))
                .collect();
            for j in 1..joints.len() {
                let [(a, along), (b, end)] = [joints[j - 1], joints[j]];
                let ((mut ka, ra), (mut kb, rb)) = (back[j - 1], back[j]);
                // A brow lower than the crest keeps the beds under it.
                let reached = 0.5 * (ra + rb);
                let stack = &stack[..stack.partition_point(|b| b.y + 0.6 * b.thick < reached)];
                let middle = 0.5 * (a + b);
                // Somewhere under it the rock shows.
                let over = 0.5 * (ka + kb);
                let hold = [0.0, 0.35, 0.7].map(|t| hill.read(&hill.bare, middle.lerp(over, t)));
                let hold = hold.into_iter().fold(0.0, f32::max);
                let barred = [a, middle, b, over].iter().any(|&q| {
                    let on = hill.within(q).round();
                    owned[on.y as usize * w + on.x as usize]
                });
                if barred
                    || stack.is_empty()
                    || hold < 0.4 + 0.25 * unit(key(j, 3))
                    || a.distance(b) < 0.05
                {
                    continue;
                }
                // Where soil holds, a riser breaks down bed by bed along the
                // hill until it lies over all of them, and it sinks into the
                // soil where the slope eases. None holds on a riser that is
                // steep anywhere: under a brow only its foot is.
                let steep = [0.0, 0.25, 0.5].map(|t| hill.slopes(middle.lerp(over, t)).length());
                let soil = 1.0 - smooth(0.8, 1.05, steep.into_iter().fold(0.0, f32::max));
                let broken = value(along / (2.5 * p.joint), riser as f32 + 0.5, salt ^ 0xb7);
                let lost = smooth(
                    0.0,
                    0.8,
                    broken + 2.0 * l.fallen - 0.6 + 0.4 * (unit(key(j, 8)) - 0.5),
                );
                let sunk = 1.0 - smooth(0.3, 0.8, hold + 0.3 * (unit(key(j, 9)) - 0.5));
                let left = 1.0 - soil * (1.0 - (1.0 - lost) * (1.0 - sunk));
                let kept = (left * beds_of(stack) as f32).round() as i32;
                let Some(first) = stack.first().map(|leaf| leaf.bed) else {
                    continue;
                };
                let whole = stack.len();
                let stack = &stack[..stack.partition_point(|leaf| leaf.bed < first + kept)];
                let Some(last) = stack.last() else {
                    continue;
                };
                if stack.len() < whole {
                    // The hill lies over what is left as soon as it is as high.
                    [ka, kb] = [a, b].map(|q| hill.climb(q, last.y + last.thick, 0.5 * cell).0);
                }
                let run = 0.5 * (a.distance(ka) + b.distance(kb));
                // How far back the panel stands, wandering along the hill,
                // and above which bed its blocks have fallen.
                let wander = value(along / (3.0 * p.joint), riser as f32, salt);
                let panel = p.relief * (0.6 + 0.55 * wander + 0.5 * (unit(key(j, 4)) - 0.5));
                let gone = (unit(key(j, 5)) < l.fallen).then(|| {
                    let kept = (unit(key(j, 6)) * stack.len() as f32) as usize;
                    (kept, (0.35 + 0.65 * unit(key(j, 7))) * 0.5 * l.rise)
                });
                let faces: Vec<Vec<Block>> = (stack.iter().enumerate())
                    .map(|(n, leaf)| {
                        let lean = (leaf.y - foot) * p.batter.to_radians();
                        let fell = gone.map_or(0.0, |(kept, by)| if n >= kept { by } else { 0.0 });
                        let stands = panel + leaf.back + lean + fell;
                        let bed = u64::from(leaf.bed.cast_unsigned());
                        let roll = |k: usize, what: u64| unit(key(j * 64 + k, what + bed * 64));
                        // What is the leaf's own, not its whole bed's.
                        let own = |k: usize, what: u64| {
                            unit(key(
                                j * 64 + k,
                                40 + what + (n as u64 + 1) * 1024 + bed * 65536,
                            ))
                        };
                        blocks(
                            &Cliffs {
                                joint: leaf.joint,
                                ..*p
                            },
                            l,
                            [along, end],
                            stands,
                            deepest.min(0.9 * run),
                            &roll,
                            &own,
                        )
                    })
                    .collect();
                let far = |n: usize| {
                    let over = faces.get(n + 1..).unwrap_or_default();
                    let over = over.iter().flatten().map(|b| b.deepest());
                    over.fold(0.0, f32::max)
                };
                let part = (middle / PART).floor().as_ivec2();
                let m = parts.entry(part.to_array()).or_insert_with(|| CliffMesh {
                    layer: p.layer,
                    bed: p.bed,
                    rise: l.rise,
                    ..CliffMesh::default()
                });
                let lies = hill.sunk(middle);
                for (n, row) in faces.iter().enumerate() {
                    let Leaf { y, thick, bed, .. } = stack[n];
                    // Each bed parts a little to one side of where the riser
                    // does, and the panel beside it from the same place.
                    let [(a, ka), (b, kb)] = [(j - 1, (a, ka)), (j, (b, kb))].map(|(at, own)| {
                        let off = p.rock.contrast
                            * 0.7
                            * (unit([
                                10 + 64 * u64::from(bed.cast_unsigned()),
                                riser as u64,
                                k as u64,
                                at as u64,
                            ]) - 0.5);
                        let beside = if off > 0.0 {
                            at + 1
                        } else {
                            at.wrapping_sub(1)
                        };
                        match (joints.get(beside), back.get(beside)) {
                            (Some(&(q, _)), Some(&(kq, _))) if off != 0.0 => {
                                (own.0.lerp(q, off.abs()), own.1.lerp(kq, off.abs()))
                            }
                            _ => own,
                        }
                    });
                    let at = |t: f32, depth: f32, y: f32| {
                        let front = a.lerp(b, t);
                        let back = ka.lerp(kb, t);
                        let q = front + (back - front).normalize_or_zero() * depth;
                        // Beds dip and fold within a panel too.
                        let [x, z] = hill.world(q);
                        let [mx, mz] = hill.world(middle);
                        let bent = (p.strata.bend(x, z) - p.strata.bend(mx, mz)) as f32;
                        Vec3::new(q.x, y - lies - bent, q.y)
                    };
                    let whole = n + 1 == stack.len();
                    let depth = if whole { run } else { far(n) + 0.15 };
                    let under = if n == 0 {
                        0.0
                    } else {
                        faces[n - 1].iter().map(Block::deepest).fold(0.0, f32::max)
                    };
                    let low = if n == 0 { y - FOOT } else { y };
                    // An arris wears where nothing covers it.
                    let next = faces.get(n + 1).map_or(f32::MAX, |over| {
                        over.iter().map(Block::least).fold(f32::MAX, f32::min)
                    });
                    let worn = |along: f32, depth: f32| {
                        let chip = value(along / 0.5, y, salt ^ 0xa1).max(0.0);
                        let round = p.rock.wear * p.bed.min(p.joint) * (0.3 + 2.5 * chip * chip);
                        round
                            .min((next - depth).max(0.0))
                            .clamp(0.004, 0.45 * thick)
                    };
                    for block in row {
                        let mut mesh = Laying {
                            m,
                            bed,
                            along,
                            wide: end - along,
                        };
                        lay(&mut mesh, block, [low, y + thick], depth, under, worn, &at);
                    }
                    let high = y + thick;
                    for block in row {
                        // By a face the ground keeps to its foot.
                        for q in &block.points {
                            let on = at(q.x, q.y, y);
                            let near = (on.xz() / spacing).floor().max(Vec2::ZERO);
                            for z in near.y as usize..(near.y as usize + 2).min(h) {
                                for x in near.x as usize..(near.x as usize + 2).min(w) {
                                    let foot = &mut feet[z * w + x];
                                    *foot = foot.min(on.y);
                                }
                            }
                        }
                        let d = block.deepest();
                        let [from, to] = [0, block.points.len() - 1].map(|k| block.points[k].x);
                        let corners = [(from, d), (to, d), (to, depth), (from, depth)]
                            .map(|(t, depth)| at(t, depth, high));
                        for t in [[0, 1, 2], [0, 2, 3]] {
                            raise(&mut top, w, h, spacing, t.map(|k| corners[k]));
                        }
                    }
                }
            }
        }
    }
    settle(field, built, open, &hill, &top, &feet);
    strew(built, open, &hill, &top);
    built.faces.extend(
        parts
            .into_values()
            .filter(|m| !m.indices.is_empty())
            .map(|mut m| {
                for q in &mut m.positions {
                    q[0] = (hill.first[0] + f64::from(q[0])) as f32;
                    q[2] = (hill.first[1] + f64::from(q[2])) as f32;
                }
                m
            }),
    );
}

/// The beds that begin a riser: where one's lot is the least of those near it,
/// of the place in the pile alone, so a riser is the same beds along the hill.
fn risers(beds: &Beds, p: &Cliffs, l: &Ledges, salt: u64) -> Vec<usize> {
    let spread = (0.5 * (l.rise / p.bed - 1.0)).round().clamp(0.0, 64.0) as i64;
    let lot = |bed: i64| mix64(hash_words([1, bed as u64]) ^ salt);
    (0..beds.beds.len())
        .filter(|&n| {
            let bed = beds.first + n as i64;
            (1..=spread).all(|d| lot(bed) < lot(bed - d) && lot(bed) < lot(bed + d))
        })
        .collect()
}

/// Parts the beds of a riser into the leaves that weather back by themselves.
fn leaves(
    beds: &Beds,
    of: std::ops::Range<usize>,
    p: &Cliffs,
    unit: &dyn Fn([u64; 4]) -> f32,
) -> Vec<Leaf> {
    let mut stack = Vec::new();
    for n in of {
        let (y, thick, hard, stand) = beds.beds[n];
        let bed = beds.first + n as i64;
        let soft = if hard > 0.0 { 1.0 - stand / 1.7 } else { 1.0 };
        // A massive bed has no more leaves to show.
        let lamina = p.rock.lamina * (p.within(thick).bed / p.bed);
        let count = ((thick / lamina).round() as usize).clamp(1, 24);
        let at = |k: usize| match k {
            0 => 0.0,
            k if k == count => 1.0,
            k => (k as f32 + 0.7 * (unit([8, bed as u64, k as u64, 0]) - 0.5)) / count as f32,
        };
        for k in 0..count {
            let etched = unit([9, bed as u64, k as u64, 0]);
            stack.push(Leaf {
                y: y + thick * at(k),
                thick: thick * (at(k + 1) - at(k)),
                bed: bed as i32,
                joint: p.spacing(thick),
                back: 0.45 * p.relief * soft + p.rock.etch * etched * etched,
            });
        }
    }
    stack
}

/// How many beds a stack of leaves is of.
fn beds_of(stack: &[Leaf]) -> i32 {
    match stack {
        [first, .., last] => last.bed - first.bed + 1,
        _ => stack.len() as i32,
    }
}

/// Lays the ground under the rock whose treads are `top`: as low as the
/// lowest tread and the `feet` of the faces by it, or its ramp from one sample
/// to the next would stand out before the riser. Beside the rock the hill is
/// as smooth as under it.
fn settle(
    field: &mut Field<f32>,
    built: &mut Built,
    open: &[bool],
    hill: &Hill,
    top: &[f32],
    feet: &[f32],
) {
    let (w, h) = (field.region.columns(), field.region.rows());
    let level = |k: usize| {
        if top[k] == f32::MIN {
            hill.smooth.data[k]
        } else {
            top[k]
        }
    };
    for i in (0..w * h).filter(|&i| open[i]) {
        if top[i] == f32::MIN {
            field.data[i] += (hill.smooth.data[i] - field.data[i]) * hill.slope[i];
            continue;
        }
        let (c, r) = (i % w, i / w);
        let mut least = top[i].min(feet[i]);
        for z in r.saturating_sub(1)..(r + 2).min(h) {
            for k in z * w + c.saturating_sub(1)..z * w + (c + 2).min(w) {
                least = least.min(level(k));
            }
        }
        field.data[i] = least - UNDER;
        built.aprons[i] = 0.0;
        let climbs = gradient(&hill.smooth, hill.spacing, c, r).length();
        built.walls[i] = og_core::math::atan(climbs).to_degrees();
    }
}

/// What has fallen lies below the rock it came from, most of it close by.
fn strew(built: &mut Built, open: &[bool], hill: &Hill, top: &[f32]) {
    let w = hill.pile.region.columns();
    let (cell, reach) = (hill.spacing.max_element(), hill.l.reach);
    for i in (0..top.len()).filter(|&i| open[i] && top[i] == f32::MIN) {
        let mut q = Vec2::new((i % w) as f32, (i / w) as f32) * hill.spacing;
        let mut gone = 0.0;
        while gone < reach {
            q += hill.uphill(q) * cell;
            gone += cell;
            let on = hill.within(q).round();
            if top[on.y as usize * w + on.x as usize] != f32::MIN {
                built.aprons[i] = built.aprons[i].max(1.0 - smooth(0.3, 1.0, gone / reach));
                break;
            }
        }
    }
}

/// A leaf of a bed: its foot in the pile, how thick it is, whose it is and how
/// far back it has weathered (m).
struct Leaf {
    y: f32,
    thick: f32,
    bed: i32,
    /// How far apart its bed's joints stand (m).
    joint: f32,
    back: f32,
}

/// The front of one block: its corners from one joint to the next, as the
/// share of the panel along it and how far back it stands (m).
struct Block {
    points: Vec<Vec2>,
}

impl Block {
    fn least(&self) -> f32 {
        self.points.iter().map(|p| p.y).fold(f32::MAX, f32::min)
    }

    fn deepest(&self) -> f32 {
        self.points.iter().map(|p| p.y).fold(0.0, f32::max)
    }
}

/// One bed of a panel `from` one place along the line `to` another, standing
/// back `stands`, in its blocks, none further back than `deepest`.
fn blocks(
    p: &Cliffs,
    l: &Ledges,
    [from, to]: [f32; 2],
    stands: f32,
    deepest: f32,
    roll: &dyn Fn(usize, u64) -> f32,
    leaf: &dyn Fn(usize, u64) -> f32,
) -> Vec<Block> {
    let long = to - from;
    let mut cuts = vec![0.0f32];
    // The panel as a whole lies askew of the hill, and its face is broken
    // rock: hollows a hand deep, finer ones in them.
    let askew = p.relief * 0.5 * (roll(0, 19) - 0.5);
    let salt = (leaf(0, 2) * 16_777_216.0) as u64;
    let rough = p.rock.swell + p.relief * (0.05 + 0.15 * p.rock.fracture);
    let broken = |t: f32| {
        let s = from + t * long;
        rough * (value(s / 1.1, 0.5, salt) + 0.7 * value(s / 0.45, 1.5, salt))
    };
    // Rock that has lain open breaks finer than a fresh face: pieces half a
    // joint long where it holds, an eighth where it is shattered.
    let piece = (p.joint * (0.5 - 0.375 * p.rock.fracture)).max(0.2);
    // Most are short and a few long.
    let mut on = 0.0;
    for k in 0..12 {
        let u = roll(k, 11);
        on += piece * (0.4 + 3.0 * u * u);
        if on > long - 0.4 * piece {
            break;
        }
        cuts.push(on / long);
    }
    cuts.push(1.0);
    (1..cuts.len())
        .map(|k| {
            let (a, b) = (cuts[k - 1], cuts[k]);
            let own = p.relief * (0.2 + 0.6 * p.rock.fracture) * (roll(k, 12) + leaf(k, 0));
            // One that has come off by itself.
            let off = if roll(k, 17) < 0.3 * l.fallen {
                (0.3 + 0.7 * roll(k, 18)) * 0.5 * l.rise
            } else {
                0.0
            };
            let turn = p.relief * (0.15 + 0.4 * p.rock.disorder) * (leaf(k, 1) - 0.5);
            let d = (stands + own + off).clamp(0.02, deepest);
            let (da, db) = ((d - turn).max(0.0), (d + turn).max(0.0));
            let mut points = vec![Vec2::new(a, da), Vec2::new(b, db)];
            // A corner broken off.
            let chip = (0.15 + 0.35 * roll(k, 15)) * 0.5;
            if roll(k, 14) < p.rock.fracture {
                let cut = chip * (b - a) * long;
                if roll(k, 16) < 0.5 {
                    points[0].y += cut;
                    points.insert(1, Vec2::new(a + chip * (b - a), da));
                } else {
                    points[1].y += cut;
                    points.insert(1, Vec2::new(b - chip * (b - a), db));
                }
            }
            // Its corners, and enough between them to break the line.
            let mut line = vec![points[0]];
            for pair in points.windows(2) {
                let steps = ((pair[1].x - pair[0].x) * long / FACET).ceil().max(1.0) as usize;
                line.extend((1..=steps).map(|k| pair[0].lerp(pair[1], k as f32 / steps as f32)));
            }
            for q in &mut line {
                q.y = (q.y + askew * (q.x - 0.5) + broken(q.x)).clamp(0.0, deepest);
            }
            Block { points: line }
        })
        .collect()
}

/// The mesh a block goes to, its bed and its panel's place along the line.
struct Laying<'a> {
    m: &'a mut CliffMesh,
    bed: i32,
    along: f32,
    wide: f32,
}

impl Laying<'_> {
    /// A quad facing `out`, its corners in turn, with their uvs.
    fn quad(&mut self, corners: [Vec3; 4], uvs: [[f32; 2]; 4], out: Vec3) {
        let across = (corners[2] - corners[0]).cross(corners[3] - corners[1]);
        let n = across.normalize_or_zero();
        if across.length_squared() < 1e-10 {
            return;
        }
        let flip = n.dot(out) < 0.0;
        let n = if flip { -n } else { n };
        let base = self.m.positions.len() as u32;
        for k in 0..4 {
            self.m.positions.push(corners[k].to_array());
            self.m.normals.push(n.to_array());
            self.m.uvs.push(uvs[k]);
            self.m.beds.push(self.bed);
        }
        let turn = if flip {
            [0, 2, 1, 0, 3, 2]
        } else {
            [0, 1, 2, 0, 2, 3]
        };
        self.m.indices.extend(turn.map(|k| base + k));
    }
}

/// Lays a block between two heights of the pile: its front, its worn upper
/// edge, its top back to `depth`, its two sides and what hangs over `under`.
fn lay(
    to: &mut Laying,
    block: &Block,
    [low, high]: [f32; 2],
    depth: f32,
    under: f32,
    worn: impl Fn(f32, f32) -> f32,
    at: &dyn Fn(f32, f32, f32) -> Vec3,
) {
    let us: Vec<f32> = (block.points.iter())
        .map(|q| to.along + q.x * to.wide)
        .collect();
    for (k, pair) in block.points.windows(2).enumerate() {
        let [a, b] = [pair[0], pair[1]];
        let (ua, ub) = (us[k], us[k + 1]);
        let (wa, wb) = (worn(ua, a.y), worn(ub, b.y));
        let front = [
            at(a.x, a.y, low),
            at(b.x, b.y, low),
            at(b.x, b.y, high - wb),
            at(a.x, a.y, high - wa),
        ];
        let outward = at(0.5 * (a.x + b.x), 0.0, low) - at(0.5 * (a.x + b.x), 1.0, low);
        to.quad(
            front,
            [[ua, low], [ub, low], [ub, high - wb], [ua, high - wa]],
            outward,
        );
        let (ia, ib) = (a.y + wa, b.y + wb);
        let edge = [front[3], front[2], at(b.x, ib, high), at(a.x, ia, high)];
        to.quad(
            edge,
            [[ua, high - wa], [ub, high - wb], [ub, high], [ua, high]],
            outward + Vec3::Y,
        );
        let far = depth.max(ia.max(ib) + 0.05);
        let tread = [edge[3], edge[2], at(b.x, far, high), at(a.x, far, high)];
        let v = |d: f32, from: f32| high + d - from;
        to.quad(
            tread,
            [[ua, high], [ub, high], [ub, v(far, ib)], [ua, v(far, ia)]],
            Vec3::Y,
        );
        if under > a.y.min(b.y) + 0.01 {
            let deep = under + 0.05;
            let below = [
                front[0],
                front[1],
                at(b.x, deep.max(b.y), low),
                at(a.x, deep.max(a.y), low),
            ];
            to.quad(
                below,
                [[ua, low], [ub, low], [ub, low - deep], [ua, low - deep]],
                Vec3::NEG_Y,
            );
        }
    }
    let ends = [
        (block.points[0], us[0], -1.0),
        (block.points[block.points.len() - 1], us[us.len() - 1], 1.0),
    ];
    for (q, u, way) in ends {
        let far = depth.max(q.y + 0.3);
        let side = [
            at(q.x, q.y, low),
            at(q.x, far, low),
            at(q.x, far, high),
            at(q.x, q.y, high),
        ];
        let out = (at(1.0, 0.0, low) - at(0.0, 0.0, low)) * way;
        let back = u + far - q.y;
        to.quad(side, [[u, low], [back, low], [back, high], [u, high]], out);
    }
}

/// Parts a line at joints some `apart` metres from one another, and sooner
/// where a straight face would stray from it by `most`: each joint's place
/// and how far along the line it is.
fn part(line: &[Vec2], apart: f32, most: f32, unit: impl Fn(usize) -> f32) -> Vec<(Vec2, f32)> {
    let mut joints = vec![(line[0], 0.0f32)];
    let (mut from, mut along) = (0, 0.0f32);
    for k in 1..line.len() {
        let (start, begun) = joints[joints.len() - 1];
        let next = along + line[k].distance(line[k - 1]);
        let long = apart * (0.45 + 1.1 * unit(joints.len()));
        let chord = line[k] - start;
        let strays = |q: &Vec2| (*q - start).perp_dot(chord).abs() > most * chord.length();
        if k > from + 1 && (next - begun > long || line[from + 1..k].iter().any(strays)) {
            joints.push((line[k - 1], along));
            from = k - 1;
        }
        along = next;
    }
    joints.push((line[line.len() - 1], along));
    joints
}

/// The highest rock of `faces` over each sample of `field`.
pub(super) fn tops(lattice: &Lattice, field: &Field<f32>, faces: &[CliffMesh]) -> Vec<f32> {
    let (w, h) = (field.region.columns(), field.region.rows());
    let first = lattice.position(field.region.index(0, 0));
    let spacing = Vec2::new(lattice.spacing[0] as f32, lattice.spacing[1] as f32);
    let mut top = vec![f32::MIN; w * h];
    for m in faces {
        for t in m.indices.as_chunks::<3>().0 {
            let corners = t.map(|v| {
                let [x, y, z] = m.positions[v as usize];
                let from = |v: f32, k: usize| (f64::from(v) - first[k]) as f32;
                Vec3::new(from(x, 0), y, from(z, 1))
            });
            raise(&mut top, w, h, spacing, corners);
        }
    }
    top
}

/// Raises the samples under a triangle to it.
fn raise(top: &mut [f32], w: usize, h: usize, spacing: Vec2, t: [Vec3; 3]) {
    let [a, b, c] = t.map(|q| q.xz() / spacing);
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-9 {
        return;
    }
    let most = Vec2::new(w as f32, h as f32) - 1.0;
    let low = a.min(b).min(c).ceil().max(Vec2::ZERO);
    let high = a.max(b).max(c).floor().min(most);
    if low.cmpgt(high).any() {
        return;
    }
    for r in low.y as usize..=high.y as usize {
        for q in low.x as usize..=high.x as usize {
            let at = Vec2::new(q as f32, r as f32) - a;
            let (u, v) = (at.perp_dot(c - a) / area, (b - a).perp_dot(at) / area);
            if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 {
                let y = t[0].y + u * (t[1].y - t[0].y) + v * (t[2].y - t[0].y);
                let on = &mut top[r * w + q];
                *on = on.max(y);
            }
        }
    }
}

/// `f` over the samples that `count`, smoothed over some `radius` metres.
fn blur(f: &Field<f32>, count: &[bool], radius: f32, spacing: Vec2) -> Vec<f32> {
    let (w, h) = (f.region.columns(), f.region.rows());
    let mut sum: Vec<[f64; 2]> = (f.data.iter().zip(count))
        .map(|(&v, &on)| if on { [f64::from(v), 1.0] } else { [0.0; 2] })
        .collect();
    // Three boxes are near enough a bell.
    for _ in 0..3 {
        for (lines, step, long, gap) in [(h, 1, w, spacing.x), (w, w, h, spacing.y)] {
            let half = (0.6 * radius / gap).round().max(1.0) as usize;
            let stride = if step == 1 { w } else { 1 };
            let mut line = vec![[0.0f64; 2]; long + 1];
            for k in 0..lines {
                for i in 0..long {
                    let v = sum[k * stride + i * step];
                    line[i + 1] = [line[i][0] + v[0], line[i][1] + v[1]];
                }
                for i in 0..long {
                    let (a, b) = (i.saturating_sub(half), (i + half + 1).min(long));
                    let n = (b - a) as f64;
                    sum[k * stride + i * step] = [0, 1].map(|q| (line[b][q] - line[a][q]) / n);
                }
            }
        }
    }
    (sum.iter().zip(&f.data))
        .map(|(&[v, n], &own)| if n > 1e-6 { (v / n) as f32 } else { own })
        .collect()
}
