//! A fall's mist (`water_mist.wgsl`): the finest of its spray, droplets
//! small enough to hang in the air, as a few soft volumes over its pool.
//! Each is a Gaussian cloud of droplets drawn on a quad facing the eye in
//! front of it; the pixel integrates the cloud's density along its view ray
//! in closed form up to what the ray meets (the scene's depth, the pool's
//! surface), so the mist wraps what stands in it with no seam, and its
//! density is broken by noise rising through it.
//!
//! The mist is made where the jet shatters ([`Jet::shatter`]): at the
//! impact of a tall fall a drizzle cloud of some 5 g/m³ in 30 µm drops,
//! whose extinction `3 LWC / (2 ρ r)` is 0.25 per metre, a lower fall's
//! thinner as its drop ([`TALL`]) and as its water ([`FULL`]), none from a
//! riffle's step. It is as
//! wide as the spray falls, about the pool's boil and a third of the drop
//! beyond it; a wide fall stands in a row of clouds along its landing, a
//! tall one in a plume up its curtain, and the air the plunge drives out
//! carries some downstream.

use super::jet::Jet;
use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec3Swizzles};

/// One cloud of mist (`MistIn` in water_mist.wgsl), drawn as an instance.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct MistBlob {
    /// Its centre (the body's frame) and its radius (m): its density
    /// falls as `exp(−r² / radius²)`.
    pub centre: [f32; 3],
    pub radius: f32,
    /// Its extinction at the centre (1/m), how fast its droplets rise
    /// (m/s), its own number (0 to 1) and its pool's level (the body's
    /// frame y), under which it holds none.
    pub density: f32,
    pub rise: f32,
    pub seed: f32,
    pub floor: f32,
}

/// The mist's instance buffer: one [`MistBlob`] a quad of six vertices.
pub(crate) const MIST_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<MistBlob>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
};

/// The extinction at a cloud's centre where the jet shatters wholly (1/m),
/// from a fall of [`TALL`] metres or more.
const DENSITY: f32 = 0.25;
/// The drop from which a fall's spray hangs as a full drizzle cloud (m): a
/// lower fall's drops fly no higher than a share of its drop and most fall
/// back into the pool before they hang, its cloud thinner in proportion.
const TALL: f32 = 20.0;
/// The discharge per metre of width from which a fall's cloud is that
/// dense (m²/s, a great river's): the spray is drops of the water that
/// falls, so a stream of less water hangs as much less in the same air.
const FULL: f32 = 2.5;
/// The most clouds along a fall's landing.
const ACROSS: usize = 5;

/// The clouds of a fall's mist, `amount` its river's mist (1 as nature
/// makes it).
pub(super) fn blobs(jet: &Jet, amount: f32) -> Vec<MistBlob> {
    let density =
        DENSITY * jet.shatter() * (jet.drop() / TALL).min(1.0) * (jet.q / FULL).min(1.0) * amount;
    if density <= 1e-4 {
        return Vec::new();
    }
    let fall = &jet.fall;
    let drop = jet.drop();
    let pool = jet.pool_radius();
    let reach = 1.6 * pool + 0.3 * drop.min(30.0);
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
    let across = Vec3::Y.cross(heading).normalize_or(Vec3::Z);
    let foot = fall.foot;
    // The droplets rise with the air the plunge drives up, faster the
    // harder it strikes.
    let rise = 0.3 + 0.04 * jet.impact();
    let mut seed = jet.seed;
    let mut blob = |centre: Vec3, radius: f32, density: f32| {
        seed = (seed * 7.31 + 0.137).fract();
        MistBlob {
            centre: centre.to_array(),
            radius,
            density,
            rise,
            seed,
            floor: foot.y,
        }
    };
    let mut out = Vec::new();
    // Along the landing: a row of clouds as wide as the jet lands, each
    // as wide as the spray falls about it.
    let landing = jet.landing();
    let radius = 0.5 * (pool + 0.3 * drop.min(30.0));
    let n = ((2.0 * landing / (1.2 * radius)).round() as usize).clamp(1, ACROSS);
    for k in 0..n {
        let x = if n == 1 {
            0.0
        } else {
            (k as f32 / (n - 1) as f32 * 2.0 - 1.0) * (landing - 0.4 * radius).max(0.0)
        };
        out.push(blob(
            foot + across * x + Vec3::Y * (0.35 * radius),
            radius,
            density,
        ));
    }
    // Carried downstream on the air the plunge drives out.
    out.push(blob(
        foot + heading * (0.7 * reach) + Vec3::Y * (0.5 * radius),
        0.8 * radius,
        0.45 * density,
    ));
    // A tall fall's plume up its curtain.
    if drop > 4.0 {
        let up = 0.35 * drop.min(40.0);
        out.push(blob(
            foot + heading * (0.4 * radius) + Vec3::Y * up,
            0.5 * up.max(radius),
            0.3 * density,
        ));
    }
    out
}

/// `blobs` sorted for drawing from `eye` (the frame's coordinates): the
/// farthest first.
pub(super) fn sorted(blobs: &[MistBlob], eye: Vec3) -> Vec<MistBlob> {
    let mut keyed: Vec<(f32, MistBlob)> = blobs
        .iter()
        .map(|b| (Vec3::from(b.centre).distance_squared(eye), *b))
        .collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    keyed.into_iter().map(|(_, b)| b).collect()
}
