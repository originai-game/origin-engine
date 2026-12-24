//! The bedrock's structure: beds that dip, fold and are broken by faults.
//! One description of it for all that cuts into the rock, so a bed that
//! holds a scarp in the eroded ground is the bed that stands out of the
//! cliff there.

use crate::simulate::{sin_cos_degrees, tan_degrees};
use og_core::hash::{StableHasher, mix64, unit24_of64};
use og_core::math::smoothstep01;
use og_core::noise::perlin3;

/// Bedrock laid in beds of `thickness` metres, the upper `hard` share of
/// each a hard bed (sandstone, limestone) over soft rock (shale). Where a
/// bed lies depends on the place alone, so every region and tile reads the
/// same rock and a scarp carries on across their edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strata {
    /// Metres from one bed to the next; 0: erosion meets no bedrock.
    pub thickness: f32,
    /// The share of each bed that is hard (0 to 1).
    pub hard: f32,
    /// Degrees the beds tilt from level (0 to 60).
    pub dip: f32,
    /// Degrees from +x towards +z of the direction the beds dip down.
    pub azimuth: f32,
    /// The angle in degrees a hard bed's face stands at (talus to 89).
    pub cliff: f32,
    /// How far folds lift and lower the beds (m), and from one crest to the
    /// next along the dip (m).
    pub fold: f32,
    pub fold_length: f32,
    /// Metres between faults (0: none) and the most the beds step at one (m).
    pub faults: f32,
    pub throw: f32,
    pub seed: u32,
    /// Where the zero of the lattice it is read on stands in the world (m):
    /// a tiled world's macro level counts from the world's corner, its tiles
    /// from the world's zero.
    pub origin: [f64; 2],
}

/// The heading of the faults from the dip's: they cut the strike aslant, so
/// a cliff along it meets them.
const ASLANT: f32 = 62.0;

impl Strata {
    /// Whether erosion meets rock of it.
    pub fn any(&self) -> bool {
        self.thickness > 0.0 && self.hard > 0.0
    }

    /// How far the beds at `(x, z)` lie below where they lie at the world's
    /// zero, but for the faults: `y` plus this is the height in the pile.
    pub fn bend(&self, x: f64, z: f64) -> f64 {
        let [x, z] = [x + self.origin[0], z + self.origin[1]];
        let (sin, cos) = sin_cos_degrees(self.azimuth);
        let along = x * f64::from(cos) + z * f64::from(sin);
        let mut down = f64::from(tan_degrees(self.dip.clamp(0.0, 60.0))) * along;
        if self.fold > 0.0 {
            let across = z * f64::from(cos) - x * f64::from(sin);
            let long = f64::from(self.fold_length);
            // No two folds alike, and each dies out along its axis.
            let wander = perlin3(
                self.seed ^ 0xf01d,
                (0.4 * along / long) as f32,
                (0.25 * across / long) as f32,
                0.5,
            );
            let turns = along / long + 0.35 * f64::from(wander);
            let turn = (turns - turns.floor()) as f32 * std::f32::consts::TAU;
            let high = 1.0 + 0.6 * wander;
            down += f64::from(self.fold * high * og_core::math::sin_cos(turn).0);
        }
        down
    }

    /// The block between two faults that `(x, z)` lies in (0 without any).
    pub fn block(&self, x: f64, z: f64) -> i64 {
        if self.faults <= 0.0 || self.throw <= 0.0 {
            return 0;
        }
        let [x, z] = [x + self.origin[0], z + self.origin[1]];
        let (sin, cos) = sin_cos_degrees(self.azimuth + ASLANT);
        let at = (x * f64::from(cos) + z * f64::from(sin)) / f64::from(self.faults);
        // Each fault lies up to a third of the way to its neighbours.
        let near = at.round() as i64;
        let off = 0.66 * (f64::from(self.unit(near, 1)) - 0.5);
        if at < near as f64 + off {
            near - 1
        } else {
            near
        }
    }

    /// How far the beds of a block have sunk (m).
    pub fn sunk(&self, block: i64) -> f32 {
        if self.faults <= 0.0 || self.throw <= 0.0 {
            return 0.0;
        }
        // Neighbours go opposite ways, so there is a step at every fault.
        let way = if block & 1 == 0 { 0.5 } else { -0.5 };
        way * self.throw * (0.4 + 0.6 * self.unit(block, 2))
    }

    fn unit(&self, k: i64, salt: u64) -> f32 {
        unit24_of64(mix64(k as u64 ^ mix64(salt ^ u64::from(self.seed) << 8)))
    }

    /// The height in the pile of beds of the rock at world `(x, z)`, `y` up.
    pub fn level(&self, x: f64, z: f64, y: f32) -> f64 {
        f64::from(y) + self.bend(x, z) + f64::from(self.sunk(self.block(x, z)))
    }

    /// The hardness (0 soft, 1 hard) of the rock at world `(x, z)` and
    /// height `y`: 1 inside a hard bed, its contacts softened over a tenth
    /// of the bed (or half the hard share, when thinner) so a slope across
    /// one changes its angle over a sample or two, not in one step.
    pub fn hardness(&self, x: f64, z: f64, y: f32) -> f32 {
        if self.any() {
            self.hard_at(self.level(x, z, y))
        } else {
            0.0
        }
    }

    /// The hardness of the bed at a height in the pile.
    pub fn hard_at(&self, level: f64) -> f32 {
        let level = level / f64::from(self.thickness);
        let f = (level - level.floor()) as f32;
        let hard = self.hard.clamp(0.0, 1.0);
        let edge = (0.5 * hard).clamp(1e-3, 0.1);
        smoothstep01((f - (1.0 - hard)) / edge + 0.5) * smoothstep01((1.0 - f) / edge + 0.5)
    }

    /// Refuses what no rock is, on ground that rests at `talus` degrees.
    pub fn check(&self, talus: f32) -> Result<(), String> {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        if !ok(self.thickness, 0.0, 1e5)
            || !ok(self.hard, 0.0, 1.0)
            || !ok(self.dip, 0.0, 60.0)
            || !self.azimuth.is_finite()
            || (self.any() && !ok(self.cliff, talus, 89.0))
        {
            return Err(format!(
                "strata: expected a thickness of 0 to 100000 m, a hard share of 0 to 1, a dip of 0 to 60°, a finite azimuth and a cliff of talus ({talus}°) to 89°, got {self:?}"
            ));
        }
        if !ok(self.fold, 0.0, 1e4)
            || (self.fold > 0.0 && !ok(self.fold_length, 1.0, 1e6))
            || !ok(self.faults, 0.0, 1e6)
            || !ok(self.throw, 0.0, 1e4)
        {
            return Err(format!(
                "strata: expected folds of 0 to 10000 m at least 1 m long, and faults 0 to 1000000 m apart with a throw of 0 to 10000 m, got {self:?}"
            ));
        }
        Ok(())
    }

    /// Hashes every parameter, for the stages that read it.
    pub fn params(&self, h: &mut StableHasher) {
        for v in [
            self.thickness,
            self.hard,
            self.dip,
            self.azimuth,
            self.cliff,
            self.fold,
            self.fold_length,
            self.faults,
            self.throw,
        ] {
            h.write_u32(v.to_bits());
        }
        h.write_u32(self.seed);
        h.write_u64(self.origin[0].to_bits());
        h.write_u64(self.origin[1].to_bits());
    }
}
