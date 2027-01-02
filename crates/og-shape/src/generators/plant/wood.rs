//! A limb's wood as a tube: its rings, a collar where it leaves its parent
//! ([`Joint`]: it widens into the parent's surface and is lit as it there, so
//! the joint reads as grown rather than pushed in), the trunk's root flare,
//! bark coordinates that keep the bark's texels square on every limb.

use super::desc::{Bark, BarkPattern, Plant};
use super::grow::{Limb, Section, Skeleton};
use super::textures::{LICHEN, bark_size};
use super::{PlantMesh, ribs, wind_of};
use crate::generators::Mesh;

use glam::{DQuat, DVec3};
use og_core::math::{double, smoothstep};
use og_core::noise::perlin3;

/// The side of the bark texture on the wood, in metres: a trunk wraps it
/// as many whole times as this fits round it.
pub const BARK_TILE: f64 = 0.45;

/// How a plant's bark lies on its limbs.
pub(super) struct Wrap {
    /// Metres of wood its texture runs up, in [`BARK_TILE`]s.
    tall: f64,
    upper: Option<Upper>,
    ribbed: bool,
}

/// Its younger bark, the right half of the texture: the heights it begins at
/// and is all its own colour by, and the tint that gives it the older one's.
/// A limb is of the colour the trunk is where it leaves, so a dead stub on
/// an old stem does not stand out of it.
struct Upper {
    from: f64,
    to: f64,
    tint: [f64; 3],
}

impl Wrap {
    pub fn new(b: &Bark, sk: &Skeleton) -> Self {
        let trunk = sk.limbs.first().and_then(|l| l.sections.last());
        let top = trunk.map_or(0.0, |s| s.origin.y);
        Wrap {
            tall: bark_size(b).1,
            ribbed: b.pattern == BarkPattern::Ribbed,
            upper: b.upper.map(|u| Upper {
                from: u.from * top,
                to: (u.from + u.fade) * top,
                tint: [0, 1, 2].map(|k| f64::from((b.color[k] / u.color[k].max(1e-4)).min(1.0))),
            }),
        }
    }
}

/// Where a limb leaves its parent, in radii of the limb: how far off the
/// parent's surface its collar begins to widen, and how much it has widened
/// at it, along the parent and across it.
const COLLAR: f64 = 2.0;
const COLLAR_WIDE: [f64; 2] = [1.0, 0.4];

/// A limb's foot on the limb it leaves.
struct Joint<'a> {
    parent: &'a Limb,
    /// The parent's way, and the limb's radius and the parent's here.
    along: DVec3,
    radius: f64,
    thick: f64,
}

/// From `limb`'s middle line to `p`, the two sections it lies between and how
/// far from the first to the second.
fn beside(limb: &Limb, p: DVec3) -> (DVec3, &[Section], f64) {
    let spans = limb.sections.windows(2).map(|s| {
        let way = s[1].origin - s[0].origin;
        let t = (p - s[0].origin).dot(way) / way.length_squared().max(1e-18);
        let t = t.clamp(0.0, 1.0);
        (p - (s[0].origin + way * t), s, t)
    });
    spans
        .min_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()))
        .expect("a limb's sections")
}

impl Joint<'_> {
    /// The parent's surface by `p`: how far off it `p` lies (inside it below
    /// 0) and its normal there, short of one by the parent's middle line, where
    /// it has none.
    fn surface(&self, p: DVec3) -> (f64, DVec3) {
        let (off, s, t) = beside(self.parent, p);
        let radius = s[0].radius + (s[1].radius - s[0].radius) * t;
        // As drawn it is a polygon, hollow in places.
        (
            off.length() - 0.93 * radius,
            off / off.length().max(0.5 * radius),
        )
    }

    /// A point of the limb's side and its normal `n`, as the collar has them.
    fn collar(&self, p: DVec3, n: DVec3) -> (DVec3, DVec3) {
        let (off, face) = self.surface(p);
        let near = (1.0 - off / (COLLAR * self.radius)).clamp(0.0, 1.0);
        let near = near * near;
        let lengthwise = n.dot(self.along).abs();
        // Never past the parent's own sides.
        let across = COLLAR_WIDE[1].min((0.92 * self.thick / self.radius - 1.0).max(0.0));
        let wide = across + (COLLAR_WIDE[0] - across) * lengthwise;
        // Along the surface, not off it: its rim stays in the parent.
        let out = n - face * (n.dot(face).max(0.0) * near);
        (
            p + out * (self.radius * wide * near),
            n.lerp(face, near).normalize_or(n),
        )
    }

    /// The limb's rings: some close together over its collar, then its own.
    fn rings(&self, rings: &[(DVec3, DQuat, f64)], coarse: bool) -> Vec<(DVec3, DQuat, f64)> {
        let mut at = vec![0.0];
        for w in rings.windows(2) {
            at.push(at[at.len() - 1] + w[0].0.distance(w[1].0));
        }
        let sides: &[f64] = if coarse {
            &[-1.0, 0.1, COLLAR]
        } else {
            &[-1.2, -0.6, -0.1, 0.4, 1.0, COLLAR]
        };
        let sin = (rings[1].0 - rings[0].0)
            .normalize_or(DVec3::Y)
            .cross(self.along)
            .length();
        let leaves = self.thick / sin.max(0.35);
        let end = 0.8 * at[at.len() - 1];
        let mut out: Vec<(DVec3, DQuat, f64)> = Vec::new();
        let mut last = -1.0;
        for side in sides {
            let d = (leaves + side * self.radius).clamp(0.0, end);
            if d - last < 0.1 * self.radius {
                continue;
            }
            last = d;
            let k = at.partition_point(|a| *a <= d).clamp(1, at.len() - 1);
            let t = (d - at[k - 1]) / (at[k] - at[k - 1]).max(1e-12);
            let (a, b) = (rings[k - 1], rings[k]);
            out.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t), a.2 + (b.2 - a.2) * t));
        }
        let own = rings.iter().zip(&at);
        out.extend(
            own.filter(|(_, a)| **a > last + 0.3 * self.radius)
                .map(|(r, _)| *r),
        );
        out
    }
}

/// One limb's rings, every `stride`th section (its ends always), at
/// `detail` of its sides, as a tube: uv u round it, v along it, both in
/// bark tiles of the same size.
pub(super) fn wood(
    out: &mut PlantMesh,
    limb: &Limb,
    parent: Option<&Limb>,
    stride: usize,
    detail: f64,
    wrap: &Wrap,
) {
    if wrap.ribbed {
        return ribs::flesh(out, limb, parent, stride, detail);
    }
    let segments = ((f64::from(limb.segments) * detail).round() as usize).max(3);
    let last = limb.sections.len() - 1;
    let mut picked: Vec<usize> = (0..=last).step_by(stride).collect();
    if picked.last() != Some(&last) {
        picked.push(last);
    }
    let mut rings: Vec<(DVec3, DQuat, f64)> = picked
        .iter()
        .map(|&i| {
            let s = &limb.sections[i];
            (s.origin, s.q, s.radius)
        })
        .collect();
    let (o, q, r) = rings[0];
    let up = q * DVec3::Y;
    let mut joint = None;
    match limb.parent {
        // The trunk's foot flares into roots, and starts a little below
        // the ground so a slope leaves no gap under it. A thin stem needs
        // less, and stands on ledges thinner than a trunk's foot is deep.
        None if limb.level == 0 => {
            rings[0].2 = r * 1.45;
            // A short first internode must not double back over the flare.
            let step = rings[1].0 - o;
            let rise = (r * 0.9).min(0.5 * step.length());
            if rise > 0.0 {
                rings.insert(1, (o + step.normalize() * rise, q, r * 1.12));
            }
            rings.insert(0, (o - up * (0.25f64.min(4.0 * r) + r), q, r * 1.6));
        }
        // A continuation from its parent's end ring has no collar, and a twig
        // is too thin to show one.
        Some((_, thick)) if r > 0.015 => {
            let parent = parent.expect("a branch's parent");
            let end = parent.sections.last().expect("a section").origin;
            if end.distance(o) > 1e-9 {
                let (_, s, t) = beside(parent, o);
                let along = (s[0].q.lerp(s[1].q, t) * DVec3::Y).normalize();
                let on = Joint {
                    parent,
                    along,
                    radius: r,
                    thick,
                };
                rings = on.rings(&rings, stride > 1 || r < 0.04);
                joint = Some(on);
            }
        }
        _ => {}
    }
    let trunk = (limb.level == 0 && limb.base_radius > 0.12).then(|| limb.sections[last].origin);
    // A stout stem is no cylinder: it swells and hollows round and up it, most
    // where its roots draw it out.
    let swell = |top: DVec3, origin: DVec3, n: DVec3| {
        let foot = double::exp(-(origin.y - o.y).max(0.0) / (1.6 * limb.base_radius));
        let at = (n * 1.5 + top).as_vec3();
        let up = 0.5 * origin.y as f32;
        1.0 + (0.07 + 0.2 * foot) * f64::from(perlin3(41, at.x, at.y + up, at.z))
    };
    // How far that would move the middle of a ring of so many sides, which
    // stays where the stem was grown or authored.
    let drift = |origin: DVec3, q: DQuat, radius: f64, sides: usize| {
        let Some(top) = trunk else {
            return DVec3::ZERO;
        };
        let out = (0..sides).map(|j| {
            let (sin, cos) = double::sin_cos(double::TAU * j as f64 / sides as f64);
            let n = q * DVec3::new(cos, 0.0, sin);
            n * swell(top, origin, n)
        });
        out.sum::<DVec3>() * (radius / sides as f64)
    };
    let side = |origin: DVec3, n: DVec3, radius: f64| match (&joint, trunk) {
        (Some(j), _) => j.collar(origin + n * radius, n),
        (None, Some(top)) => {
            let swell = |n: DVec3| swell(top, origin, n);
            const TURN: f64 = 0.05;
            let round = (up.cross(n)).normalize_or(DVec3::X);
            let lean = (swell((n + round * TURN).normalize())
                - swell((n - round * TURN).normalize()))
                / (2.0 * TURN);
            (
                origin + n * (radius * swell(n)),
                (n - round * lean).normalize(),
            )
        }
        _ => (origin + n * radius, n),
    };
    let circumference = double::TAU * limb.base_radius;
    let wraps = (circumference / BARK_TILE).round().max(1.0);
    let tile = circumference / wraps;
    let m = &mut out.wood;
    let first = m.positions.len() as u32;
    let wind = wind_of(limb.sway, DVec3::ZERO, 0.0);
    let wind = [wind[0], wind[1], wind[2], wind[3], 0.0, 0.0, 0.0, 0.0];
    if let Some(upper) = &wrap.upper {
        // Each wrap is a strip of its own, on one half of the texture and,
        // up the trunk, on the other.
        let sides = (segments as f64 / wraps).ceil() as usize;
        let around = sides * wraps as usize;
        for strip in 0..wraps as usize {
            // Its strips change over apart, or a line would ring the stem.
            let apart = (strip as f64 * 0.618).fract() * 0.5 * (upper.to - upper.from);
            let changes = if limb.level > 0 && limb.parent.is_none() {
                // A root wears the bark of the stem's foot.
                rings.len() - 1
            } else if limb.level > 0 {
                0
            } else {
                rings
                    .iter()
                    .position(|r| r.0.y >= upper.from + apart)
                    .unwrap_or(rings.len() - 1)
            };
            // On the trunk its colour comes in from where the strip changes.
            let rise = (upper.to - upper.from).max(1e-6);
            let grown = |y: f64| match limb.level {
                0 => (y - rings[changes].0.y) / rise,
                _ => (rings[0].0.y - upper.from) / rise,
            };
            let mut v = 0.0;
            for (k, &(origin, q, radius)) in rings.iter().enumerate() {
                if k > 0 {
                    v += origin.distance(rings[k - 1].0) / tile;
                }
                let drift = drift(origin, q, radius, around);
                for young in [false, true] {
                    if young && k < changes || !young && (k > changes || changes == 0) {
                        continue;
                    }
                    let row = m.positions.len() as u32;
                    let tint = if young {
                        let own = grown(origin.y).clamp(0.0, 1.0);
                        upper.tint.map(|t| (t + (1.0 - t) * own) as f32)
                    } else {
                        [1.0; 3]
                    };
                    for j in 0..=sides {
                        let at = (strip * sides + j) % around;
                        let (sin, cos) = double::sin_cos(double::TAU * at as f64 / around as f64);
                        let n = q * DVec3::new(cos, 0.0, sin);
                        let (p, n) = side(origin, n, radius);
                        m.positions.push((p - drift).as_vec3().to_array());
                        m.normals.push(n.as_vec3().to_array());
                        let u = 0.5 * (j as f64 / sides as f64 + f64::from(u8::from(young)));
                        m.uvs.push([u as f32, (v / wrap.tall) as f32]);
                        m.colors.push([tint[0], tint[1], tint[2], 1.0]);
                        out.wood_wind.push(wind);
                    }
                    if k == if young { changes } else { 0 } {
                        continue;
                    }
                    // The row under it lies before it, and before the
                    // older strip's last where the two meet.
                    let n = sides as u32 + 1;
                    let under = row - n;
                    for j in 0..sides as u32 {
                        let (a, c) = (under + j, row + j);
                        m.indices.extend([a, c, a + 1, a + 1, c, c + 1]);
                    }
                }
            }
        }
        return;
    }
    let mut v = 0.0;
    for (k, &(origin, q, radius)) in rings.iter().enumerate() {
        if k > 0 {
            v += origin.distance(rings[k - 1].0) / tile;
        }
        let drift = drift(origin, q, radius, segments);
        for j in 0..=segments {
            let (sin, cos) = double::sin_cos(double::TAU * (j % segments) as f64 / segments as f64);
            let n = q * DVec3::new(cos, 0.0, sin);
            let (p, n) = side(origin, n, radius);
            let p = p - drift;
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push([
                (j as f64 / segments as f64 * wraps) as f32,
                (v / wrap.tall) as f32,
            ]);
            // Weather and age lie on it in patches wider than its texture.
            let at = (1.4 * p * DVec3::new(1.0, 0.45, 1.0)).as_vec3();
            let worn = 1.0 + 0.3 * perlin3(43, at.x, at.y, at.z);
            m.colors.push([worn, worn, worn, 1.0]);
            out.wood_wind.push(wind);
        }
    }
    let n = segments as u32 + 1;
    for i in 0..rings.len() as u32 - 1 {
        for j in 0..segments as u32 {
            let a = first + i * n + j;
            let (b, c, d) = (a + 1, a + n, a + n + 1);
            m.indices.extend([a, c, b, b, c, d]);
        }
    }
}

/// What moss makes of the wood's vertex colour, over the bark of `p`; `None`
/// where none grows. The tint takes the bark's mean, its lichen counted, so
/// pale crusts under moss are moss too.
pub fn moss_tint(p: &Plant) -> Option<[f32; 3]> {
    // Of moss in shade.
    const MOSS: [f64; 3] = [0.038, 0.052, 0.017];
    let crust = 0.7 * p.bark.lichen;
    (p.moss > 0.0).then(|| {
        std::array::from_fn(|k| {
            let bark = f64::from(p.bark.color[k]);
            (MOSS[k] / (bark + (LICHEN[k] - bark) * crust).max(1e-3)).min(1.0) as f32
        })
    })
}

/// Moss over the wood of `p`: in the colours, what grows whichever way it
/// is turned, on what looks up and round its stem's foot; in their alpha,
/// how much of the rest it covers where it faces away from the sun, which
/// is known once the plant stands (foliage_canopy.wgsl `wood_moss`).
pub(super) fn moss(p: &Plant, tint: [f32; 3], wood: &mut Mesh) {
    let grown = p.moss as f32;
    for ((at, n), c) in (wood.positions.iter().zip(&wood.normals)).zip(&mut wood.colors) {
        let [x, y, z] = at.map(|v| 2.3 * v);
        let patch = 0.7 * perlin3(p.seed, x, y, z);
        let share = |damp: f32| {
            let up = 1.0 - at[1] / (0.3 + (1.6 + 6.0 * damp) * grown);
            let held = (n[1].max(-0.4) + 0.35).max((0.8 + 0.55 * damp) * up.max(-1.0));
            smoothstep(0.35, 0.95, 1.3 * grown * held + patch * grown)
        };
        let (dry, damp) = (share(0.0), share(1.0));
        for k in 0..3 {
            c[k] *= 1.0 + (tint[k] - 1.0) * dry;
        }
        c[3] = (damp - dry) / (1.0 - dry).max(1e-3);
    }
}
