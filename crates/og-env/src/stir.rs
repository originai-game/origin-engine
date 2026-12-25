//! What an og.WaterStir does to water: its footprint, how hard it presses
//! and where in it there is water. The tick finds the water
//! (og-physics' wakes); the renderer raises the waves and throws the drops.

use og_core::glam::{Vec2, Vec3};

/// Places a footprint is asked for water at.
pub const PLACES: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StirKind {
    #[default]
    Disc,
    /// Only the outer `band` of the disc.
    Ring,
    Strip,
}

/// An og.WaterStir where its entity stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir {
    pub entity: u64,
    pub position: Vec3,
    /// A strip's own x in xz, across its length; unit.
    pub axis: Vec2,
    pub radius: f32,
    /// A strip's length.
    pub length: f32,
    pub push: StirPush,
}

/// What it does over its footprint.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StirPush {
    pub kind: StirKind,
    /// A ring's thickness (m).
    pub band: f32,
    /// The head of water it bears with (m), along the way it pushes.
    pub press: Vec3,
    /// The water it throws, 0 to 1.
    pub splash: f32,
    /// The water's surface (world y) at each of [`PLACES`]; `None` where
    /// there is none within reach.
    pub levels: [Option<f32>; PLACES],
}

impl Stir {
    /// The footprint's half extents along `axis` and across it.
    pub fn half(&self) -> Vec2 {
        match self.push.kind {
            StirKind::Strip => Vec2::new(self.radius, self.length * 0.5),
            _ => Vec2::splat(self.radius),
        }
    }
}

impl StirPush {
    /// Place `i` of a footprint (`half`, `axis`), from its centre.
    pub fn place(&self, i: usize, half: Vec2, axis: Vec2) -> Vec2 {
        let share = (i as f32 + 0.5) / PLACES as f32;
        let round = |angle: f32, r: f32| {
            let (s, c) = og_core::math::sin_cos(angle);
            Vec2::new(c, s) * r
        };
        match self.kind {
            // Evenly over the disc: the golden angle.
            StirKind::Disc => round(i as f32 * 2.399_963, half.x * share.sqrt()),
            StirKind::Ring => round(
                share * std::f32::consts::TAU,
                half.x - 0.5 * self.band.min(half.x),
            ),
            StirKind::Strip => {
                let side = if i % 2 == 0 { 0.5 } else { -0.5 };
                axis * (half.x * side) + axis.perp() * (half.y * (2.0 * share - 1.0))
            }
        }
    }
}
