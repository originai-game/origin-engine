//! Places (`file.place`): one building to walk into and play in, from what
//! it is for. Each layer is one the engine already has: og-shape's
//! `building` lays out the rooms, doors, stairs and furniture ([`uses`] is
//! the desc of each use), [`Raiser`] stands it as a district stands its
//! own, the navmesh is `file.navmesh`'s bake of the scene this makes, and
//! the spots are a table of og.Spot. What this adds is what joins them:
//! the furniture's models, colliders and lights ([`kit`]), the ground
//! before the door, and the proof that it can be played.
//!
//! The front door's place and the seed are tried until every room holds
//! what it cannot do without and a body walks from `start` to every room
//! and spot; when no try does, the cook refuses the place naming what is
//! wrong. The navmesh's own bake proves the walk again, with whatever
//! models the author put in the furniture's place ([`navmesh::Reach`]).

mod kit;
mod spawns;
mod uses;

use super::buildings::{Raiser, model_glb};
use super::parse::Material;
use super::*;
use crate::cook::source_schemas::desc::Desc;
use crate::cook::source_schemas::world::{
    materials::MaterialsInput,
    place::{PlaceInput, Purpose},
    scene::SceneInput,
};
use glam::{DQuat, DVec2, DVec3, Vec3};
use kit::THINGS;
use og_ai::nav::{Link, LinkKind, NavMesh, NavParams};
use og_api::wire::BuildingDesc;
use og_shape::generators::Mesh;
use og_shape::generators::building as b;
use serde_json::{Value, json};
use uses::{Try, Wanted};

/// The body the navmesh is for, and its cells: a dressed door 0.95 m wide
/// and the narrow ends of winding steps need them this fine.
const RADIUS: f32 = 0.3;
const CELL: f32 = 0.05;
/// Metres of ground about the building.
const YARD: f64 = 6.0;
/// Metres before the front door one starts.
const START: f64 = 3.2;
/// Metres a body's middle keeps off a wall or a thing to stand by it.
const BODY: f64 = 0.35;

/// What a place expands to.
pub(super) struct Output {
    pub scene: SceneInput,
    pub models: Vec<(String, Vec<u8>)>,
    /// `#nav`'s input, and what its bake must reach.
    pub nav: Value,
    pub reach: navmesh::Reach,
    /// `#spots`' input.
    pub spots: Value,
}

/// The surfaces of a place that names no library.
pub(super) fn materials() -> Result<Vec<Material>, String> {
    let own: MaterialsInput =
        serde_json::from_str(include_str!("materials.json")).map_err(|e| e.to_string())?;
    crate::cook::materials::declaration(own)
}

fn named(purpose: Purpose) -> String {
    format!("{purpose:?}").to_lowercase()
}

/// The room `u` is in.
fn room<'a>(made: &'a b::Built, u: &b::Unplaced) -> &'a b::Room {
    let is = |r: &&b::Room| (r.storey, r.room) == (u.storey, u.room);
    made.rooms.iter().find(is).expect("a furnished room")
}

/// The building of `w` that can be played, `seed`'s first, and its spots.
fn settle(w: &Wanted, seed: u32, rel: &str) -> Result<(b::Building, b::Built, Spots), String> {
    /// Seeds tried with the door in each of its places.
    const SEEDS: u32 = 8;
    let mut nearest: Option<(usize, String)> = None;
    for winding in [false, true] {
        for n in 0..SEEDS * 3 {
            let t = Try {
                door: seed.wrapping_add(n) as usize % 3,
                seed: seed.wrapping_add((n / 3).wrapping_mul(0x9e37_79b9)),
                winding,
            };
            let (desc, rules) = uses::building(w, t);
            let desc: Desc<BuildingDesc> =
                serde_json::from_value(desc).map_err(|e| format!("its building: {e}"))?;
            let desc = og_generation::building_of(&desc.0)?;
            let (short, why) = match b::build(&desc) {
                Err(e) => (usize::MAX, e),
                Ok(made) => {
                    let lacks: Vec<String> = (made.unplaced.iter())
                        .filter(|u| {
                            let rule = &desc.interior.as_ref().expect("rooms").furnish;
                            rules[u.rule as usize] && u.groups >= rule[u.rule as usize].count
                        })
                        .map(|u| {
                            let rule =
                                &desc.interior.as_ref().expect("rooms").furnish[u.rule as usize];
                            format!(
                                "the {} (room {} of storey {}) has no place for its {}: {}",
                                named(w.purpose(room(&made, u))),
                                u.room,
                                u.storey,
                                THINGS[rule.main.pieces[0].0 as usize].name,
                                u.why
                            )
                        })
                        .collect();
                    if lacks.is_empty() {
                        let mut spots = spots(w, &desc, &made, rel)?;
                        let floor = floor(w, &made)?;
                        spawns::add(&mut spots, w, &desc, &made, &floor);
                        match spots.reach.check(&floor) {
                            Ok(()) => return Ok((desc, made, spots)),
                            Err(e) => (0, e),
                        }
                    } else {
                        (lacks.len(), lacks.join("; "))
                    }
                }
            };
            if nearest.as_ref().is_none_or(|(n, _)| short < *n) {
                nearest = Some((short, why));
            }
        }
    }
    let [wide, deep] = w.size;
    Err(format!(
        "{}; give it more than {wide} by {deep} m, fewer rooms, or a room it lacks space in a larger share",
        nearest.expect("tried").1
    ))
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

/// Its doors' leaves, each with its door, in the order [`Raiser`] stands
/// and links them.
fn leaves(made: &b::Built) -> Vec<(&b::Door, &b::Leaf)> {
    (made.doors.iter())
        .filter_map(|d| Some((d, d.leaf.as_ref()?)))
        .collect()
}

/// The pieces that are things of the kit; an opening's names none.
fn things(made: &b::Built) -> impl Iterator<Item = (&b::Piece, &'static kit::Thing)> {
    (made.pieces.iter()).filter_map(|p| Some((p, THINGS.get(p.kind as usize)?)))
}

/// The ground's size, 0.4 m thick.
fn slab(w: &Wanted) -> DVec3 {
    DVec3::new(w.size[0] + 2.0 * YARD, 0.4, w.size[1] + 2.0 * YARD)
}

/// The floors as the navmesh's bake will find them, to try a plan on.
fn floor(w: &Wanted, made: &b::Built) -> Result<NavMesh, String> {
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
        kit::cuboid(&mut m, middle, size / 2.0, false);
        m
    };
    let ground = slab(w);
    stand(
        &solid(ground, DVec3::Y * (-ground.y / 2.0)),
        DVec3::ZERO,
        0.0,
    );
    stand(&made.collision, DVec3::ZERO, 0.0);
    for (p, thing) in things(made) {
        for (_, mesh) in thing.meshes() {
            stand(&mesh, p.position, p.yaw);
        }
    }
    let mut links = Vec::new();
    for (i, (_, l)) in leaves(made).into_iter().enumerate() {
        let size = DVec3::new(l.width, l.height, l.thickness);
        stand(&solid(size, size.with_z(0.0) / 2.0), l.position, l.yaw);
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
        agent_radius: RADIUS,
        agent_height: 1.8,
        agent_climb: 0.4,
        max_slope: 45.0,
        tile_size: 128,
        max_error: 1.3,
    };
    let grid = og_ai::nav::bake::bake(&tris, &params, None)?;
    Ok(NavMesh::build_with_areas(grid, Vec::new()).with_links(links))
}

/// Where people stand in a place, as og.Spot rows, and that one can walk
/// there.
struct Spots {
    rows: Vec<Value>,
    reach: navmesh::Reach,
}

fn spots(w: &Wanted, desc: &b::Building, made: &b::Built, rel: &str) -> Result<Spots, String> {
    let house = format!("{rel}/building");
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
    for (name, p, thing) in numbered(made) {
        let turn = DQuat::from_rotation_y(p.yaw);
        for u in thing.uses {
            let stands = p.position + turn * DVec3::new(u.at[0], 0.0, u.at[1]);
            // A seat is walked up to, a spot before a thing stood on.
            let slack = if u.at == [0.0, 0.0] { 0.7 } else { 0.25 };
            goals.push(navmesh::Goal {
                what: format!("where one can {} at {name}", u.does),
                at: vec![stands.as_vec3()],
                slack,
            });
            spot(
                name.clone(),
                json!({
                    "kind": u.kind, "role": u.role, "use": u.does, "position": stands.to_array(),
                    "yaw": p.yaw + u.turn, "capacity": u.capacity, "sheltered": true,
                }),
            );
        }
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
                && things(made).all(|(at, thing)| {
                    let q = DQuat::from_rotation_y(-at.yaw)
                        * (DVec3::new(p.x, at.position.y, p.y) - at.position);
                    !thing.solid
                        || at.storey != r.storey
                        || q.x.abs() > thing.size[0] / 2.0 + BODY
                        || q.z.abs() > thing.size[1] / 2.0 + BODY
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

/// The things in it, each by its name and number: `table-2`.
fn numbered(made: &b::Built) -> Vec<(String, &b::Piece, &'static kit::Thing)> {
    let mut counts = vec![0; THINGS.len()];
    things(made)
        .map(|(p, thing)| {
            let n = &mut counts[p.kind as usize];
            *n += 1;
            (format!("{}-{n}", thing.name), p, thing)
        })
        .collect()
}

pub(super) fn build(rel: &str, d: &PlaceInput, materials: &[Material]) -> Result<Output, String> {
    if let Some(name) = d.models.keys().find(|n| kit::kind(n).is_none()) {
        let all: Vec<&str> = THINGS.iter().map(|t| t.name).collect();
        return Err(format!(
            "models: nothing in it is called `{name}`; it holds {}",
            all.join(", ")
        ));
    }
    let w = uses::wanted(d);
    let (desc, made, spots) = settle(&w, d.seed.unwrap_or(0), rel)?;
    let mut raiser = Raiser::new(materials, rel);
    let house = format!("{rel}/building");
    let at = DVec3::new(0.0, made.floor, 0.0);
    let id = format!("{rel}#building");
    let (mut entity, _) = raiser.entity(&desc, &made, &id, &house, at, "it")?;

    // Its doors stand open, are on its navmesh and turn as they are used:
    // an outer one into the building, an inner one into its second room.
    let children = entity["children"].as_array_mut().expect("its parts");
    let swung = (children.iter_mut())
        .filter_map(|c| c["components"].get_mut("og.Door"))
        .map(|door| door.as_object_mut().expect("a door"));
    for (door, (d, _)) in swung.zip(leaves(&made)) {
        let swing = if d.rooms[1] == b::OUTSIDE { 1.5 } else { -1.5 };
        door.insert("open".into(), json!(true));
        door.insert("swing".into(), json!(swing));
        door.insert("mesh".into(), json!({"$ogRef": format!("{rel}#nav")}));
    }

    let depth = rel.matches('/').count();
    let mut model = |id: String, parts: Vec<(&str, Mesh)>| {
        let mut acc = build::Acc::new();
        for (label, mesh) in parts {
            let look = raiser.library.draw(label, desc.seed, "it")?;
            build::add_mesh(&mut acc, &look, &mesh, DVec3::ZERO);
        }
        raiser.models.push((id, model_glb(&acc, materials, depth)?));
        Ok::<_, String>(())
    };
    let ground = slab(&w);
    let mut mesh = Mesh::default();
    kit::cuboid(&mut mesh, DVec3::Y * (-ground.y / 2.0), ground / 2.0, false);
    model(format!("{rel}#ground"), vec![("ground", mesh)])?;
    let mut entities = vec![
        json!({
            "name": format!("{rel}/ground"),
            "model": {"$ogRef": format!("{rel}#ground")},
            "static": true,
            "components": {
                "og.Transform": {},
                "og.Collider": {"shape": "box", "size": ground.to_array(), "offset": [0.0, -ground.y / 2.0, 0.0]},
            },
        }),
        entity,
    ];
    let mut made_of = BTreeSet::new();
    for (name, p, thing) in numbered(&made) {
        let asset = match d.models.get(thing.name) {
            Some(m) => m.id.clone(),
            None => {
                let own = format!("{rel}#{}", thing.name);
                if made_of.insert(thing.name) {
                    model(own.clone(), thing.meshes())?;
                }
                own
            }
        };
        let turn = DQuat::from_rotation_y(p.yaw).as_quat();
        let mut components = json!({"og.Transform": {
            "position": p.position.as_vec3().to_array(),
            "quaternion": turn.to_array(),
        }});
        let [wide, deep, high] = thing.size;
        if thing.solid {
            components["og.Collider"] = json!({"shape": "box", "size": [wide, high, deep], "offset": [0.0, high / 2.0, 0.0]});
        }
        // A lamp's light is inside it, and is not to be shut in.
        if thing.light.is_some() && !thing.solid {
            components["og.Model"] = json!({"castShadow": false});
        }
        let children: Vec<Value> = (thing.light.iter())
            .map(|l| {
                json!({
                    "name": format!("{rel}/{name}/light"),
                    "components": {
                        "og.Transform": {"position": [0.0, l.height, l.ahead]},
                        "og.PointLight": {
                            "color": l.color, "intensity": l.intensity, "distance": l.distance,
                            "radius": 0.06, "castShadow": true,
                        },
                    },
                })
            })
            .collect();
        entities.push(json!({
            "name": format!("{rel}/{name}"),
            "model": {"$ogRef": asset},
            "static": true,
            "components": components,
            "children": children,
        }));
    }

    let scene = serde_json::from_value(json!({ "entities": entities }))
        .map_err(|e| format!("its scene: {e}"))?;
    Ok(Output {
        scene,
        models: raiser.models,
        nav: json!({
            "scene": {"$ogRef": rel}, "agents": [{"radius": RADIUS}],
            "cellSize": CELL, "cellHeight": CELL, "tileSize": 128,
        }),
        reach: spots.reach,
        spots: json!({ "record": "og.Spot", "rows": spots.rows }),
    })
}
