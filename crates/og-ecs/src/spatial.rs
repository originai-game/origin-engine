//! A spatial hash over entities' positions, for neighbourhood queries on
//! entities without colliders: everything within a radius, the k nearest.
//!
//! The index is a snapshot of positions taken when it is built
//! ([`crate::World::spatial`], [`crate::SystemContext::spatial`]): it owns
//! its data and does not follow later writes. Answers are deterministic by
//! construction: positions are read as stored (f32), distances computed in
//! f64, and every answer is ordered by distance, then by entity id, so ties
//! never depend on storage order.

use crate::entity::Entity;
use crate::registry::{FieldRef, SchemaId};
use og_core::reflect::FieldType;
use og_core::{Error, ErrorKind, Result};

/// What a spatial index holds. `field` is a `vec3` (or `vec2`, at z = 0)
/// field of a component: every entity that has that component (and every
/// component of `with`, and none of `without`) is placed at its value.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialDesc {
    pub field: FieldRef,
    /// The cell size; 0 picks one from the points' spread (about two points
    /// per cell on average). Answers do not depend on it, only speed does.
    pub cell: f32,
    pub with: Vec<SchemaId>,
    pub without: Vec<SchemaId>,
}

/// One answer: an entity and its distance from the query's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neighbour {
    pub entity: Entity,
    pub distance: f64,
}

fn by_distance(a: &Neighbour, b: &Neighbour) -> std::cmp::Ordering {
    a.distance
        .total_cmp(&b.distance)
        .then(a.entity.cmp(&b.entity))
}

/// A built index. See the module docs.
#[derive(Clone, Debug)]
pub struct SpatialHash {
    /// Points in entity order.
    points: Vec<(Entity, [f64; 3])>,
    cell: f64,
    /// (cell key, point index), sorted.
    cells: Vec<([i64; 3], u32)>,
    /// The bounds of the points (min, max).
    bounds: ([f64; 3], [f64; 3]),
}

/// Cells past this many along an axis per query fall back to a scan.
const MAX_SPAN: i64 = 64;

impl SpatialHash {
    /// An index of `points` (entity, position). `cell` 0 picks one.
    pub fn new(mut points: Vec<(Entity, [f32; 3])>, cell: f32) -> Result<SpatialHash> {
        if !cell.is_finite() || cell < 0.0 {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("a spatial cell size is 0 (automatic) or positive, got {cell}"),
            ));
        }
        og_core::sort::sort_by_key(&mut points, |(e, _)| *e);
        let points: Vec<(Entity, [f64; 3])> = points
            .into_iter()
            .filter(|(_, p)| p.iter().all(|v| v.is_finite()))
            .map(|(e, p)| (e, p.map(f64::from)))
            .collect();
        let mut lo = [0.0f64; 3];
        let mut hi = [0.0f64; 3];
        if let Some((_, first)) = points.first() {
            lo = *first;
            hi = *first;
        }
        for (_, p) in &points {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let cell = if cell > 0.0 {
            f64::from(cell)
        } else {
            // About two points per cell over the occupied axes.
            let extents: Vec<f64> = (0..3).map(|k| hi[k] - lo[k]).filter(|e| *e > 0.0).collect();
            if extents.is_empty() || points.len() < 2 {
                1.0
            } else {
                let volume: f64 = extents.iter().product();
                let per = og_core::math::double::pow(
                    volume * 2.0 / points.len() as f64,
                    1.0 / extents.len() as f64,
                );
                per.max(1e-3)
            }
        };
        let mut cells: Vec<([i64; 3], u32)> = points
            .iter()
            .enumerate()
            .map(|(i, (_, p))| (key(p, cell), i as u32))
            .collect();
        og_core::sort::sort(&mut cells);
        Ok(SpatialHash {
            points,
            cell,
            cells,
            bounds: (lo, hi),
        })
    }

    /// How many entities it holds.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The cell size it was built with.
    pub fn cell(&self) -> f64 {
        self.cell
    }

    /// Every entity at most `radius` from `center`, nearest first (equal
    /// distances in entity order). A negative or non-finite radius finds
    /// nothing.
    pub fn within(&self, center: [f32; 3], radius: f32) -> Vec<Neighbour> {
        let mut out = Vec::new();
        self.within_into(center, radius, &mut out);
        out
    }

    /// Reuses `out` to return every entity at most `radius` from `center`,
    /// nearest first (equal distances in entity order).
    pub fn within_into(&self, center: [f32; 3], radius: f32, out: &mut Vec<Neighbour>) {
        self.ball_into(center.map(f64::from), f64::from(radius), out);
        Self::finish(out);
    }

    /// Same order as `within`, but defer ordering the tail until the caller
    /// needs more than `first` neighbours (e.g. after rejecting other floors).
    pub fn within_iter<'a>(
        &self,
        center: [f32; 3],
        radius: f32,
        first: usize,
        scratch: &'a mut Vec<Neighbour>,
    ) -> impl Iterator<Item = Neighbour> + 'a {
        self.ball_into(center.map(f64::from), f64::from(radius), scratch);
        let split = first.min(scratch.len());
        if split < scratch.len() {
            scratch.select_nth_unstable_by(split, by_distance);
        }
        let (head, tail) = scratch.split_at_mut(split);
        Self::finish(head);
        head.iter().copied().chain(
            std::iter::once_with(move || {
                Self::finish(tail);
                tail.iter().copied()
            })
            .flatten(),
        )
    }

    fn ball(&self, c: [f64; 3], r: f64) -> Vec<Neighbour> {
        let mut out = Vec::new();
        self.ball_into(c, r, &mut out);
        Self::finish(&mut out);
        out
    }

    fn ball_into(&self, c: [f64; 3], r: f64, out: &mut Vec<Neighbour>) {
        out.clear();
        if r.is_nan() || r < 0.0 || !c.iter().all(|v| v.is_finite()) {
            return;
        }
        let lo = key(&[c[0] - r, c[1] - r, c[2] - r], self.cell);
        let hi = key(&[c[0] + r, c[1] + r, c[2] + r], self.cell);
        let (max_span, volume) = if r.is_finite() {
            let mut m = 1i64;
            let mut v = 1u128;
            for k in 0..3 {
                let s = (hi[k] - lo[k] + 1).max(1);
                m = m.max(s);
                v = v.saturating_mul(s as u128);
            }
            (m, v)
        } else {
            (i64::MAX, u128::MAX)
        };
        let r2 = r * r;
        let mut take = |i: u32| {
            let (e, p) = self.points[i as usize];
            let d2 = dist2(&p, &c);
            if d2 <= r2 {
                out.push(Neighbour {
                    entity: e,
                    distance: d2,
                });
            }
        };
        if self.bounds.0[2] == self.bounds.1[2]
            && max_span <= MAX_SPAN
            && max_span as usize <= self.cells.len()
        {
            // In a plane, every y in one x column is a contiguous run.
            // The distance test also rejects a plane outside the ball.
            for x in lo[0]..=hi[0] {
                let from = self
                    .cells
                    .partition_point(|(k, _)| *k < [x, lo[1], i64::MIN]);
                for &(k, i) in &self.cells[from..] {
                    if k[0] != x || k[1] > hi[1] {
                        break;
                    }
                    take(i);
                }
            }
        } else if max_span > MAX_SPAN || volume > self.cells.len() as u128 {
            // A box of more cells than points: a scan is cheaper.
            for i in 0..self.points.len() {
                take(i as u32);
            }
        } else {
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    let from = self.cells.partition_point(|(k, _)| *k < [x, y, lo[2]]);
                    let to = self.cells.partition_point(|(k, _)| *k <= [x, y, hi[2]]);
                    for &(_, i) in &self.cells[from..to] {
                        take(i);
                    }
                }
            }
        }
    }

    fn finish(out: &mut [Neighbour]) {
        out.sort_unstable_by(by_distance);
        for n in out.iter_mut() {
            n.distance = n.distance.sqrt();
        }
    }

    /// The `k` entities nearest `center`, nearest first (equal distances in
    /// entity order); fewer when it holds fewer.
    pub fn nearest(&self, center: [f32; 3], k: usize) -> Vec<Neighbour> {
        if k == 0 || self.points.is_empty() || !center.iter().all(|v| v.is_finite()) {
            return Vec::new();
        }
        let c = center.map(f64::from);
        // The farthest any point can be: the distance to the farthest corner.
        let (lo, hi) = self.bounds;
        let far = (0..3)
            .map(|i| (c[i] - lo[i]).abs().max((c[i] - hi[i]).abs()))
            .map(|d| d * d)
            .sum::<f64>()
            .sqrt();
        // Grow a ball until it holds k points: then the k nearest are in
        // it. Past the farthest point, every point.
        let mut r = self.cell;
        loop {
            let mut ball = if r >= far {
                self.ball(c, f64::INFINITY)
            } else {
                self.ball(c, r)
            };
            if ball.len() >= k || r >= far {
                ball.truncate(k);
                return ball;
            }
            r *= 2.0;
        }
    }
}

fn key(p: &[f64; 3], cell: f64) -> [i64; 3] {
    p.map(|v| (v / cell).floor().clamp(-1e15, 1e15) as i64)
}

fn dist2(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum()
}

/// A position field's value as three coordinates.
pub(crate) fn position(ty: FieldType, bytes: &[u8]) -> Option<[f32; 3]> {
    let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().expect("4 bytes"));
    match ty {
        FieldType::Vec3 => Some([f(0), f(1), f(2)]),
        FieldType::Vec2 => Some([f(0), f(1), 0.0]),
        _ => None,
    }
}

#[test]
fn neighbours_past_the_first_batch_keep_distance_and_tie_order() {
    let index = SpatialHash::new(
        [3., -1., 2., 1., 0., -2., 4.]
            .into_iter()
            .enumerate()
            .map(|(i, x)| (Entity::from_bits(1 + i as u64), [x, 0., 0.]))
            .collect(),
        1.,
    )
    .unwrap();
    let mut scratch = Vec::new();
    for first in [0, 2, 4, 8] {
        let found: Vec<_> = index
            .within_iter([0.; 3], 3., first, &mut scratch)
            .map(|n| (n.entity.to_bits(), n.distance))
            .collect();
        assert_eq!(
            found,
            [(5, 0.), (2, 1.), (4, 1.), (3, 2.), (6, 2.), (1, 3.)]
        );
    }
}
