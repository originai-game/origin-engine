//! og.Water as the simulation reads it: a lake, a sea, a river or a mesh,
//! represented by [`og_env::WaterShape`].

use super::{Waves, waves::Raised};
use og_core::glam::{Vec2, Vec3};
use og_env::WaterShape;
use og_env::ocean::SurfacePoint;

/// A body of water from an og.Water (a renderer's record the host reads),
/// for og.Buoyancy, og.Splash and og.physics.water / waterHeight.
///
/// An entity that expands into several water bodies (such as an `og.Water`
/// naming an `og.Terrain` with rivers, lakes and sea) gives each body a
/// distinct `sub_id` under the same `entity` so queries and submersion
/// tracking address every body without collisions.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterBody {
    pub entity: u64,
    /// Stable sub-body identifier within `entity` (0 for single-body waters).
    pub sub_id: u32,
    pub position: Vec3,
    /// Vertical depth below the surface. Zero disables the water volume.
    pub depth: f32,
    pub shape: WaterShape,
    pub stirred: Stirred,
}

/// The waves things raise on a water ([`Waves`]), the step's own, and how much
/// of them it shows and floats bodies on (og.Water.disturbance).
#[derive(Clone, Debug, PartialEq)]
pub struct Stirred {
    /// The entity's world xz, which the waves and what cuts the water lie by:
    /// one for all of a terrain's waters.
    pub place: Vec2,
    pub scale: f32,
    pub(crate) waves: Waves,
    /// How long ago what pressed on them did (s): a tick's substeps read the
    /// last tick's.
    pub(crate) age: f32,
}

impl Default for Stirred {
    fn default() -> Self {
        Stirred {
            place: Vec2::ZERO,
            scale: 1.0,
            waves: Waves::default(),
            age: 0.0,
        }
    }
}

impl WaterBody {
    /// Stable key identifying this water body across ticks and snapshots.
    pub fn key(&self) -> (u64, u32) {
        (self.entity, self.sub_id)
    }

    /// The surface's height over the rest level at world point (`x`, `z`)
    /// at `seconds` of the world's clock (its tick over its rate); `None`
    /// outside the water's extent.
    pub fn height(&self, x: f64, z: f64, seconds: f64) -> Option<f32> {
        self.surface(x, z, seconds).map(|s| s.height)
    }

    /// The most the surface stands over or under its rest level anywhere (m).
    pub fn reach(&self) -> f32 {
        let raised = if self.stirred.waves.is_calm() {
            0.0
        } else {
            super::waves::TROUGH
        };
        self.shape.reach() + raised * self.stirred.scale
    }

    /// [`Self::height`] with the water's velocity and acceleration there.
    pub fn surface(&self, x: f64, z: f64, seconds: f64) -> Option<SurfacePoint> {
        self.lifted(x, z, seconds).map(|(surface, _)| surface)
    }

    /// [`Self::surface`], and the waves things raise that are in it.
    pub(crate) fn lifted(&self, x: f64, z: f64, seconds: f64) -> Option<(SurfacePoint, Raised)> {
        let mut surface = self.calm(x, z, seconds)?;
        if self.stirred.waves.is_calm() {
            return Some((surface, Raised::default()));
        }
        let raised = self.raised(x, z);
        raised.on(&mut surface);
        Some((surface, raised))
    }

    /// [`Self::surface`] without the waves things raise on it.
    pub(crate) fn calm(&self, x: f64, z: f64, seconds: f64) -> Option<SurfacePoint> {
        self.shape.surface(self.position, x, z, seconds)
    }

    fn raised(&self, x: f64, z: f64) -> Raised {
        let at = [
            x - f64::from(self.stirred.place.x),
            z - f64::from(self.stirred.place.y),
        ];
        let all = self.stirred.waves.at(Vec2::new(at[0] as f32, at[1] as f32));
        let scale = self.stirred.scale;
        Raised {
            height: all.height * scale,
            speed: all.speed * scale,
            slope: all.slope * scale,
            age: self.stirred.age * scale,
        }
    }

    /// How far things raise its surface at world (`x`, `z`) (m).
    pub(crate) fn lift(&self, x: f32, z: f32) -> f32 {
        if self.stirred.waves.is_calm() {
            return 0.0;
        }
        self.raised(x.into(), z.into()).height
    }

    /// The power it loses within `radius` of `at` as it breaks
    /// ([`WaterShape::breaking`]).
    pub fn breaking(&self, at: Vec3, radius: f32, seconds: f64) -> og_env::Breaking {
        self.shape.breaking(self.position, at, radius, seconds)
    }

    /// Effective column depth (m) beneath the surface at world (`x`, `z`) for
    /// a surface sample whose offset over `self.position.y` is `surface_offset`.
    pub fn depth_at(&self, surface_offset: f32, x: f64, z: f64) -> f32 {
        self.shape.depth_at(self.depth, surface_offset, x, z)
    }
}
