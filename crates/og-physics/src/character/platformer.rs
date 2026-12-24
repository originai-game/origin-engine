//! The 2D platformer controller, run before rigid integration: timers, run
//! acceleration, gravity from jump height and time to apex, jumps (ground,
//! coyote, buffered, air, wall), the move against the world with one-way
//! platforms, corner correction, then ground and wall probes.

use super::ext::{carried, push, swim_stroke, swims};
use super::mover::{Mover, collider_body, collider_entity};
use super::sim::{Handles, Sim, controller_teleported, support_pose, write_controller_pose};
use super::sweep::sweeps;
use super::{pose, rp, unpose, unv, v};
use crate::gather::{Control, Scene};
use crate::schema::*;
use crate::{ControlOut, StepOut};
use og_core::Result;
use og_core::glam::{Vec2, Vec3};
use rapier2d::geometry::BoundingVolume;

/// `x` moved towards `target` by at most `step`.
fn approach(x: f32, target: f32, step: f32) -> f32 {
    if x < target {
        (x + step).min(target)
    } else {
        (x - step).max(target)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn platformers(
    scene: &Scene,
    settings: &Physics,
    dt: f32,
    shared: &crate::Shared,
    sim: &mut Sim,
    handles: &Handles<'_>,
    loads: &mut super::sim::Loads,
    out: &mut StepOut,
) -> Result<()> {
    for (k, b) in scene.bodies.iter().enumerate() {
        let Some(Control::Platformer(mut p)) = b.control else {
            continue;
        };
        let handle = *handles.get(&b.entity.to_bits()).unwrap();
        if controller_teleported(sim, b) {
            p.grounded = false;
            p.ground = 0;
            p.ground_body = 0;
            p.coyote = 0.0;
            p.on_wall = 0;
            p.wall_coyote = 0.0;
            p.dropping_through = 0;
        }
        let rb = &sim.world.bodies[handle];
        let Some(&ch) = rb.colliders().first() else {
            continue;
        };
        let collider = &sim.world.colliders[ch];
        let shape = collider.shared_shape().clone();
        let groups = collider.collision_groups();
        let local = *collider
            .position_wrt_parent()
            .unwrap_or(&rp::Pose::IDENTITY);
        let at = *rb.position() * local;
        // Ride the platform it stood on.
        let centre = unv(at.translation);
        let mut ride = if p.grounded {
            support_pose(sim, handles, p.ground_body, p.ground).map_or(Vec3::ZERO, |after| {
                carried(
                    pose(p.ground_position, p.ground_quaternion),
                    after,
                    p.ground_point,
                    Vec3::Y,
                )
                .0
            })
        } else {
            Vec3::ZERO
        };
        if p.grounded {
            ride += scene
                .hooks
                .get(&p.ground)
                .or_else(|| scene.hooks.get(&p.ground_body))
                .map_or(Vec3::ZERO, |h| h.surface_velocity)
                * dt;
        }
        let filter = rp::QueryFilter::new()
            .exclude_rigid_body(handle)
            .exclude_sensors()
            .groups(groups);
        let mut mover = Mover {
            qp: sweeps(&sim.world, filter),
            shape: &*shape,
            rot: at.rotation,
            skin: p.skin.max(0.0),
            walkable: og_core::math::cos(p.max_slope.clamp(0.0, 89.0).to_radians()),
            step_height: 0.0,
            up: Vec3::Y,
            scene,
            entity: b.entity.to_bits(),
            one_way_mask: p.one_way_mask,
            dropping_through: p.dropping_through,
        };
        if p.dropping_through != 0 {
            let aabb = shape.compute_aabb(&at).loosened(p.skin * 2.0);
            if !mover.qp.intersect_aabb_conservative(aabb).any(|(_, c)| {
                collider_entity(c) == p.dropping_through && aabb.intersects(&c.compute_aabb())
            }) {
                p.dropping_through = 0;
                mover.dropping_through = 0;
            }
        }

        // The game's `addVelocity` and `velocityOp`, taken once: an upward one leaves the ground.
        let was_grounded = p.grounded;
        if p.add_velocity != Vec2::ZERO {
            p.velocity += Vec3::new(p.add_velocity.x, p.add_velocity.y, 0.0);
            if p.add_velocity.y > 0.0 {
                p.grounded = false;
                p.jumping = false;
                p.coyote = 0.0;
            }
            p.add_velocity = Vec2::ZERO;
        }
        let op = VelocityOp::from_u32(p.velocity_op);
        let op_arg = p.velocity_arg;
        p.velocity_op = VELOCITY_OP_NONE;
        p.velocity_arg = Vec2::ZERO;
        match op {
            VelocityOp::None => {}
            VelocityOp::Add => {
                p.velocity += Vec3::new(op_arg.x, op_arg.y, 0.0);
                if op_arg.y > 0.0 {
                    p.grounded = false;
                    p.jumping = false;
                    p.coyote = 0.0;
                }
            }
            VelocityOp::Set => {
                p.velocity.x = op_arg.x;
                p.velocity.y = op_arg.y;
                if op_arg.y > 0.0 {
                    p.grounded = false;
                    p.jumping = false;
                    p.coyote = 0.0;
                }
            }
            VelocityOp::SetX | VelocityOp::SetXZ => {
                p.velocity.x = op_arg.x;
            }
            VelocityOp::SetY => {
                p.velocity.y = op_arg.y;
                if op_arg.y > 0.0 {
                    p.grounded = false;
                    p.jumping = false;
                    p.coyote = 0.0;
                }
            }
        }

        // Timers and the jump press.
        let pressed = p.jump && !p.jump_was_held;
        p.coyote = if p.grounded {
            p.coyote_time
        } else {
            (p.coyote - dt).max(0.0)
        };
        p.buffer = if pressed {
            p.jump_buffer
        } else {
            (p.buffer - dt).max(0.0)
        };
        p.wall_lock = (p.wall_lock - dt).max(0.0);
        p.wall_coyote = if p.on_wall != 0 {
            p.wall_coyote_time
        } else {
            (p.wall_coyote - dt).max(0.0)
        };
        if p.on_wall != 0 {
            p.last_wall = p.on_wall;
        }
        if p.grounded {
            p.air_jumps_left = p.air_jumps;
        }
        if p.down
            && p.grounded
            && p.dropping_through == 0
            && let Some(hit) = mover.cast(centre, -Vec3::Y, p.skin * 3.0 + p.snap_distance)
            && mover.one_way(&sim.world.colliders[hit.handle]) != Vec3::ZERO
        {
            p.dropping_through = collider_entity(&sim.world.colliders[hit.handle]);
            mover.dropping_through = p.dropping_through;
            p.grounded = false;
            p.coyote = 0.0;
        }

        let swim = swims(scene, &shared.waters, sim, handle, b.entity.to_bits());
        let pace = swim.map_or(1.0, |s| 1.0 - (1.0 - p.water_speed.clamp(0.0, 1.0)) * s.1);

        // Run.
        let mut vx = p.velocity.x;
        let mut vy = p.velocity.y;
        let input = p.run.clamp(-1.0, 1.0);
        if p.wall_lock <= 0.0 {
            let target = input * p.max_speed * pace;
            let (accel, decel) = if p.grounded {
                (p.acceleration, p.deceleration)
            } else {
                (p.air_acceleration, p.air_deceleration)
            };
            let turning = target != 0.0 && vx != 0.0 && target.signum() != vx.signum();
            let rate = if target == 0.0 || (!turning && vx.abs() > target.abs()) {
                decel
            } else if turning {
                accel.max(decel)
            } else {
                accel
            };
            vx = approach(vx, target, rate * dt);
        }
        if input != 0.0 {
            p.facing = if input > 0.0 { 1 } else { -1 };
        }

        // Gravity from the jump's height and time to apex.
        let apex = p.time_to_apex.max(0.05);
        let base_g = 2.0 * p.jump_height.max(0.0) / (apex * apex);
        let world_scale = (-settings.gravity.y / 9.81).max(0.0);
        let jump_speed = base_g * apex * world_scale.sqrt();
        let plain_g = if p.jump_height > 0.0 {
            base_g * world_scale
        } else {
            -settings.gravity.y
        };
        let mut g = plain_g;
        if !p.grounded && p.jump && vy.abs() < p.apex_threshold {
            g *= p.apex_gravity.clamp(0.0, 1.0);
        } else if vy < 0.0 {
            g *= p.fall_gravity.max(0.0);
        } else if p.jumping && !p.jump {
            g *= p.jump_cut.max(1.0);
        }
        if let Some((_, under, _)) = swim.filter(|s| s.1 > 0.0) {
            g += (plain_g - g) * under;
        }

        // Jumps: ground (or coyote), wall, air, or surface breach out of water.
        let mut event = None;
        let mut jumped = false;
        if (pressed || p.buffer > 0.0) && (p.grounded || p.coyote > 0.0) {
            vy = jump_speed;
            p.buffer = 0.0;
            p.coyote = 0.0;
            p.jumping = true;
            p.grounded = false;
            jumped = true;
            event = Some(CHARACTER_JUMPED);
        } else if (pressed || p.buffer > 0.0)
            && p.wall_jumps
            && (p.on_wall != 0 || p.wall_coyote > 0.0)
            && !p.grounded
        {
            let wall = if p.on_wall != 0 {
                p.on_wall
            } else {
                p.last_wall
            };
            vx = -(wall as f32) * p.wall_jump.x;
            vy = p.wall_jump.y;
            p.facing = -wall;
            p.wall_coyote = 0.0;
            p.buffer = 0.0;
            p.wall_lock = p.wall_jump_lock;
            p.jumping = true;
            jumped = true;
            event = Some(CHARACTER_WALL_JUMPED);
        } else if pressed && !p.grounded && p.coyote <= 0.0 && p.air_jumps_left > 0 {
            vy = jump_speed;
            p.air_jumps_left -= 1;
            p.buffer = 0.0;
            p.jumping = true;
            jumped = true;
            event = Some(CHARACTER_AIR_JUMPED);
        } else if let Some((_, under, _)) = swim
            && pressed
            && !p.grounded
            && under > 0.0
            && under <= 0.65
            && vy >= -1.0
        {
            vy = vy.max(jump_speed * 0.85);
            p.buffer = 0.0;
            p.jumping = true;
            jumped = true;
            event = Some(CHARACTER_JUMPED);
        } else {
            vy -= g * dt;
        }
        if !jumped && let Some((buoy, under, water)) = swim.filter(|s| s.1 > 0.0) {
            vy += buoy.water_density * under * (plain_g + water.acceleration.y).max(0.0) * dt;
            vy -= (vy - water.velocity.y) * (buoy.drag.max(0.0) * dt).min(1.0) * under;
            let wanted = (if p.jump { 1.0 } else { 0.0 } - if p.down { 1.0 } else { 0.0 })
                * p.max_speed
                * pace;
            vy = swim_stroke(vy, wanted, &buoy, under, water.velocity.y, dt);
        }
        if vy <= 0.0 {
            p.jumping = false;
        }
        if p.max_fall_speed > 0.0 {
            vy = vy.max(-p.max_fall_speed);
        }
        let pushing_wall = p.on_wall != 0 && input != 0.0 && input.signum() == p.on_wall as f32;
        if p.wall_jumps && pushing_wall && vy < 0.0 && !p.grounded {
            vy = vy.max(-p.wall_slide_speed);
        }

        let inherited = was_grounded && (!p.grounded || event == Some(CHARACTER_JUMPED));
        if inherited {
            let k = p.platform_inherit.clamp(0.0, 1.0);
            vx += ride.x / dt * k;
            vy += ride.y / dt * k;
            ride *= 1.0 - k;
        }
        let flow_x = swim.map_or(0.0, |(_, under, water)| {
            water.velocity.x * under.clamp(0.0, 1.0)
        });
        let desired = Vec3::new((vx + flow_x) * dt, vy * dt, 0.0);
        let snap = if p.grounded && vy <= 0.0 && !p.jumping {
            p.snap_distance
        } else {
            0.0
        };
        let mut moved = mover.travel(centre, ride, desired, snap, false);
        let mut nudge = 0.0;
        // Corner correction: a rising jump clipped by a ceiling corner slides past it.
        if vy > 0.0 && moved.bumped && p.corner_correction > 0.0 {
            let carried = moved.carried;
            let start = centre + carried;
            let steps = 6;
            'search: for i in 1..=steps {
                let d = p.corner_correction * i as f32 / steps as f32;
                for dir in [1.0f32, -1.0] {
                    if mover.cast(start, Vec3::X * dir, d + p.skin).is_some() {
                        continue;
                    }
                    if mover
                        .cast(start + Vec3::X * (d * dir), Vec3::Y, desired.y + p.skin)
                        .is_none()
                    {
                        nudge = d * dir;
                        break 'search;
                    }
                }
            }
            if nudge != 0.0 {
                let corrected =
                    mover.travel(start + Vec3::X * nudge, Vec3::ZERO, desired, snap, false);
                moved.translation = carried + corrected.translation;
                moved.carried = carried + corrected.carried;
                moved.bumped = corrected.bumped;
                moved.ground = corrected.ground;
                moved.hits.extend(corrected.hits);
            }
        }
        let end = centre + Vec3::X * nudge + moved.translation;
        let impact_speed = vy;
        if vy > 0.0 && moved.bumped {
            vy = 0.0;
            p.jumping = false;
        }
        let own_motion = moved.translation - moved.carried;
        if own_motion.x.abs() < (desired.x.abs() - 1e-4) && desired.x != 0.0 {
            vx = own_motion.x / dt;
        }
        let grounded = moved.ground.is_some() && vy <= 0.0;
        if grounded {
            vy = 0.0;
        }
        let ground = if grounded {
            moved
                .ground
                .map(|h| collider_entity(&sim.world.colliders[h.handle]))
        } else {
            None
        };
        // Walls: a short probe to each side while in the air.
        let mut on_wall = 0;
        if !grounded {
            let preferred = if input != 0.0 {
                input.signum() as i32
            } else if p.on_wall != 0 {
                p.on_wall
            } else {
                p.facing
            };
            for dir in [preferred, -preferred] {
                if let Some(hit) = mover.cast(end, Vec3::X * dir as f32, p.skin * 3.0 + 0.02)
                    && hit.normal.x * (dir as f32) < -0.7
                    && hit.normal.y.abs() < mover.walkable
                {
                    on_wall = dir;
                    break;
                }
            }
        }
        p.on_wall = on_wall;
        p.grounded = grounded;
        p.ground = ground.unwrap_or(0);
        p.ground_body = 0;
        if let Some(hit) = moved.ground.filter(|_| grounded) {
            p.ground_body = collider_body(&sim.world.colliders[hit.handle]);
            p.ground_point = hit.point;
            if let Some(frame) = support_pose(sim, handles, p.ground_body, p.ground) {
                (p.ground_position, p.ground_quaternion) = unpose(&frame, Vec3::ZERO);
            }
        }
        if was_grounded && !grounded && !inherited {
            vx += ride.x / dt * p.platform_inherit.clamp(0.0, 1.0);
            vy += ride.y / dt * p.platform_inherit.clamp(0.0, 1.0);
        }
        p.velocity = Vec3::new(vx, vy, 0.0);
        p.jump_was_held = p.jump;
        if event.is_none() {
            if grounded && !was_grounded {
                event = Some(CHARACTER_LANDED);
            } else if !grounded && was_grounded && !p.jumping {
                event = Some(CHARACTER_LEFT_GROUND);
            }
        }
        let new_body = rp::Pose::from_parts(v(end), at.rotation) * local.inverse();
        let (position, quaternion) = unpose(&new_body, b.position);
        out.moved[k] = Some((position, quaternion, None));
        write_controller_pose(sim, handle, new_body);
        if p.push_bodies {
            push(
                &mut sim.world,
                &moved.hits,
                moved.ground.filter(|_| grounded),
                desired / dt + ride / dt,
                p.mass,
                p.push_strength,
                settings.gravity,
                dt,
                loads,
                &mut out.controller_impulses,
            );
        }
        for kind in event
            .into_iter()
            .chain(moved.bumped.then_some(CHARACTER_BUMPED))
            .chain(moved.crushed.then_some(CHARACTER_CRUSHED))
        {
            out.events.push(CharacterEvent {
                entity: b.entity.to_bits(),
                kind,
                speed: if kind == CHARACTER_LANDED || kind == CHARACTER_BUMPED {
                    impact_speed
                } else {
                    vy
                },
            });
        }
        out.controls.push((b.entity, ControlOut::Platformer(p)));
        let limp = sim
            .ragdolls
            .get(&b.entity.to_bits())
            .is_some_and(|r| r.dynamic);
        if let Some((float, submerged, _)) = swim.filter(|_| !limp) {
            out.floats.push((b.entity, Buoyancy { submerged, ..float }));
        }
    }
    Ok(())
}
