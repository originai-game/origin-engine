//! og.Water as the simulation reads it: a lake, a sea, a river or a mesh,
//! represented by [`og_env::WaterShape`].

use og_core::glam::Vec3;
use og_env::WaterShape;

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
        self.shape.reach()
    }

    /// [`Self::height`] with the water's velocity and acceleration there.
    pub fn surface(&self, x: f64, z: f64, seconds: f64) -> Option<og_env::ocean::SurfacePoint> {
        self.shape.surface(self.position, x, z, seconds)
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
