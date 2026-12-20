//! Unified geometric shape for a body of water, shared by simulation and renderer:
//! a finite or endless planar surface (still or wind-driven sea, with optional seabed),
//! a river ribbon, or still water standing over arbitrary world-space mesh triangles.

use crate::ocean::{Coast, Ocean, Shore, ShoreTrains, SurfacePoint};
use crate::river::River;
use crate::water_mesh::WaterMesh;
use og_core::glam::{DVec2, DVec3, Quat, Vec2, Vec3};
use std::sync::Arc;

/// The geometric shape and wave field of a water body.
#[derive(Clone, Debug, PartialEq)]
pub enum WaterShape {
    /// Still planar water at the entity's rest plane: finite rectangle `Some((size, rotation))`
    /// or endless `None`, optionally bounded below by a terrain seabed (`shore`).
    Plane {
        extent: Option<(Vec2, Quat)>,
        shore: Option<Arc<Shore>>,
    },
    /// A wind-driven sea over a finite rectangle `Some((size, rotation))` or endless `None`,
    /// whose Gerstner waves evaluate in absolute world coordinates (`zero`), optionally shoaled
    /// by a terrain seabed and its shore trains.
    Sea {
        extent: Option<(Vec2, Quat)>,
        ocean: Arc<Ocean>,
        zero: DVec3,
        shore: Option<(Arc<Shore>, ShoreTrains)>,
    },
    /// A river ribbon along its world-space centreline, with downstream current.
    River(Arc<River>),
    /// Still water standing over world-space mesh triangles.
    Mesh(Arc<WaterMesh>),
}

impl WaterShape {
    /// Whether `world (x, z)` lies inside a finite planar extent centred on `position`.
    fn in_extent(extent: Option<(Vec2, Quat)>, position: Vec3, x: f64, z: f64) -> Option<f32> {
        let Some((size, rotation)) = extent else {
            return Some(0.0);
        };
        let half = size * 0.5;
        let normal = rotation * Vec3::Y;
        if normal.y.abs() < 1e-6 {
            return None;
        }
        let dx = (x - f64::from(position.x)) as f32;
        let dz = (z - f64::from(position.z)) as f32;
        let dy = -(normal.x * dx + normal.z * dz) / normal.y;
        let local = rotation.conjugate() * Vec3::new(dx, dy, dz);
        if local.x.abs() <= half.x && local.z.abs() <= half.y {
            Some(dy)
        } else {
            None
        }
    }

    /// Maximum vertical displacement over or under the rest plane (m).
    pub fn reach(&self) -> f32 {
        match self {
            WaterShape::Plane { .. } | WaterShape::River(_) | WaterShape::Mesh(_) => 0.0,
            WaterShape::Sea { ocean, shore, .. } => {
                let trains = shore.as_ref().map_or(0.0, |(_, t)| t.reach());
                ocean.waves.iter().map(|w| w.amplitude).sum::<f32>() + trains
            }
        }
    }

    /// True when the surface's rest elevation is defined relative to `position.y`
    /// (planes and seas); rivers and meshes carry absolute y per point.
    pub fn is_planar_reference(&self) -> bool {
        matches!(self, WaterShape::Plane { .. } | WaterShape::Sea { .. })
    }

    /// The seabed field attached to a plane or sea, if any.
    pub fn shore(&self) -> Option<&Arc<Shore>> {
        match self {
            WaterShape::Plane { shore, .. } => shore.as_ref(),
            WaterShape::Sea { shore, .. } => shore.as_ref().map(|(s, _)| s),
            WaterShape::River(_) | WaterShape::Mesh(_) => None,
        }
    }

    /// Surface height relative to `position.y` and surface motion at world `(x, z)` and `seconds`;
    /// `None` outside the water's horizontal extent.
    pub fn surface(&self, position: Vec3, x: f64, z: f64, seconds: f64) -> Option<SurfacePoint> {
        match self {
            WaterShape::Mesh(mesh) => Some(SurfacePoint {
                height: mesh.level(x as f32, z as f32)? - position.y,
                ..Default::default()
            }),
            WaterShape::River(river) => {
                let at = river.at(Vec2::new(x as f32, z as f32))?;
                if at.depth <= 0.0 {
                    return None;
                }
                Some(SurfacePoint {
                    height: at.level - position.y,
                    velocity: Vec3::new(at.velocity.x, at.slope.dot(at.velocity), at.velocity.y),
                    acceleration: Vec3::ZERO,
                })
            }
            WaterShape::Plane { extent, .. } => {
                let dy = Self::in_extent(*extent, position, x, z)?;
                Some(SurfacePoint {
                    height: dy,
                    ..Default::default()
                })
            }
            WaterShape::Sea {
                extent,
                ocean,
                zero,
                shore,
            } => {
                Self::in_extent(*extent, position, x, z)?;
                let coast = shore.as_ref().map(|(shore, trains)| Coast {
                    shore,
                    trains: *trains,
                    zero: DVec2::new(zero.x, zero.z),
                });
                Some(ocean.surface_near(
                    DVec2::new(x + zero.x, z + zero.z),
                    seconds,
                    coast.as_ref(),
                ))
            }
        }
    }

    /// Effective column depth (m) beneath the surface at world `(x, z)` given the body's
    /// configured `base_depth` and the local `surface_offset` (relative to `position.y`).
    ///
    /// - `base_depth <= 0.0` explicitly disables the physics volume (`0.0`).
    /// - When a terrain seabed (`shore`) is attached, the seabed caps or supplies the actual
    ///   floor depth inside the grid (`position.y - sp.depth`), so dry shore above sea level
    ///   yields `0.0` while deep seabed basins stay wet down to the terrain floor.
    pub fn depth_at(&self, base_depth: f32, surface_offset: f32, x: f64, z: f64) -> f32 {
        if base_depth <= 0.0 {
            return 0.0;
        }
        let Some(shore) = self.shore() else {
            return base_depth;
        };
        let Some(sp) = shore.sample(Vec2::new(x as f32, z as f32)) else {
            return base_depth;
        };
        let local_column = surface_offset + sp.depth;
        if local_column <= 0.0 {
            return 0.0;
        }
        // Blend smoothly to base_depth near the seabed grid edge (`inside: 0 -> 1`)
        // so the open sea outside the terrain has no hard depth cliff.
        base_depth + (local_column - base_depth) * sp.inside
    }

    /// World-space xz bounding box `(min, max)`, or `None` when endless.
    pub fn bounds_xz(&self, position: Vec3) -> Option<(Vec2, Vec2)> {
        match self {
            WaterShape::Plane { extent, .. } | WaterShape::Sea { extent, .. } => {
                let (size, rotation) = (*extent)?;
                let h = size * 0.5;
                let mut lo = Vec2::splat(f32::MAX);
                let mut hi = Vec2::splat(f32::MIN);
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let p = position + rotation * Vec3::new(sx * h.x, 0.0, sz * h.y);
                    lo = lo.min(Vec2::new(p.x, p.z));
                    hi = hi.max(Vec2::new(p.x, p.z));
                }
                Some((lo, hi))
            }
            WaterShape::River(river) => Some(river.bounds_xz()),
            WaterShape::Mesh(mesh) => Some(mesh.bounds_xz()),
        }
    }
}
