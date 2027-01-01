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
    Building, Built, FacadePart, FacadeUse, Facing, Foundation, Furnish, FurnishAt, Furniture,
    Interior, Level, Opening, Piece, Roof, RoofKind, Satellite, Side, Sides, Size, Spiral, Stairs,
    Steps, Stonework, Storey, Turn, Unfit, build,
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
        faces: Vec::new(),
        joined: Vec::new(),
        seed: 3,
        form: og_core::form::Form::LIFE,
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
                rooms: Vec::new(),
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
                form: og_core::form::Form::LIFE,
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
            chimneys: None,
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
        open: false,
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
            open: false,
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
            open: false,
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
        ("an inn's bedrooms over its taproom", {
            let mut b = building(house(14.0, 10.0), false, &[3.0, 1.0], stairs(None));
            b.storeys[1].rooms = vec![1.0; 4];
            b.storeys[2].rooms = vec![1.0, 1.5, 1.0];
            b
        }),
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
        let each = desc.storeys.iter().map(|s| match s.rooms.len() {
            0 => rooms,
            own => own,
        });
        assert_eq!(built.rooms.len(), each.sum::<usize>());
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
        open: false,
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

/// Furniture of `kind`, `size` across, along its facing and high, its foot
/// `up` over the floor, with `front` free before it.
fn thing(kind: u32, [width, depth, height]: [f64; 3], up: f64, front: f64) -> Furniture {
    Furniture {
        pieces: vec![(kind, 1.0)],
        width,
        depth,
        height,
        up,
        front,
    }
}

/// A wardrobe, a bed, a desk with its chair, a shelf over whatever stands
/// below it, and lamps.
fn things() -> [Furniture; 6] {
    [
        thing(10, [1.2, 0.6, 2.0], 0.0, 0.7),
        thing(11, [1.6, 2.0, 0.6], 0.0, 0.5),
        thing(12, [1.4, 0.7, 0.75], 0.0, 0.6),
        thing(13, [0.5, 0.5, 0.9], 0.0, 0.0),
        thing(14, [1.0, 0.3, 0.3], 2.2, 0.0),
        thing(15, [0.4, 0.4, 0.5], 0.1, 0.0),
    ]
}

/// The corners in x and z of what is `size` across and along its facing,
/// `ahead` of the middle of `p`.
fn plan(p: &Piece, size: [f64; 2], ahead: f64) -> [DVec2; 4] {
    let (s, c) = double::sin_cos(p.yaw);
    let (f, side) = (DVec2::new(s, c), DVec2::new(c, -s));
    let mid = DVec2::new(p.position.x, p.position.z) + f * ahead;
    [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
        .map(|(x, z)| mid + side * (x * size[0]) + f * (z * size[1]))
}

/// How deep two rectangles lie in each other.
fn depth(a: &[DVec2; 4], b: &[DVec2; 4]) -> f64 {
    let axes = [a[1] - a[0], a[3] - a[0], b[1] - b[0], b[3] - b[0]];
    let span = |q: &[DVec2; 4], n: DVec2| {
        q.map(|p| p.dot(n))
            .into_iter()
            .fold([f64::MAX, f64::MIN], |[l, h], x| [l.min(x), h.max(x)])
    };
    (axes.into_iter().map(DVec2::normalize))
        .map(|n| {
            let ([a0, a1], [b0, b1]) = (span(a, n), span(b, n));
            a1.min(b1) - a0.max(b0)
        })
        .fold(f64::MAX, f64::min)
}

#[test]
fn furniture_opens_and_leaves_a_way_to_every_door_and_to_itself() {
    let [wardrobe, bed, desk, chair, shelf, lamp] = things();
    let rule = |at, main: Furniture, satellites, count, clear| Furnish {
        roles: Vec::new(),
        rooms: Vec::new(),
        from: 0,
        to: 9,
        at,
        main,
        satellites,
        count,
        clear,
    };
    let seat = Satellite {
        piece: chair,
        side: Side::Front,
        facing: Facing::Toward,
        offset: 0.0,
        gap: 0.05,
    };
    let rules = vec![
        rule(FurnishAt::Wall, bed, Vec::new(), 1, 0.05),
        rule(FurnishAt::Wall, wardrobe, Vec::new(), 2, 0.05),
        rule(FurnishAt::Wall, desk, vec![seat], 2, 0.05),
        rule(FurnishAt::Wall, shelf, Vec::new(), 3, 0.05),
        rule(FurnishAt::Ceiling, lamp, Vec::new(), 2, 0.3),
    ];
    let box_of = |w: f64, d: f64| vec![(-w, d), (w, d), (w, -d), (-w, -d)];
    let ell = vec![
        (-5.0, 4.5),
        (5.0, 4.5),
        (5.0, 0.0),
        (0.5, 0.0),
        (0.5, -4.5),
        (-5.0, -4.5),
    ];
    let start = Vec3::new(0.0, 0.0, 7.0);
    let mut stood = [0; 6];
    let mut over = 0;
    for (footprint, seeds) in [(box_of(4.0, 3.5), 0..3), (ell, 0..3)] {
        for seed in seeds {
            let corners = footprint.iter().map(|(x, z)| DVec2::new(*x, *z)).collect();
            let mut desc = building(corners, false, &[2.0, 1.5, 1.0], stairs(None));
            desc.seed = seed;
            desc.interior.as_mut().unwrap().furnish = rules.clone();
            let built = match build(&desc) {
                Ok(b) => b,
                Err(e) => panic!("seed {seed}: {e}"),
            };
            let of = |p: &Piece| things()[p.kind as usize - 10].clone();
            let pieces: Vec<&Piece> = built.pieces.iter().filter(|p| p.kind >= 10).collect();
            // What stands, with every piece as a box.
            let mut m = solid(&built);
            for p in &pieces {
                let f = of(p);
                stood[p.kind as usize - 10] += 1;
                let floor = built
                    .rooms
                    .iter()
                    .find(|r| r.storey == p.storey)
                    .unwrap()
                    .floor;
                let foot = p.position.y - if p.kind == 15 { f.height } else { 0.0 };
                match p.kind {
                    // Under the ceiling: a storey of 3.2 m less the next's slab.
                    15 => assert!(foot + f.height - floor > 2.85, "a lamp at {foot}"),
                    14 => assert!((foot - floor - 2.2).abs() < 1e-6),
                    _ => assert!((foot - floor).abs() < 1e-6),
                }
                let q = plan(p, [f.width, f.depth], 0.0);
                let first = m.positions.len() as u32;
                for y in [foot, foot + f.height] {
                    m.positions
                        .extend(q.map(|c| Vec3::new(c.x as f32, y as f32, c.y as f32)));
                }
                let sides = (0..4).flat_map(|i| {
                    let j = (i + 1) % 4;
                    [[i, j, j + 4], [i, j + 4, i + 4]]
                });
                m.indices.extend(
                    (sides.chain([[4, 5, 6], [4, 6, 7]])).map(|t| t.map(|i: u32| first + i)),
                );
            }
            let mesh = navmesh(&m, 0.05, 0.25);
            for (i, p) in pieces.iter().enumerate() {
                let f = of(p);
                let body = plan(p, [f.width, f.depth], 0.0);
                // Doors, as deep as they are wide.
                for d in built
                    .doors
                    .iter()
                    .filter(|d| d.storey == p.storey && p.kind < 14)
                {
                    let at = DVec2::new(d.position.x, d.position.z);
                    let near = body.iter().map(|c| c.distance(at)).fold(f64::MAX, f64::min);
                    assert!(near > d.width / 2.0, "{} before a door", p.kind);
                }
                let front = plan(p, [f.width, f.front], (f.depth + f.front) / 2.0);
                for (j, o) in pieces.iter().enumerate().filter(|(j, _)| *j != i) {
                    let g = of(o);
                    if o.storey != p.storey {
                        continue;
                    }
                    let other = plan(o, [g.width, g.depth], 0.0);
                    let tall = |k: u32| k >= 14;
                    if depth(&body, &other) > 1e-3 {
                        assert!(tall(p.kind) != tall(o.kind), "{} in {}", p.kind, o.kind);
                        over += 1;
                    }
                    let own = p.kind == 12 && o.kind == 13 && j == i + 1;
                    assert!(
                        f.front == 0.0 || own || tall(o.kind) || depth(&front, &other) < 1e-3,
                        "{} opens into {}",
                        p.kind,
                        o.kind
                    );
                }
                if f.front > 0.0 {
                    let to = |s: f64| {
                        let q = plan(p, [f.width * s, 0.0], f.depth / 2.0 + 0.35)[1];
                        Vec3::new(q.x as f32, p.position.y as f32, q.y as f32)
                    };
                    let reach = Vec3::new(0.15, 0.3, 0.15);
                    let there = (-9..=9).any(|k| {
                        (mesh.find_path(start, to(f64::from(k) / 10.0), reach))
                            .is_some_and(|w| w.complete)
                    });
                    assert!(
                        there,
                        "seed {seed}: no way to {} at {} in storey {}",
                        p.kind, p.position, p.storey
                    );
                }
            }
            // What found no place is told, rule by rule.
            for (storey, (i, rule)) in
                (0..3).flat_map(|k| rules.iter().enumerate().map(move |r| (k, r)))
            {
                let main = rule.main.pieces[0].0;
                let of = |at: u32| at == storey;
                let there = (pieces.iter().filter(|p| of(p.storey) && p.kind == main)).count();
                let short: u32 = (built.unplaced.iter())
                    .filter(|u| of(u.storey) && u.rule == i as u32)
                    .map(|u| u.groups)
                    .sum();
                let rooms = built.rooms.iter().filter(|r| of(r.storey)).count();
                assert_eq!(there + short as usize, rooms * rule.count as usize);
            }
            for d in &built.doors {
                let at = Vec3::new(
                    d.position.x as f32,
                    d.position.y as f32,
                    d.position.z as f32,
                );
                let way = mesh.find_path(start, at, Vec3::new(0.6, 0.3, 0.6));
                assert!(
                    way.is_some_and(|w| w.complete),
                    "seed {seed}: no way to the door at {at}"
                );
            }
        }
    }
    assert!(stood.iter().all(|n| *n > 6), "{stood:?}");
    assert!(over > 0);
}

#[test]
fn a_group_without_a_place_says_what_is_in_its_way() {
    let q = [(-3.0, 3.0), (3.0, 3.0), (3.0, -3.0), (-3.0, -3.0)];
    let q = q.map(|(x, z)| DVec2::new(x, z)).to_vec();
    let why = |mains: &[Furniture]| {
        let mut desc = building(q.clone(), false, &[1.0], None);
        desc.storeys.truncate(1);
        desc.interior.as_mut().unwrap().furnish = (mains.iter())
            .map(|main| Furnish {
                roles: Vec::new(),
                rooms: Vec::new(),
                from: 0,
                to: 0,
                at: FurnishAt::Wall,
                main: main.clone(),
                satellites: Vec::new(),
                count: 1,
                clear: 0.1,
            })
            .collect();
        let built = build(&desc).unwrap();
        (built.unplaced.iter())
            .map(|u| (u.rule, u.storey, u.room, u.groups, u.why))
            .collect::<Vec<_>>()
    };
    let wide = |w, front| thing(1, [w, 0.6, 1.0], 0.0, front);
    assert_eq!(why(&[wide(5.0, 0.7)]), []);
    assert_eq!(why(&[wide(7.0, 0.0)]), [(0, 0, 0, 1, Unfit::Size)]);
    let tall = thing(1, [1.0, 0.6, 3.5], 0.0, 0.0);
    assert_eq!(why(&[tall]), [(0, 0, 0, 1, Unfit::Size)]);
    assert_eq!(why(&[wide(1.0, 5.5)]), [(0, 0, 0, 1, Unfit::Front)]);
    // One each side of the door's wall and the back take what there is.
    let full = [
        wide(5.0, 0.7),
        wide(5.0, 0.7),
        wide(5.0, 0.7),
        wide(5.0, 0.7),
    ];
    let left = why(&full);
    assert!(left.iter().any(|u| u.4 == Unfit::Group), "{left:?}");
}

/// A rule that names rooms furnishes those of its storeys and no others,
/// whatever roles the plan reads into them.
#[test]
fn a_rule_furnishes_the_rooms_it_names() {
    let q = [(-6.0, 5.0), (6.0, 5.0), (6.0, -5.0), (-6.0, -5.0)];
    let q = q.map(|(x, z)| DVec2::new(x, z)).to_vec();
    let mut desc = building(q, false, &[3.0, 1.0], stairs(None));
    desc.storeys.truncate(2);
    desc.storeys[1].rooms = vec![1.0; 4];
    desc.interior.as_mut().unwrap().furnish = vec![Furnish {
        roles: Vec::new(),
        rooms: vec![1, 3],
        from: 1,
        to: 1,
        at: FurnishAt::Wall,
        main: thing(1, [0.6, 0.4, 0.5], 0.0, 0.0),
        satellites: Vec::new(),
        count: 1,
        clear: 0.1,
    }];
    let built = build(&desc).unwrap();
    assert_eq!(built.unplaced, []);
    let mut held: Vec<(u32, u32)> = (built.pieces.iter().filter(|p| p.kind == 1))
        .map(|p| {
            let at = DVec2::new(p.position.x, p.position.z);
            let room = (built.rooms.iter())
                .find(|r| {
                    let n = r.polygon.len();
                    // Counter-clockwise from above, where z runs down.
                    r.storey == p.storey
                        && (0..n).all(|i| {
                            let e = r.polygon[(i + 1) % n] - r.polygon[i];
                            e.perp_dot(at - r.polygon[i]) < 0.0
                        })
                })
                .expect("it stands in a room");
            (room.storey, room.room)
        })
        .collect();
    held.sort_unstable();
    assert_eq!(held, [(1, 1), (1, 3)]);
}

#[test]
fn a_count_past_what_fits_places_what_fits_and_tells_the_rest() {
    let q = [(-3.0, 3.0), (3.0, 3.0), (3.0, -3.0), (-3.0, -3.0)];
    let stood = |at| {
        let mut desc = building(
            q.map(|(x, z)| DVec2::new(x, z)).to_vec(),
            false,
            &[1.0],
            None,
        );
        desc.storeys.truncate(1);
        desc.interior.as_mut().unwrap().furnish = vec![Furnish {
            roles: Vec::new(),
            rooms: Vec::new(),
            from: 0,
            to: 0,
            at,
            main: thing(1, [0.4, 0.4, 0.5], 0.0, 0.0),
            satellites: Vec::new(),
            count: u32::MAX,
            clear: 0.0,
        }];
        let built = build(&desc).unwrap();
        let stood = built.pieces.iter().filter(|p| p.kind == 1).count() as u32;
        let [left] = built.unplaced[..] else {
            panic!("{:?}", built.unplaced)
        };
        assert_eq!(left.groups, u32::MAX - stood, "{at:?}");
        stood
    };
    // 5.4 m between the walls.
    assert_eq!(stood(FurnishAt::Ceiling), 13);
    for at in [FurnishAt::Wall, FurnishAt::Corner, FurnishAt::Middle] {
        assert!(stood(at) > 0, "{at:?}");
    }
}
