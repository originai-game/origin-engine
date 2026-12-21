//! A limb's wood as a tube: its rings, a collar where it leaves its parent
//! (its foot sunk into the parent and flared, so the joint reads as grown
//! rather than pushed in), the trunk's root flare, bark coordinates that
//! keep the bark's texels square on every limb.

use super::grow::Limb;
use super::{PlantMesh, wind_of};

use glam::{DQuat, DVec3};
use og_core::math::double;

/// The side of the bark texture on the wood, in metres: a trunk wraps it
/// as many whole times as this fits round it.
pub const BARK_TILE: f64 = 0.45;

/// One limb's rings, every `stride`th section (its ends always), at
/// `detail` of its sides, as a tube: uv u round it, v along it, both in
/// bark tiles of the same size.
pub(super) fn wood(
    out: &mut PlantMesh,
    limb: &Limb,
    parent_end: Option<DVec3>,
    stride: usize,
    detail: f64,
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
        // the ground so a slope leaves no gap under it.
        None if limb.level == 0 => {
            rings[0].2 = r * 1.45;
            // A short first internode must not double back over the flare.
            let step = rings[1].0 - o;
            let rise = (r * 0.9).min(0.5 * step.length());
            if rise > 0.0 {
                rings.insert(1, (o + step.normalize() * rise, q, r * 1.12));
            }
            rings.insert(0, (o - up * (0.25 + r), q, r * 1.6));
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
            m.uvs
                .push([(j as f64 / segments as f64 * wraps) as f32, v as f32]);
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
