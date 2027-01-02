//! Places (`file.place`): one building to walk into and play in, or a street
//! ([`town`]) or a village ([`village`]) of them, from what it is for, or wild
//! land ([`wild`]). Each layer is one the engine already has: og-shape's
//! `building` lays out the rooms, doors, stairs and furniture ([`uses`] is
//! the desc of each use), [`Raiser`] stands it as a district stands its
//! own, the navmesh is `file.navmesh`'s bake of the scene this makes, and
//! the spots are a table of og.Spot. What this adds is what joins them:
//! the furniture, each thing one og.procgen.prop ([`kit`]), the ground
//! before the door, what lies about ([`dress`]), and the proof that it can
//! be played.
//!
//! The front door's place and the seed are tried until it opens into the
//! first room, every room holds what it cannot do without and a body walks
//! from `start` to every room and spot; when no try does, the cook refuses
//! the place naming what is wrong. The navmesh's own bake proves the walk again, with whatever
//! models the author put in the furniture's place ([`navmesh::Reach`]).

mod castle;
mod dress;
mod dungeon;
mod gear;
mod hewn;
mod keep;
mod kit;
mod outhouse;
pub(super) mod rampart;
mod settlement;
mod spawns;
mod town;
mod uses;
mod vault;
pub(super) mod village;
pub(super) mod wild;

use super::buildings::{Raiser, collision_glb, leaves, model_glb, swing};
use super::parse::Material;
use super::*;
use crate::cook::source_schemas::world::{
    materials::MaterialsInput,
    place::{Building, Make, PlaceInput, Purpose, Use},
    scene::SceneInput,
};
use crate::cook::source_schemas::{ContentRef, desc::Desc};
use glam::{DQuat, DVec2, DVec3, Vec3};
use kit::{Kit, Thing};
use og_ai::nav::{Link, LinkKind, NavMesh, NavParams};
use og_api::wire::BuildingDesc;
use og_core::form::Form;
use og_shape::generators::Mesh;
use og_shape::generators::{building as b, prop};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use uses::{Look, Try, Wanted};

/// The body the navmesh is for, and its cells: a dressed door 0.95 m wide
/// and the narrow ends of winding steps need them this fine.
const RADIUS: f32 = 0.3;
/// The step an og.Character takes by default: a stair, never a bed.
const CLIMB: f32 = 0.3;
const CELL: f32 = 0.05;
/// The body a plan is tried with first, a cell wider: a gap this one passes
/// stays open wherever its walls fall on the cells. Written out: the sum
/// rounds up to two cells.
const TRIED: f32 = 0.35;
/// Metres of ground about a building alone, and before one along a street.
const YARD: f64 = 6.0;
/// Metres before the front door one starts.
const START: f64 = 3.2;
/// Metres a body's middle keeps off a wall or a thing to stand by it.
const BODY: f64 = 0.35;

/// How many times brighter its lamps are than such a flame is: by day a
/// candle's own light is lost beside a window's.
const LIT: f64 = 6.0;

/// What a place expands to.
pub(super) struct Output {
    pub scene: SceneInput,
    /// Its sub-scenes, and its streets as they are driven.
    pub scenes: Vec<(String, SceneInput)>,
    pub streets: terrain::Lines,
    pub models: Vec<(String, Vec<u8>)>,
    /// Whether a fire burns in it, or can ([`fire`]).
    pub fires: bool,
    pub warnings: Vec<String>,
    /// Its props' models, as `file.model` takes them.
    pub props: Vec<(String, Value)>,
    /// `#nav`'s input, and what its bake must reach.
    pub nav: Value,
    pub reach: navmesh::Reach,
    /// `#spots`' input.
    pub spots: Value,
    /// `#instances`: what grows there.
    pub instances: Option<og_render_data::instances::InstanceSet>,
}

/// Whether its hearths and stoves burn.
fn lit(d: &PlaceInput) -> bool {
    d.fires.unwrap_or(true)
}

/// A hearth's fire (`#fire`) and the texture of its flames (`#flames`), as
/// `file.vfx` and `file.effect-texture` take them: the camp fire of `og api
/// show file:vfx`, its smoke gone up the flue, its light kept in by the walls.
/// At a scale of 1 it is some [`FIRE`] metres wide and high.
pub(super) fn fire(rel: &str) -> Result<[Value; 2], String> {
    let text =
        include_str!("fire.json").replace("base/textures/campfire#", &format!("{rel}#flames#"));
    let mut all: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(["fire", "flames"].map(|k| all[k].take()))
}

const FIRE: [f64; 2] = [1.0, 1.7];

/// The surfaces of a place that names no library.
pub(super) fn materials(form: Form) -> Result<Vec<Material>, String> {
    let own: MaterialsInput =
        serde_json::from_str(include_str!("materials.json")).map_err(|e| e.to_string())?;
    crate::cook::materials::declaration(own, form)
}

fn named(purpose: Purpose) -> String {
    format!("{purpose:?}").to_lowercase()
}

/// The room `u` is in.
fn room<'a>(made: &'a b::Built, u: &b::Unplaced) -> &'a b::Room {
    let is = |r: &&b::Room| (r.storey, r.room) == (u.storey, u.room);
    made.rooms.iter().find(is).expect("a furnished room")
}

/// A building that can be played, and its spots.
type Settled = (b::Building, b::Built, Spots);

/// A rigid move: turned about +y, then to a place.
#[derive(Clone, Copy)]
struct Move {
    to: DVec3,
    yaw: f64,
}

impl Move {
    fn turn(self) -> DQuat {
        DQuat::from_rotation_y(self.yaw)
    }

    fn of(self, p: DVec3) -> DVec3 {
        self.to + self.turn() * p
    }
}

/// Where a building stands among others, and the corner their navmesh counts
/// its cells from.
type Among = (Move, DVec3);

/// The building of `w` that can be played, `seed`'s first, and its spots.
fn settle(
    w: &Wanted,
    kit: &Kit,
    seed: u32,
    house: &str,
    among: Option<Among>,
) -> Result<Settled, String> {
    /// Seeds tried with the door in each of its places.
    const SEEDS: u32 = 8;
    // Straight stairs where all its rooms fit beside them. Where they do not,
    // every other seed gives up a room upstairs for them, the rest wind.
    let mut order = [(0, false), (1, false), (0, true), (1, true)];
    if seed % 2 == 1 {
        order.swap(1, 2);
    }
    let tries: Vec<Try> = order
        .into_iter()
        .flat_map(|(fewer, winding)| {
            (0..SEEDS * 3).map(move |n| Try {
                door: seed.wrapping_add(n) as usize % 3,
                seed: seed.wrapping_add((n / 3).wrapping_mul(0x9e37_79b9)),
                fewer,
                winding,
            })
        })
        .collect();
    // At once, as many as there are cores; the first in order that can be
    // played is the one, so none after it is begun once it is found.
    let (next, first) = (AtomicUsize::new(0), AtomicUsize::new(tries.len()));
    let run = || {
        let mut own = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= first.load(Ordering::Relaxed) {
                return own;
            }
            let tried = attempt(w, kit, tries[i], house, among);
            if tried.is_ok() {
                first.fetch_min(i, Ordering::Relaxed);
            }
            own.push((i, tried));
        }
    };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut tried: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..cores.min(tries.len()))
            .map(|_| scope.spawn(run))
            .collect();
        (threads.into_iter())
            .flat_map(|t| t.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    tried.sort_by_key(|(i, _)| *i);
    let mut nearest: Option<(usize, String)> = None;
    for (_, tried) in tried {
        match tried {
            Ok(settled) => return Ok(settled),
            Err(e) if nearest.as_ref().is_none_or(|n| e.0 < n.0) => nearest = Some(e),
            Err(_) => {}
        }
    }
    let [wide, deep] = w.size;
    Err(format!(
        "{}; give it more than {wide} by {deep} m, fewer rooms, or a room it lacks space in a larger share",
        nearest.expect("tried").1
    ))
}

/// The building `t` makes; one that cannot be played, how many things it
/// lacks, and which.
fn attempt(
    w: &Wanted,
    kit: &Kit,
    t: Try,
    house: &str,
    among: Option<Among>,
) -> Result<Settled, (usize, String)> {
    let broken = |e| (usize::MAX, e);
    let (desc, rules) = uses::building(w, kit, t);
    let desc: Desc<BuildingDesc> =
        serde_json::from_value(desc).map_err(|e| broken(format!("its building: {e}")))?;
    let desc = og_generation::building_of(&desc.0).map_err(broken)?;
    let made = b::build(&desc).map_err(broken)?;
    if !opens_into_first(&made) {
        let first = named(w.ground[0].0);
        return Err(broken(format!("no front door opens into the {first}")));
    }
    let furnish = &desc.interior.as_ref().expect("rooms").furnish;
    let lacks: Vec<String> = (made.unplaced.iter())
        .filter(|u| rules[u.rule as usize] && u.groups >= furnish[u.rule as usize].count)
        .map(|u| {
            format!(
                "the {} (room {} of storey {}) has no place for its {}: {}",
                named(w.purpose(room(&made, u))),
                u.room,
                u.storey,
                kit.0[furnish[u.rule as usize].main.pieces[0].0 as usize].name,
                u.why
            )
        })
        .collect();
    if !lacks.is_empty() {
        return Err((lacks.len(), lacks.join("; ")));
    }
    let mut spots = spots(w, kit, &desc, &made, house).map_err(broken)?;
    let alone = floor(w, kit, &desc, &made, TRIED, None).map_err(broken)?;
    spawns::add(&mut spots, w, &desc, &made, &alone);
    spots.reach.check(&alone).map_err(|e| (0, e))?;
    // Then with the body it is for and where it will stand. That one gets
    // into gaps the wider does not, and a gap no way leads into draws to it
    // whoever makes for the seat or the door beside it.
    let there = floor(w, kit, &desc, &made, RADIUS, among).map_err(broken)?;
    let at = |p: &Vec3| among.map_or(*p, |(to, _)| to.of(p.as_dvec3()).as_vec3());
    let reach = navmesh::Reach {
        start: at(&spots.reach.start),
        goals: (spots.reach.goals.iter())
            .map(|g| navmesh::Goal {
                what: g.what.clone(),
                at: g.at.iter().map(at).collect(),
                slack: g.slack,
            })
            .collect(),
    };
    reach.check(&there).map_err(|e| (0, e))?;
    Ok((desc, made, spots))
}

/// Whether the front door opens into the first room.
fn opens_into_first(made: &b::Built) -> bool {
    (made.doors.iter()).any(|d| d.storey == 0 && d.rooms == [0, b::OUTSIDE])
}

/// Whether `p` is in `poly`, `clear` metres or more off its edges.
fn inside(poly: &[DVec2], p: DVec2, clear: f64) -> bool {
    let mut odd = false;
    for (i, a) in poly.iter().enumerate() {
        let c = poly[(i + 1) % poly.len()];
        if (a.y > p.y) != (c.y > p.y) && p.x < (c.x - a.x) * (p.y - a.y) / (c.y - a.y) + a.x {
            odd = !odd;
        }
        let e = c - *a;
        let t = ((p - *a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        if p.distance(*a + e * t) < clear {
            return false;
        }
    }
    odd
}

/// The pieces that are things of the kit; an opening's names none.
fn things<'a>(kit: &'a Kit, made: &'a b::Built) -> impl Iterator<Item = (&'a b::Piece, &'a Thing)> {
    (made.pieces.iter()).filter_map(|p| Some((p, kit.of(p.kind)?)))
}

/// The ground about a building, 0.4 m thick: its top's middle and its size.
fn slab(w: &Wanted) -> (DVec3, DVec3) {
    let ([wide, deep], [side, back]) = (w.size, w.yard);
    let middle = DVec3::new(0.0, 0.0, (YARD - back) / 2.0);
    let size = DVec3::new(wide + 2.0 * side, 0.4, deep + YARD + back);
    (middle, size)
}

/// The floors as the navmesh's bake will find them, to try a plan on: from
/// all that is drawn and all that is solid, as the bake takes the scene, or
/// a gap a cell wide is open to one and shut to the other. `among` others it
/// is where it stands there, on the cells and tiles of their navmesh.
fn floor(
    w: &Wanted,
    kit: &Kit,
    desc: &b::Building,
    made: &b::Built,
    radius: f32,
    among: Option<Among>,
) -> Result<NavMesh, String> {
    let mut tris: Vec<[Vec3; 3]> = Vec::new();
    let mut stand = |m: &Mesh, at: DVec3, yaw: f64| {
        let turn = DQuat::from_rotation_y(yaw);
        let p = |i: u32| {
            let [x, y, z] = m.positions[i as usize].map(f64::from);
            (at + turn * DVec3::new(x, y, z)).as_vec3()
        };
        tris.extend(m.indices.as_chunks::<3>().0.iter().map(|t| t.map(p)));
    };
    let solid = |size: DVec3, middle: DVec3| {
        let mut m = Mesh::default();
        kit::cuboid(&mut m, middle, size / 2.0);
        m
    };
    let (middle, ground) = slab(w);
    stand(&solid(ground, DVec3::Y * (-ground.y / 2.0)), middle, 0.0);
    stand(&made.collision, DVec3::ZERO, 0.0);
    for (_, drawn) in &made.parts {
        stand(drawn, DVec3::ZERO, 0.0);
    }
    for drawn in dress::beams(w, kit, made, Form::LIFE).values() {
        stand(drawn, DVec3::ZERO, 0.0);
    }
    let lying = dress::lay(w.density, kit, made, desc.seed);
    let lying = (lying.iter()).map(|l| (&kit.0[l.kind], l.position, l.yaw));
    for (thing, at, yaw) in things(kit, made)
        .map(|(p, thing)| (thing, p.position, p.yaw))
        .chain(lying)
    {
        for part in &thing.made.parts {
            stand(&part.mesh, at, yaw);
        }
        if thing.solid {
            stand(&thing.blocks(), at, yaw);
        }
    }
    let mut links = Vec::new();
    for (i, (d, l)) in leaves(made).into_iter().enumerate() {
        let size = DVec3::new(l.width, l.height, l.thickness);
        stand(&l.mesh, l.position, l.yaw);
        stand(&l.iron, l.position, l.yaw);
        for yaw in [l.yaw, l.yaw + swing(d)] {
            stand(&solid(size, size.with_z(0.0) / 2.0), l.position, yaw);
        }
        let across = |z: f64| {
            (l.position + DQuat::from_rotation_y(l.yaw) * DVec3::new(l.width / 2.0, 0.0, z))
                .as_vec3()
        };
        let past = f64::from(RADIUS) + 0.35;
        links.push((
            i as u32 + 1,
            Link {
                start: across(-past),
                end: across(past),
                kind: LinkKind::Door,
                bidirectional: true,
                cost: 0.0,
                duration: 0.0,
                open: true,
                game: false,
                area: 0,
            },
        ));
    }
    let params = NavParams {
        cell_size: CELL,
        cell_height: CELL,
        agent_radius: radius,
        agent_height: 1.8,
        agent_climb: CLIMB,
        max_slope: 45.0,
        tile_size: 128,
        max_error: 1.3,
    };
    let bounds = among.map(|(to, corner)| {
        let at = |p: Vec3| to.of(p.as_dvec3()).as_vec3();
        for p in tris.iter_mut().flatten() {
            *p = at(*p);
        }
        for (_, link) in &mut links {
            (link.start, link.end) = (at(link.start), at(link.end));
        }
        let (lo, hi) = (tris.iter().flatten())
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |a, p| {
                (a.0.min(*p), a.1.max(*p))
            });
        let tile = f64::from(CELL) * f64::from(params.tile_size);
        let from = |lo: f32, corner: f64| corner + ((f64::from(lo) - corner) / tile).floor() * tile;
        // Its foundations can reach below the ground they stand in.
        let lo = DVec3::new(
            from(lo.x, corner.x),
            corner.y.min(lo.y.into()),
            from(lo.z, corner.z),
        );
        (lo.as_vec3(), hi)
    });
    let grid = og_ai::nav::bake::bake(&tris, &params, bounds)?;
    Ok(NavMesh::build_with_areas(grid, Vec::new()).with_links(links))
}

/// Where people stand in a place, as og.Spot rows, and that one can walk
/// there.
struct Spots {
    rows: Vec<Value>,
    reach: navmesh::Reach,
}

/// What one does at the things of `made`, a spot each by its name, and that
/// one can walk there.
fn stations(kit: &Kit, made: &b::Built) -> (Vec<(String, Value)>, Vec<navmesh::Goal>) {
    let (mut rows, mut goals) = (Vec::new(), Vec::new());
    for (name, thing, p) in numbered(things(kit, made).map(|(p, t)| (t, p))) {
        let turn = DQuat::from_rotation_y(p.yaw);
        for (n, u) in thing.uses.iter().enumerate() {
            let stands = p.position + turn * DVec3::new(u.at[0], 0.0, u.at[1]);
            // A seat is walked up to, a spot before a thing stood on.
            let slack = if u.does.r#use == "sit" { 0.7 } else { 0.25 };
            goals.push(navmesh::Goal {
                what: format!("where one can {} at {name}", u.does.r#use),
                at: vec![stands.as_vec3()],
                slack,
            });
            rows.push((
                match n {
                    0 => name.clone(),
                    n => format!("{name}-{}", n + 1),
                },
                json!({
                    "kind": u.does.kind, "role": u.does.role, "use": u.does.r#use, "position": stands.to_array(),
                    "yaw": p.yaw + u.turn, "sheltered": true,
                }),
            ));
        }
    }
    (rows, goals)
}

fn spots(
    w: &Wanted,
    kit: &Kit,
    desc: &b::Building,
    made: &b::Built,
    house: &str,
) -> Result<Spots, String> {
    let leaves = leaves(made);
    let front = (leaves.iter().position(|(d, _)| d.rooms[1] == b::OUTSIDE))
        .ok_or("no front door fits its front")?;
    let (mut goals, mut rows) = (Vec::new(), Vec::new());
    let mut spot = |id: String, mut values: Value| {
        let own = values.as_object_mut().expect("a spot's fields");
        own.insert("building".into(), json!(house));
        own.insert("door".into(), json!(format!("{house}/door-{front}")));
        own.insert("link".into(), json!(front + 1));
        rows.push(json!({"id": id, "values": values}));
    };
    let leaf = leaves[front].1;
    let out = DQuat::from_rotation_y(leaf.yaw) * DVec3::Z;
    let start = (leaves[front].0.position + out * START).with_y(0.0);
    spot(
        "start".into(),
        json!({"kind": "start", "position": start.to_array(), "yaw": leaf.yaw + std::f64::consts::PI, "capacity": 1}),
    );
    let (stations, reached) = stations(kit, made);
    goals.extend(reached);
    for (id, values) in stations {
        spot(id, values);
    }
    for r in &made.rooms {
        let purpose = named(w.purpose(r));
        let (lo, hi) = (r.polygon.iter()).fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |a, p| {
            (a.0.min(*p), a.1.max(*p))
        });
        let (mid, size) = ((lo + hi) / 2.0, hi - lo);
        // Anywhere in it clear of its walls and of what stands there.
        let free = |p: DVec2| {
            inside(&r.polygon, p, BODY)
                && things(kit, made).all(|(at, thing)| {
                    let q = DQuat::from_rotation_y(-at.yaw)
                        * (DVec3::new(p.x, at.position.y, p.y) - at.position);
                    !thing.solid
                        || at.storey != r.storey
                        || q.x.abs() > thing.made.size.x / 2.0 + BODY
                        || q.z.abs() > thing.made.size.z / 2.0 + BODY
                })
        };
        const STEP: f64 = 0.5;
        let at = (0..=(size.x / STEP) as usize)
            .flat_map(|i| (0..=(size.y / STEP) as usize).map(move |j| (i, j)))
            .map(|(i, j)| lo + DVec2::new(i as f64, j as f64) * STEP)
            .filter(|p| free(*p))
            .map(|p| DVec3::new(p.x, r.floor, p.y).as_vec3())
            .collect();
        goals.push(navmesh::Goal {
            what: format!("the {purpose} (room {} of storey {})", r.room, r.storey),
            at,
            slack: 0.25,
        });
        let height = desc.storeys[r.storey as usize].height;
        spot(
            format!("room-{}-{}", r.storey, r.room),
            json!({
                "kind": "room", "role": purpose, "position": [mid.x, r.floor, mid.y],
                "size": [size.x, height, size.y], "capacity": 1, "sheltered": true,
            }),
        );
    }
    let start = start.as_vec3();
    Ok(Spots {
        rows,
        reach: navmesh::Reach { start, goals },
    })
}

/// Things and what goes with each, each by its name and number: `table-2`.
fn numbered<'a, T>(all: impl Iterator<Item = (&'a Thing, T)>) -> Vec<(String, &'a Thing, T)> {
    let mut counts = BTreeMap::new();
    all.map(|(thing, with)| {
        let n = counts.entry(thing.name).or_insert(0);
        *n += 1;
        (format!("{}-{n}", thing.name), thing, with)
    })
    .collect()
}

/// The building of `w` that can be played, as [`settle`]; one whose storeys
/// no one `asked` for loses them when their stairs find no place, and says so.
/// It is laid out and walked as life has it, then drawn in `form`.
fn settle_down(
    w: &mut Wanted,
    kit: &Kit,
    seed: u32,
    house: &str,
    asked: bool,
    among: Option<Among>,
    form: Form,
) -> Result<(Settled, Option<String>), String> {
    let mut settled = settle(w, kit, seed, house, among);
    let mut warning = None;
    while let Err(why) = &settled
        && !asked
        && w.storeys > 1
    {
        w.storeys -= 1;
        warning = Some(format!(
            "it stands {} storeys high, not more: {why}",
            w.storeys
        ));
        settled = settle(w, kit, seed, house, among).map_err(|_| why.clone());
    }
    let (mut desc, mut made, spots) = settled?;
    if !form.is_life() {
        desc.form = form;
        made = b::build(&desc)?;
    }
    Ok(((desc, made, spots), warning))
}

/// Puts a place's entities together, with their models.
struct Stand<'a> {
    rel: &'a str,
    /// The author's models in place of its own things.
    own: &'a BTreeMap<String, ContentRef>,
    materials: &'a [Material],
    raiser: Raiser<'a>,
    props: BTreeMap<String, Value>,
    /// Whether its fires burn.
    lit: bool,
    /// Whether it has any.
    fires: bool,
}

impl<'a> Stand<'a> {
    fn new(rel: &'a str, d: &'a PlaceInput, materials: &'a [Material]) -> Self {
        Stand {
            rel,
            own: &d.models,
            materials,
            raiser: Raiser::new(materials, rel),
            props: BTreeMap::new(),
            lit: lit(d),
            fires: false,
        }
    }

    /// The model `id` of `mesh`, in what `seed` draws for `label`.
    fn model(&mut self, id: &str, label: &str, mesh: &Mesh, seed: u64) -> Result<(), String> {
        let mut acc = build::Acc::new();
        let look = self.raiser.library.draw(label, seed, "it")?;
        build::add_mesh(&mut acc, &look, mesh, DVec3::ZERO);
        let glb = model_glb(&acc, self.materials, self.rel.matches('/').count(), 0)?;
        self.raiser.models.push((id.into(), glb));
        Ok(())
    }

    /// Level ground of `size`, its top's middle at `at` and drawn `under`
    /// metres lower.
    fn ground(
        &mut self,
        (at, size): (DVec3, DVec3),
        under: f64,
        seed: u64,
    ) -> Result<Value, String> {
        let mut mesh = Mesh::default();
        let middle = DVec3::Y * (-size.y / 2.0 - under);
        kit::cuboid(&mut mesh, middle, size / 2.0);
        let id = format!("{}#ground", self.rel);
        self.model(&id, "ground", &mesh, seed)?;
        Ok(json!({
            "name": format!("{}/ground", self.rel),
            "model": {"$ogRef": id},
            "static": true,
            "components": {
                "og.Transform": {"position": at.as_vec3().to_array()},
                "og.Collider": {"shape": "box", "size": size.to_array(), "offset": [0.0, -size.y / 2.0, 0.0]},
            },
        }))
    }

    /// A building as entity `house`, its models under `id`, about its own
    /// middle; and what stands in its rooms, in its frame, named `within`.
    fn building(
        &mut self,
        [id, house, within]: [&str; 3],
        (w, kit): (&Wanted, &Kit),
        (desc, made): (&b::Building, &b::Built),
    ) -> Result<(Value, Vec<Value>), String> {
        let at = DVec3::new(0.0, made.floor, 0.0);
        let (mut entity, _) = self.raiser.entity(desc, made, id, house, at, "it")?;
        // Its inner doors stand open; all are on its navmesh, whatever else
        // it is baked in.
        let children = entity["children"].as_array_mut().expect("its parts");
        let swung = (children.iter_mut())
            .filter_map(|c| c["components"].get_mut("og.Door"))
            .map(|door| door.as_object_mut().expect("a door"));
        for (door, (d, _)) in swung.zip(leaves(made)) {
            door.insert("open".into(), json!(d.rooms[1] != b::OUTSIDE));
            door.insert(
                "mesh".into(),
                json!({"$ogRef": format!("{}#nav", self.rel)}),
            );
        }
        let mut inside = Vec::new();
        if w.beams() > 0.0 {
            for (storey, mesh) in dress::beams(w, kit, made, desc.form) {
                let own = format!("{id}#beams-{storey}");
                self.model(&own, "frame", &mesh, desc.seed)?;
                inside.push(json!({
                    "name": format!("{within}/beams-{storey}"),
                    "model": {"$ogRef": own},
                    "static": true,
                    "components": {"og.Transform": {}},
                }));
            }
        }
        inside.extend(self.standing(within, w.density, kit, made, desc.seed));
        Ok((entity, inside))
    }

    /// What stands in the rooms of `made` and, as `density` has it, lies about
    /// there, each named `within`.
    fn standing(
        &mut self,
        within: &str,
        density: f64,
        kit: &Kit,
        made: &b::Built,
        seed: u64,
    ) -> Vec<Value> {
        let standing = things(kit, made).map(|(p, t)| (t, (p.position, p.yaw)));
        let lying = dress::lay(density, kit, made, seed);
        let lying = lying.iter().map(|l| (&kit.0[l.kind], (l.position, l.yaw)));
        (numbered(standing.chain(lying)).into_iter())
            .map(|(name, thing, (position, yaw))| {
                self.thing(&format!("{within}/{name}"), thing, position, yaw)
            })
            .collect()
    }

    /// A thing's entity `name`: its model and lights, its colliders where it
    /// is in a body's way, and what opens as og.Door children.
    fn thing(&mut self, name: &str, thing: &Thing, position: DVec3, yaw: f64) -> Value {
        let own = self.own.get(thing.name).map(|m| m.id.as_str());
        self.fires |= thing.fire().is_some();
        let lit = self.lit;
        entity_of(
            self.rel,
            name,
            thing,
            position,
            yaw,
            (own, lit),
            &mut self.props,
        )
    }

    /// The place, its spots `rows` and what one must be able to walk to.
    fn finish(
        self,
        entities: Vec<Value>,
        Spots { rows, reach }: Spots,
        warnings: Vec<String>,
    ) -> Result<Output, String> {
        Ok(Output {
            scene: scene_of(entities)?,
            scenes: Vec::new(),
            streets: Vec::new(),
            warnings,
            models: self.raiser.models,
            fires: self.fires,
            props: self.props.into_iter().collect(),
            nav: json!({
                "scene": {"$ogRef": self.rel}, "agents": [{"radius": RADIUS, "climb": CLIMB}],
                "cellSize": CELL, "cellHeight": CELL, "tileSize": 128,
            }),
            reach,
            spots: json!({ "record": "og.Spot", "rows": rows }),
            instances: None,
        })
    }
}

fn scene_of(entities: Vec<Value>) -> Result<SceneInput, String> {
    serde_json::from_value(json!({ "entities": entities })).map_err(|e| format!("its scene: {e}"))
}

/// Err: `d` has a model for a thing no place holds.
fn known(d: &PlaceInput) -> Result<(), String> {
    if let Some(name) = (d.models.keys()).find(|n| !kit::names().any(|k| k == *n)) {
        let all: Vec<&str> = kit::names().collect();
        return Err(format!(
            "models: nothing in it is called `{name}`; it holds {}",
            all.join(", ")
        ));
    }
    Ok(())
}

/// Builds all but a village and wild land; `relief`: the ground its terrain
/// leaves a castle that names one.
pub(super) fn build(
    rel: &str,
    d: &PlaceInput,
    materials: &[Material],
    relief: Option<&terrain::Relief>,
    form: Form,
) -> Result<Output, String> {
    known(d)?;
    if d.land.is_some() {
        return Err("land: only a desert has one".into());
    }
    if d.r#use == Use::Castle {
        return rampart::build(rel, d, materials, relief, form);
    }
    if (d.plan.as_ref()).is_some_and(|p| p.terrain.is_some() || p.at.is_some()) {
        return Err("plan.terrain: only a village or a castle lies on one".into());
    }
    if d.r#use == Use::Dungeon {
        return hewn::build(rel, d, materials, form);
    }
    let Some((usual, ..)) = uses::usual(d.r#use) else {
        return town::build(rel, d, materials, form);
    };
    if d.plan.is_some() {
        return Err("plan: only a street, a village, a dungeon or a castle has one".into());
    }
    let one = Building {
        r#use: d.r#use,
        share: None,
        size: d.size,
        storeys: d.storeys,
        rooms: d.rooms.clone(),
        make: d.make,
        density: d.density,
    };
    let mut w = uses::wanted(&one, d.size.unwrap_or(usual), [YARD; 2], Look::default());
    let seed = d.seed.unwrap_or(0);
    let kit = Kit::new(w.make, seed, w.density, lit(d), "")?;
    let house = format!("{rel}/building");
    let ((desc, made, spots), warning) =
        settle_down(&mut w, &kit, seed, &house, d.storeys.is_some(), None, form)?;
    let mut stand = Stand::new(rel, d, materials);
    let id = format!("{rel}#building");
    let (entity, inside) = stand.building([&id, &house, rel], (&w, &kit), (&desc, &made))?;
    let mut entities = vec![stand.ground(slab(&w), 0.0, desc.seed)?, entity];
    entities.extend(inside);
    stand.finish(entities, spots, warning.into_iter().collect())
}

/// [`Stand::thing`]: `own` is the author's model in its place; the models it
/// wants of its own go into `props`. Its fire is its child `fire`, which waits
/// to be lit unless `lit`.
fn entity_of(
    rel: &str,
    name: &str,
    thing: &Thing,
    position: DVec3,
    yaw: f64,
    (own, lit): (Option<&str>, bool),
    props: &mut BTreeMap<String, Value>,
) -> Value {
    let made = &thing.made;
    let mut wear = |piece: Option<&str>, turned: DQuat| {
        let id = match piece {
            None | Some("still") => format!("{rel}#{}", thing.model),
            Some(piece) => format!("{rel}#{}-{piece}", thing.model),
        };
        (props.entry(id.clone())).or_insert_with(|| thing.input(piece, turned));
        id
    };
    let solids = |on: Option<usize>| {
        (made.solids.iter())
            .filter(move |s| thing.solid && s.on == on)
            .map(|s| &s.collider)
    };
    let mut children = Vec::new();
    for (n, c) in solids(None).enumerate() {
        children.push(json!({
            "name": format!("{name}/solid-{n}"),
            "components": {"og.Transform": {}, "og.Collider": collider(c, DVec3::ZERO, DQuat::IDENTITY)},
        }));
    }
    let fire = thing.fire();
    if let Some(f) = fire {
        let scale = (f.size.x / FIRE[0]).min(f.size.y / FIRE[1]);
        let mut burns = json!({
            "asset": {"$ogRef": format!("{rel}#fire")}, "scale": scale,
            "seed": og_core::hash::hash_bytes(name.as_bytes()) as u32,
        });
        if lit {
            burns["startTick"] = json!(0);
        }
        children.push(json!({
            "name": format!("{name}/fire"),
            "components": {"og.Transform": {"position": f.position.to_array()}, "og.Vfx": burns},
        }));
    }
    // What lights a room casts shadows; a flame by a wall or on a table lights
    // what is round it, and the mantel under one shuts nothing off.
    let wide = thing.solid || matches!(thing.name, "chandelier" | "corona" | "pendant" | "torch");
    let lights = match fire {
        Some(_) => Vec::new(),
        None => crate::cook::model_text::prop_lights(made),
    };
    for (n, l) in lights.iter().enumerate() {
        children.push(json!({
            "name": format!("{name}/light-{n}"),
            "components": {
                "og.Transform": {"position": l.position.to_array()},
                "og.PointLight": {
                    "color": l.color.to_array(), "intensity": l.intensity * LIT,
                    // A torch has a chamber to itself, and lights its middle.
                    "distance": match thing.name {
                        "torch" => 1.6 * l.range * LIT.sqrt(),
                        _ if wide => l.range * LIT.sqrt(),
                        _ => l.range,
                    },
                    "radius": 0.04, "castShadow": wide,
                },
            },
        }));
    }
    // A sign only sways.
    let moves = match own.is_some() || thing.name == "sign" {
        true => &[][..],
        false => &made.moves,
    };
    for (i, m) in moves.iter().enumerate() {
        // A door turns about its own +y and slides along its own +z.
        let (frame, how, by) = if m.slide {
            (DQuat::from_rotation_arc(DVec3::Z, m.axis), "slide", m.reach)
        } else if m.axis.y.abs() > 0.999 {
            (DQuat::IDENTITY, "swing", m.reach * m.axis.y.signum())
        } else {
            (DQuat::from_rotation_arc(DVec3::Y, m.axis), "swing", m.reach)
        };
        let back = frame.inverse();
        let mut components = json!({
            "og.Transform": {"position": m.pivot.to_array(), "quaternion": frame.to_array()},
            "og.Interactable": {},
            "og.Door": {how: by},
        });
        if let Some(c) = solids(Some(i)).next() {
            components["og.RigidBody"] = json!({"kind": "kinematic"});
            components["og.Collider"] = collider(c, m.pivot, back);
        }
        children.push(json!({
            "name": format!("{name}/{}", m.name),
            "model": {"$ogRef": wear(Some(&m.name), back)},
            "components": components,
        }));
    }
    let model = match own {
        Some(own) => own.to_string(),
        None if moves.is_empty() => wear(None, DQuat::IDENTITY),
        None => wear(Some("still"), DQuat::IDENTITY),
    };
    let mut components = json!({"og.Transform": {
        "position": position.as_vec3().to_array(),
        "quaternion": DQuat::from_rotation_y(yaw).as_quat().to_array(),
    }});
    // A lamp's light is inside it, and is not to be shut in.
    if !made.lamps.is_empty() && !thing.solid {
        components["og.Model"] = json!({"castShadow": false});
    }
    json!({
        "name": name,
        "model": {"$ogRef": model},
        "static": true,
        "components": components,
        "children": children,
    })
}

/// A prop's solid as an og.Collider in the frame at `origin` turned `back`
/// from the prop's own.
fn collider(c: &prop::Collider, origin: DVec3, back: DQuat) -> Value {
    let mut out = match c.shape {
        prop::Shape::Box(size) => json!({"shape": "box", "size": size.to_array()}),
        prop::Shape::Cylinder(r, h) => json!({"shape": "cylinder", "radius": r, "height": h}),
    };
    out["offset"] = json!((back * (c.position - origin)).to_array());
    out["quaternion"] = json!((back * c.rotation).to_array());
    out
}
