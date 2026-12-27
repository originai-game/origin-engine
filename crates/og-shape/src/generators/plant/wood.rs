//! A limb's wood as a tube: its rings, a collar where it leaves its parent
//! (its foot sunk into the parent and flared, so the joint reads as grown
//! rather than pushed in), the trunk's root flare, bark coordinates that
//! keep the bark's texels square on every limb.

use super::desc::{Bark, Plant};
use super::grow::{Limb, Skeleton};
use super::textures::{LICHEN, bark_size};
use super::{PlantMesh, wind_of};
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
            upper: b.upper.map(|u| Upper {
                from: u.from * top,
                to: (u.from + u.fade) * top,
                tint: [0, 1, 2].map(|k| f64::from((b.color[k] / u.color[k].max(1e-4)).min(1.0))),
            }),
        }
    }
}

/// One limb's rings, every `stride`th section (its ends always), at
/// `detail` of its sides, as a tube: uv u round it, v along it, both in
/// bark tiles of the same size.
pub(super) fn wood(
    out: &mut PlantMesh,
    limb: &Limb,
    parent_end: Option<DVec3>,
    stride: usize,
    detail: f64,
    wrap: &Wrap,
) {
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
        // A branch's foot is sunk into its parent and flared at the
        // collar, except a continuation from its parent's end ring.
        // (A twig too thin to show a collar is left as it is.)
        Some((_, parent_radius))
            if r > 0.015 && parent_end.is_none_or(|e| e.distance(o) > 1e-9) =>
        {
            // The first centre already lies on the parent's axis. Place
            // the swelling at the exit instead of pushing an open ring
            // through the opposite side of the parent.
            let step = rings[1].0 - o;
            let reach = parent_radius.min(0.5 * step.length());
            if reach > 0.0 {
                rings.insert(1, (o + step.normalize() * reach, q, r * 1.25));
            }
        }
        _ => {}
    }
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
                        m.positions.push((origin + n * radius).as_vec3().to_array());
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
        for j in 0..=segments {
            let (sin, cos) = double::sin_cos(double::TAU * (j % segments) as f64 / segments as f64);
            let n = q * DVec3::new(cos, 0.0, sin);
            m.positions.push((origin + n * radius).as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push([
                (j as f64 / segments as f64 * wraps) as f32,
                (v / wrap.tall) as f32,
            ]);
            m.colors.push([1.0; 4]);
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
