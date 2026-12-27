//! Contact between independently integrated surfaces. Join in entity order,
//! before readback, using the inverse masses the integrators assigned this tick.
use og_core::glam::Vec3;

pub(crate) enum Faces<'a> {
    Links(&'a [bool]),
    Ring,
    Sheet(&'a [[u32; 3]]),
    Garment(&'a [[u32; 3]]),
    Shell(&'a [[u32; 3]]),
    Particles,
}

pub(crate) struct Surface<'a> {
    pub id: u64,
    pub radius: f32,
    pub points: &'a mut [Vec3],
    pub velocities: &'a mut [Vec3],
    pub weights: &'a [f32],
    pub faces: Faces<'a>,
}

struct Hit {
    ids: [usize; 3],
    bary: [f32; 3],
    delta: Vec3,
}

impl Surface<'_> {
    fn bounds(&self) -> (Vec3, Vec3) {
        let lo = self.points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let hi = self
            .points
            .iter()
            .copied()
            .fold(Vec3::NEG_INFINITY, Vec3::max);
        (lo - Vec3::splat(self.radius), hi + Vec3::splat(self.radius))
    }
    fn closed(&self) -> bool {
        matches!(self.faces, Faces::Ring | Faces::Shell(_))
    }
    fn translation(&self) -> (Vec3, f32) {
        let mut mass = 0.;
        let mut momentum = Vec3::ZERO;
        for (&v, &w) in self.velocities.iter().zip(self.weights) {
            if w == 0. {
                return (Vec3::ZERO, 0.);
            }
            mass += 1. / w;
            momentum += v / w;
        }
        (momentum / mass, 1. / mass)
    }
}

/// The sorted coordinates stay fixed while earlier sheets push particles.
/// Widen the search by their travel, then test the current coordinates.
#[derive(Default)]
struct Sweep {
    order: Vec<(f32, usize)>,
    travel: f32,
}

/// Keep only the nearest feature of the other object per vertex. In particular
/// a point on a triangulation seam must not receive two impulses.
fn against(
    a: &mut Surface<'_>,
    b: &mut Surface<'_>,
    sweep: &mut Sweep,
    scene: &crate::gather::Scene,
    flat: bool,
    dt: f32,
) {
    if matches!(b.faces, Faces::Particles) {
        return;
    }
    let plane = |v: Vec3| if flat { v.truncate().extend(0.) } else { v };
    let gap = a.radius + b.radius;
    let order = &mut sweep.order;
    if order.is_empty() {
        order.extend(a.points.iter().enumerate().map(|(i, p)| (p.x, i)));
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    }
    let mut hits: Vec<Option<Hit>> = (0..order.len()).map(|_| None).collect();
    let mut face = |ids: [usize; 3]| {
        let [x, y, z] = ids.map(|k| plane(b.points[k]));
        let lo = x.min(y).min(z) - Vec3::splat(gap);
        let hi = x.max(y).max(z) + Vec3::splat(gap);
        let start = order.partition_point(|&(x, _)| x < lo.x - sweep.travel);
        for &(initial_x, i) in &order[start..] {
            if initial_x > hi.x + sweep.travel {
                break;
            }
            let p = plane(a.points[i]);
            if p.cmplt(lo).any() || p.cmpgt(hi).any() {
                continue;
            }
            let (q, u, v) = if ids[1] == ids[2] {
                let d = y - x;
                let t = ((p - x).dot(d) / d.length_squared().max(1e-20)).clamp(0., 1.);
                (x + d * t, t, 0.)
            } else {
                og_core::bvh::closest_on_triangle(&[x, y, z], p)
            };
            let delta = p - q;
            let d2 = delta.length_squared();
            if d2 < gap * gap
                && hits[i]
                    .as_ref()
                    .is_none_or(|h| d2 < h.delta.length_squared())
            {
                hits[i] = Some(Hit {
                    ids,
                    bary: [1. - u - v, u, v],
                    delta,
                });
            }
        }
    };
    match b.faces {
        Faces::Ring => {
            for i in 0..b.points.len() {
                let j = (i + 1) % b.points.len();
                face([i, j, j]);
            }
        }
        Faces::Links(broken) => {
            for (i, &cut) in broken.iter().enumerate() {
                if !cut {
                    face([i, i + 1, i + 1]);
                }
            }
        }
        Faces::Sheet(tris) | Faces::Garment(tris) | Faces::Shell(tris) => {
            for t in tris {
                face(t.map(|i| i as usize));
            }
        }
        Faces::Particles => return,
    }
    // The free translation of a closed volume carries all its mass. Solve
    // that mode once per patch before resolving the local deformation: a
    // single vertex alone cannot arrest a falling shell in a tick.
    if a.closed() && b.closed() {
        let mut axis = Vec3::ZERO;
        for h in hits.iter().flatten() {
            let [x, y, z] = h.ids.map(|k| b.points[k]);
            let n = if flat {
                Vec3::new(y.y - x.y, x.x - y.x, 0.)
            } else {
                (y - x).cross(z - x)
            };
            let point = if h.delta.dot(n) < 0. {
                -h.delta
            } else {
                h.delta
            };
            axis += point.normalize_or_zero() * (gap - h.delta.length());
        }
        if axis != Vec3::ZERO {
            let (va, wa) = a.translation();
            let (vb, wb) = b.translation();
            if wa + wb > 0. {
                let n = axis.normalize_or_zero();
                let relative = va - vb;
                let closing = -relative.dot(n).min(0.);
                let slip = relative - n * relative.dot(n);
                let friction = |id| {
                    scene
                        .softs
                        .iter()
                        .find(|s| s.0.to_bits() == id)
                        .map_or(0., |s| s.3.friction)
                };
                let limit = closing * friction(a.id).min(friction(b.id)).max(0.);
                let impulse = (n * closing - slip.clamp_length_max(limit)) / (wa + wb);
                let depth = hits
                    .iter()
                    .flatten()
                    .map(|h| gap - h.delta.length())
                    .fold(0., f32::max);
                let shift = n * (depth / (wa + wb));
                for (p, v) in a.points.iter_mut().zip(&mut *a.velocities) {
                    *v += impulse * wa;
                    *p += shift * wa;
                }
                for (p, v) in b.points.iter_mut().zip(&mut *b.velocities) {
                    *v -= impulse * wb;
                    *p -= shift * wb;
                }
                for h in hits.iter_mut().flatten() {
                    h.delta += shift * (wa + wb);
                }
            }
        }
    }
    let mut moved = 0.0f32;
    for (i, hit) in hits.into_iter().enumerate() {
        let Some(Hit { ids, bary, delta }) = hit else {
            continue;
        };
        let mut mass = a.weights[i];
        let mut rel = a.velocities[i];
        for (j, t) in ids.into_iter().zip(bary) {
            mass += b.weights[j] * t * t;
            rel -= b.velocities[j] * t;
        }
        if mass <= 0. {
            continue;
        }
        let rel = plane(rel);
        let mut normal = delta.normalize_or_zero();
        if normal == Vec3::ZERO {
            normal = -rel.normalize_or_zero();
        }
        // A point that just crossed the face still belongs to its incoming side.
        let [x, y, z] = ids.map(|k| b.points[k]);
        let outside = match b.faces {
            Faces::Ring => Vec3::new(y.y - x.y, x.x - y.x, 0.),
            Faces::Shell(_) => (y - x).cross(z - x),
            _ => delta - rel * dt,
        };
        if outside.dot(normal) < 0. {
            normal = -normal;
        }
        let push = normal * ((gap - delta.dot(normal)).max(0.) / mass);
        let impulse = normal * (-rel.dot(normal).min(0.) / mass);
        let before = a.points[i].x;
        a.points[i] += push * a.weights[i];
        moved = moved.max((a.points[i].x - before).abs());
        a.velocities[i] += impulse * a.weights[i];
        for (j, t) in ids.into_iter().zip(bary) {
            b.points[j] -= push * (b.weights[j] * t);
            b.velocities[j] -= impulse * (b.weights[j] * t);
        }
    }
    if moved > 0. {
        sweep.travel = (sweep.travel + moved).next_up();
    }
}

pub(crate) fn ignored(scene: &crate::gather::Scene, a: u64, b: u64) -> bool {
    let ignores = |a, b| {
        scene
            .hooks
            .get(&a)
            .is_some_and(|h| h.ignore.as_slice().contains(&b))
    };
    a == b || ignores(a, b) || ignores(b, a)
}

pub(crate) fn water(
    w: &mut Surface<'_>,
    surfaces: &mut [Surface<'_>],
    scene: &crate::gather::Scene,
    flat: bool,
    dt: f32,
) {
    let (lo, hi) = w.bounds();
    let mut sweep = Sweep::default();
    for s in surfaces {
        let (min, max) = s.bounds();
        let d = (lo - max).max(min - hi);
        if d.x > 0. || d.y > 0. || (!flat && d.z > 0.) || ignored(scene, w.id, s.id) {
            continue;
        }
        against(w, s, &mut sweep, scene, flat, dt);
    }
}

pub(crate) fn meet(
    surfaces: &mut [Surface<'_>],
    scene: &crate::gather::Scene,
    flat: bool,
    dt: f32,
) {
    surfaces.sort_by_key(|s| s.id);
    let bounds: Vec<_> = surfaces.iter().map(Surface::bounds).collect();
    for (i, &(lo, hi)) in bounds.iter().enumerate() {
        let (left, right) = surfaces.split_at_mut(i + 1);
        let a = &mut left[i];
        for (b, &(min, max)) in right.iter_mut().zip(&bounds[i + 1..]) {
            // Tethers may run together, including through a common anchor.
            // Garment panels already solve edge and vertex contacts together.
            if matches!(
                (&a.faces, &b.faces),
                (Faces::Links(_), Faces::Links(_)) | (Faces::Garment(_), Faces::Garment(_))
            ) {
                continue;
            }
            let d = (lo - max).max(min - hi);
            if d.x > 0. || d.y > 0. || (!flat && d.z > 0.) || ignored(scene, a.id, b.id) {
                continue;
            }
            against(a, b, &mut Sweep::default(), scene, flat, dt);
            against(b, a, &mut Sweep::default(), scene, flat, dt);
        }
    }
}

#[test]
fn a_particle_pushed_sideways_reaches_the_next_sheet() {
    let mut points = [Vec3::X * 0.01, Vec3::X];
    let mut velocities = [Vec3::ZERO; 2];
    let mut water_points = Surface {
        id: 1,
        radius: 0.05,
        points: &mut points,
        velocities: &mut velocities,
        weights: &[1.; 2],
        faces: Faces::Particles,
    };
    let mut sheets = [0., 0.17].map(|x| {
        (
            [
                Vec3::new(x, -1., -1.),
                Vec3::new(x, 1., -1.),
                Vec3::new(x, 0., 1.),
            ],
            [Vec3::ZERO; 3],
        )
    });
    let mut surfaces: Vec<_> = sheets
        .iter_mut()
        .enumerate()
        .map(|(i, (p, v))| Surface {
            id: i as u64 + 2,
            radius: 0.05,
            points: p,
            velocities: v,
            weights: &[0.; 3],
            faces: Faces::Sheet(&[[0, 1, 2]]),
        })
        .collect();
    water(
        &mut water_points,
        &mut surfaces,
        &Default::default(),
        false,
        1. / 60.,
    );
    assert!((points[0].x - 0.07).abs() < 1e-5);
    assert_eq!(points[1], Vec3::X);
}
