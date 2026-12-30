//! og.traffic: og.Driver's cars on the lanes og.traffic.roads laid, over
//! og-ai's traffic. The system runs after the game's systems and before
//! physics: it reads where every driver is, steps them together
//! (`og_ai::traffic::drive`) and moves each one. All a driver's state is in
//! its component, so saves, rollbacks and the world hash carry it; the
//! lanes are an asset of the engine, as og.path's paths.
//!
//! A driver with an og.Vehicle on a body is two things in turn: a kinematic
//! body carried along its lane, and near a player a dynamic one whose
//! pedals and wheel this system works. What it is off its lane by then
//! (`offset`) it keeps as it goes back to gliding, and loses over a second.
//!
//! og.Driver is lazy (crate::engine::lazy): a world that names none runs
//! nothing here.

use crate::bind::physics_ext::Reader;
use crate::engine::{Engine, engine};
use crate::host::codec::{Layout, RowMut};
use crate::host::wire::{self, DriverStart, DriverStartsDesc, TrafficRoadsDesc, WheelPose, record};
use glam::{Quat, Vec2, Vec3};
use og_ai::nav::{NavAgent, STATUS_MOVING, STATUS_PARTIAL};
use og_ai::traffic::drive::{self, Car, Doing, NONE, Obstacle, Walker};
use og_ai::traffic::network::{Network, Street};
use og_core::math::{atan2, quat_from_axis_angle};
use og_core::{IdMap, Reflect, lock};
use og_ecs::{Entity, QueryDesc, SystemContext, SystemDesc, World};
use og_physics::{
    CharacterController, Parent, PhysicsSystem, QueryFilter, RaycastDesc, RigidBody, Transform,
    Vehicle, VehicleWheel, Velocity,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub(crate) const DRIVER: &str = "og.Driver";
pub(crate) const SYSTEM: &str = "og.traffic";
/// Lane handles: this tag, then the index plus one.
const TAG: u64 = 4 << 32;
/// og.RigidBody.kind.
const DYNAMIC: u32 = 0;
const KINEMATIC: u32 = 2;
/// A road's own width counts its shoulders: of more than this the lanes keep
/// to the middle.
const WIDEST: f32 = 9.0;
/// How much farther than `solidWithin` a solid car stays one.
const LINGER: f32 = 10.0;
/// A driver this far from where it was left was moved by the game: a
/// gliding one, and one that may have been pushed.
const MOVED: f32 = 1.0;
const SHOVED: f32 = 9.0;

/// Lanes, and how far each is from the goals asked for so far.
struct Laid {
    net: Network,
    towards: Mutex<BTreeMap<u32, Arc<[f32]>>>,
}

/// og.traffic on one engine.
#[derive(Default)]
pub(crate) struct ModuleState {
    /// The lanes it laid, by handle; `None` once destroyed.
    laid: Mutex<Vec<Option<Arc<Laid>>>>,
    /// The wheels of every gliding og.Vehicle, which physics does not turn:
    /// as the last tick left them, or as a restored world's rows say.
    wheels: Mutex<IdMap<u64, Vec<WheelPose>>>,
}

/// The wheels of the og.Vehicle on `e` while it glides.
pub(crate) fn wheels(eng: &Engine, e: Entity) -> Option<Vec<WheelPose>> {
    lock(&eng.modules.traffic.wheels).get(&e.to_bits()).cloned()
}

fn laid(eng: &Engine, h: u64) -> Option<Arc<Laid>> {
    if h & !0xffff_ffff != TAG {
        return None;
    }
    let i = ((h & 0xffff_ffff) as usize).checked_sub(1)?;
    lock(&eng.modules.traffic.laid).get(i).cloned().flatten()
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Turned to face `way`, its +Z along it and level across.
fn facing(way: Vec3) -> Quat {
    let yaw = atan2(way.x, way.z);
    let pitch = -atan2(way.y, flat(way).length());
    quat_from_axis_angle(Vec3::Y, yaw) * quat_from_axis_angle(Vec3::X, pitch)
}

/// Lets og.traffic at og.Driver, named only now.
pub(crate) fn enable(world: &mut World) -> og_core::Result<()> {
    crate::bind::physics_ext::grant_mounted(world, SYSTEM, DRIVER)
}

pub(crate) fn install(
    world: &mut World,
    mount: crate::engine::Mount<'_>,
    physics: &PhysicsSystem,
) -> Result<(), String> {
    if world.id_by_name(RigidBody::NAME).is_err() {
        return Ok(());
    }
    let engine_id = mount.id;
    let physics = physics.clone();
    let mut desc = SystemDesc::new(SYSTEM)
        .read::<CharacterController>()
        .write::<NavAgent>()
        .write::<Transform>()
        .write::<Velocity>()
        .write::<RigidBody>()
        .write::<Vehicle>()
        .write::<VehicleWheel>();
    desc.reads.push(Parent::NAME.into());
    world
        .add_system(desc, move |ctx| {
            let (Ok(_), Ok(eng)) = (ctx.id_by_name(DRIVER), engine(engine_id)) else {
                return Ok(());
            };
            run(ctx, &eng, &physics)
                .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))
        })
        .map_err(|e| e.reason().to_string())
}

/// One og.Driver as a tick finds it.
struct Row {
    entity: Entity,
    bytes: Vec<u8>,
    row: record::Driver,
    at: Transform,
    body: Option<RigidBody>,
    vehicle: Option<Vehicle>,
}

impl Row {
    fn solid(&self) -> bool {
        self.vehicle.is_some() && self.body.is_some_and(|b| b.kind == DYNAMIC)
    }

    /// The distance between its axles.
    fn base(&self) -> f32 {
        (self.vehicle).map_or(self.row.length * 0.58, |v| v.wheel_base.max(0.5))
    }

    /// How high its place is above the road.
    fn height(&self) -> f32 {
        self.vehicle.map_or(self.row.height, |v| {
            // On four springs under its own weight.
            let sag = 9.81 / (4.0 * v.suspension_stiffness.max(1.0));
            v.mount_height + v.suspension_rest - sag.min(v.suspension_travel) + v.wheel_radius
        })
    }
}

/// The og.Residents.
fn residents(ctx: &SystemContext<'_>) -> og_core::Result<IdMap<u64, ()>> {
    let mut out = IdMap::new();
    let Ok(id) = ctx.id_by_name(crate::bind::town::RESIDENT) else {
        return Ok(out);
    };
    for a in ctx.query_with(&QueryDesc::new().read::<NavAgent>())? {
        if a.has(id) {
            out.extend(a.entities().iter().map(|e| (e.to_bits(), ())));
        }
    }
    Ok(out)
}

/// Every `T` and the place of its entity, in entity order.
fn standing<T: Reflect>(ctx: &SystemContext<'_>) -> og_core::Result<Vec<(Entity, T, Vec3)>> {
    let mut entities: Vec<Entity> = Vec::new();
    for a in ctx.query_with(&QueryDesc::new().read::<T>().read::<Transform>())? {
        entities.extend_from_slice(a.entities());
    }
    og_core::sort::sort_by_key(&mut entities, |e| e.index());
    let r = Reader::System(ctx);
    let mut out = Vec::with_capacity(entities.len());
    for e in entities {
        if let Some(at) = r.position(e) {
            out.push((e, ctx.get::<T>(e)?, at));
        }
    }
    Ok(out)
}

/// A car's axles on its lanes: its middle between them, and its way.
fn axles(net: &Network, car: &Car, base: f32) -> (Vec3, Vec3) {
    let (front, way) = net.along(car, car.at + base / 2.0);
    let (rear, _) = net.along(car, car.at - base / 2.0);
    ((front + rear) / 2.0, (front - rear).normalize_or(way))
}

fn run(ctx: &mut SystemContext<'_>, eng: &Engine, physics: &PhysicsSystem) -> Result<(), String> {
    let reason = |e: og_core::Error| e.reason().to_string();
    let (layout, origin, resident) = {
        let st = eng.state.borrow();
        let of = |name: &str| st.layouts.get(name).cloned();
        (
            of(DRIVER),
            of(crate::world::origin::RESOURCE),
            of(crate::bind::town::RESIDENT),
        )
    };
    let Some(layout) = layout else {
        return Ok(());
    };
    let (raw, zero) = {
        let r = Reader::System(ctx);
        (
            r.raw_rows(Some(&layout))?,
            r.zero(origin.as_ref())?.as_vec3(),
        )
    };
    lock(&eng.modules.traffic.wheels).clear();
    if raw.is_empty() {
        return Ok(());
    }
    let mut towns: BTreeMap<u64, Vec<Row>> = BTreeMap::new();
    let mut drivers: IdMap<u64, ()> = IdMap::new();
    for (e, bytes) in raw {
        let entity = Entity::from_bits(e);
        let row = layout.read::<record::Driver>(&bytes)?;
        let Ok(at) = ctx.get::<Transform>(entity) else {
            continue;
        };
        drivers.insert(e, ());
        towns.entry(row.roads).or_default().push(Row {
            entity,
            bytes,
            row,
            at,
            body: ctx.try_get(entity).map_err(reason)?,
            vehicle: ctx.try_get(entity).map_err(reason)?,
        });
    }

    // Who is about: people, and the cars no driver drives.
    let mut obstacles = Vec::new();
    let mut players = Vec::new();
    let mut walkers = Vec::new();
    let minds = residents(ctx).map_err(reason)?;
    for (e, a, at) in standing::<NavAgent>(ctx).map_err(reason)? {
        let goes = a.seeking && a.drive && matches!(a.status, STATUS_MOVING | STATUS_PARTIAL);
        if goes && minds.contains_key(&e.to_bits()) {
            let who = Walker {
                position: at + zero,
                way: a.waypoint - at,
                speed: a.speed,
                radius: a.radius,
            };
            walkers.push((e, obstacles.len(), who));
        }
        obstacles.push(Obstacle {
            position: at + zero,
            velocity: a.velocity,
            radius: a.radius,
            over: Vec3::ZERO,
            asks: false,
        });
    }
    for (_, c, at) in standing::<CharacterController>(ctx).map_err(reason)? {
        players.push(at);
        obstacles.push(Obstacle {
            position: at + zero,
            velocity: c.velocity,
            radius: 0.4,
            over: Vec3::ZERO,
            asks: false,
        });
    }
    for (e, v, at) in standing::<Vehicle>(ctx).map_err(reason)? {
        if drivers.contains_key(&e.to_bits()) {
            continue;
        }
        players.push(at);
        let velocity = ctx.try_get::<Velocity>(e).map_err(reason)?;
        let way = ctx.get::<Transform>(e).map_err(reason)?.quaternion * Vec3::Z;
        for along in [-0.6, 0.0, 0.6] {
            obstacles.push(Obstacle {
                position: at + zero + way * along * v.wheel_base,
                velocity: velocity.map_or(Vec3::ZERO, |v| v.linear),
                radius: v.track / 2.0,
                over: Vec3::ZERO,
                asks: false,
            });
        }
    }

    let mut hubs = Hubs::new();
    for (e, wheel, _) in standing::<VehicleWheel>(ctx).map_err(reason)? {
        let Some((car, w)) = hub(&Reader::System(ctx), e) else {
            continue;
        };
        if !drivers.contains_key(&car) {
            continue;
        }
        // Kept from now on: the game turns the wheel's own place.
        if wheel.mount != w.mount {
            ctx.set(e, w).map_err(reason)?;
        }
        hubs.entry(car).or_default().push((e.to_bits(), w));
    }

    let round = Round {
        eng,
        physics,
        layout: &layout,
        resident: resident.as_ref(),
        obstacles,
        walkers,
        players,
        hubs,
        zero,
        dt: ctx.scaled_dt(),
    };
    for (h, rows) in towns {
        if let Some(town) = laid(eng, h) {
            round.drive(ctx, &town, rows).map_err(reason)?;
        }
    }
    Ok(())
}

/// What a tick's drivers all read.
struct Round<'a> {
    eng: &'a Engine,
    physics: &'a PhysicsSystem,
    layout: &'a Layout,
    /// og.Resident's, once a world names it.
    resident: Option<&'a Layout>,
    obstacles: Vec<Obstacle>,
    /// Who minds the cars before crossing, with their place among
    /// `obstacles`.
    walkers: Vec<(Entity, usize, Walker)>,
    /// Who makes a car near them solid.
    players: Vec<Vec3>,
    hubs: Hubs,
    /// Where the lanes' zero is.
    zero: Vec3,
    dt: f32,
}

/// A driver on its lanes as its component says.
fn on_lanes(net: &Network, d: &record::Driver) -> Car {
    let lane = |n: u32| {
        if n as usize > net.lanes.len() {
            NONE
        } else {
            n.wrapping_sub(1)
        }
    };
    Car {
        seed: u64::from(d.seed),
        length: d.length,
        width: d.width,
        pace: d.pace,
        goal: None,
        lane: lane(d.lane),
        last: lane(d.from),
        next: lane(d.to),
        at: d.along,
        speed: d.speed,
        gather: 0.0,
        go: d.crossing,
        waited: d.waited_ticks,
        chosen: d.turns,
        doing: Doing::Driving,
    }
}

/// Where a driver is on its lanes and where it goes; set down on the
/// nearest lane when it is on none yet or was moved.
fn take_up(net: &Network, r: &Row, zero: Vec3) -> Option<Car> {
    let d = &r.row;
    let here = r.at.position + zero;
    let mut car = on_lanes(net, d);
    if d.travelling {
        car.goal = net.place(d.destination + zero, Vec3::ZERO);
    }
    if car.lane != NONE {
        if r.solid() {
            // Where physics took it: on its lane, or already on the next.
            let line = |l: u32| &net.lanes[l as usize].line;
            let (mut at, mut off) = line(car.lane).nearest(here);
            if car.next != NONE {
                let (on, beside) = line(car.next).nearest(here);
                if beside < off {
                    (at, off) = (line(car.lane).length() + on, beside);
                }
            }
            if off < SHOVED {
                car.at = at;
                car.speed = r.vehicle.map_or(0.0, |v| v.speed.max(0.0));
                return Some(car);
            }
        } else {
            let (middle, _) = axles(net, &car, r.base());
            if flat(middle + d.offset).distance(flat(here)) < MOVED {
                return Some(car);
            }
        }
    }
    let (lane, at) = net.place(here, r.at.quaternion * Vec3::Z)?;
    (car.lane, car.last, car.next, car.at) = (lane, NONE, NONE, at);
    (car.speed, car.go, car.waited) = (0.0, false, 0);
    if d.seed == 0 {
        car.seed = u64::from(og_core::hash::lowbias32(lane << 12 ^ at as u32).max(1));
    }
    Some(car)
}

/// The road under `p` as physics has it, or `p`'s own height.
fn ground(physics: &PhysicsSystem, p: Vec3, but: Entity) -> f32 {
    let Ok(q) = physics.tick_query() else {
        return p.y;
    };
    let hit = q.raycast(&RaycastDesc {
        origin: p + Vec3::Y,
        direction: Vec3::NEG_Y,
        max_distance: 2.5,
        solid: true,
        filter: QueryFilter {
            mask: 0,
            include_sensors: false,
            exclude: Some(but),
            kind_flags: og_physics::QUERY_FIXED,
        },
    });
    hit.ok().flatten().map_or(p.y, |h| p.y + 1.0 - h.distance)
}

impl Round<'_> {
    /// Every driver on one town's lanes, a tick on.
    fn drive(&self, ctx: &SystemContext<'_>, town: &Laid, rows: Vec<Row>) -> og_core::Result<()> {
        let &Round {
            eng,
            physics,
            layout,
            zero,
            dt,
            ..
        } = self;
        let net = &town.net;
        let (mut rows, mut cars): (Vec<Row>, Vec<Car>) = (rows.into_iter())
            .filter_map(|r| take_up(net, &r, zero).map(|c| (r, c)))
            .unzip();
        let towards = |goal: u32| {
            let mut held = lock(&town.towards);
            held.entry(goal)
                .or_insert_with(|| net.towards(goal).into())
                .clone()
        };
        let mut obstacles = self.obstacles.clone();
        for (e, at, who) in &self.walkers {
            let c = drive::crossing(net, &cars, who);
            obstacles[*at] = obstacles[*at].crossing(c);
            let Some(c) = c else {
                continue;
            };
            if let (Some(round), Some(layout)) = (c.round, self.resident) {
                let id = ctx.id_by_name(crate::bind::town::RESIDENT)?;
                let mut bytes = ctx.get_bytes(*e, id)?;
                let mut row = RowMut::new(layout, &mut bytes);
                row.set_bool("rounding", true);
                row.set_vec3("via", (round - zero).to_array());
                ctx.set_bytes(*e, id, &bytes)?;
            } else if c.waits {
                // Through og.nav's next tick.
                let mut agent = ctx.get::<NavAgent>(*e)?;
                agent.held_until = agent.held_until.max(ctx.time().tick as u32 + 2);
                ctx.set(*e, agent)?;
            }
        }
        drive::step(net, &mut cars, &obstacles, |i| rows[i].solid(), towards, dt);

        for (r, car) in rows.iter_mut().zip(&cars) {
            let base = r.base();
            let travelled = r.row.travelled + car.speed * dt;
            let (mut middle, _) = axles(net, car, base);
            let solid = r.solid();
            let mut offset = r.row.offset;
            if solid {
                let v = r.vehicle.as_mut().expect("a solid driver has one");
                work(net, car, v, r.body.map_or(0.0, |b| b.mass), &r.at, zero);
                ctx.set(r.entity, *v)?;
            }
            // Where a lane bends tighter than its wheels steer, it glides,
            // whoever is near, till its tail is through.
            let least = r.vehicle.as_ref().map_or(0.0, tightest);
            let tight =
                |lane: u32| (net.lanes.get(lane as usize)).is_some_and(|l| l.tightest < least);
            let back = tight(car.lane) || car.go && (tight(car.next) || tight(car.last));
            // Solid near a player, once it is on its lane to be so.
            if let (Some(body), Some(_)) = (&mut r.body, &r.vehicle) {
                let reach = r.row.solid_within + if solid { LINGER } else { 0.0 };
                let near = r.row.solid_within > 0.0
                    && !back
                    && self
                        .players
                        .iter()
                        .any(|p| p.distance(r.at.position) < reach);
                if near != solid {
                    body.kind = if near { DYNAMIC } else { KINEMATIC };
                    body.use_target = !near;
                    if near {
                        let way = r.at.quaternion * Vec3::Z;
                        let velocity = Velocity {
                            linear: way * car.speed,
                            ..Velocity::default()
                        };
                        if ctx.try_get::<Velocity>(r.entity)?.is_some() {
                            ctx.set(r.entity, velocity)?;
                        }
                    }
                    ctx.set(r.entity, *body)?;
                }
            }
            if r.solid() || solid {
                offset = r.at.position + zero - middle;
                offset.y = 0.0;
            } else {
                offset *= (1.0 - 3.0 * dt).max(0.0);
                if offset.length_squared() < 1e-4 {
                    offset = Vec3::ZERO;
                }
            }
            if !r.solid() {
                // Its axles on the road there is.
                let wheel = |s: f32| {
                    let (p, _) = net.along(car, car.at + s);
                    let p = p - zero;
                    Vec3::new(p.x, ground(physics, p, r.entity), p.z)
                };
                let (front, rear) = (wheel(base / 2.0), wheel(-base / 2.0));
                middle = (front + rear) / 2.0;
                let mut quaternion = facing((front - rear).normalize_or(Vec3::Z));
                if offset != Vec3::ZERO {
                    quaternion =
                        og_core::math::quat_slerp(r.at.quaternion, quaternion, (6.0 * dt).min(1.0));
                }
                let position = middle + offset + Vec3::Y * r.height();
                match &mut r.body {
                    Some(body) if body.kind == KINEMATIC => {
                        (body.use_target, body.target_position) = (true, position);
                        body.target_quaternion = quaternion;
                        ctx.set(r.entity, *body)?;
                    }
                    _ => {
                        (r.at.position, r.at.quaternion) = (position, quaternion);
                        ctx.set(r.entity, r.at)?;
                    }
                }
            }
            let mut out = RowMut::new(layout, &mut r.bytes);
            let lane = |l: u32| l.wrapping_add(1);
            out.set_u32("seed", car.seed as u32);
            out.set_u32("state", car.doing as u32);
            out.set_f32("speed", car.speed);
            out.set_u32("lane", lane(car.lane));
            out.set_u32("from", lane(car.last));
            out.set_u32("to", lane(car.next));
            out.set_f32("along", car.at);
            out.set_bool("crossing", car.go);
            out.set_u32("waitedTicks", car.waited);
            out.set_u32("turns", car.chosen);
            out.set_f32("travelled", travelled);
            out.set_vec3("offset", offset.to_array());
            ctx.set_bytes(r.entity, ctx.id_by_name(DRIVER)?, &r.bytes)?;
            let now = layout
                .read::<record::Driver>(&r.bytes)
                .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))?;
            turn(eng, net, &now, r, &self.hubs);
        }
        Ok(())
    }
}

/// The og.VehicleWheel children of each car, by its bits.
type Hubs = BTreeMap<u64, Vec<(u64, VehicleWheel)>>;

/// The car of wheel `e`, and the wheel with the mount it starts with: the
/// nearest og.Vehicle it hangs from, as physics finds it.
fn hub(r: &Reader<'_>, e: Entity) -> Option<(u64, VehicleWheel)> {
    let mut wheel = r.get::<VehicleWheel>(e)?;
    let mut mount = r.get::<Transform>(e)?.position;
    let mut on = Entity::from_bits(r.get::<Parent>(e)?.entity);
    while r.get::<Vehicle>(on).is_none() {
        let t = r.get::<Transform>(on)?;
        mount = t.position + t.quaternion * (t.scale * mount);
        on = Entity::from_bits(r.get::<Parent>(on)?.entity);
    }
    if wheel.mount == Vec3::ZERO {
        wheel.mount = mount;
    }
    Some((on.to_bits(), wheel))
}

/// The tightest bend `v` steers round, by its front wheels.
fn tightest(v: &Vehicle) -> f32 {
    v.wheel_base / og_core::math::sin(v.max_steer).max(0.05)
}

/// Keeps the wheels of `r` where its driver `d` has them, if it glides.
fn turn(eng: &Engine, net: &Network, d: &record::Driver, r: &Row, hubs: &Hubs) {
    let Some(v) = r.vehicle.as_ref().filter(|_| !r.solid() && d.lane != 0) else {
        return;
    };
    let (position, quaternion) = (r.body.as_ref()).map_or((r.at.position, r.at.quaternion), |b| {
        (b.target_position, b.target_quaternion)
    });
    let car = on_lanes(net, d);
    let (_, way) = net.along(&car, car.at + r.base() / 2.0);
    let way = quaternion.inverse() * way;
    let steering = atan2(way.x, way.z).clamp(-v.max_steer, v.max_steer);
    let own = |i: usize| {
        let (side, end) = (1.0 - 2.0 * (i % 2) as f32, 1.0 - 2.0 * (i / 2) as f32);
        let mount = Vec3::new(side * v.track, -2.0 * v.mount_height, end * v.wheel_base) / 2.0;
        let wheel = VehicleWheel {
            mount,
            radius: v.wheel_radius,
            suspension_rest: v.suspension_rest,
            suspension_travel: v.suspension_travel,
            suspension_stiffness: v.suspension_stiffness,
            steer: if i < 2 { 1.0 } else { 0.0 },
            ..VehicleWheel::default()
        };
        (0, wheel)
    };
    let all: Vec<(u64, VehicleWheel)> =
        (hubs.get(&r.entity.to_bits()).cloned()).unwrap_or_else(|| (0..4).map(own).collect());
    let share = all.len() as f32;
    let poses = (all.into_iter())
        .map(|(entity, w)| {
            let sag = 9.81 / (share * w.suspension_stiffness.max(1.0));
            let sag = sag.min(w.suspension_travel);
            let radius = w.radius.max(0.01);
            let hub = w.mount * r.at.scale - Vec3::Y * (w.suspension_rest - sag);
            let rolled = og_core::math::wrap_angle(d.travelled / radius);
            WheelPose {
                position: position + quaternion * hub,
                quaternion: quaternion
                    * quat_from_axis_angle(Vec3::Y, steering * w.steer)
                    * quat_from_axis_angle(Vec3::X, rolled),
                steering: steering * w.steer,
                contact: true,
                entity,
                suspension_compression: sag,
                contact_point: position + quaternion * (hub - Vec3::Y * radius),
                contact_normal: quaternion * Vec3::Y,
                angular_velocity: d.speed / radius,
                ..WheelPose::default()
            }
        })
        .collect();
    lock(&eng.modules.traffic.wheels).insert(r.entity.to_bits(), poses);
}

/// The gliding cars' wheels of a world just restored, before its next tick.
pub(crate) fn after_restore(eng: &Engine, world: &World) {
    lock(&eng.modules.traffic.wheels).clear();
    let Some(layout) = eng.state.borrow().layouts.get(DRIVER).cloned() else {
        return;
    };
    let read = Reader::World(world);
    let rows = read.raw_rows(Some(&layout)).unwrap_or_default();
    if rows.is_empty() {
        return;
    }
    let mut hubs = Hubs::new();
    for e in world.entities() {
        if let Some((car, w)) = hub(&read, e) {
            hubs.entry(car).or_default().push((e.to_bits(), w));
        }
    }
    for wheels in hubs.values_mut() {
        og_core::sort::sort_by_key(wheels, |(e, _)| Entity::from_bits(*e).index());
    }
    for (e, bytes) in rows {
        let entity = Entity::from_bits(e);
        let (Ok(row), Some(at)) = (layout.read::<record::Driver>(&bytes), read.get(entity)) else {
            continue;
        };
        let Some(town) = laid(eng, row.roads) else {
            continue;
        };
        let r = Row {
            entity,
            bytes,
            row,
            at,
            body: read.get(entity),
            vehicle: read.get(entity),
        };
        turn(eng, &town.net, &r.row, &r, &hubs);
    }
}

/// Works a car's pedals and wheel: what `car` gathers, and towards the
/// place on its lanes some way ahead.
fn work(net: &Network, car: &Car, v: &mut Vehicle, mass: f32, at: &Transform, zero: Vec3) {
    let mass = if mass > 0.0 { mass } else { 1400.0 };
    let driven = if v.drive == og_physics::DRIVE_ALL {
        4.0
    } else {
        2.0
    };
    let radius = v.wheel_radius.max(0.05);
    let most = driven * v.engine_force / radius / mass;
    let brakes = 4.0 * v.brake_force / radius / mass;
    // What drag and the wheels take, made up for.
    let gather = car.gather + 0.12 + 0.0004 * v.speed * v.speed;
    v.throttle = (gather / most.max(0.1)).clamp(0.0, 1.0);
    v.brake = (-gather / brakes.max(0.1)).clamp(0.0, 1.0);
    if car.speed < 0.3 && car.gather <= 0.0 {
        (v.throttle, v.brake) = (0.0, 1.0);
    }
    let rear = v.wheel_base / 2.0;
    // Nearer it weaves on rough ground, farther it cuts the bends.
    let ahead = 2.5 + 0.3 * car.speed;
    let (to, _) = net.along(car, car.at - rear + ahead);
    let from = at.position - at.quaternion * Vec3::Z * rear;
    let local = at.quaternion.inverse() * (to - zero - from);
    // The arc through it: the wheel goes right for what is at -X.
    let far = Vec2::new(local.x, local.z).length_squared().max(1.0);
    let angle = atan2(-2.0 * v.wheel_base * local.x, far);
    let fade = 1.0 + v.steering_fade.max(0.0) * car.speed;
    v.steer = (angle * fade / v.max_steer.max(0.05)).clamp(-1.0, 1.0);
}

// ── og.traffic ──────────────────────────────────────────────────────────

pub fn og_traffic_roads(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let eng = engine(world)?;
    let d: TrafficRoadsDesc = wire::decode(desc, "desc")?;
    let mut streets: Vec<Street> = (d.streets.into_iter())
        .map(|s| Street {
            points: s.points,
            width: s.width,
            speed: s.speed,
        })
        .collect();
    for id in &d.content {
        let laid = crate::bind::terrain::semantics::load_optional_semantics(&eng, id);
        let laid = laid.ok_or_else(|| {
            format!("`{id}` has no streets: name a file.district or a terrain with a roads stage, loaded before")
        })?;
        streets.extend(laid.roads(0).into_iter().map(|r| {
            Street {
                points: (laid.stations_of(r).iter())
                    .map(|s| Vec3::new(s.x, s.y, s.z))
                    .collect(),
                width: r.width.min(WIDEST),
                speed: d.speed,
            }
        }));
    }
    for (i, s) in streets.iter().enumerate() {
        if s.points.len() < 2 || !s.points.iter().all(|p| p.is_finite()) {
            return Err(format!("street {i} needs at least 2 points, each finite"));
        }
    }
    let net = Network::new(&streets, d.left);
    if net.lanes.is_empty() {
        return Err("no street to lay lanes along".into());
    }
    let handle = {
        let mut all = lock(&eng.modules.traffic.laid);
        all.push(Some(Arc::new(Laid {
            net,
            towards: Mutex::default(),
        })));
        TAG | all.len() as u64
    };
    let given = desc.unwrap_or_default();
    (eng.assets.borrow_mut()).made("Roads", handle, "og.traffic.roads", &[given]);
    Ok(handle)
}

fn known(eng: &Engine, roads: f64) -> Result<Arc<Laid>, String> {
    laid(eng, roads as u64).ok_or_else(|| {
        format!("{roads} is not lanes og.traffic.roads laid (or they were destroyed)")
    })
}

pub fn og_traffic_destroy(world: u32, roads: f64) -> Result<(), String> {
    let eng = engine(world)?;
    known(&eng, roads)?;
    let h = roads as u64;
    crate::world::assets::refuse_named(&eng, "og.traffic.destroy", "roads", &["Roads"], &[h])?;
    lock(&eng.modules.traffic.laid)[(h & 0xffff_ffff) as usize - 1] = None;
    Ok(())
}

pub fn og_traffic_starts(
    world: u32,
    roads: f64,
    desc: Option<&[u8]>,
) -> Result<Vec<DriverStart>, String> {
    let eng = engine(world)?;
    let town = known(&eng, roads)?;
    let d: DriverStartsDesc = wire::decode(desc, "desc")?;
    let at = drive::starts(&town.net, d.count as usize, u64::from(d.seed), d.apart);
    Ok((at.into_iter())
        .map(|(lane, s)| {
            let (position, way) = town.net.lanes[lane as usize].line.sample(s);
            DriverStart {
                position,
                quaternion: facing(way),
            }
        })
        .collect())
}
