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
//!
//! Under a toon style none hangs: the water strikes up round lumps of froth
//! and drops instead ([`lumps`]), which the shader throws by the clock.
//!
//! The wind takes each cloud along in a plume ([`super::drift`]): the
//! droplets it holds at every age, spread wider the further they have gone.

use super::drift::{AGE, Plume};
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
    /// The way of its plume ([`Plume`]), and how far the air has gone along
    /// x and along z.
    pub along: [f32; 3],
    pub way_x: f32,
    pub bend: [f32; 3],
    pub way_z: f32,
}

/// The mist's instance buffer: one [`MistBlob`] a quad of six vertices.
pub(crate) const MIST_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<MistBlob>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4
    ],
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
/// At most one suspended core per third of a simulated lip.
pub(super) const IMPACTS: usize = 3;

/// The clouds a plume is told as along its way, closer by its root, each this
/// much further on than the last (water_mist.wgsl `mist_puff`).
const PUFFS: i32 = 12;
const FURTHER: f32 = 1.25;
/// How much wider a cloud is for each metre the air has taken it: a plume's
/// standard deviation grows by a tenth of its way in neutral air (Pasquill's
/// class D), and its radius here is √2 of them.
const SPREAD: f32 = 0.15;
/// A droplet's radius (m), and of water its share of the air for each 1/m of
/// extinction: `2 r / 3`.
const DROPLET: f32 = 3e-5;
const WATER: f32 = 2.0 * DROPLET / 3.0;

/// The radius of the clouds along the landing (m).
fn radius(jet: &Jet) -> f32 {
    0.5 * (jet.pool_radius() + 0.3 * jet.drop().min(30.0))
}

/// How fast the droplets rise with the air the plunge drives up (m/s),
/// faster the harder it strikes.
fn rise(jet: &Jet) -> f32 {
    0.3 + 0.04 * jet.impact()
}

/// How long a droplet hangs in the mist (s): as long as the air the plunge
/// stirs takes to cross it.
pub(super) fn hang(jet: &Jet) -> f32 {
    radius(jet) / rise(jet)
}

/// The share of the air at `p` that is water in `blobs` carried along
/// `plume`.
pub(super) fn water(blobs: &[MistBlob], plume: &Plume, p: Vec3) -> f32 {
    let edge = |k: i32| AGE * (FURTHER.powi(k) - 1.0) / (FURTHER.powi(PUFFS) - 1.0);
    let mut extinction = 0.0;
    for b in blobs.iter().filter(|b| p.y > b.floor) {
        for k in 0..PUFFS {
            let (from, to) = (edge(k), edge(k + 1));
            let left = if k + 1 == PUFFS { 0.0 } else { (-to).exp() };
            let at = plume.at(0.5 * (from + to));
            let r = b.radius + SPREAD * at.length();
            let far = (Vec3::from(b.centre) + at).distance_squared(p) / (r * r);
            let share = ((-from).exp() - left) * (b.radius / r).powi(3);
            extinction += b.density * share * (-far).exp();
        }
    }
    extinction * WATER
}

/// How much of the droplets of an air that blows at `speed` at a lens strike
/// it (0 to 1): the finer they are and the slower it blows, the more go round
/// it with the air (Langmuir and Blodgett 1946, a sphere's).
pub(super) fn strikes(speed: f32) -> f32 {
    const AIR_VISCOSITY: f32 = 1.8e-5;
    const LENS: f32 = 0.075;
    let stokes = 1000.0 * (2.0 * DROPLET).powi(2) * speed / (18.0 * AIR_VISCOSITY * LENS);
    (stokes / (stokes + 0.25)).powi(2)
}

/// The clouds of a fall's mist, `amount` its river's mist (1 as nature
/// makes it).
pub(super) fn blobs(jet: &Jet, amount: f32, impact: bool) -> Vec<MistBlob> {
    let density =
        DENSITY * jet.shatter() * (jet.drop() / TALL).min(1.0) * (jet.q / FULL).min(1.0) * amount;
    if density <= 1e-4 {
        return Vec::new();
    }
    let fall = &jet.fall;
    let drop = jet.drop();
    let pool = jet.pool_radius();
    let rise = rise(jet);
    let reach = 1.6 * pool + 0.3 * drop.min(30.0);
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
    let across = Vec3::Y.cross(heading).normalize_or(Vec3::Z);
    let foot = fall.foot.with_y(jet.pool());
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
            ..MistBlob::zeroed()
        }
    };
    let mut out = Vec::new();
    if impact {
        // Match the emitter's transverse axis and launch speed. A shallow
        // thread lands closer to the rock; a dry strip throws no mist.
        let forward = jet.toward();
        let side = forward.cross(Vec3::Y);
        let start = jet.at(0.0).0;
        let r = (0.32 * pool).min(0.5 * drop);
        const SAMPLES: usize = 8;
        for group in 0..IMPACTS {
            let mut centre = Vec3::ZERO;
            let mut flow = 0.0;
            for i in 0..SAMPLES {
                let u = (group * SAMPLES + i) as f32 + 0.5;
                let x = 2.0 * u / (IMPACTS * SAMPLES) as f32 - 1.0;
                let depth = jet.lip_depth(x);
                let speed = depth.sqrt();
                let share = depth * speed;
                let height = start.y + jet.thread_rise(depth) - foot.y;
                let time = (2.0 * height.max(0.0) / super::jet::G).sqrt();
                let at =
                    start + side * (0.5 * x * fall.width) + forward * (jet.launch() * speed * time);
                centre += at * share;
                flow += share;
            }
            if flow > 0.0 {
                let at = (centre / flow).with_y(foot.y + 0.45 * r);
                out.push(blob(at, r, density * (flow / SAMPLES as f32).sqrt()));
            }
        }
        return out;
    }
    // Along the landing: a row of clouds as wide as the jet lands, each
    // as wide as the spray falls about it.
    let landing = jet.landing();
    let radius = radius(jet);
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

/// How hard what strikes the pool falls back on a lump and on a drop (m/s²):
/// froth is light, and is drawn to hang.
const LUMP_FALL: f32 = 3.5;
const DROP_FALL: f32 = 7.0;
/// The most lumps, and as many drops, along a landing.
const LUMPS: usize = 28;

/// What a fall strikes up under a toon style, `amount` its river's mist:
/// lumps of froth along its landing and drops over them. Each is thrown
/// again as it comes down: [`MistBlob::along`] is how fast it goes out (m/s),
/// `rise` up, `density` how long it is out (s), `radius` its largest.
pub(super) fn lumps(jet: &Jet, amount: f32) -> Vec<MistBlob> {
    let strike = ((jet.impact() - 1.5) / 3.0).clamp(0.0, 1.0);
    let drop = jet.drop().min(12.0);
    let radius = (0.1 + 0.07 * drop) * strike;
    if radius <= 0.03 || amount <= 0.0 {
        return Vec::new();
    }
    let out = jet.toward();
    let across = Vec3::Y.cross(out);
    let landing = jet.landing();
    let foot = jet.fall.foot.with_y(jet.pool());
    let n = (amount * 5.0 * landing / radius).ceil().min(LUMPS as f32) as usize;
    let mut seed = jet.seed;
    let mut next = || {
        seed = (seed * 7.31 + 0.137).fract();
        seed
    };
    let mut thrown = Vec::with_capacity(2 * n);
    for (kind, size, high, fall) in [
        (0.0, radius, 0.3 * radius + 0.05 * drop, LUMP_FALL),
        (1.0, 0.24 * radius, radius + 0.16 * drop, DROP_FALL),
    ] {
        for k in 0..n {
            let x = 2.0 * (k as f32 + next()) / n as f32 - 1.0;
            let rise = (2.0 * fall * high * (0.5 + 0.5 * next())).sqrt();
            let life = 2.0 * rise / fall;
            let away = out * (0.2 + next()) + across * (x + next() - 0.5);
            let reach = (1.0 + kind) * radius * (0.8 + 0.8 * next());
            thrown.push(MistBlob {
                centre: (foot + across * (x * landing)).to_array(),
                radius: size * (0.6 + 0.4 * next()),
                density: life,
                rise,
                seed: next(),
                floor: foot.y,
                along: (away.normalize_or_zero() * (reach / life)).to_array(),
                ..MistBlob::zeroed()
            });
        }
    }
    thrown
}

/// `lumps` for drawing from `eye`, the farthest first, each on its pool as it
/// stands now (`pool`, by its fall's point).
pub(super) fn afloat(
    lumps: &[(usize, MistBlob)],
    pool: impl Fn(usize) -> Option<f32>,
    eye: Vec3,
) -> Vec<MistBlob> {
    let mut out: Vec<MistBlob> = (lumps.iter())
        .map(|(point, b)| {
            let mut b = *b;
            b.floor = pool(*point).unwrap_or(b.floor);
            b.centre[1] = b.floor;
            b
        })
        .collect();
    let far = |b: &MistBlob| Vec3::from(b.centre).distance_squared(eye);
    out.sort_by(|a, b| far(b).total_cmp(&far(a)));
    out
}

/// `blobs` for drawing from `eye` (the frame's coordinates): the farthest
/// first, each carried along its fall's plume.
pub(super) fn sorted(
    blobs: &[(usize, MistBlob)],
    plume: impl Fn(usize) -> Plume,
    eye: Vec3,
) -> Vec<MistBlob> {
    let mut keyed: Vec<(f32, MistBlob)> = blobs
        .iter()
        .map(|(point, b)| {
            let Plume { along, bend, way } = plume(*point);
            let carried = MistBlob {
                along: along.to_array(),
                way_x: way.x,
                bend: bend.to_array(),
                way_z: way.z,
                ..*b
            };
            (Vec3::from(b.centre).distance_squared(eye), carried)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    keyed.into_iter().map(|(_, b)| b).collect()
}
