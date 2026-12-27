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

impl Stir {
    /// An explosion's blow: it drives the water within `radius` of `position`
    /// down at `speed` (m/s) at once.
    pub fn blast(position: Vec3, radius: f32, speed: f32) -> Stir {
        let at = position.to_array().map(|v| u64::from(v.to_bits()));
        Stir {
            entity: og_core::hash::hash_words(at),
            position,
            axis: Vec2::X,
            radius,
            length: 0.0,
            push: StirPush {
                blow: speed,
                splash: 1.0,
                ..Default::default()
            },
        }
    }
}

/// What it does over its footprint.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StirPush {
    pub kind: StirKind,
    /// A ring's thickness (m).
    pub band: f32,
    /// The head of water it bears with (m), along the way it pushes.
    pub press: Vec3,
    /// The speed it drives the water down with at once (m/s): a blast's.
    pub blow: f32,
    /// The water it throws, 0 to 1.
    pub splash: f32,
    /// The water's surface (world y) at each of [`PLACES`]; `None` where
    /// there is none within reach.
    pub levels: [Option<f32>; PLACES],
}

/// The waves things raise on a water (og-physics' `Waves`): the distance
/// between two of its points (m) and a tile's points along a side.
pub const WAVE_CELL: f32 = 0.5;
pub const WAVE_POINTS: usize = 32;

/// A tile of them for the picture: which it is, counted from the water's place along
/// x and z, and its points' height (m) and how much of each breaks (0 to 1),
/// row-major along +z.
#[derive(Clone, Debug, PartialEq)]
pub struct WaveTile {
    pub at: [i32; 2],
    pub points: Vec<[f32; 2]>,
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

/// Something that was in the water and drips from its foot: where it is (xz in
/// the water's frame, world y), as a cut has its footprint, how it moves
/// and how wet it still is, 1 to 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drip {
    pub entity: u64,
    pub part: u8,
    pub foot: Vec3,
    pub half: Vec2,
    pub axis: Vec2,
    pub velocity: Vec3,
    pub wet: f32,
}

/// A thing that came down into water from over it, as the water felt it: the
/// renderer throws up by it what it drives out, and what comes back up where
/// the hole it made closes.
#[derive(Clone, Debug, PartialEq)]
pub struct Plunge {
    pub entity: u64,
    /// The tick it was first in the water.
    pub tick: u64,
    /// Where it went in (xz in the water's frame, world y the surface), and its
    /// footprint there, as a cut's ([`Stroke`] has each tick's).
    pub foot: Vec3,
    pub half: Vec2,
    pub axis: Vec2,
    /// How it went over the water (m/s, xz).
    pub through: Vec2,
    /// Which side of it was in first: from the middle of its footprint towards
    /// what bore on the water in that tick (xz, 0 all at once to 1 an edge alone).
    pub first: Vec2,
    /// What it did in each tick from then on, until it was under or stopped.
    pub strokes: Vec<Stroke>,
    /// It went under: the water closed over it.
    pub under: bool,
    /// The tick it first came up again after that.
    pub back: Option<u64>,
}

/// A tick of a [`Plunge`]: how fast the thing went down (m/s), how much more
/// water it pushed aside (m³), and the middle of the part of its footprint that
/// was in then (xz in the water's frame) and that one's half extents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub speed: f32,
    pub volume: f32,
    pub foot: Vec2,
    pub half: Vec2,
}

impl Plunge {
    /// The slowest thing that throws any up (m/s), and the slowest it goes on at.
    pub const LEAST: f32 = 1.5;
    pub const STOPS: f32 = 0.3;
    /// The most ticks of one: a long thing that slides in is seconds about it.
    pub const STROKES: usize = 120;
}
