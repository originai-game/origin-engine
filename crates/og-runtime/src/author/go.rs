//! The script steps that play the game: `go:<where>`, a driver or a walker
//! for the entity GameDesc.go names, and `play:<name>`, the game's own
//! (GameDesc.play). Both hold actions as a player does ([`Hands`]) and only
//! read the world: a run of the same steps is the same run.

use crate::engine::{call, engine};
use crate::host::wire::{GoDesc, record};
use og_api::host::DISPATCH_FACTS;
use og_core::glam::{Mat4, Quat, Vec2, Vec3};
use og_core::lock;
use og_ecs::{Entity, World};
use og_input::Hands;
use og_physics::{OverlapDesc, PhysicsQuery, QueryFilter, RaycastDesc, ShapeDesc};
use og_probe::command::PLAYERS;
use og_probe::{Played, Player};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BinaryHeap};

const GO: &str = PLAYERS[0].1;
const PLAY: &str = PLAYERS[1].1;
/// No nearer for this long is stuck, in seconds.
const STUCK: f32 = 8.0;
/// The longest a game's own way to play goes on, in seconds.
const LONGEST: u32 = 300;
/// The sideways pull a car corners at and what it slows down by, m/s².
const PULL: f32 = 3.0;
const SLOWS: f32 = 3.0;
/// The fastest it drives, m/s.
const FAST: f32 = 25.0;
/// A walker's search: its cells, the step it takes and the body it needs, m.
const CELL: f32 = 0.25;
const STEP: f32 = 0.45;
const BODY: f32 = 0.3;
const MOST_CELLS: usize = 150_000;

pub(crate) fn register(probe: &mut og_probe::Probe, id: u32) {
    let _ = probe.register_player(
        PLAYERS[0].0,
        og_probe::CommandDesc {
            usage: GO.trim_start_matches("go:").into(),
            doc: PLAYERS[0].2.into(),
        },
        |args| Target::parse(args).map(|_| ()),
        move |world, args| Go::start(id, world, args).map(|g| Box::new(g) as Box<dyn Player>),
    );
    let _ = probe.register_player(
        PLAYERS[1].0,
        og_probe::CommandDesc {
            usage: PLAY.trim_start_matches("play:").into(),
            doc: PLAYERS[1].2.into(),
        },
        |args| match args.first() {
            Some(name) if !name.is_empty() => Ok(()),
            _ => Err(format!("missing argument; write `{PLAY}`")),
        },
        move |_, args| Own::start(id, args).map(|p| Box::new(p) as Box<dyn Player>),
    );
}

/// The input that holds `values`, as the world's action map binds them.
fn hold(id: u32, hands: &mut Hands, values: &[(String, Vec2)]) -> Result<Played, String> {
    let eng = engine(id)?;
    let shared = (eng.state.borrow().actions.clone()).ok_or("the world has no action map")?;
    let input = hands.hold(&lock(&shared), values)?;
    Ok(Played { input, done: None })
}

fn over(hands: &mut Hands, outcome: Result<(), String>) -> Played {
    Played {
        input: hands.release(),
        done: Some(outcome),
    }
}

// ── play ────────────────────────────────────────────────────────────────────

/// One of the game's own ways to play.
#[derive(Clone)]
struct Own {
    engine: u32,
    name: String,
    args: Vec<String>,
    ticks: u32,
    hands: Hands,
}

impl Own {
    fn start(id: u32, args: &[String]) -> Result<Own, String> {
        let name = args.first().cloned().unwrap_or_default();
        let eng = engine(id)?;
        let state = eng.state.borrow();
        if !state.play.contains_key(&name) {
            let known: Vec<&str> = state.play.keys().map(String::as_str).collect();
            return Err(if known.is_empty() {
                "the game declares no way to play; write GameDesc.play".into()
            } else {
                format!("GameDesc.play has no '{name}'; it has {}", known.join(", "))
            });
        }
        Ok(Own {
            engine: id,
            name,
            args: args[1..].to_vec(),
            ticks: 0,
            hands: Hands::default(),
        })
    }

    fn ask(&mut self, world: &World) -> Result<Played, String> {
        let eng = engine(self.engine)?;
        let handler = (eng.state.borrow().play.get(&self.name).copied())
            .ok_or_else(|| format!("the game no longer has '{}'", self.name))?;
        let answer = eng.with_world_ref(world, || {
            call(
                &eng,
                DISPATCH_FACTS,
                handler,
                json!([self.ticks, self.args]),
            )
        })?;
        let Value::Object(answer) = answer else {
            return Err("it answered nothing; answer { actions, done, failed }".into());
        };
        if let Some(key) =
            (answer.keys()).find(|k| !["actions", "done", "failed"].contains(&k.as_str()))
        {
            return Err(format!(
                "it answered '{key}'; answer {{ actions, done, failed }}"
            ));
        }
        if let Some(why) = answer.get("failed").and_then(Value::as_str)
            && !why.is_empty()
        {
            return Err(why.to_owned());
        }
        if answer.get("done") == Some(&Value::Bool(true)) {
            return Ok(over(&mut self.hands, Ok(())));
        }
        let actions = answer.get("actions").and_then(Value::as_object);
        let mut values = Vec::new();
        for (name, v) in actions.into_iter().flatten() {
            let number = |v: &Value| v.as_f64().map(|n| n as f32);
            let value = match v {
                Value::Bool(on) => Vec2::new(f32::from(u8::from(*on)), 0.0),
                Value::Object(o) => {
                    match (o.get("x").and_then(number), o.get("y").and_then(number)) {
                        (Some(x), Some(y)) => Vec2::new(x, y),
                        _ => {
                            return Err(format!(
                                "action '{name}': write a number, true or {{ x, y }}"
                            ));
                        }
                    }
                }
                v => Vec2::new(
                    number(v).ok_or_else(|| {
                        format!("action '{name}': write a number, true or {{ x, y }}")
                    })?,
                    0.0,
                ),
            };
            values.push((name.clone(), value));
        }
        hold(self.engine, &mut self.hands, &values)
    }
}

impl Player for Own {
    fn tick(&mut self, world: &mut World) -> Played {
        let played = if self.ticks >= LONGEST * world.time().rate {
            Err(format!("it was not done after {LONGEST} s"))
        } else {
            self.ask(world)
        };
        self.ticks += 1;
        played.unwrap_or_else(|reason| over(&mut self.hands, Err(reason)))
    }

    fn copy(&self) -> Box<dyn Player> {
        Box::new(self.clone())
    }
}

// ── go ──────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum Target {
    Entity(String),
    Point(f32, f32),
    Ford,
    Bridge,
    End,
    Along(f32),
}

impl Target {
    fn parse(args: &[String]) -> Result<Target, String> {
        let number = |s: &str| s.trim().parse::<f32>().ok().filter(|n| n.is_finite());
        match args {
            [what] if what.contains(',') => {
                let at: Option<Vec<f32>> = what.split(',').map(number).collect();
                match at.as_deref() {
                    Some([x, z]) => Ok(Target::Point(*x, *z)),
                    _ => Err(format!("'{what}' is not `x,z`; write `{GO}`")),
                }
            }
            [road, to] if road == "road" => match to.as_str() {
                "ford" => Ok(Target::Ford),
                "bridge" => Ok(Target::Bridge),
                "end" => Ok(Target::End),
                metres => number(metres)
                    .filter(|m| *m >= 0.0)
                    .map(Target::Along)
                    .ok_or_else(|| format!("'{to}' is not a place on a road; write `{GO}`")),
            },
            [name] if !name.is_empty() && name != "road" => Ok(Target::Entity(name.clone())),
            _ => Err(format!("write `{GO}`")),
        }
    }
}

/// The way there: a line, measured from the world's zero before og.WorldOrigin
/// moved it, as a terrain's roads are.
#[derive(Clone, Debug, Default)]
struct Way {
    points: Vec<Vec3>,
    /// The distance along the line of each point.
    at: Vec<f32>,
}

impl Way {
    fn new(points: Vec<Vec3>) -> Way {
        let mut at = Vec::with_capacity(points.len());
        let mut sum = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                sum += flat(*p - points[i - 1]).length();
            }
            at.push(sum);
        }
        Way { points, at }
    }

    fn length(&self) -> f32 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The point `s` metres along.
    fn point(&self, s: f32) -> Vec3 {
        let i = self.at.partition_point(|a| *a < s);
        match (i, self.points.get(i)) {
            (0, Some(p)) => *p,
            (_, Some(p)) => {
                let (a, b) = (self.at[i - 1], self.at[i]);
                self.points[i - 1].lerp(*p, ((s - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
            }
            _ => self.points.last().copied().unwrap_or(Vec3::ZERO),
        }
    }

    /// How far along the line's nearest point to `p` between `from` and `to` is.
    fn nearest(&self, p: Vec3, from: f32, to: f32) -> f32 {
        let mut best = (f32::INFINITY, from);
        for (i, w) in self.points.windows(2).enumerate() {
            if self.at[i + 1] < from || self.at[i] > to {
                continue;
            }
            let (a, d) = (flat(w[0]), flat(w[1] - w[0]));
            let t = ((flat(p) - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let s = (self.at[i] + t * d.length()).clamp(from, to);
            let off = (flat(p) - a - d * t).length_squared();
            if off < best.0 {
                best = (off, s);
            }
        }
        best.1
    }

    /// The way it heads at `s`.
    fn heading(&self, s: f32) -> Vec2 {
        flat(self.point(s + 1.0) - self.point(s - 1.0)).normalize_or_zero()
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The turn from `a` to `b` in radians, positive to the right (from +z towards -x).
fn turn(a: Vec2, b: Vec2) -> f32 {
    og_core::math::atan2(a.x * b.y - a.y * b.x, a.dot(b))
}

#[derive(Clone)]
struct Go {
    engine: u32,
    desc: GoDesc,
    /// What was asked for, for its reasons.
    asked: String,
    entity: Entity,
    /// The entity it goes to.
    to: Option<Entity>,
    /// Where that was when the way was found.
    end: Vec3,
    /// Whether it is there when it passes the end, or comes to rest at it.
    passes: bool,
    way: Way,
    /// How far along the way it is.
    along: f32,
    /// The most it got to, and the ticks since it got further.
    best: f32,
    idle: u32,
    last: Vec3,
    speed: f32,
    hands: Hands,
    held: Vec<(String, Vec2)>,
}

impl Go {
    fn start(id: u32, world: &World, args: &[String]) -> Result<Go, String> {
        let target = Target::parse(args)?;
        let eng = engine(id)?;
        if eng.state.borrow().profile == og_physics::PROFILE_2D {
            return Err("`go` goes over the ground of a 3D game; a 2D one is played by its own GameDesc.play: `play:<name>`".into());
        }
        let desc = eng.state.borrow().go.clone();
        if desc.entity.is_empty() || (desc.steer.is_empty() == desc.r#move.is_empty()) {
            return Err("the game does not say who goes; write GameDesc.go: { entity, move } for a walker or { entity, steer, throttle, brake } for a car".into());
        }
        let entity = find(world, &desc.entity)
            .map_err(|e| format!("{e}, whom GameDesc.go names; give it the player's name"))?;
        let from = place(world, entity)?.w_axis.truncate();
        let car = !desc.steer.is_empty();
        let mut to = None;
        let mut to_at = Vec3::ZERO;
        let mut passes = false;
        let points = match &target {
            Target::Entity(name) => {
                let e = find(world, name)?;
                to = Some(e);
                to_at = place(world, e)?.w_axis.truncate();
                route(id, world, entity, e, car, from, to_at)?
            }
            Target::Point(x, z) => {
                let end = Vec3::new(*x, from.y, *z);
                route(id, world, entity, entity, car, from, end)?
            }
            on_road => {
                passes = *on_road != Target::End;
                along_road(id, from + zero(id, world), on_road)?
            }
        };
        let from = from + zero(id, world);
        let way = Way::new(points);
        let along = way.nearest(from, 0.0, way.length());
        Ok(Go {
            engine: id,
            desc,
            asked: args.join(":"),
            entity,
            to,
            end: to_at + zero(id, world),
            passes,
            along,
            best: along,
            idle: 0,
            last: from,
            speed: 0.0,
            hands: Hands::default(),
            held: Vec::new(),
            way,
        })
    }

    fn step(&mut self, world: &World) -> Result<Played, String> {
        let time = world.time();
        let pose =
            place(world, self.entity).map_err(|_| format!("'{}' is gone", self.desc.entity))?;
        let at = pose.w_axis.truncate() + zero(self.engine, world);
        self.speed = flat(at - self.last).length() * time.rate as f32;
        self.last = at;
        // It never takes a later pass of a road that crosses itself for this one.
        self.along = self
            .way
            .nearest(at, (self.along - 5.0).max(0.0), self.along + 30.0);
        let left = self.way.length() - self.along;
        let off = flat(at - self.way.point(self.along)).length();
        let walker = self.desc.steer.is_empty();
        let near = if walker { 0.35 } else { 3.0 };
        let there = if self.passes {
            left <= 0.5 && off < 12.0
        } else {
            left + off <= near
        };
        if there {
            return Ok(over(&mut self.hands, Ok(())));
        }
        if self.along > self.best + 0.25 {
            self.best = self.along;
            self.idle = 0;
        } else {
            self.idle += 1;
            if self.idle as f32 > STUCK * time.rate as f32 {
                return Err(self.stuck(world, pose, left, off));
            }
        }
        self.held = if walker {
            self.walk(world, at, left)?
        } else {
            self.drive(pose, at, left)
        };
        hold(self.engine, &mut self.hands, &self.held)
    }

    /// A car's actions: at a point on the road ahead, as fast as the bends
    /// within reach let it.
    fn drive(&self, pose: Mat4, at: Vec3, left: f32) -> Vec<(String, Vec2)> {
        let nose = flat(pose.z_axis.truncate()).normalize_or(Vec2::Y);
        let aim = self.way.point(self.along + 5.0 + self.speed * 0.55);
        let steer = turn(nose, flat(aim - at));
        let mut limit = FAST;
        let mut d = 0.0;
        while d < 90.0 && d < left {
            let s = self.along + d;
            let bend = turn(self.way.heading(s - 6.0), self.way.heading(s + 6.0)).abs() / 12.0;
            limit = limit.min((PULL / bend.max(1e-3) + 2.0 * SLOWS * d).sqrt());
            d += 4.0;
        }
        // A sharp turn onto the way is taken slowly.
        if steer.abs() > 0.6 {
            limit = limit.min(5.0);
        }
        if !self.passes {
            limit = limit.min((2.0 * SLOWS * (left - 2.0).max(0.0)).sqrt() + 1.5);
        }
        let spare = limit - self.speed;
        let mut out = vec![
            (self.desc.steer.clone(), (steer * 2.4).clamp(-1.0, 1.0)),
            (self.desc.throttle.clone(), (spare * 0.5).clamp(0.0, 1.0)),
            (
                self.desc.brake.clone(),
                ((-spare - 0.6) * 0.35).clamp(0.0, 1.0),
            ),
        ];
        out.retain(|(name, _)| !name.is_empty());
        out.into_iter()
            .map(|(n, v)| (n, Vec2::new(v, 0.0)))
            .collect()
    }

    /// A walker's action, as the camera turns it.
    fn walk(&self, world: &World, at: Vec3, left: f32) -> Result<Vec<(String, Vec2)>, String> {
        let layout = engine(self.engine)?
            .state
            .borrow()
            .layouts
            .get("og.Camera")
            .cloned();
        let camera: record::Camera = crate::bind::physics_ext::Reader::World(world)
            .typed_resource(layout.as_ref())
            .ok_or("the world has no og.Camera")?;
        let q = Quat::from_array(camera.quaternion.to_array()).normalize();
        // Looking straight down, its up says where forward is.
        let ahead = (flat(q * Vec3::NEG_Z) + flat(q * Vec3::Y) * 0.001).normalize_or(Vec2::NEG_Y);
        let right = Vec2::new(-ahead.y, ahead.x);
        let way = flat(self.way.point(self.along + 0.5) - at).normalize_or_zero();
        let pace = (left / 0.8).clamp(0.35, 1.0);
        let stick = Vec2::new(way.dot(right), way.dot(ahead)) * pace;
        Ok(vec![(self.desc.r#move.clone(), stick)])
    }

    /// Where it stopped and what is ahead of it.
    fn stuck(&self, world: &World, pose: Mat4, left: f32, off: f32) -> String {
        let here = pose.w_axis.truncate();
        let ahead = self.way.point(self.along + 3.0) - self.last;
        let direction = Vec3::new(ahead.x, 0.0, ahead.z).normalize_or_zero();
        let found = physics(self.engine, world).ok().and_then(|q| {
            [0.3, 0.9, 1.5].into_iter().find_map(|up| {
                q.raycast(&RaycastDesc {
                    origin: here + Vec3::Y * up,
                    direction,
                    max_distance: 5.0,
                    solid: false,
                    filter: except(self.entity),
                })
                .ok()
                .flatten()
            })
        });
        let what = match found {
            Some(hit) => format!(
                "{} is {:.1} m ahead",
                name_of(world, hit.body),
                hit.distance
            ),
            None => "no collider stands within 5 m ahead, so if a wall of the game's own code does, `go` cannot see it: go round it by places, `go:<x>,<z>`".into(),
        };
        let actions = engine(self.engine)
            .ok()
            .and_then(|e| e.state.borrow().actions.clone());
        let held: Vec<String> = (self.held.iter())
            .map(|(n, v)| {
                if actions.as_ref().is_some_and(|a| !lock(a).is_live(n)) {
                    format!("no {n}, whose action map is not active")
                } else if self.desc.steer.is_empty() {
                    format!("{n} {:.2},{:.2}", v.x, v.y)
                } else {
                    format!("{n} {:.2}", v.x)
                }
            })
            .collect();
        format!(
            "'{}' got no nearer to {} for {STUCK} s: it is at ({:.1}, {:.1}, {:.1}), {:.1} m short of it and {off:.1} m off its way, at {:.1} m/s; {what}; it held {}",
            self.desc.entity,
            self.asked,
            here.x,
            here.y,
            here.z,
            left,
            self.speed,
            held.join(", ")
        )
    }
}

impl Player for Go {
    fn tick(&mut self, world: &mut World) -> Played {
        // What it goes to may walk: the way follows it, twice a second.
        if let Some(to) = self.to
            && world
                .time()
                .tick
                .is_multiple_of(u64::from(world.time().rate / 2).max(1))
            && let Err(reason) = self.follow(world, to)
        {
            return over(&mut self.hands, Err(reason));
        }
        match self.step(world) {
            Ok(played) => played,
            Err(reason) => over(&mut self.hands, Err(reason)),
        }
    }

    fn copy(&self) -> Box<dyn Player> {
        Box::new(self.clone())
    }
}

impl Go {
    /// Finds the way again when what it goes to has moved.
    fn follow(&mut self, world: &World, to: Entity) -> Result<(), String> {
        let end = place(world, to)?.w_axis.truncate();
        let moved = flat(end + zero(self.engine, world) - self.end).length();
        if moved < 1.5 {
            return Ok(());
        }
        let from = place(world, self.entity)?.w_axis.truncate();
        let car = !self.desc.steer.is_empty();
        let points = route(self.engine, world, self.entity, to, car, from, end)?;
        let left = self.way.length() - self.best;
        self.way = Way::new(points);
        self.along = 0.0;
        self.end = end + zero(self.engine, world);
        // Nearer counts from here on, whatever the new way's length.
        if self.way.length() < left {
            self.idle = 0;
        }
        self.best = 0.0;
        Ok(())
    }
}

// ── what the world has ──────────────────────────────────────────────────────

fn find(world: &World, name: &str) -> Result<Entity, String> {
    og_probe::Names
        .resolve(world, name)
        .ok_or_else(|| format!("no live entity '{name}'"))
}

fn place(world: &World, e: Entity) -> Result<Mat4, String> {
    world.matrix_world(e).map_err(|e| e.reason().to_owned())
}

fn name_of(world: &World, e: Entity) -> String {
    match og_probe::Names.name_of(world, e) {
        Some(name) => format!("'{name}'"),
        None => format!("an unnamed entity ({})", og_probe::Names.id_of(world, e)),
    }
}

fn zero(id: u32, world: &World) -> Vec3 {
    let Ok(eng) = engine(id) else {
        return Vec3::ZERO;
    };
    let layout = eng.state.borrow().layouts.get("og.WorldOrigin").cloned();
    crate::world::origin::zero(world, layout.as_ref()).as_vec3()
}

fn physics(id: u32, world: &World) -> Result<PhysicsQuery, String> {
    let system = (engine(id)?.state.borrow().physics.clone()).ok_or("the world has no physics")?;
    system.query(world).map_err(|e| e.reason().to_owned())
}

fn except(e: Entity) -> QueryFilter {
    QueryFilter {
        exclude: Some(e),
        ..QueryFilter::default()
    }
}

/// The way from `from` to `end`: a car's along the roads, else a walker's.
fn route(
    id: u32,
    world: &World,
    entity: Entity,
    to: Entity,
    car: bool,
    from: Vec3,
    end: Vec3,
) -> Result<Vec<Vec3>, String> {
    let zero = zero(id, world);
    if car {
        let (from, end) = (from + zero, end + zero);
        return Ok(by_road(id, from, end).unwrap_or_else(|| vec![from, end]));
    }
    let points = match by_navmesh(id, from, end) {
        Some(points) => points,
        None => on_foot(&physics(id, world)?, entity, to, from, end)?,
    };
    Ok(points.into_iter().map(|p| p + zero).collect())
}

/// Every road of the loaded terrains: its line, and where it crosses water.
fn roads(id: u32) -> Result<Vec<(Way, Vec<u32>)>, String> {
    let eng = engine(id)?;
    let rs = eng.render.borrow();
    let mut out = Vec::new();
    for (_, terrain) in rs.terrain.loaded.iter() {
        let Some(sem) = terrain.semantics.as_deref() else {
            continue;
        };
        for road in sem.roads(0) {
            let stations = sem.stations_of(road);
            if stations.len() < 2 {
                continue;
            }
            let line = stations.iter().map(|s| Vec3::new(s.x, s.y, s.z)).collect();
            out.push((
                Way::new(line),
                stations.iter().map(|s| s.crossing).collect(),
            ));
        }
    }
    Ok(out)
}

/// The road nearest `p`, how far along it `p` is and how far off.
fn nearest_road(roads: &[(Way, Vec<u32>)], p: Vec3) -> Option<(usize, f32, f32)> {
    (roads.iter().enumerate())
        .map(|(i, (way, _))| {
            let s = way.nearest(p, 0.0, way.length());
            (i, s, flat(way.point(s) - p).length())
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// From `from` along `way` from `s` to `to`, whichever end that is towards.
fn stretch(from: Vec3, way: &Way, s: f32, to: f32) -> Vec<Vec3> {
    let mut points = vec![from];
    let (lo, hi) = (s.min(to), s.max(to));
    let mut between: Vec<Vec3> = (way.points.iter().zip(&way.at))
        .filter(|(_, at)| **at > lo + 2.0 && **at < hi)
        .map(|(p, _)| *p)
        .collect();
    if to < s {
        between.reverse();
    }
    points.extend(between);
    points.push(way.point(to));
    points
}

/// `road:`: on along the road `from` is on.
fn along_road(id: u32, from: Vec3, target: &Target) -> Result<Vec<Vec3>, String> {
    let roads = roads(id)?;
    let Some((i, s, off)) = nearest_road(&roads, from) else {
        return Err("no loaded terrain has a road (og.terrain.roads); name an entity or a point `x,z`, or write GameDesc.play".into());
    };
    if off > 60.0 {
        return Err(format!(
            "the nearest road is {off:.0} m away; go nearer first, with `go:x,z`"
        ));
    }
    let (way, crossings) = &roads[i];
    let crossing = |code: u32, what: &str| {
        // The nearest one on from here, else the nearest one back.
        let found = (way.at.iter().zip(crossings)).filter(|(_, c)| **c == code);
        let (on, back): (Vec<f32>, Vec<f32>) =
            found.map(|(at, _)| *at).partition(|at| *at > s + 1.0);
        (on.first().or(back.last()).copied())
            .ok_or_else(|| format!("the road it is on has no {what}"))
    };
    let to = match target {
        Target::Ford => crossing(
            og_bundle::format::world_semantics::crossing_kind::FORD,
            "ford",
        )?,
        Target::Bridge => crossing(
            og_bundle::format::world_semantics::crossing_kind::BRIDGE,
            "bridge",
        )?,
        Target::Along(metres) if *metres > way.length() => {
            return Err(format!("the road it is on is {:.0} m long", way.length()));
        }
        Target::Along(metres) => *metres,
        _ => way.length(),
    };
    Ok(stretch(from, way, s, to))
}

/// A car's way by the road, when one passes near both ends.
fn by_road(id: u32, from: Vec3, end: Vec3) -> Option<Vec<Vec3>> {
    let roads = roads(id).ok()?;
    let (i, s, off) = nearest_road(&roads, from)?;
    let way = &roads[i].0;
    let to = way.nearest(end, 0.0, way.length());
    let last = flat(way.point(to) - end).length();
    if off + last > flat(end - from).length() * 0.7 {
        return None;
    }
    let mut points = stretch(from, way, s, to);
    points.push(end);
    Some(points)
}

/// The way over the first navmesh of the world that has one.
fn by_navmesh(id: u32, from: Vec3, end: Vec3) -> Option<Vec<Vec3>> {
    let navs = crate::bind::nav::navs(id).ok()?;
    let navs = lock(&navs);
    navs.mesh_facts().iter().find_map(|fact| {
        let Some(og_ai::nav::Nav::Mesh(mesh)) = navs.get(fact.handle) else {
            return None;
        };
        let path = mesh.find_path_filtered(
            from,
            end,
            Vec3::new(2.0, 2.0, 2.0),
            &og_ai::nav::Filter::default(),
        )?;
        path.complete.then_some(path.points)
    })
}

/// A cell of a walker's search, by its place from where it starts.
type Cell = (i32, i32);

/// A walker's way round the colliders, found on the spot: cells it can
/// stand in, a step up or down from one to the next. The nearest it can get
/// is the end when what it goes to is solid.
fn on_foot(
    physics: &PhysicsQuery,
    entity: Entity,
    to: Entity,
    from: Vec3,
    end: Vec3,
) -> Result<Vec<Vec3>, String> {
    let ground = |x: f32, y: f32, z: f32| -> Option<f32> {
        let hit = physics.raycast(&RaycastDesc {
            origin: Vec3::new(x, y + STEP + 0.05, z),
            direction: Vec3::NEG_Y,
            max_distance: 2.0 * STEP + 0.1,
            solid: false,
            filter: except(entity),
        });
        hit.ok().flatten().map(|h| h.point.y)
    };
    let free = |p: Vec3| {
        [STEP + BODY, 1.4].into_iter().all(|up| {
            let body = OverlapDesc {
                shape: ShapeDesc {
                    shape: og_physics::SHAPE_SPHERE,
                    radius: BODY,
                    ..ShapeDesc::default()
                },
                position: p + Vec3::Y * up,
                rotation: Quat::IDENTITY,
                filter: except(entity),
            };
            physics.overlap(&body).is_ok_and(|hits| hits.is_empty())
        })
    };
    // Its place may be its middle: the ground under it says where its feet are.
    let Some(under) = physics
        .raycast(&RaycastDesc {
            origin: from + Vec3::Y * 0.2,
            direction: Vec3::NEG_Y,
            max_distance: 3.0,
            solid: false,
            filter: except(entity),
        })
        .ok()
        .flatten()
    else {
        // No body holds it up, so none is known to stand in its way.
        return Ok(vec![from, end]);
    };
    let feet = under.point.y;
    let place = |c: Cell| (from.x + c.0 as f32 * CELL, from.z + c.1 as f32 * CELL);
    let far = |c: Cell| {
        let (x, z) = place(c);
        Vec2::new(end.x - x, end.z - z).length()
    };
    // Costs in thousandths of a cell, ties in the order found: one way on every machine.
    let guess = |c: Cell| (far(c) / CELL * 1000.0) as u64;
    let mut open = BinaryHeap::new();
    let mut seen: BTreeMap<Cell, (u64, Cell, f32)> = BTreeMap::new();
    let mut nearest = ((0, 0), far((0, 0)));
    seen.insert((0, 0), (0, (0, 0), feet));
    open.push(std::cmp::Reverse((guess((0, 0)), 0u64, (0, 0))));
    while let Some(std::cmp::Reverse((_, cost, cell))) = open.pop() {
        let (best, _, y) = seen[&cell];
        if cost > best {
            continue;
        }
        let left = far(cell);
        if left < nearest.1 {
            nearest = (cell, left);
        }
        if left <= CELL || seen.len() > MOST_CELLS {
            break;
        }
        for (dx, dz) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let next = (cell.0 + dx, cell.1 + dz);
            let cost = cost + if dx != 0 && dz != 0 { 1414 } else { 1000 };
            if seen.get(&next).is_some_and(|(was, ..)| *was <= cost) {
                continue;
            }
            let (x, z) = place(next);
            let Some(there) = ground(x, y, z) else {
                continue;
            };
            if (there - y).abs() > STEP || !free(Vec3::new(x, there, z)) {
                continue;
            }
            seen.insert(next, (cost, cell, there));
            open.push(std::cmp::Reverse((cost + guess(next), cost, next)));
        }
    }
    let (mut cell, left) = nearest;
    let solid = to != entity;
    if left > if solid { 2.5 } else { 0.5 } {
        let (x, z) = place(cell);
        return Err(format!(
            "no way on foot from ({:.1}, {:.1}) to ({:.1}, {:.1}): the nearest it can get is ({x:.1}, {z:.1}), {left:.1} m short",
            from.x, from.z, end.x, end.z
        ));
    }
    let mut points = Vec::new();
    if left <= CELL {
        points.push(Vec3::new(end.x, seen[&cell].2, end.z));
    }
    while cell != (0, 0) {
        let (x, z) = place(cell);
        let (_, before, y) = seen[&cell];
        points.push(Vec3::new(x, y, z));
        cell = before;
    }
    points.push(from);
    points.reverse();
    Ok(points)
}
