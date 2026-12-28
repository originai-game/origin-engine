//! The motion blur a lifelike 3D world draws unasked: none but while its
//! camera travels with a fast og.Vehicle (PostEffects.motionBlurShutter -1).
//! Read from the tick's own state, the world's and the camera's a tick
//! before, so a capture and a replay draw what play did; written nowhere.

use super::*;

/// The vehicle's speed (m/s) where the blur begins, and where it is whole.
const SPEED: [f32; 2] = [12.0, 35.0];
/// How far the camera's velocity may be off the vehicle's, as a share of its
/// speed: whole up to the first, none from the second. A camera that lets the
/// car go by does not travel with it.
const ASTRAY: [f32; 2] = [0.3, 0.6];
/// How far from the vehicle the camera may be (m).
const AWAY: [f32; 2] = [20.0, 40.0];
/// The whole of it: a 90 degree shutter, which draws the road out and leaves
/// what is a car's length away or moves with the camera sharp.
const SHUTTER: f32 = 0.25;

fn ramp([a, b]: [f32; 2], x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The shutter behind a vehicle that is `away` from the camera.
fn shutter(vehicle: Vec3, camera: Vec3, away: f32) -> f32 {
    let speed = vehicle.length();
    if speed <= SPEED[0] {
        return 0.0;
    }
    let astray = camera.distance(vehicle) / speed;
    SHUTTER * ramp(SPEED, speed) * (1.0 - ramp(ASTRAY, astray)) * (1.0 - ramp(AWAY, away))
}

/// The shutter this frame, 0 for none.
pub(super) fn unasked(world: &World, rs: &RenderState) -> f32 {
    let layouts = &rs.draw.fx;
    let quality = &rs.scene.frame.quality;
    // A review's camera is its own: it travels with nothing.
    let still = rs.review.is_some() || !rs.fx.lifelike;
    if still || quality.effects == og_render::QualityPreset::Low {
        return 0.0;
    }
    let (Some(vehicle), Some(velocity), Some(transform)) =
        (&layouts.vehicle, &layouts.velocity, &layouts.transform)
    else {
        return 0.0;
    };
    let query = og_ecs::QueryDesc {
        read: [vehicle, velocity, transform]
            .map(|l| l.schema.clone())
            .to_vec(),
        ..Default::default()
    };
    let Ok(vehicles) = world.query(&query) else {
        return 0.0;
    };
    let time = world.time();
    let Some((before, origin)) = rs.interp.tick_view(time.tick) else {
        return 0.0;
    };
    let Some(camera) =
        read_resource::<record::Camera>(world, rs.camera.as_ref()).filter(|c| !c.orthographic)
    else {
        return 0.0;
    };
    let zero = crate::world::origin::zero(world, rs.draw.origin.as_ref());
    let from = (before.position.as_dvec3() + (origin - zero)).as_vec3();
    let moved = (camera.position - from) / time.dt().max(1e-6);
    let read = |e, l: &Layout| world.get_bytes(e, world.id_by_name(&l.schema).ok()?).ok();
    vehicles
        .flat_map(|a| a.entities().to_vec())
        .filter_map(|e| {
            let v: record::Velocity = velocity.read(&read(e, velocity)?).ok()?;
            let t: record::Transform = transform.read(&read(e, transform)?).ok()?;
            Some(shutter(
                v.linear,
                moved,
                camera.position.distance(t.position),
            ))
        })
        .fold(0.0, f32::max)
}
