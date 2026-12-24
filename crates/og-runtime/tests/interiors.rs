//! A building's stairs and rooms are one layout to its collision, the
//! navmesh baked on that and whoever walks it: a character that follows the
//! mesh's path from before the front door reaches every room of every
//! storey, and back.

use og_ai::nav::bake::bake;
use og_ai::nav::{NavMesh, NavParams};
use og_core::glam::{DVec2, Vec2, Vec3};
use og_core::math::double;
use og_ecs::{World, WorldDesc};
use og_physics::{CharacterController, Collider, MeshDesc, Physics, Transform, install};
use og_shape::generators::building::{
    Building, Built, FacadePart, FacadeUse, Foundation, Interior, Level, Opening, Roof, RoofKind,
    Sides, Size, Spiral, Stairs, Steps, Stonework, Storey, Turn, build,
};
use og_shape::generators::masonry::Masonry;

/// Of the body, 5 cm less than the finest mesh keeps clear of walls.
const RADIUS: f32 = 0.25;

fn building(footprint: Vec<DVec2>, stone: bool, rooms: &[f64], stairs: Option<Stairs>) -> Building {
    let part = |size, length, opening| FacadePart {
        size,
        length,
        opening,
    };
    let door = |width, height| Opening {
        width,
        height,
        sill: 0.0,
        rise: 0.0,
        kind: 0,
        depth: 0.1,
        dressing: None,
    };
    Building {
        footprint,
        plot: Vec::new(),
        seed: 3,
        ground: None,
        foundation: Foundation {
            level: Level::Fixed,
            height: 0.0,
            plinth: 0.0,
            depth: 0.4,
        },
        storeys: [0.0, 0.2, 0.2]
            .map(|slab| Storey {
                height: 3.2,
                inset: 0.0,
                slab,
            })
            .to_vec(),
        wall: if stone { 0.9 } else { 0.3 },
        stonework: stone.then_some(Stonework {
            laid: Masonry {
                course: 0.4,
                length: 0.8,
                vary: 0.5,
                bed: 0.35,
                joint: 0.012,
                recess: 0.03,
                ease: 0.012,
                rough: 0.02,
                relief: 0.0,
                chip: 0.0,
                chip_size: 0.0,
                snap: 0.0,
                bite: 0.0,
                tone: 0.0,
                hue: 0.0,
                turn: 0.0,
            },
            ring: 0.4,
            ruin: None,
        }),
        openings: vec![door(1.4, 2.4), door(0.9, 2.1)],
        facades: vec![vec![
            part(Size::Fill, 1.0, None),
            part(Size::Abs, 2.0, Some(0)),
            part(Size::Fill, 1.0, None),
        ]],
        uses: vec![FacadeUse {
            facade: 0,
            from: 0,
            to: 0,
            sides: Sides::Front,
        }],
        roof: Roof {
            kind: RoofKind::Flat,
            angle: 0.0,
            upper: 0.0,
            rise: 0.0,
            overhang: 0.0,
            thickness: 0.2,
            parapet: 0.0,
            coping: 0.0,
        },
        interior: Some(Interior {
            rooms: rooms.to_vec(),
            partition: 0.12,
            door: 1,
            loops: 0.0,
            stairs,
            furnish: Vec::new(),
        }),
        steps: Steps {
            riser: 0.0,
            tread: 0.3,
            margin: 0.0,
        },
        corner: None,
        courses: Vec::new(),
        quoins: None,
    }
}

fn stairs(spiral: Option<Spiral>) -> Option<Stairs> {
    Some(Stairs {
        room: 0,
        width: 1.0,
        riser: 0.2,
        tread: 0.25,
        spiral,
    })
}

fn spiral(newel: f64, open: bool, turn: Turn) -> Option<Spiral> {
    Some(Spiral {
        newel,
        open,
        turn,
        thickness: 0.12,
        headroom: 1.95,
    })
}

/// A ring of 32 whose front faces +z.
fn ring() -> Vec<DVec2> {
    (0..32)
        .map(|i| {
            let a = std::f64::consts::TAU * (f64::from(i) - 0.5) / 32.0;
            DVec2::new(double::sin(a), double::cos(a)) * 3.6
        })
        .collect()
}

/// What stands: the building on a field.
fn solid(b: &Built) -> MeshDesc {
    let mut positions: Vec<Vec3> = b.collision.positions.iter().map(|p| (*p).into()).collect();
    let mut indices = b.collision.indices.as_chunks::<3>().0.to_vec();
    let first = positions.len() as u32;
    positions.extend(
        [(-14, -14), (-14, 14), (14, 14), (14, -14)]
            .map(|(x, z)| Vec3::new(x as f32, 0.0, z as f32)),
    );
    indices.extend([[0, 1, 2], [0, 2, 3]].map(|t| t.map(|i| first + i)));
    MeshDesc { positions, indices }
}

/// The navmesh of `m` for an agent of `radius`, by cells `cell` wide.
fn navmesh(m: &MeshDesc, cell: f32, radius: f32) -> NavMesh {
    let triangles: Vec<[Vec3; 3]> = (m.indices.iter())
        .map(|t| t.map(|i| m.positions[i as usize]))
        .collect();
    let params = NavParams {
        cell_size: cell,
        agent_radius: radius,
        ..NavParams::default()
    };
    NavMesh::build(bake(&triangles, &params, None).unwrap())
}

/// Walks a character along `path`; where it stops.
fn walk(m: &MeshDesc, path: &[Vec3]) -> Vec3 {
    let mut w = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 1,
    })
    .unwrap();
    w.register::<Transform>().unwrap();
    let physics = install(&mut w, Physics::default()).unwrap();
    physics.set_mesh(7, m.clone()).unwrap();
    w.spawn((Transform::at(Vec3::ZERO), Collider::trimesh(7)))
        .unwrap();
    // A capsule 1.8 m tall, its middle 0.9 m over its feet.
    let up = Vec3::Y * 0.9;
    let body = w
        .spawn((
            Transform::at(path[0] + up + Vec3::Y * 0.05),
            Collider::capsule(RADIUS, 1.8 - 2.0 * RADIUS),
            CharacterController::default(),
        ))
        .unwrap();
    let feet = |w: &World| w.get::<Transform>(body).unwrap().position - up;
    for to in &path[1..] {
        // As long again as the way there takes.
        let far = feet(&w).distance(*to);
        for _ in 0..(far / 1.5 * 60.0 * 2.0) as u32 + 30 {
            let d = *to - feet(&w);
            let flat = Vec2::new(d.x, d.z);
            if flat.length() < 0.05 {
                break;
            }
            let v = flat.normalize() * (flat.length() * 60.0).min(1.5);
            let mut c = w.get::<CharacterController>(body).unwrap();
            c.movement = Vec3::new(v.x, 0.0, v.y);
            w.insert(body, c).unwrap();
            w.step().unwrap();
        }
    }
    feet(&w)
}

#[test]
fn a_character_walks_the_navmesh_from_the_door_to_every_room_and_back() {
    let house = |w: f64, d: f64| {
        // Its front faces +z, as the ring's.
        [(-w, d), (w, d), (w, -d), (-w, -d)]
            .map(|(x, z)| DVec2::new(x, z) / 2.0)
            .to_vec()
    };
    let gentle = |riser| {
        Some(Stairs {
            room: 0,
            width: 1.0,
            riser,
            tread: 0.28,
            spiral: spiral(0.3, false, Turn::Either),
        })
    };
    let tall = |mut b: Building| {
        b.storeys.iter_mut().for_each(|s| s.height = 4.2);
        b
    };
    let one = [1.0];
    let three = [2.0, 1.5, 1.0];
    let open = |width| {
        Some(Stairs {
            room: 0,
            width,
            riser: 0.19,
            tread: 0.27,
            spiral: spiral(0.9, true, Turn::Either),
        })
    };
    let low = |w, d, width| {
        let mut b = building(house(w, d), false, &three, open(width));
        b.storeys.iter_mut().for_each(|s| s.height = 2.9);
        b
    };
    let cases = [
        (
            "a tower's post",
            building(
                ring(),
                true,
                &one,
                stairs(spiral(0.15, false, Turn::Either)),
            ),
        ),
        (
            "the API's defaults",
            building(ring(), true, &one, gentle(0.18)),
        ),
        (
            "more than a turn a storey",
            tall(building(ring(), true, &one, gentle(0.2))),
        ),
        (
            "round a tower's wall",
            building(
                ring(),
                true,
                &one,
                stairs(spiral(1.6, true, Turn::Counterclockwise)),
            ),
        ),
        (
            "a house's post",
            building(
                house(11.0, 9.0),
                false,
                &three,
                stairs(spiral(0.15, false, Turn::Clockwise)),
            ),
        ),
        (
            "a house's straight flights",
            building(house(11.0, 9.0), false, &three, stairs(None)),
        ),
        // Partitions stand close by both wells.
        ("a well as wide as its room", low(9.6, 8.32, 0.9)),
        ("a well by a door", low(11.2, 9.44, 1.2)),
    ];
    // As wide as a navmesh of the default settings needs: og.nav.bake's
    // and file.navmesh's.
    let wide = |stair, door: f64| {
        let mut b = building(house(16.0, 12.0), false, &three, stairs(None));
        b.interior.as_mut().unwrap().stairs.as_mut().unwrap().width = stair;
        b.openings.iter_mut().for_each(|o| o.width = door);
        b
    };
    let bake = NavParams::default();
    let coarse = [
        (
            "og.nav.bake's defaults",
            wide(1.75, 1.5),
            [bake.cell_size, bake.agent_radius],
        ),
        ("file.navmesh's defaults", wide(1.4, 1.2), [0.2, 0.4]),
    ];
    let cases = (cases.into_iter())
        .map(|(what, desc)| {
            let stairs = desc.interior.as_ref().unwrap().stairs.as_ref();
            // As fine as winding stairs need.
            let cell = if stairs.unwrap().spiral.is_some() {
                0.05
            } else {
                0.1
            };
            (what, desc, [cell, 0.3])
        })
        .chain(coarse);
    let start = Vec3::new(0.0, 0.0, 7.0);
    let reach = Vec3::new(0.15, 0.3, 0.15);
    for (what, desc, [cell, radius]) in cases {
        let built = build(&desc).unwrap_or_else(|e| panic!("{what}: {e}"));
        let ground = solid(&built);
        let mesh = navmesh(&ground, cell, radius);
        let rooms = desc.interior.as_ref().unwrap().rooms.len();
        assert_eq!(built.rooms.len(), 3 * rooms);
        for r in &built.rooms {
            let n = r.polygon.len() as f64;
            let mid = r.polygon.iter().copied().sum::<DVec2>() / n;
            // The floor between its middle and each corner that can be
            // stood on.
            let stands: Vec<Vec3> = (r.polygon.iter())
                .flat_map(|c| [0.2, 0.5, 0.8].map(|t| mid.lerp(*c, t)))
                .map(|p| Vec3::new(p.x as f32, r.floor as f32, p.y as f32))
                .filter(|p| mesh.nearest(*p, reach).is_some())
                .collect();
            assert!(stands.len() > 3, "{what}: room {} has no floor", r.room);
            let path = |to: &Vec3| mesh.find_path(start, *to, reach).unwrap();
            // A well may cut off the corner behind it, but no more.
            let missed: Vec<&Vec3> = stands.iter().filter(|p| !path(p).complete).collect();
            assert!(
                missed.len() < 2,
                "{what}: no way to {missed:?} in storey {}'s room {}",
                r.storey,
                r.room
            );
            let mut way = path(&stands[0]).points;
            assert!(way[way.len() - 1].distance(stands[0]) < 0.3);
            for _ in 0..2 {
                let got = walk(&ground, &way);
                let end = way[way.len() - 1];
                assert!(
                    got.distance(end) < 0.3,
                    "{what}: walking to room {} it stopped at {got}, not {end}",
                    r.room
                );
                way.reverse();
            }
        }
    }
}

/// A storey no stairs climb to is no place the mesh leads.
#[test]
fn no_path_leads_up_without_stairs() {
    let built = build(&building(ring(), true, &[1.0], None)).unwrap();
    let mesh = navmesh(&solid(&built), 0.1, 0.3);
    let reach = Vec3::new(0.3, 0.3, 0.3);
    let start = Vec3::new(0.0, 0.0, 7.0);
    let inside = mesh.find_path(start, Vec3::ZERO, reach).unwrap();
    assert!(inside.complete, "the door leads in");
    let up = mesh.find_path(start, Vec3::Y * 3.2, reach);
    assert!(!up.unwrap().complete);
}

#[test]
fn stairs_that_leave_a_room_no_way_in_are_refused() {
    let house = [(-4.0, 3.6), (4.0, 3.6), (4.0, -3.6), (-4.0, -3.6)]
        .map(|(x, z)| DVec2::new(x, z))
        .to_vec();
    let wide = Stairs {
        room: 0,
        width: 1.2,
        riser: 0.19,
        tread: 0.27,
        spiral: spiral(0.15, false, Turn::Either),
    };
    let mut b = building(house, false, &[2.0, 1.5, 1.0], Some(wide));
    b.storeys.iter_mut().for_each(|s| s.height = 4.2);
    let why = build(&b).unwrap_err();
    assert!(
        why.contains("storey 1: the stairs leave no way to room 0"),
        "{why}"
    );
}
