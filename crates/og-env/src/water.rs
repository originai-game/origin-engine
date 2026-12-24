//! Unified geometric shape for a body of water, shared by simulation and renderer:
//! a finite or endless planar surface (still or wind-driven sea, with optional seabed),
//! a river ribbon, or still water standing over arbitrary world-space mesh triangles.

use crate::ocean::{Coast, GRAVITY, Ocean, Shore, ShoreTrains, SurfacePoint};
use crate::river::River;
use crate::water_mesh::WaterMesh;
use og_core::glam::{DVec2, DVec3, Quat, Vec2, Vec3, Vec3Swizzles};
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

/// The power water loses near a point as it breaks ([`WaterShape::breaking`]):
/// what a fall, a rapid and the surf are heard by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Breaking {
    /// Watts, what is lost farther off counted less.
    pub power: f32,
    /// The places it is lost at, from the point asked for, each times its power
    /// (W m): over `power`, the middle of them.
    pub moment: Vec3,
}

impl Breaking {
    /// Fresh water's density (kg/m³).
    pub(crate) const DENSITY: f32 = 1000.0;

    /// Adds `power` lost `off` from the point. It counts in full there and
    /// fades to none at `radius`, so nothing starts or stops at once as the
    /// point moves.
    pub(crate) fn add(&mut self, power: f32, off: Vec3, radius: f32) {
        let share = (1.0 - off.length_squared() / (radius * radius)).max(0.0);
        let power = power * share * share;
        self.power += power;
        self.moment += off * power;
    }
}

impl WaterShape {
    /// The power this water loses within `radius` of `at` as it breaks, at
    /// `seconds`: a river to its bed and in its falls, a sea in the surf on its
    /// shore, wave by wave. Still water, and a sea away from its shore, lose
    /// none.
    pub fn breaking(&self, position: Vec3, at: Vec3, radius: f32, seconds: f64) -> Breaking {
        let mut lost = Breaking::default();
        match self {
            WaterShape::River(river) => river.breaking(at, radius, &mut lost),
            WaterShape::Sea {
                ocean,
                extent,
                shore: Some((shore, trains)),
                ..
            } if trains.amplitude > 0.0 => {
                let phase = Ocean::train_phase(trains, seconds);
                // The seabed's own samples, every one or every few: they stay
                // where they are as the point moves.
                let step = (radius / (12.0 * shore.cell)).ceil().max(1.0);
                let across = step * shore.cell;
                let from = (at.xz() - shore.origin - radius) / across;
                let to = (at.xz() - shore.origin + radius) / across;
                for z in from.y.ceil() as i32..=to.y.floor() as i32 {
                    for x in from.x.ceil() as i32..=to.x.floor() as i32 {
                        let p = shore.origin + Vec2::new(x as f32, z as f32) * across;
                        let Some(bed) = shore.sample(p).filter(|bed| bed.depth > 0.0) else {
                            continue;
                        };
                        if Self::in_extent(*extent, position, p.x.into(), p.y.into()).is_none() {
                            continue;
                        }
                        let depth = bed.depth;
                        let wave = ocean.shoaling(Some(bed), trains, phase);
                        // A bore's: ρ g f H³ / 4d over each metre of the bed
                        // (Battjes and Janssen 1978), lost where its front is.
                        let height = 2.0 * wave.amplitude;
                        let often = trains.omega / std::f32::consts::TAU;
                        let mean = 0.25
                            * Breaking::DENSITY
                            * GRAVITY
                            * often
                            * wave.breaking
                            * (height * height * height / depth);
                        let front = 1.0 + og_core::math::sin_cos(wave.phase).0;
                        let off = Vec3::new(p.x, position.y, p.y) - at;
                        lost.add(mean * across * across * front * front / 1.5, off, radius);
                    }
                }
            }
            _ => {}
        }
        lost
    }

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

#[test]
fn a_fall_and_the_surf_are_heard_by_the_power_they_lose() {
    let course = [
        Vec3::new(0.0, 6.0, -30.0),
        Vec3::new(0.0, 6.0, 0.0),
        Vec3::new(0.0, 0.0, 0.2),
        Vec3::new(0.0, 0.0, 30.0),
    ];
    let mut river = River::new(&course, 4.0, 1.5).unwrap();
    for _ in 0..600 {
        river.advance(1.0 / 60.0);
    }
    let (flow, _) = river.outflow(1).unwrap();
    let river = WaterShape::River(Arc::new(river));
    let at = |p: Vec3, radius: f32| river.breaking(Vec3::ZERO, p, radius, 0.0);
    let heard = at(course[2], 1.0);
    let fall = 1000.0 * 9.81 * flow * 6.0;
    assert!((heard.power / fall - 1.0).abs() < 0.05, "{heard:?} {fall}");
    // From the bank it comes from the fall, and from out of its reach not at all.
    let bank = Vec3::new(12.0, 0.0, 6.0);
    let heard = at(bank, 40.0);
    let from = bank + heard.moment / heard.power;
    assert!(
        heard.power < fall && from.distance(course[2]) < 1.5,
        "{from}"
    );
    assert_eq!(at(Vec3::new(200.0, 0.0, 0.0), 40.0), Breaking::default());

    // A beach falling to -z, one in twenty.
    let depth: Vec<f32> = (0..64 * 64).map(|i| 1.6 - 0.1 * (i / 64) as f32).collect();
    let shore = Shore::new(Vec2::new(-64.0, -64.0), 2.0, 64, 64, &depth).unwrap();
    let ocean = Ocean::of(&crate::ocean::SeaState {
        wind: Vec2::new(0.0, 6.0),
        fetch: 0.0,
        swell: None,
        choppiness: 0.5,
    });
    let sea = WaterShape::Sea {
        extent: None,
        ocean: Arc::new(ocean.unwrap()),
        zero: DVec3::ZERO,
        shore: Some((Arc::new(shore), ShoreTrains::new(1.0, 1.0, 20.0))),
    };
    let surf = |radius: f32| -> Vec<f32> {
        let at = Vec3::new(0.0, 1.0, -30.0);
        (0..36)
            .map(|k| {
                sea.breaking(Vec3::ZERO, at, radius, f64::from(k) * 0.1)
                    .power
            })
            .collect()
    };
    let near = surf(8.0);
    let (least, most) = (
        near.iter().copied().fold(f32::MAX, f32::min),
        near.iter().copied().fold(0.0, f32::max),
    );
    assert!(least > 0.0 && most > 2.0 * least, "{least} {most}");
}
