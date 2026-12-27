//! An og.Vehicle in the water. A wheel is a disc: what of it is under the
//! surface parts the water as it goes, is held up by what it displaces, and
//! drives water with its tread as far as it turns faster or slower than it
//! rolls. The chassis, unless og.Buoyancy floats it, is held back as a hull is.

use super::*;
use crate::water::{WHEEL_WIDTH, disc};
use og_core::math::sin_cos;

/// How hard the water a wheel parts holds it back along its way, across it
/// and up and down (drag coefficients; ahead, air follows it in behind), and how its tread grips the water.
const PARTS: Vec3 = Vec3::new(0.35, 1.1, 1.0);
const TREAD: f32 = 0.08;
/// A chassis' drag coefficient over its volume's own area.
const CHASSIS: f32 = 0.8;
/// The speed (m/s) from which a tyre rides up on the water before it.
const PLANES: f32 = 12.0;
/// The most of a vehicle its wheels float.
const CARRIES: f32 = 0.4;

/// A wheel for a substep: where it is, its way and its axle, how it moves
/// (`spin` forward) and how readily an impulse moves it and turns it.
pub(crate) struct Wheel {
    pub centre: Vec3,
    pub radius: f32,
    pub forward: Vec3,
    pub velocity: Vec3,
    pub spin: f32,
    pub inv_mass: f32,
    pub inertia: f32,
}

/// What the water does to a wheel in a substep.
pub(crate) struct Waded {
    /// On the wheel at `at` (N·s).
    pub impulse: Vec3,
    // A 2D wheel is a body of its own, pushed at its centre.
    #[allow(dead_code)]
    pub at: Vec3,
    /// The change of its spin (rad/s).
    pub spin: f32,
    /// The share of its grip it keeps.
    pub grip: f32,
}

/// What the water weighs against `veh` of `mass`, whose wheels have `radii`
/// (kg/m³): never so much that the wheels alone carry over [`CARRIES`] of it.
pub(crate) fn density(veh: &Vehicle, mass: f32, radii: impl Iterator<Item = f32>) -> f32 {
    let wheels: f32 = radii.map(wheel_volume).sum();
    if !(veh.water_density > 0.0 && veh.water_density.is_finite()) || wheels <= 0.0 {
        return 0.0;
    }
    veh.water_density.min(CARRIES * mass / wheels)
}

fn wheel_volume(r: f32) -> f32 {
    std::f32::consts::PI * r * r * r * WHEEL_WIDTH
}

/// The wheel in the water it stands in, if any. Drag is integrated so that it
/// never turns a wheel back on its way.
#[allow(clippy::too_many_arguments)]
pub(crate) fn wade(
    scene: &Scene,
    waters: &[crate::WaterBody],
    veh: &Vehicle,
    density: f32,
    g: f32,
    dt: f32,
    w: &Wheel,
    drag: &mut Vec<crate::RiverDrag>,
) -> Option<Waded> {
    if density <= 0.0 || dt <= 0.0 {
        return None;
    }
    let water = crate::water::level(
        &scene.surfaces,
        &scene.lines,
        waters,
        w.centre,
        w.radius,
        scene.seconds,
    )?;
    let foot = w.centre.y - w.radius;
    let depth = (water.surface.height - foot).min(2.0 * w.radius);
    if depth <= 0.0 {
        return None;
    }
    let width = WHEEL_WIDTH * w.radius;
    let (area, chord, angle) = disc(w.radius, depth);
    let forward = Vec3::new(w.forward.x, 0.0, w.forward.z).normalize_or_zero();
    let through = w.velocity - water.surface.velocity;
    let along = through.dot(forward);
    // Quadratic, implicit: v' = v / (1 + k dt / m), k = ½ ρ C A |v|.
    let faces = Vec3::new(width * depth, area, 2.0 * width * chord) * PARTS;
    let axes = [forward, forward.cross(Vec3::Y), Vec3::Y];
    let speed = through.length();
    let mut parted = Vec3::ZERO;
    for (axis, face) in axes.into_iter().zip(faces.to_array()) {
        let k = 0.5 * density * face * speed * dt;
        parted -= axis * (through.dot(axis) * k / (1.0 + k * w.inv_mass));
    }
    // The tread, by how much faster it runs than it rolls.
    let slips = w.spin * w.radius - along;
    let k = 0.5 * density * TREAD * (2.0 * angle * w.radius * width) * slips.abs() * dt;
    let turns = w.radius * w.radius / w.inertia.max(1e-6);
    let tread = slips * k / (1.0 + k * (w.inv_mass + turns));
    let lift = Vec3::Y * (density * g.max(0.0) * area * width * dt);
    let shove = parted + forward * tread;
    if let Some(water) = water.river {
        let impulse = Vec2::new(-shove.x, -shove.z) / density;
        if impulse.is_finite() && impulse != Vec2::ZERO {
            drag.push(crate::RiverDrag {
                water,
                point: Vec2::new(w.centre.x, w.centre.z),
                impulse,
            });
        }
    }
    let rides = depth / w.radius * (0.5 + (along / PLANES) * (along / PLANES));
    // In steps, so that a parked wheel's grip is one number.
    let grip = 1.0 - veh.water_grip.clamp(0.0, 1.0) * rides / (1.0 + rides);
    Some(Waded {
        impulse: flat(shove + lift),
        at: Vec3::new(w.centre.x, foot + 0.5 * depth, w.centre.z),
        spin: -tread * w.radius / w.inertia.max(1e-6),
        grip: (grip * 64.0).round() / 64.0,
    })
}

/// How the water holds back the chassis of `veh`, `None` where nothing does:
/// og.Buoyancy's drag without its lift.
pub(super) fn chassis_drag(density: f32, rb: &rp::RigidBody, volume: f32) -> Option<Buoyancy> {
    if density <= 0.0 || volume <= 0.0 {
        return None;
    }
    let face = og_core::math::cbrt(volume);
    let speed = unv(rb.linvel()).length();
    Some(Buoyancy {
        water_density: 0.0,
        drag: 0.5 * CHASSIS * density * face * face * speed / rb.mass().max(1e-6),
        angular_drag: 0.0,
        ..Buoyancy::default()
    })
}

/// The wheels of every vehicle as water sees them.
pub(super) fn wheel_floaters(scene: &Scene, sim: &Sim, list: &mut Vec<Floater>) {
    for (e, veh) in &scene.vehicles {
        if veh.water_density <= 0.0 {
            continue;
        }
        let key = e.to_bits();
        let Some(body) = sim
            .bodies
            .get(&key)
            .and_then(|t| sim.world.bodies.get(t.handle))
        else {
            continue;
        };
        let q = unpose(body.position(), Vec3::ZERO).1;
        let poses = super::super::wheels(sim, key).unwrap_or_default();
        for (i, w) in poses.iter().enumerate() {
            let (r, centre) = (w.radius, flat(w.position));
            let ahead = if DIM == 3 {
                let (s, c) = sin_cos(w.steering);
                q * Vec3::new(s, 0.0, c)
            } else {
                q * Vec3::X
            };
            let forward = Vec2::new(ahead.x, ahead.z).normalize_or(Vec2::Y);
            let axle = Vec2::new(forward.y, -forward.x);
            let reach = (axle.abs() * WHEEL_WIDTH * 0.5 + forward.abs()) * r;
            let reach = flat(Vec3::new(reach.x, r, reach.y));
            list.push(Floater {
                entity: key,
                part: i as u8 + 1,
                min: centre - reach,
                max: centre + reach,
                centre,
                velocity: unv(body.velocity_at_point(v(centre))),
                mass: veh.wheel_mass,
                dynamic: false,
                hull: false,
                wheel: Some(crate::water::Wheel {
                    axle,
                    radius: r,
                    rim: w.angular_velocity * r,
                }),
                triangles: Vec::new(),
                volume: wheel_volume(r),
            });
        }
    }
}
