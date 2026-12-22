//! The snow lying on a small uneven object, settled as grains settle: an
//! even fall on its upper surface slides off whatever is steeper than snow
//! can stand, comes to rest in the hollows and on the ledges below, and
//! drops off the rim (the relaxation of Fearing, *Computer modelling of
//! fallen snow*, SIGGRAPH 2000, on a grid). The depth is a function of
//! place alone, so facets meeting at hard edges share one surface of snow.
//!
//! A bed depends on the object's shape and turn, never on where it stands,
//! and is kept while the object is drawn.

use super::top::Top;
use super::*;
use glam::{Mat3, Vec2, Vec3Swizzles};
use std::collections::HashMap;
use std::sync::Arc;

/// The even fall a bed settles from (m); the shader scales it to the
/// snow lying.
pub(super) const FULL: f32 = 0.1;
/// The steepest slope settled snow stands at (rise over run; 50 degrees).
const REPOSE: f32 = 1.2;
/// How much steeper it holds at its edge, where it is packed.
const EDGE: f32 = 1.8;
/// Snow sliding over a face too steep to hold any breaks up and blows off
/// within about this far (m).
const POWDER: f32 = 0.3;
/// The finest grid (m), and the most cells across an object.
const CELL: f32 = 0.016;
const CELLS: f32 = 96.0;
/// The objects small enough for a grid to resolve their snow (m).
const SIZES: std::ops::Range<f32> = 0.15..8.0;
/// Neighbouring cells further apart than this many cells of height are a
/// cliff the snow's surface does not hang across.
const CLIFF: f32 = 1.8;
/// The least of what lies round a cell that it takes to hold snow: a cell at
/// a rim has at most this share on its own side, however the rim is turned.
const RIM: f32 = 0.8;

pub(super) struct Bed {
    /// From the object's lowest corner: the surface under the snow, the
    /// snow's own normal and its depth.
    pub points: Vec<(Vec3, Vec3, f32)>,
    pub indices: Vec<u32>,
}

type Key = (usize, u64, [u32; 9], bool);

/// The faces one frame joins into upper surfaces, past its first object.
const JOINED: usize = 20_000;

/// How the objects drawn lately carry their snow.
#[derive(Default)]
pub(super) struct Beds {
    /// Whether this frame used it.
    kept: HashMap<Key, (Lies, bool)>,
    /// Whether this frame has settled one.
    settled: bool,
    /// The faces this frame has joined.
    joined: usize,
}

/// How an object carries its snow.
#[derive(Clone)]
pub(super) enum Lies {
    /// Draped over its upper surface.
    OnTop(Arc<Top>),
    /// In a bed, its corner from the object's origin.
    InBed(Arc<Bed>, Vec3),
    /// As a later frame works out.
    Later,
}

impl Beds {
    /// A new frame: drops the beds the last one did not use.
    pub fn turn(&mut self) {
        self.settled = false;
        self.joined = 0;
        self.kept
            .retain(|_, (_, used)| std::mem::replace(used, false));
    }

    /// How a mesh under `turn`, its box `span` across, carries its snow.
    /// `dense`: a mesh of too many faces to drape; `flat`: shaded by facet.
    /// Settling one takes milliseconds, so a frame settles one.
    pub fn under(
        &mut self,
        (mesh, revision): (usize, u64),
        data: &MeshData,
        turn: Mat3,
        span: Vec3,
        dense: bool,
        flat: bool,
    ) -> Lies {
        if turn.determinant() == 0.0 {
            return Lies::Later;
        }
        let key = (mesh, revision, turn.to_cols_array().map(f32::to_bits), flat);
        if let Some((lies, used)) = self.kept.get_mut(&key) {
            *used = true;
            return lies.clone();
        }
        let faces = data.indices.len() / 3;
        let fits = SIZES.contains(&span.x.max(span.z));
        if self.settled || (self.joined > 0 && self.joined + faces > JOINED) {
            return Lies::Later;
        }
        let mut lies = None;
        if fits {
            let faces = self::faces(data, turn);
            if dense || uneven(&faces) {
                self.settled = true;
                lies = settle(&faces).map(|(bed, low)| Lies::InBed(Arc::new(bed), low));
            }
        }
        let lies = lies.unwrap_or_else(|| {
            self.joined += faces;
            // (Its snow is only the material's.)
            let top = if dense {
                Top::weld(&[])
            } else {
                Top::of(data, turn, flat)
            };
            Lies::OnTop(Arc::new(top))
        });
        self.kept.insert(key, (lies.clone(), true));
        lies
    }
}

fn faces(data: &MeshData, turn: Mat3) -> Vec<[Vec3; 3]> {
    let at = |i: u32| Some(turn * Vec3::from(data.vertices.get(i as usize)?.position));
    let faces = data.indices.as_chunks::<3>().0.iter();
    faces
        .filter_map(|&[a, b, c]| Some([at(a)?, at(b)?, at(c)?]))
        .collect()
}

/// Whether the top is chipped or curved: its upward faces meet at more
/// bends than a box's, a table's or a gable's do.
fn uneven(faces: &[[Vec3; 3]]) -> bool {
    let place = |p: Vec3| (p * 2048.0).round().to_array().map(|v| v as i32);
    let mut edges = HashMap::new();
    let mut bends = 0;
    for &[a, b, c] in faces {
        let n = (b - a).cross(c - a).normalize_or_zero();
        // (Either winding: a mirrored mesh turns its faces over.)
        if n.y.abs() < 0.15 {
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let (p, q) = (place(p), place(q));
            match edges.entry((p.min(q), p.max(q))) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(n);
                }
                std::collections::hash_map::Entry::Occupied(e) => {
                    bends += u32::from(e.get().dot(n) < 0.996);
                }
            }
        }
    }
    bends >= 8
}

/// Settles an even fall on the faces' upper surface.
fn settle(faces: &[[Vec3; 3]]) -> Option<(Bed, Vec3)> {
    let mut low = Vec3::INFINITY;
    let mut high = Vec3::NEG_INFINITY;
    for &p in faces.iter().flatten() {
        low = low.min(p);
        high = high.max(p);
    }
    let size = (high - low).xz();
    let step = (size.max_element() / CELLS).max(CELL);
    // A cell of nothing all round: every cell inside has eight neighbours.
    low -= Vec3::new(step, 0.0, step);
    let wide = (size.x / step).ceil() as usize + 3;
    let deep = (size.y / step).ceil() as usize + 3;
    let ground = upper_surface(faces, low, step, wide, deep);
    let mut order: Vec<usize> = (0..ground.len())
        .filter(|&i| ground[i].is_finite())
        .collect();
    if order.is_empty() {
        return None;
    }
    order.sort_by(|&a, &b| ground[b].total_cmp(&ground[a]).then(a.cmp(&b)));
    let w = wide as isize;
    let round = [-1, 1, -w, w, -w - 1, -w + 1, w - 1, w + 1];
    let stands = |k: usize| REPOSE * step * if k < 4 { 1.0 } else { std::f32::consts::SQRT_2 };
    let mut snow = vec![0.0_f32; ground.len()];
    for &i in &order {
        snow[i] = FULL;
    }
    // From the top down, so what slides reaches where it rests in a pass or two; the rest evens the slopes.
    for _ in 0..24 {
        let mut moved = 0.0_f32;
        for &i in &order {
            if snow[i] <= 0.0 {
                continue;
            }
            let top = ground[i] + snow[i];
            let mut over = [0.0_f32; 8];
            let mut steep = false;
            for (k, d) in round.iter().enumerate() {
                let j = i.wrapping_add_signed(*d);
                let back = i.wrapping_add_signed(-*d);
                // Off the rim the face goes on as it came to it.
                let (under, beside) = if ground[j].is_finite() {
                    (ground[j], ground[j] + snow[j])
                } else if ground[back].is_finite() {
                    let on = ground[i].min(2.0 * ground[i] - ground[back]);
                    (on, on)
                } else {
                    (ground[i], ground[i])
                };
                over[k] = (top - beside - stands(k)).max(0.0);
                steep |= ground[i] - under > stands(k);
            }
            let most = over.iter().copied().fold(0.0, f32::max);
            if most <= 1e-5 {
                continue;
            }
            let (slides, kept) = if steep {
                (snow[i], 1.0 - (step / POWDER).min(1.0))
            } else {
                (snow[i].min(0.5 * most), 1.0)
            };
            let share = slides * kept / over.iter().sum::<f32>();
            snow[i] -= slides;
            moved += slides;
            for (k, d) in round.iter().enumerate() {
                let j = i.wrapping_add_signed(*d);
                if ground[j].is_finite() {
                    snow[j] += over[k] * share;
                }
            }
        }
        if moved < FULL * 0.01 {
            break;
        }
    }
    // Grains bind: ridges between two slides round off into what they join.
    for _ in 0..6 {
        let was = snow.clone();
        for &i in &order {
            for d in &round[..4] {
                let j = i.wrapping_add_signed(*d);
                if was[i] > 0.0 && ground[j].is_finite() && was[j] > 0.0 {
                    let drop = ground[i] + was[i] - ground[j] - was[j];
                    // Each pair is met from both sides: one gives, the other takes.
                    snow[i] -= (0.12 * drop).clamp(-0.2 * was[j], 0.2 * was[i]);
                }
            }
        }
    }
    // And its edge is as smooth as a grain is small, whatever steps the grid cuts the rim into.
    for _ in 0..2 {
        let was = snow.clone();
        for &i in &order {
            let beside = |d: &isize| {
                let j = i.wrapping_add_signed(*d);
                was[if (ground[i] - ground[j]).abs() < CLIFF * step {
                    j
                } else {
                    i
                }]
            };
            let around = round.iter().map(beside).sum::<f32>();
            snow[i] = 0.5 * was[i] + around / 16.0;
        }
    }
    // It rounds off towards the rim and has thinned to nothing in the last
    // cells before it, where a fifth of what lies round a cell is gone: the
    // surface ends on what it lies on along an even line, not where its faces
    // do, which is along the cells the rim is cut into. What falls away
    // beside it is gone by degrees, from as steep as snow stands to a cliff: a
    // face near a cliff's slope broke up into the cells that passed for one.
    let column = |i: usize| (i % wide) as isize;
    for &i in &order {
        let mut held = 0.0;
        let mut whole = 0.0;
        for dz in -2..=2_isize {
            for dx in -2..=2_isize {
                let share = ((3 - dx.abs()) * (3 - dz.abs())) as f32;
                whole += share;
                let j = i as isize + dz * w + dx;
                let within =
                    (0..w).contains(&(column(i) + dx)) && (0..ground.len() as isize).contains(&j);
                let far = dx.abs().max(dz.abs()).max(1) as f32;
                if within {
                    let falls = (ground[i] - ground[j as usize]) / (step * far);
                    let gone = ((falls - REPOSE) / (CLIFF - REPOSE)).clamp(0.0, 1.0);
                    held += share * if falls > -CLIFF { 1.0 - gone } else { 0.0 };
                }
            }
        }
        let t = ((held / whole - RIM) / (1.0 - RIM)).clamp(0.0, 1.0);
        snow[i] *= t * (2.0 - t);
    }
    // It climbs from there no steeper than packed snow holds at an edge.
    for sweep in 0..4 {
        for n in 0..order.len() {
            let i = order[if sweep % 2 == 0 { n } else { order.len() - 1 - n }];
            for (k, d) in round.iter().enumerate() {
                let j = i.wrapping_add_signed(*d);
                if (ground[i] - ground[j]).abs() < CLIFF * step {
                    let most = ground[j] + snow[j] + EDGE * stands(k) - ground[i];
                    snow[i] = snow[i].min(most.max(0.0));
                }
            }
        }
    }
    let ridges = ridges(faces, &ground, low, step, wide, deep);
    let mut ground = ground;
    for &i in &order {
        ground[i] += ridges[i] * (snow[i] / (0.1 * FULL)).min(1.0);
    }
    let bed = surface(&ground, &snow, step, wide);
    Some((bed, low))
}

/// How far the faces stand over the grid's own surface round each of its
/// points: the snow's surface is straight between them, and a ridge that runs
/// there came up through it in a row of teeth.
fn ridges(
    faces: &[[Vec3; 3]],
    ground: &[f32],
    low: Vec3,
    step: f32,
    wide: usize,
    deep: usize,
) -> Vec<f32> {
    const PARTS: usize = 4;
    let across = (wide - 1) * PARTS + 1;
    let part = step / PARTS as f32;
    let fine = upper_surface(faces, low, part, across, (deep - 1) * PARTS + 1);
    let mut over = vec![0.0_f32; ground.len()];
    for z in 0..deep - 1 {
        for x in 0..wide - 1 {
            let at = z * wide + x;
            let round = [at, at + 1, at + wide, at + wide + 1];
            let h = round.map(|i| ground[i]);
            let apart = h.iter().copied().fold(f32::NEG_INFINITY, f32::max)
                - h.iter().copied().fold(f32::INFINITY, f32::min);
            // (Nor across a cliff, which the surface does not hang over.)
            if h.iter().any(|h| !h.is_finite()) || apart >= 2.0 * CLIFF * step {
                continue;
            }
            let mut most = 0.0_f32;
            for v in 0..=PARTS {
                for u in 0..=PARTS {
                    let (s, t) = (u as f32 / PARTS as f32, v as f32 / PARTS as f32);
                    // The two triangles `surface` cuts the cell into.
                    let flat = if s > t {
                        h[0] + s * (h[1] - h[0]) + t * (h[3] - h[1])
                    } else {
                        h[0] + t * (h[2] - h[0]) + s * (h[3] - h[2])
                    };
                    most = most.max(fine[(z * PARTS + v) * across + x * PARTS + u] - flat);
                }
            }
            for i in round {
                over[i] = over[i].max(most.min(0.5 * CLIFF * step));
            }
        }
    }
    over
}

/// The highest point of the faces over each cell of the grid; minus
/// infinity where there is none.
fn upper_surface(faces: &[[Vec3; 3]], low: Vec3, step: f32, wide: usize, deep: usize) -> Vec<f32> {
    let mut ground = vec![f32::NEG_INFINITY; wide * deep];
    for face in faces {
        let [a, b, c] = face.map(|p| p - low);
        let [u, v] = [(b - a).xz(), (c - a).xz()];
        let det = u.perp_dot(v);
        if det.abs() < 1e-10 {
            continue;
        }
        let from = (a.min(b).min(c).xz() / step).ceil().as_uvec2();
        let to = (a.max(b).max(c).xz() / step).as_uvec2();
        for z in from.y..=to.y {
            for x in from.x..=to.x {
                let q = Vec2::new(x as f32, z as f32) * step - a.xz();
                let s = q.perp_dot(v) / det;
                let t = u.perp_dot(q) / det;
                if s >= -1e-4 && t >= -1e-4 && s + t <= 1.0001 {
                    let h = &mut ground[z as usize * wide + x as usize];
                    *h = h.max(a.y + s * (b.y - a.y) + t * (c.y - a.y));
                }
            }
        }
    }
    ground
}

/// The snow's surface over the cells it lies in and the bare ones round
/// them, where it thins to nothing.
fn surface(ground: &[f32], snow: &[f32], step: f32, wide: usize) -> Bed {
    let top = |i: usize| ground[i] + snow[i];
    // (Or by the snow's surface: a crack it has filled does not part it.)
    let joined = |i: usize, j: usize| {
        let apart = (ground[i] - ground[j]).abs();
        apart.min((top(i) - top(j)).abs()) < CLIFF * step
    };
    let mut bed = Bed {
        points: Vec::new(),
        indices: Vec::new(),
    };
    let mut ids = vec![u32::MAX; ground.len()];
    let mut id = |bed: &mut Bed, i: usize| {
        if ids[i] == u32::MAX {
            ids[i] = bed.points.len() as u32;
            let slope = |a: usize, b: usize| {
                let (a, b) = (
                    if joined(i, a) { a } else { i },
                    if joined(i, b) { b } else { i },
                );
                let run = f32::from(u8::from(a != i) + u8::from(b != i)) * step;
                if run > 0.0 {
                    (top(a) - top(b)) / run
                } else {
                    0.0
                }
            };
            let n = Vec3::new(slope(i - 1, i + 1), 1.0, slope(i - wide, i + wide));
            let (x, z) = ((i % wide) as f32, (i / wide) as f32);
            let at = Vec3::new(x * step, ground[i], z * step);
            bed.points.push((at, n.normalize(), snow[i]));
        }
        ids[i]
    };
    for i in wide + 1..ground.len() {
        if i % wide == 0 {
            continue;
        }
        for face in [[i - wide - 1, i - 1, i], [i - wide - 1, i, i - wide]] {
            let [a, b, c] = face;
            if face.iter().all(|&j| ground[j].is_finite())
                && face.iter().any(|&j| snow[j] > 0.0)
                && joined(a, b)
                && joined(b, c)
                && joined(c, a)
            {
                let face = face.map(|j| id(&mut bed, j));
                bed.indices.extend(face);
            }
        }
    }
    bed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square roof `side` across, its ridge `rise` over its eaves.
    fn gable(side: f32, rise: f32) -> Vec<[Vec3; 3]> {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y * rise, z * side);
        let slab = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [[a, b, c], [a, c, d]];
        [
            slab(p(0., 0., 0.), p(0., 0., 1.), p(0.5, 1., 1.), p(0.5, 1., 0.)),
            slab(p(0.5, 1., 0.), p(0.5, 1., 1.), p(1., 0., 1.), p(1., 0., 0.)),
        ]
        .concat()
    }

    #[test]
    fn snow_lies_on_what_it_can_stand_on_and_slides_off_the_rest() {
        let (gentle, _) = settle(&gable(1.0, 0.25)).unwrap();
        let ridge = |bed: &Bed| {
            let mid =
                |p: &&(Vec3, Vec3, f32)| (p.0.x - 0.5).abs() < 0.1 && (p.0.z - 0.5).abs() < 0.2;
            let held: Vec<f32> = bed.points.iter().filter(mid).map(|p| p.2).collect();
            held.iter().sum::<f32>() / held.len().max(1) as f32
        };
        assert!(ridge(&gentle) > 0.8 * FULL, "{}", ridge(&gentle));
        let (steep, _) = settle(&gable(1.0, 1.0)).unwrap();
        let most = steep.points.iter().map(|p| p.2).fold(0.0, f32::max);
        assert!(most < 0.5 * FULL, "{most}");
    }

    #[test]
    fn a_ridge_between_the_grids_points_stays_under_its_snow() {
        // The ridge runs across the grid at an angle, and little snow lies yet.
        let turn = Mat3::from_rotation_y(0.3);
        let roof = gable(1.0, 0.45);
        let roof: Vec<_> = roof.iter().map(|f| f.map(|p| turn * p)).collect();
        let (bed, low) = settle(&roof).unwrap();
        let mut checked = 0;
        for face in bed.indices.as_chunks::<3>().0 {
            let p = face.map(|i| bed.points[i as usize]);
            if p.iter().any(|p| p.2 < 0.1 * FULL) {
                continue;
            }
            for (s, t) in [(0.5, 0.5), (0.5, 0.0), (0.0, 0.5), (0.33, 0.33), (0.2, 0.6)] {
                let top = |k: usize| p[k].0 + Vec3::Y * 0.02 * p[k].2;
                let at = top(0) + s * (top(1) - top(0)) + t * (top(2) - top(0)) + low;
                let x = (turn.transpose() * at).x;
                let roof = 0.45 * (1.0 - 2.0 * (x - 0.5).abs());
                assert!(at.y > roof - 0.001, "{at} under the roof's {roof}");
                checked += 1;
            }
        }
        assert!(checked > 1000, "{checked}");
    }

    #[test]
    fn a_bed_thins_to_nothing_before_its_surface_ends() {
        // A flat top turned against the grid, its side falling away.
        let turn = Mat3::from_rotation_y(0.4);
        let p = |x: f32, y: f32, z: f32| turn * Vec3::new(x, y, z);
        let faces = [
            [p(0., 1., 0.), p(0., 1., 1.), p(1., 1., 1.)],
            [p(0., 1., 0.), p(1., 1., 1.), p(1., 1., 0.)],
            [p(1., 1., 0.), p(1., 1., 1.), p(1.2, 0., 1.)],
            [p(1., 1., 0.), p(1.2, 0., 1.), p(1.2, 0., 0.)],
        ];
        let (bed, _) = settle(&faces).unwrap();
        let mut edges = HashMap::new();
        for &[a, b, c] in bed.indices.as_chunks::<3>().0 {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                *edges.entry((i.min(j), i.max(j))).or_insert(0) += 1;
            }
        }
        let depth = |i: u32| bed.points[i as usize].2;
        let most = bed.points.iter().map(|p| p.2).fold(0.0, f32::max);
        assert!(most > 0.9 * FULL, "{most}");
        for ((i, j), _) in edges.into_iter().filter(|(_, count)| *count == 1) {
            let left = depth(i).max(depth(j));
            assert!(left < 0.15 * FULL, "{left}");
        }
    }

    #[test]
    fn settled_snow_is_steeper_than_it_can_stand_nowhere() {
        // A pit between two peaks: what slides in stays in.
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let faces = [
            [p(0., 0.4, 0.), p(0., 0.4, 1.), p(0.4, 0., 1.)],
            [p(0., 0.4, 0.), p(0.4, 0., 1.), p(0.4, 0., 0.)],
            [p(0.4, 0., 0.), p(0.4, 0., 1.), p(1., 0.9, 1.)],
            [p(0.4, 0., 0.), p(1., 0.9, 1.), p(1., 0.9, 0.)],
        ];
        let (bed, low) = settle(&faces).unwrap();
        let at = |x: f32| {
            let near = bed
                .points
                .iter()
                .filter(|q| ((q.0 + low).z - 0.5).abs() < 0.02);
            near.min_by(|a, b| {
                ((a.0 + low).x - x)
                    .abs()
                    .total_cmp(&((b.0 + low).x - x).abs())
            })
            .unwrap()
        };
        assert!(at(0.4).2 > 1.05 * FULL, "{}", at(0.4).2);
        for (_, n, depth) in &bed.points {
            assert!(*depth >= 0.0 && *depth < 1.0);
            assert!(*depth < 0.02 || n.xz().length() / n.y < 2.0 * REPOSE);
        }
    }
}
