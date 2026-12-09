//! A world server's own simulation (`"authority": "simulate"`): the shard
//! hands a [`Simulator`] each client's input and takes every avatar's place
//! from it, so no client decides where its avatar is.
//!
//! [`EcsSimulator`] is the one the server runs: a headless [`og_ecs::World`]
//! at the server's tick rate, an entity with [`SimAvatar`] per avatar, and
//! the system [`SYSTEM`] that moves each by its input. Along x and z an
//! avatar goes at the velocity its input asks for, held to its kind's
//! `maxSpeed` and to the world's bounds. The server knows no ground, so the
//! height is the client's: the avatar rises or sinks towards it at no more
//! than `maxSpeed`, inside the bounds. A game that wants more of its rules
//! on the server adds its systems to [`EcsSimulator::world_mut`]; they read
//! [`SimAvatar::buttons`], which the engine gives no meaning. A shard's
//! worlds share the one simulation and nothing else: each avatar says
//! which it stands in ([`SimAvatar::world`]), and a system that has avatars
//! meet keeps to one.
//!
//! The positions of the last [`HISTORY`] ticks are kept
//! ([`Simulator::rewind_positions`]): what a server-side hit check judges a
//! late shot against.

use crate::config::{Config, KindRules};
use crate::protocol::Input;
use og_core::Reflect;
use og_ecs::{Entity, QueryDesc, SystemDesc, World, WorldDesc};
use std::collections::BTreeMap;

/// The ticks of positions a simulator keeps.
pub const HISTORY: usize = 64;

/// The system that moves the avatars of an [`EcsSimulator`].
pub const SYSTEM: &str = "og.shared.simulate";

/// Where an avatar is: metres, m/s and radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub position: [f64; 3],
    pub velocity: [f32; 3],
    pub yaw: f32,
}

/// What moves a simulating shard's avatars. The shard calls it on its own
/// thread: [`Self::on_join`] when an avatar takes its first place or is
/// placed again (a teleport the policy allows), [`Self::on_input`] for each
/// proposal's input, [`Self::step`] once a tick, then [`Self::pose`] for
/// every avatar.
pub trait Simulator: Send {
    /// Puts `session`'s avatar at `pose` in the shard's world `world`,
    /// moving by `rules` from now on. Avatars of two worlds never meet.
    fn on_join(&mut self, session: u64, world: u32, rules: KindRules, pose: Pose);
    /// `session`'s avatar is gone.
    fn on_leave(&mut self, session: u64);
    /// What `session` wants from now on: `input`, at `height` metres.
    fn on_input(&mut self, session: u64, input: Input, height: f64);
    /// Advances every avatar by one of the server's ticks, `tick` the tick
    /// it ends. An error stops the server's world: the shard drains.
    fn step(&mut self, tick: u32) -> Result<(), String>;
    /// Where `session`'s avatar is.
    fn pose(&self, session: u64) -> Option<Pose>;
    /// Where every avatar of the shard's world `world` was as `tick`
    /// ended; empty for a tick older than the last [`HISTORY`] or not
    /// stepped yet.
    fn rewind_positions(&self, world: u32, tick: u32) -> Vec<(u64, [f64; 3])>;
}

/// One avatar of an [`EcsSimulator`]'s world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.SimAvatar")]
pub struct SimAvatar {
    /// Its position.
    #[reflect(unit = "m")]
    pub x: f64,
    #[reflect(unit = "m")]
    pub y: f64,
    #[reflect(unit = "m")]
    pub z: f64,
    /// The height its client wants.
    #[reflect(unit = "m")]
    pub height: f64,
    /// The yaw it faces.
    #[reflect(unit = "rad")]
    pub yaw: f32,
    /// Its kind's top speed.
    #[reflect(name = "maxSpeed", unit = "m/s")]
    pub max_speed: f32,
    /// The velocity its client wants along x and z.
    #[reflect(name = "moveX", unit = "m/s")]
    pub move_x: f32,
    #[reflect(name = "moveZ", unit = "m/s")]
    pub move_z: f32,
    /// The velocity of its last step.
    #[reflect(name = "velocityX", unit = "m/s")]
    pub velocity_x: f32,
    #[reflect(name = "velocityY", unit = "m/s")]
    pub velocity_y: f32,
    #[reflect(name = "velocityZ", unit = "m/s")]
    pub velocity_z: f32,
    /// The game's buttons, as its client last sent them.
    pub buttons: u32,
    /// The shard's world it stands in: one of another is not there to it.
    pub world: u32,
}

impl SimAvatar {
    fn pose(&self) -> Pose {
        Pose {
            position: [self.x, self.y, self.z],
            velocity: [self.velocity_x, self.velocity_y, self.velocity_z],
            yaw: self.yaw,
        }
    }

    /// One tick of `dt` seconds inside the bounds.
    fn advance(&mut self, dt: f64, bounds: ([f64; 3], [f64; 3])) {
        let (min, max) = bounds;
        let top = f64::from(self.max_speed.max(0.0));
        let (mut vx, mut vz) = (f64::from(self.move_x), f64::from(self.move_z));
        let speed = (vx * vx + vz * vz).sqrt();
        if speed > top {
            (vx, vz) = (vx * top / speed, vz * top / speed);
        }
        let x = (self.x + vx * dt).max(min[0]).min(max[0]);
        let z = (self.z + vz * dt).max(min[2]).min(max[2]);
        let rise = (self.height - self.y).max(-top * dt).min(top * dt);
        let y = (self.y + rise).max(min[1]).min(max[1]);
        self.velocity_x = ((x - self.x) / dt) as f32;
        self.velocity_y = ((y - self.y) / dt) as f32;
        self.velocity_z = ((z - self.z) / dt) as f32;
        (self.x, self.y, self.z) = (x, y, z);
    }
}

/// Where every avatar was as one tick ended, by session.
#[derive(Clone, Default)]
struct Row {
    tick: u32,
    positions: Vec<(u64, u32, [f64; 3])>,
}

/// The server's simulation: a headless world of [`SimAvatar`] entities.
pub struct EcsSimulator {
    world: World,
    entities: BTreeMap<u64, Entity>,
    /// The positions as each of the last ticks ended, at `tick % HISTORY`.
    history: Vec<Row>,
    /// Why the world stopped: [`Simulator::step`] answers it.
    fault: Option<String>,
}

impl EcsSimulator {
    /// A world at `config`'s tick rate, its avatars held to its bounds.
    pub fn new(config: &Config) -> og_core::Result<EcsSimulator> {
        let mut world = World::new(&WorldDesc {
            tick_rate: config.tick_hz.max(1),
            seed: 0,
        })?;
        world.register::<SimAvatar>()?;
        let dt = 1.0 / f64::from(config.tick_hz.max(1));
        // The box its two corners span, whichever way round they are given.
        let bounds: ([f64; 3], [f64; 3]) = (
            std::array::from_fn(|k| config.bounds_min[k].min(config.bounds_max[k])),
            std::array::from_fn(|k| config.bounds_min[k].max(config.bounds_max[k])),
        );
        world.add_system(
            SystemDesc::new(SYSTEM)
                .write::<SimAvatar>()
                .query(QueryDesc::new().write::<SimAvatar>()),
            move |ctx| {
                for view in ctx.query(0)? {
                    for &e in view.entities() {
                        let mut a: SimAvatar = ctx.get(e)?;
                        a.advance(dt, bounds);
                        ctx.set(e, a)?;
                    }
                }
                Ok(())
            },
        )?;
        Ok(EcsSimulator {
            world,
            entities: BTreeMap::new(),
            history: vec![Row::default(); HISTORY],
            fault: None,
        })
    }

    /// The world, to read.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The world, for a game's own components and systems.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    fn failed(&mut self, r: og_core::Result<()>) {
        if let Err(e) = r {
            self.fault.get_or_insert(e.to_string());
        }
    }

    fn avatar(&self, session: u64) -> Option<(Entity, SimAvatar)> {
        let e = *self.entities.get(&session)?;
        Some((e, self.world.get::<SimAvatar>(e).ok()?))
    }
}

impl Simulator for EcsSimulator {
    fn on_join(&mut self, session: u64, world: u32, rules: KindRules, pose: Pose) {
        let placed = SimAvatar {
            world,
            x: pose.position[0],
            y: pose.position[1],
            z: pose.position[2],
            height: pose.position[1],
            yaw: pose.yaw,
            max_speed: rules.max_speed,
            ..SimAvatar::default()
        };
        let r = match self.entities.get(&session) {
            Some(e) => self.world.insert(*e, placed),
            None => self.world.spawn((placed,)).map(|e| {
                self.entities.insert(session, e);
            }),
        };
        self.failed(r);
    }

    fn on_leave(&mut self, session: u64) {
        if let Some(e) = self.entities.remove(&session) {
            let r = self.world.despawn(e);
            self.failed(r);
        }
    }

    fn on_input(&mut self, session: u64, input: Input, height: f64) {
        let Some((e, mut a)) = self.avatar(session) else {
            return;
        };
        // An input that is no number asks for nothing: the avatar stops,
        // facing as it did (one would put it nowhere for good).
        let moves = input.move_x.is_finite() && input.move_z.is_finite();
        (a.move_x, a.move_z) = if moves {
            (input.move_x, input.move_z)
        } else {
            (0.0, 0.0)
        };
        if input.yaw.is_finite() {
            a.yaw = input.yaw;
        }
        a.buttons = input.buttons;
        if height.is_finite() {
            a.height = height;
        }
        let r = self.world.insert(e, a);
        self.failed(r);
    }

    fn step(&mut self, tick: u32) -> Result<(), String> {
        if self.fault.is_none() {
            let r = self.world.step();
            self.failed(r);
        }
        if let Some(e) = &self.fault {
            return Err(e.clone());
        }
        let row = &mut self.history[tick as usize % HISTORY];
        row.tick = tick;
        row.positions.clear();
        for (session, e) in &self.entities {
            if let Ok(a) = self.world.get::<SimAvatar>(*e) {
                row.positions.push((*session, a.world, [a.x, a.y, a.z]));
            }
        }
        Ok(())
    }

    fn pose(&self, session: u64) -> Option<Pose> {
        self.avatar(session).map(|(_, a)| a.pose())
    }

    fn rewind_positions(&self, world: u32, tick: u32) -> Vec<(u64, [f64; 3])> {
        let row = &self.history[tick as usize % HISTORY];
        if row.tick == tick && tick != 0 {
            let there = row.positions.iter().filter(|(_, w, _)| *w == world);
            there.map(|(session, _, at)| (*session, *at)).collect()
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(max_speed: f32) -> KindRules {
        KindRules { max_speed }
    }

    fn at(x: f64, y: f64, z: f64) -> Pose {
        Pose {
            position: [x, y, z],
            ..Pose::default()
        }
    }

    #[test]
    fn an_avatar_moves_by_its_input_no_faster_than_its_kind_and_inside_the_bounds() {
        let config = Config {
            tick_hz: 20,
            bounds_min: [-100.0, 0.0, -100.0],
            bounds_max: [100.0, 50.0, 3.0],
            ..Config::default()
        };
        let mut sim = EcsSimulator::new(&config).unwrap();
        sim.on_join(7, 0, rules(10.0), at(1.0, 2.0, 0.0));
        // 4 m/s along x for a second: 4 m.
        let walk = Input {
            move_x: 4.0,
            yaw: 1.5,
            buttons: 5,
            ..Input::default()
        };
        sim.on_input(7, walk, 2.0);
        for tick in 1..=20 {
            sim.step(tick).unwrap();
        }
        let p = sim.pose(7).unwrap();
        assert!((p.position[0] - 5.0).abs() < 1e-9, "{p:?}");
        assert_eq!((p.velocity[0], p.yaw), (4.0, 1.5));
        assert_eq!(sim.avatar(7).unwrap().1.buttons, 5);
        // Asked for 300 m/s across, it goes its kind's 10, and stops at the
        // bounds; the height wanted is reached at no more than 10 m/s.
        let dash = Input {
            move_x: 180.0,
            move_z: 240.0,
            ..Input::default()
        };
        sim.on_input(7, dash, 40.0);
        sim.step(21).unwrap();
        let q = sim.pose(7).unwrap();
        let (dx, dz) = (q.position[0] - 5.0, q.position[2]);
        let moved = (dx * dx + dz * dz).sqrt();
        assert!((moved - 0.5).abs() < 1e-9, "{q:?}");
        assert!((q.position[1] - 2.5).abs() < 1e-9, "{q:?}");
        for tick in 22..=200 {
            sim.step(tick).unwrap();
        }
        let end = sim.pose(7).unwrap();
        assert_eq!(end.position[2], 3.0);
        assert_eq!(end.position[1], 40.0);
        assert_eq!(end.velocity[2], 0.0);
        // An input that is no number stops it where it is, and corners
        // given the wrong way round span the same box.
        let lost = Input {
            move_x: f32::NAN,
            yaw: f32::INFINITY,
            ..Input::default()
        };
        sim.on_input(7, lost, f64::NAN);
        sim.step(201).unwrap();
        let held = sim.pose(7).unwrap();
        assert_eq!((held.position, held.yaw), (end.position, end.yaw));
        let swapped = Config {
            bounds_min: config.bounds_max,
            bounds_max: config.bounds_min,
            ..config.clone()
        };
        let mut other = EcsSimulator::new(&swapped).unwrap();
        other.on_join(1, 0, rules(10.0), at(0.0, 0.0, 0.0));
        other.on_input(1, dash, 0.0);
        for tick in 1..=200 {
            other.step(tick).unwrap();
        }
        assert_eq!(other.pose(1).unwrap().position[2], 3.0);
        // Gone, it is nowhere.
        sim.on_leave(7);
        assert!(sim.pose(7).is_none());
        assert_eq!(sim.world().entity_count(), 0);
    }

    #[test]
    fn the_last_64_ticks_positions_are_kept_exactly_and_older_ones_are_not() {
        let mut sim = EcsSimulator::new(&Config::default()).unwrap();
        sim.on_join(1, 0, rules(60.0), at(0.0, 0.0, 0.0));
        sim.on_join(2, 0, rules(60.0), at(100.0, 0.0, 0.0));
        // One of another world of the shard: never among this one's.
        sim.on_join(3, 1, rules(60.0), at(0.0, 0.0, 0.0));
        let mut was = Vec::new();
        for tick in 1..=100u32 {
            // A speed of its own every tick, so no two ticks look alike.
            let input = Input {
                move_x: (tick % 7) as f32,
                move_z: -((tick % 5) as f32),
                ..Input::default()
            };
            sim.on_input(1, input, 0.0);
            sim.step(tick).unwrap();
            was.push((tick, sim.pose(1).unwrap().position));
        }
        for &(tick, position) in &was[100 - HISTORY..] {
            let then = sim.rewind_positions(0, tick);
            assert_eq!(then.len(), 2);
            assert_eq!(then[0], (1, position), "tick {tick}");
            assert_eq!(then[1], (2, [100.0, 0.0, 0.0]));
            assert_eq!(sim.rewind_positions(1, tick), vec![(3, [0.0; 3])]);
        }
        // Past the window, and a tick not stepped yet: nothing.
        assert!(sim.rewind_positions(0, 100 - HISTORY as u32).is_empty());
        assert!(sim.rewind_positions(0, 101).is_empty());
        assert!(sim.rewind_positions(0, 0).is_empty());
    }
}
