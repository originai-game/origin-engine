//! The ECS side: the `og.NavAgent` and `og.Steering` records, the registry
//! of grids, navmeshes and flow fields an engine holds, and the `og.nav`
//! system that moves agents every tick.
//!
//! Per tick, in query order: an agent that is `seeking` re-plans when its
//! target moved more than `repathDistance`, every `repathTicks`, or when
//! its grid or navmesh changed; it follows the path's corners (arriving at
//! the last), or a flow field's direction; the steering behaviours of its
//! `og.Steering` are added by weight; the velocity turns towards the result
//! by at most `acceleration · dt` and is capped at `speed`. An agent with an
//! `og.Velocity` (a physics body) gets its velocity written and physics
//! moves it; any other agent's `og.Transform` moves (along the navmesh
//! surface on a navmesh). The time is the scaled tick, so a hit stop holds
//! agents with everything else.
//!
//! A knock-back is `pushVelocity`: the agent is moved by it besides its own
//! velocity, `speed` not capping it, and it brakes to zero by
//! `acceleration`. Until `heldUntil` (a stagger) an agent plans on but
//! seeks nothing.
//!
//! The paths and the registry's edits (grid cells, obstacles, flow targets)
//! are the `og.nav` state block: snapshots restore them, the world hash
//! covers them.

use crate::nav::flow::FlowField;
use crate::nav::grid::{Algorithm, Grid, Scratch};
use crate::nav::ground::{CellReader, Ground};
use crate::nav::mesh::{
    Filter, Link, LinkKind, NODE_BUDGET_PER_TICK, NONE as NO_POLY, NavMesh, PathLink, PathScratch,
    PolyRef, Shape, SlicedPathQuery, SlicedStatus,
};
use crate::steer;
use og_core::IdMap;
use og_core::glam::{Vec2, Vec3};
use og_core::{Error, ErrorKind, Reflect, Result};
use og_ecs::{Entity, FieldRef, QueryDesc, StateBlock, SystemContext, SystemDesc, World};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
mod block;
mod tick;
use tick::*;

/// The system's and the state block's name.
pub const SYSTEM_NAME: &str = "og.nav";

/// `NavAgent.status`: not seeking.
pub const STATUS_IDLE: u32 = 0;
/// Moving along a path (or a flow field).
pub const STATUS_MOVING: u32 = 1;
/// Within `stopDistance` of the target.
pub const STATUS_ARRIVED: u32 = 2;
/// No path reaches the target (or the agent is off its grid or navmesh).
pub const STATUS_UNREACHABLE: u32 = 3;
/// The target is unreachable; moving to the reachable point nearest it.
pub const STATUS_PARTIAL: u32 = 4;
/// Crossing an off-mesh link (a jump, a ladder, a door, a teleport).
pub const STATUS_ON_LINK: u32 = 5;
/// Waiting before a shut door its path goes through (`NavFilter.opensDoors`), the link `active_link`.
pub const STATUS_AT_DOOR: u32 = 6;

/// Sent when an agent reaches an off-mesh link and starts across it (
/// registered only once a navmesh has a link, [`enable_links`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.NavLinkReached")]
pub struct NavLinkReached {
    /// The agent.
    pub agent: u64,
    /// The navmesh.
    pub mesh: u64,
    /// The link's id.
    pub link: u32,
    /// Its kind: 0 jump, 1 ladder, 2 door, 3 teleport.
    pub kind: u32,
    /// Where the agent leaves the surface, and where it lands.
    pub start: Vec3,
    pub end: Vec3,
    /// The game moves the agent across (`og.nav.finishLink` ends it).
    pub game: bool,
    /// True when crossing from the link's `end` to its `start`.
    pub reverse: bool,
    /// Expected crossing duration in seconds.
    #[reflect(unit = "s")]
    pub duration: f32,
}

/// Sent when an agent finishes crossing an off-mesh link and lands on the far side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.NavLinkCompleted")]
pub struct NavLinkCompleted {
    /// The agent.
    pub agent: u64,
    /// The navmesh.
    pub mesh: u64,
    /// The link's id.
    pub link: u32,
    /// Its kind: 0 jump, 1 ladder, 2 door, 3 teleport.
    pub kind: u32,
    /// Where the agent left the surface, and where it landed.
    pub start: Vec3,
    pub end: Vec3,
    /// True when crossed from `end` to `start`.
    pub reverse: bool,
}

/// Sent when an off-mesh link crossing is cancelled or interrupted before landing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.NavLinkAborted")]
pub struct NavLinkAborted {
    /// The agent.
    pub agent: u64,
    /// The navmesh.
    pub mesh: u64,
    /// The link's id.
    pub link: u32,
    /// Its kind: 0 jump, 1 ladder, 2 door, 3 teleport.
    pub kind: u32,
    /// Where the crossing started, and where it would have landed.
    pub start: Vec3,
    pub end: Vec3,
    /// True when crossing from `end` to `start`.
    pub reverse: bool,
}

/// Registers `og.NavLinkReached`, `og.NavLinkCompleted` and `og.NavLinkAborted`
/// and grants og.nav their sends: what a host calls the first time a navmesh
/// has an off-mesh link.
pub fn enable_links(world: &mut World) -> Result<()> {
    world.register::<NavLinkReached>()?;
    world.register::<NavLinkCompleted>()?;
    world.register::<NavLinkAborted>()?;
    world.grant(
        SYSTEM_NAME,
        &[
            NavLinkReached::NAME,
            NavLinkCompleted::NAME,
            NavLinkAborted::NAME,
        ],
    )
}

/// An agent part way across a link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traverse {
    pub link: u32,
    pub kind: LinkKind,
    pub from: Vec3,
    pub to: Vec3,
    /// Seconds since it left `from`, and what the crossing takes.
    pub elapsed: f32,
    pub duration: f32,
    /// The game moves it; `finished` once the game said it is over.
    pub game: bool,
    pub finished: bool,
    /// True when crossing from the link's `end` to its `start`.
    pub reverse: bool,
    /// Set by `og.nav.cancelLink` to abort on the next tick.
    pub cancelled: bool,
    /// The path corner the link starts at.
    pub corner: u32,
    /// The polygon it lands on.
    pub land: PolyRef,
}

impl Traverse {
    /// Where an engine-moved agent is now: on an arc for a jump, straight otherwise.
    fn at(&self) -> Vec3 {
        let t = if self.duration > 0.0 {
            (self.elapsed / self.duration).min(1.0)
        } else {
            1.0
        };
        let mut p = self.from.lerp(self.to, t);
        if self.kind == LinkKind::Jump {
            let d = Vec2::new(self.to.x - self.from.x, self.to.z - self.from.z).length();
            let h = 0.5 + 0.25 * d;
            p.y += 4.0 * h * t * (1.0 - t);
        }
        p
    }
}

/// An agent that moves itself: towards `target` while `seeking`, by a path
/// over `nav` (a grid, navmesh or flow field handle; 0 goes straight).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.NavAgent")]
pub struct NavAgent {
    /// The grid, navmesh or flow field it plans on (og.nav.grid, og.nav.load, og.nav.flowField); 0 moves straight at the target.
    pub nav: u64,
    /// Where it goes while seeking.
    pub target: Vec3,
    /// Moves towards the target while true.
    pub seeking: bool,
    /// Top speed.
    #[reflect(min = 0, max = 100, default = 3.5, unit = "mps", tunable)]
    pub speed: f32,
    /// How fast it changes velocity.
    #[reflect(min = 0, max = 1000, default = 20, unit = "mps2", tunable)]
    pub acceleration: f32,
    /// Its radius: paths keep this clear of grid walls; separation uses it.
    #[reflect(min = 0, max = 10, default = 0.4, unit = "m", tunable)]
    pub radius: f32,
    /// It has arrived within this distance of the target.
    #[reflect(
        name = "stopDistance",
        min = 0,
        max = 10,
        default = 0.1,
        unit = "m",
        tunable
    )]
    pub stop_distance: f32,
    /// It slows down inside this distance of the target.
    #[reflect(
        name = "slowRadius",
        min = 0,
        max = 20,
        default = 1,
        unit = "m",
        tunable
    )]
    pub slow_radius: f32,
    /// Comes to rest this far short of the target, a chaser's reach or a ranged attacker's distance (0 goes all the way); stopDistance and slowRadius then measure from there. A behaviour's movement actions write it: chase its reach, the others 0.
    #[reflect(min = 0, max = 1000, unit = "m", tunable)]
    pub standoff: f32,
    /// Re-plans this often while seeking (0: only when the target moves).
    #[reflect(
        name = "repathTicks",
        min = 0,
        max = 3600,
        default = 30,
        unit = "ticks"
    )]
    pub repath_ticks: u32,
    /// Re-plans when the target moved farther than this from the last plan.
    #[reflect(name = "repathDistance", min = 0, max = 100, default = 0.5, unit = "m")]
    pub repath_distance: f32,
    /// Pulls grid paths straight where nothing is in the way.
    #[reflect(default = 1)]
    pub smooth: bool,
    /// Turns the entity to face where it moves (3D: about +Y, its +Z forward; 2D: about +Z, its +X forward).
    #[reflect(name = "faceMovement")]
    pub face_movement: bool,
    /// With faceMovement, brake for sharp turns and turn in place before running towards a target behind the agent. Crowd avoidance can still move it sideways.
    #[reflect(name = "turnBeforeMoving")]
    pub turn_before_moving: bool,
    /// How fast it turns when facing its movement.
    #[reflect(name = "turnSpeed", min = 0, max = 100, default = 10, unit = "radps")]
    pub turn_speed: f32,
    /// Moves the entity (its og.Velocity, or its og.Transform) while true; false keeps planning but leaves the motion to the game (a lunge, a cutscene) and drops pushVelocity.
    #[reflect(default = 1)]
    pub drive: bool,
    /// A velocity it is carried with besides its own (a knock-back, a blast): og.nav moves it by this too, along the navmesh, braking it to zero by `acceleration`. `speed` does not cap it. og.combat sets it at a hit (og.Hurt.applyKnockback).
    #[reflect(name = "pushVelocity", unit = "mps")]
    pub push_velocity: Vec3,
    /// The first tick it steers again: until then it plans but seeks nothing, braking to rest (a stagger, a stun). og.combat keeps it at og.Hurt.staggeredUntil while its entity is staggered.
    #[reflect(name = "heldUntil", min = 0)]
    pub held_until: u32,
    /// NAV_IDLE, NAV_MOVING, NAV_ARRIVED, NAV_UNREACHABLE or NAV_PARTIAL (written by og.nav).
    pub status: u32,
    /// Its own velocity, without pushVelocity (written by og.nav).
    pub velocity: Vec3,
    /// The path corner it heads for (written by og.nav).
    pub waypoint: Vec3,
    /// The path length left (written by og.nav).
    pub remaining: f32,
    /// Paths planned so far (written by og.nav).
    pub plans: u32,
    /// Id of the off-mesh link being crossed at `NAV_ON_LINK`, or of the shut door waited at (`NAV_AT_DOOR`).
    #[reflect(name = "activeLink")]
    pub active_link: u32,
    /// Kind of the active off-mesh link (0 jump, 1 ladder, 2 door, 3 teleport; written by og.nav).
    #[reflect(name = "activeLinkKind")]
    pub active_link_kind: u32,
    /// Normalized crossing progress in 0..1 while `status == NAV_ON_LINK` (written by og.nav).
    #[reflect(name = "linkProgress", min = 0, max = 1)]
    pub link_progress: f32,
}

impl Default for NavAgent {
    fn default() -> Self {
        NavAgent {
            nav: 0,
            target: Vec3::ZERO,
            seeking: false,
            speed: 3.5,
            acceleration: 20.0,
            radius: 0.4,
            stop_distance: 0.1,
            slow_radius: 1.0,
            standoff: 0.0,
            repath_ticks: 30,
            repath_distance: 0.5,
            smooth: true,
            face_movement: false,
            turn_before_moving: false,
            turn_speed: 10.0,
            drive: true,
            push_velocity: Vec3::ZERO,
            held_until: 0,
            status: STATUS_IDLE,
            velocity: Vec3::ZERO,
            waypoint: Vec3::ZERO,
            remaining: 0.0,
            plans: 0,
            active_link: 0,
            active_link_kind: 0,
            link_progress: 0.0,
        }
    }
}

/// Steering behaviours an agent adds to its path following, each by weight
/// (0 is off).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Steering")]
pub struct Steering {
    /// Weight of following the path to the target (seek, arrive at the end).
    #[reflect(min = 0, max = 10, default = 1, tunable)]
    pub seek: f32,
    /// Weight of fleeing fleeFrom.
    #[reflect(min = 0, max = 10, tunable)]
    pub flee: f32,
    /// What it flees.
    #[reflect(name = "fleeFrom")]
    pub flee_from: Vec3,
    /// It flees only inside this distance (0: always).
    #[reflect(
        name = "fleeRadius",
        min = 0,
        max = 100,
        default = 6,
        unit = "m",
        tunable
    )]
    pub flee_radius: f32,
    /// Weight of wandering.
    #[reflect(min = 0, max = 10, tunable)]
    pub wander: f32,
    /// The wander circle's radius.
    #[reflect(
        name = "wanderRadius",
        min = 0,
        max = 20,
        default = 1,
        unit = "m",
        tunable
    )]
    pub wander_radius: f32,
    /// How far ahead the wander circle is.
    #[reflect(
        name = "wanderDistance",
        min = 0,
        max = 20,
        default = 2,
        unit = "m",
        tunable
    )]
    pub wander_distance: f32,
    /// How fast the wander point moves round the circle.
    #[reflect(
        name = "wanderJitter",
        min = 0,
        max = 50,
        default = 3,
        unit = "radps",
        tunable
    )]
    pub wander_jitter: f32,
    /// An entity to pursue (seek where it will be); 0: none.
    pub pursue: u64,
    /// Weight of pursuing.
    #[reflect(name = "pursueWeight", min = 0, max = 10, default = 1, tunable)]
    pub pursue_weight: f32,
    /// An entity to evade (flee where it will be); 0: none.
    pub evade: u64,
    /// Weight of evading.
    #[reflect(name = "evadeWeight", min = 0, max = 10, default = 1, tunable)]
    pub evade_weight: f32,
    /// Weight of keeping apart from other agents.
    #[reflect(min = 0, max = 10, tunable)]
    pub separation: f32,
    /// Other agents closer than this push it away.
    #[reflect(
        name = "separationRadius",
        min = 0,
        max = 20,
        default = 1,
        unit = "m",
        tunable
    )]
    pub separation_radius: f32,
    /// Weight of avoiding colliders ahead (three physics rays).
    #[reflect(min = 0, max = 10, tunable)]
    pub avoidance: f32,
    /// How far ahead the avoidance rays reach.
    #[reflect(
        name = "avoidDistance",
        min = 0,
        max = 50,
        default = 2,
        unit = "m",
        tunable
    )]
    pub avoid_distance: f32,
    /// Collision layers the rays hit (0: every layer).
    #[reflect(name = "avoidMask")]
    pub avoid_mask: u32,
    /// The wander angle (written by og.nav).
    #[reflect(name = "wanderAngle")]
    pub wander_angle: f32,
}

impl Default for Steering {
    fn default() -> Self {
        Steering {
            seek: 1.0,
            flee: 0.0,
            flee_from: Vec3::ZERO,
            flee_radius: 6.0,
            wander: 0.0,
            wander_radius: 1.0,
            wander_distance: 2.0,
            wander_jitter: 3.0,
            pursue: 0,
            pursue_weight: 1.0,
            evade: 0,
            evade_weight: 1.0,
            separation: 0.0,
            separation_radius: 1.0,
            avoidance: 0.0,
            avoid_distance: 2.0,
            avoid_mask: 0,
            wander_angle: 0.0,
        }
    }
}

/// Which navmesh areas an agent crosses and at what cost. Registered
/// with the world only once a game uses it ([`enable_filters`]), so a world
/// without it keeps its type table and hash.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.NavFilter")]
pub struct NavFilter {
    /// Per area id (0 is ground, then the areas a navmesh marks), the cost of a metre in it; past the list's length 1, and at least 0.01.
    #[reflect(name = "areaCosts")]
    pub area_costs: og_core::List<f32, 64>,
    /// Area ids the agent never enters (0 to 63).
    pub excluded: og_core::List<u32, 64>,
    /// It opens doors.
    #[reflect(name = "opensDoors")]
    pub opens_doors: bool,
}

impl NavFilter {
    /// The path filter it describes.
    pub fn filter(&self) -> Filter {
        let mut excluded = 0u64;
        for &a in self.excluded.as_slice() {
            if a < 64 {
                excluded |= 1u64 << a;
            }
        }
        Filter {
            costs: self.area_costs.as_slice().to_vec(),
            excluded,
            doors: self.opens_doors,
        }
    }
}

/// Reciprocal crowd avoidance for an agent (ORCA): beside an
/// og.NavAgent, its velocity each tick is the one nearest its path's (and
/// steering's) that keeps it clear of its nearest agents for `horizon`
/// seconds and of the navmesh's walls for `obstacle_horizon`. Registered
/// with the world only once a game uses it ([`enable_crowds`]): an agent
/// without it moves as before (separation only).
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Crowd")]
pub struct Crowd {
    /// How many nearest agents it avoids.
    #[reflect(min = 0, max = 32, default = 8, tunable)]
    pub neighbours: u32,
    /// Seconds ahead it keeps clear of other agents.
    #[reflect(min = 0, max = 10, default = 2, unit = "s", tunable)]
    pub horizon: f32,
    /// Seconds ahead it keeps clear of walls (a navmesh's edges).
    #[reflect(
        name = "obstacleHorizon",
        min = 0,
        max = 10,
        default = 0.5,
        unit = "s",
        tunable
    )]
    pub obstacle_horizon: f32,
    /// Its share of each avoidance with another crowd agent.
    #[reflect(min = 0, max = 1, default = 0.5, tunable)]
    pub weight: f32,
}

impl Default for Crowd {
    fn default() -> Self {
        Crowd {
            neighbours: 8,
            horizon: 2.0,
            obstacle_horizon: 0.5,
            weight: 0.5,
        }
    }
}

/// Registers `og.Crowd` and grants og.nav its reads.
pub fn enable_crowds(world: &mut World) -> Result<()> {
    world.register::<Crowd>()?;
    world.grant(SYSTEM_NAME, &[Crowd::NAME])
}

/// Registers `og.NavFilter` and grants og.nav its reads: what a host calls
/// the first time a game uses the component.
pub fn enable_filters(world: &mut World) -> Result<()> {
    world.register::<NavFilter>()?;
    world.grant(SYSTEM_NAME, &[NavFilter::NAME])
}

/// `og.Transform` and `og.Velocity`, og-ecs's.
pub use og_ecs::transform::{Transform, Velocity};

/// Which world axes agents move on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    /// x and y (the 2D profile); z is kept.
    Xy,
    /// x and z (3D); y is kept, or follows the navmesh.
    Xz,
}

impl Plane {
    pub fn to_plane(self, v: Vec3) -> Vec2 {
        match self {
            Plane::Xy => Vec2::new(v.x, v.y),
            Plane::Xz => Vec2::new(v.x, v.z),
        }
    }
    /// A plane vector back in the world, the off-plane axis from `height`.
    pub fn to_world(self, p: Vec2, height: f32) -> Vec3 {
        match self {
            Plane::Xy => Vec3::new(p.x, p.y, height),
            Plane::Xz => Vec3::new(p.x, height, p.y),
        }
    }
    pub fn height(self, v: Vec3) -> f32 {
        match self {
            Plane::Xy => v.z,
            Plane::Xz => v.y,
        }
    }
}

/// One thing agents plan on.
#[derive(Clone, Debug)]
pub enum Nav {
    Grid(Grid),
    Mesh(Box<NavMesh>),
    /// A flow field over grid `grid` towards `targets` (cells).
    Flow {
        grid: u64,
        targets: Vec<(u32, u32)>,
        field: FlowField,
    },
}

impl Nav {
    pub fn kind(&self) -> &'static str {
        match self {
            Nav::Grid(_) => "grid",
            Nav::Mesh(_) => "navmesh",
            Nav::Flow { .. } => "flow",
        }
    }
}

/// The grids, navmeshes and flow fields of one engine, by handle.
#[derive(Debug, Default)]
pub struct Navs {
    pub entries: IdMap<u64, Nav>,
    next: u64,
    /// Per entry made in a world whose zero og.WorldOrigin had moved, that
    /// world's nav origin ([`NavSystem::origin`]) as it was made: its data
    /// is in the frame the world had then (R12). An entry without one
    /// (loaded from a file, or made before any shift) is in the world's
    /// first frame.
    frames: IdMap<u64, Vec3>,
    /// Per entry, what it names ([`Navs::name`]).
    names: IdMap<u64, String>,
    /// The ground an entry follows ([`Navs::insert_on`]).
    pub(super) grounds: IdMap<u64, Ground>,
}

impl Navs {
    /// Stores `nav` under a fresh handle (`index + 2^32`).
    pub fn insert(&mut self, nav: Nav) -> u64 {
        self.next += 1;
        let h = self.next | (1u64 << 32);
        // Named by what it is as made, whatever else was made before it.
        let name = self.name_of(&nav);
        self.names.insert(h, name);
        self.entries.insert(h, nav);
        h
    }

    /// Stores `nav`, made in the frame of a world whose nav origin is
    /// `at` ([`NavSystem::origin`]): its coordinates are that world's then.
    pub fn insert_at(&mut self, nav: Nav, at: Vec3) -> u64 {
        let h = self.insert(nav);
        if at != Vec3::ZERO {
            self.frames.insert(h, at);
        }
        h
    }

    /// What to add to a point of entry `h`'s data for the place it is in a
    /// world whose nav origin is `origin` (subtract it from a world point
    /// for the entry's): how far the world's zero moved since the entry's
    /// frame. Exact: both are multiples of og.WorldOrigin's step.
    pub fn offset(&self, h: u64, origin: Vec3) -> Vec3 {
        origin - self.frames.get(&h).copied().unwrap_or(Vec3::ZERO)
    }

    pub fn get(&self, h: u64) -> Option<&Nav> {
        self.entries.get(&h)
    }

    /// Seam 5 read-only diagnostic snapshots of every registered navmesh, sorted
    /// deterministically by handle.
    pub fn mesh_facts(&self) -> Vec<crate::nav::NavMeshFact> {
        let mut out: Vec<crate::nav::NavMeshFact> = self
            .entries
            .iter()
            .filter_map(|(&h, nav)| match nav {
                Nav::Mesh(m) => Some(m.fact(h)),
                _ => None,
            })
            .collect();
        out.sort_by_key(|f| f.handle);
        out
    }

    /// What handle `h` names, independent of the order the grids,
    /// navmeshes and flow fields were made in: its kind and a hash of its
    /// contents as made (`grid #…`, `navmesh #…`), a flow field by its
    /// grid's name and its targets; equal ones made twice name the same.
    /// `None` for a handle never given.
    pub fn name(&self, h: u64) -> Option<String> {
        self.names.get(&h).cloned()
    }

    fn name_of(&self, nav: &Nav) -> String {
        match nav {
            Nav::Flow { grid, targets, .. } => {
                let grid = self.name(*grid).unwrap_or_else(|| "none".into());
                let mut h = og_core::hash::StableHasher::new();
                h.write_u32(targets.len() as u32);
                for &(x, y) in targets {
                    h.write_u32(x);
                    h.write_u32(y);
                }
                format!("flow over {grid} to #{:016x}", h.finish())
            }
            Nav::Grid(g) => format!("grid #{:016x}", g.asset_hash()),
            Nav::Mesh(m) => format!("navmesh #{:016x}", m.asset_hash()),
        }
    }

    pub fn get_mut(&mut self, h: u64) -> Option<&mut Nav> {
        self.entries.get_mut(&h)
    }

    /// Frees entry `h`; its handle is never given again. Its name stays, so
    /// a snapshot taken while it lived still reads by what it named.
    pub fn remove(&mut self, h: u64) -> Option<Nav> {
        self.frames.remove(&h);
        self.grounds.remove(&h);
        self.entries.remove(&h)
    }

    /// Rebuilds every flow field whose grid changed since it was built.
    pub fn refresh_flows(&mut self) {
        let stale: Vec<(u64, u64)> = self
            .entries
            .iter()
            .filter_map(|(h, n)| match n {
                Nav::Flow { grid, field, .. } => match self.entries.get(grid) {
                    Some(Nav::Grid(g)) if g.version() != field.grid_version => Some((*h, *grid)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        for (h, g) in stale {
            let Some(Nav::Grid(grid)) = self.entries.get(&g).cloned() else {
                continue;
            };
            if let Some(Nav::Flow { targets, field, .. }) = self.entries.get_mut(&h) {
                *field = FlowField::build(&grid, targets);
            }
        }
    }
}

/// An engine's navigation, shared by the runtime's functions and the system.
pub type SharedNavs = Arc<Mutex<Navs>>;

/// What an avoidance ray reports: (distance, surface normal).
pub type Raycaster = Arc<dyn Fn(Vec3, Vec3, f32, u32, Entity) -> Option<(f32, Vec3)> + Send + Sync>;

/// How og.nav joins a world.
#[derive(Clone)]
pub struct NavDesc {
    pub plane: Plane,
    /// The physics ray the avoidance behaviour casts; without one it is off.
    pub raycast: Option<Raycaster>,
    /// Reads the grounds that navmeshes follow ([`Navs::insert_on`]).
    pub cells: Option<CellReader>,
    /// Path plans per tick across all agents (0: no limit). Agents over the
    /// budget plan on the next ticks, in query order, so a crowd that gets
    /// a new target at once spreads its planning instead of one long tick.
    pub plans_per_tick: u32,
}

/// An agent farther than this (or four radii) from its path's current leg plans again.
pub const OFF_PATH: f32 = 1.5;

/// The default [`NavDesc::plans_per_tick`].
pub const PLANS_PER_TICK: u32 = 32;

/// A path an agent follows.
#[derive(Clone, Debug, PartialEq)]
pub struct PathState {
    pub corners: Vec<Vec3>,
    pub next: u32,
    /// What the plan was made for.
    pub target: Vec3,
    pub nav: u64,
    pub version: u64,
    /// Whether it was made for one who opens doors.
    pub doors: bool,
    /// Ticks since the plan.
    pub age: u32,
    /// The navmesh polygon the agent stands on; [`crate::nav::mesh::NONE`] until it is
    /// located (an agent that has never planned stands on none).
    pub poly: PolyRef,
    pub status: u32,
    /// The links the path crosses.
    pub links: Vec<PathLink>,
    /// The link it is crossing now.
    pub traverse: Option<Traverse>,
    /// Consecutive ticks without meaningful progress while actively moving.
    pub stuck_ticks: u32,
    /// Last position where progress was observed (world space).
    pub last_progress_pos: Vec3,
}

impl Default for PathState {
    fn default() -> Self {
        PathState {
            corners: Vec::new(),
            next: 0,
            target: Vec3::ZERO,
            nav: 0,
            version: 0,
            doors: false,
            age: 0,
            poly: NO_POLY,
            status: 0,
            links: Vec::new(),
            traverse: None,
            stuck_ticks: 0,
            last_progress_pos: Vec3::ZERO,
        }
    }
}

/// The polygon of `mesh` an agent at `pos` stands on: `poly` while it still
/// holds the agent (under it on x and z, its surface within the agent's
/// height), else the nearest within the agent's height and radius, else
/// [`crate::nav::mesh::NONE`] (off the mesh). An agent that has never planned, or that the
/// game teleported, is located here before the surface moves it.
fn locate(mesh: &NavMesh, poly: PolyRef, pos: Vec3, radius: f32) -> PolyRef {
    let height = mesh.meta.params.agent_height;
    if let Some((tile, p)) = mesh.poly(poly) {
        let (_, _, pi) = crate::nav::mesh::split_ref(poly);
        let on = NavMesh::closest_on_idx(tile, pi, p, pos);
        if Vec2::new(on.x - pos.x, on.z - pos.z).length_squared() < 1e-6
            && (on.y - pos.y).abs() <= height
        {
            return poly;
        }
    }
    let reach = (radius * 2.0).max(1.0);
    mesh.nearest(pos, Vec3::new(reach, height, reach))
        .map_or(NO_POLY, |n| n.0)
}

#[derive(Debug)]
struct State {
    paths: IdMap<u64, PathState>,
    /// Active time-sliced navmesh A* queries per agent (`entity_bits -> (nav_handle, query)`).
    sliced: IdMap<u64, (u64, SlicedPathQuery)>,
    /// Maximum A* polygon expansions budgeted per tick across all sliced navmesh queries.
    node_budget: u32,
    /// How far og.WorldOrigin has moved the world's zero (R12, the sum of
    /// its shifts): an entry of [`Navs`] is read at
    /// [`Navs::offset`] of it.
    origin: Vec3,
    /// Round-robin planning cursor persisted across ticks & snapshots to prevent
    /// `PLANS_PER_TICK` starvation when more than 32 agents repath concurrently.
    plan_cursor: u32,
    /// Persistent grid A* scratch (reused across ticks via generation stamps so
    /// we never allocate/zero ~5 MB every tick).
    scratch: Box<Scratch>,
    /// Persistent navmesh A* scratch reused across ticks.
    mesh_scratch: PathScratch,
    /// The agents as the last tick found them. No state: the first tick
    /// after a restore has none and steps everyone, to the same end.
    found: Vec<tick::Found>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            paths: IdMap::new(),
            sliced: IdMap::new(),
            node_budget: NODE_BUDGET_PER_TICK,
            origin: Vec3::ZERO,
            plan_cursor: 0,
            scratch: Box::default(),
            mesh_scratch: PathScratch::default(),
            found: Vec::new(),
        }
    }
}

use og_core::lock;

/// og.nav on one world: the registry it reads and the agents' paths.
#[derive(Clone)]
pub struct NavSystem {
    pub navs: SharedNavs,
    state: Arc<Mutex<State>>,
}

impl NavSystem {
    /// How far og.WorldOrigin has moved this world's zero, as the nav data
    /// sees it ([`Navs::offset`]).
    pub fn origin(&self) -> Vec3 {
        lock(&self.state).origin
    }

    /// The path an agent follows now (for the probe's dumps).
    pub fn path_of(&self, e: Entity) -> Option<PathState> {
        lock(&self.state).paths.get(&e.to_bits()).cloned()
    }

    /// Ends a game crossing of a link (`og.nav.finishLink`): the agent lands
    /// at the link's end as og.nav next runs. False when it is not on one
    /// the game moves.
    pub fn finish_link(&self, e: Entity) -> bool {
        let mut st = lock(&self.state);
        match st
            .paths
            .get_mut(&e.to_bits())
            .and_then(|p| p.traverse.as_mut())
        {
            Some(t) if t.game => {
                t.finished = true;
                true
            }
            _ => false,
        }
    }

    /// Cancels an active off-mesh link crossing (`og.nav.cancelLink`): emits
    /// `og.NavLinkAborted` and re-snaps the agent to the surface on the next tick.
    pub fn cancel_link(&self, e: Entity) -> bool {
        let mut st = lock(&self.state);
        match st
            .paths
            .get_mut(&e.to_bits())
            .and_then(|p| p.traverse.as_mut())
        {
            Some(t) => {
                t.cancelled = true;
                true
            }
            None => false,
        }
    }

    /// Consecutive ticks an agent has made no progress while moving (for diagnostics / Seam 5).
    pub fn stuck_ticks(&self, e: Entity) -> u32 {
        lock(&self.state)
            .paths
            .get(&e.to_bits())
            .map_or(0, |p| p.stuck_ticks)
    }

    /// Every agent's path now, by entity bits (the debug view's `nav`).
    pub fn paths(&self) -> Vec<(u64, PathState)> {
        lock(&self.state)
            .paths
            .iter()
            .map(|(e, p)| (*e, p.clone()))
            .collect()
    }
}

/// Registers the records, adds `og.nav` to the schedule (after the game's
/// systems, before physics) and its state block.
pub fn install(world: &mut World, navs: SharedNavs, desc: NavDesc) -> Result<NavSystem> {
    world.register::<Transform>()?;
    world.register::<Velocity>()?;
    world.register::<NavAgent>()?;
    world.register::<Steering>()?;
    let sys = NavSystem {
        navs,
        state: Arc::new(Mutex::new(State::default())),
    };
    let run_sys = sys.clone();
    let position = world.field::<Transform>("position")?;
    world.add_system(
        SystemDesc::new(SYSTEM_NAME)
            .write::<NavAgent>()
            .write::<Transform>()
            .write::<Velocity>()
            .write::<Steering>()
            .query(QueryDesc::new().write::<NavAgent>().write::<Transform>()),
        move |ctx| run(ctx, &run_sys, &desc, position),
    )?;
    world.add_state_block(SYSTEM_NAME, Box::new(NavBlock(sys.clone())))?;
    Ok(sys)
}

/// A deterministic value in [-1, 1] from an entity and a tick.
fn noise(e: u64, tick: u64) -> f32 {
    let mut h = og_core::hash::StableHasher::new();
    h.write_u64(e);
    h.write_u64(tick);
    og_core::hash::unit24_of64(h.finish()) * 2.0 - 1.0
}

/// What [`plan`] answers: world corners, a status, the navmesh polygon
/// the start stands on and the links the path crosses.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub corners: Vec<Vec3>,
    pub status: u32,
    pub poly: PolyRef,
    pub links: Vec<PathLink>,
}

impl From<(Vec<Vec3>, u32, PolyRef)> for Plan {
    fn from((corners, status, poly): (Vec<Vec3>, u32, PolyRef)) -> Plan {
        Plan {
            corners,
            status,
            poly,
            links: Vec::new(),
        }
    }
}

/// Plans a path on `nav` from `from` to `to` for `agent` (its radius and
/// smoothing) through `filter`: world corners and a status.
pub fn plan(
    nav: &Nav,
    plane: Plane,
    from: Vec3,
    to: Vec3,
    agent: &NavAgent,
    filter: &Filter,
    scratch: &mut Scratch,
) -> Plan {
    let mut mesh_scratch = PathScratch::default();
    plan_with_scratch(
        nav,
        plane,
        from,
        to,
        agent,
        filter,
        scratch,
        &mut mesh_scratch,
    )
}

/// [`plan`] reusing both grid [`Scratch`] and navmesh [`PathScratch`].
#[allow(clippy::too_many_arguments)]
pub fn plan_with_scratch(
    nav: &Nav,
    plane: Plane,
    from: Vec3,
    to: Vec3,
    agent: &NavAgent,
    filter: &Filter,
    scratch: &mut Scratch,
    mesh_scratch: &mut PathScratch,
) -> Plan {
    let (radius, smooth) = (agent.radius, agent.smooth);
    match nav {
        Nav::Grid(g) => {
            let (a, b) = (plane.to_plane(from), plane.to_plane(to));
            let reach = 4;
            let (Some(sc), Some(gc)) = (g.nearest_walkable(a, reach), g.nearest_walkable(b, reach))
            else {
                return (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into();
            };
            let Some(path) = g.find_path(sc, gc, Algorithm::Jps, scratch) else {
                return (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into();
            };
            let end = if g.cell_at(b) == Some(gc) {
                b
            } else {
                g.center(gc.0, gc.1)
            };
            let clearance = (radius / g.cell_size).min(0.45);
            let pts = g.waypoints(&path, a, end, smooth, clearance);
            let h = plane.height(from);
            let status = if g.cell_at(b) == Some(gc) {
                STATUS_MOVING
            } else {
                STATUS_PARTIAL
            };
            (
                pts.into_iter().map(|p| plane.to_world(p, h)).collect(),
                status,
                NO_POLY,
            )
                .into()
        }
        Nav::Mesh(m) => {
            let extent = Vec3::new(2.0, m.meta.params.agent_height.max(2.0), 2.0);
            match m.find_path_filtered_with_scratch(from, to, extent, filter, mesh_scratch) {
                Some(p) => {
                    let status = if p.complete {
                        STATUS_MOVING
                    } else {
                        STATUS_PARTIAL
                    };
                    Plan {
                        corners: p.points,
                        status,
                        poly: p.polys.first().copied().unwrap_or(NO_POLY),
                        links: p.links,
                    }
                }
                None => (Vec::new(), STATUS_UNREACHABLE, NO_POLY).into(),
            }
        }
        Nav::Flow { .. } => (Vec::new(), STATUS_MOVING, NO_POLY).into(),
    }
}

// ── the state block ────────────────────────────────────────────────────────

struct NavBlock(NavSystem);
