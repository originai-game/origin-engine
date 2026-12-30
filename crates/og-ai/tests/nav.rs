//! og-ai's navigation through its public API: the og.nav agent system in a
//! world.
//!
//! Ways it could fail: two runs of a crowd differ, or a world restored from
//! a snapshot replays to a different world.

use og_ai::nav::{BLOCKED, Grid, Nav, NavAgent, NavDesc, Navs, Plane, STATUS_ARRIVED, install};
use og_core::glam::{Vec2, Vec3};
use og_ecs::{World, WorldDesc};
use std::sync::{Arc, Mutex};

fn xorshift(s: &mut u32) -> u32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    *s
}

fn maze(w: u32, h: u32, seed: u32, density: u32) -> Grid {
    let mut g = Grid::new(w, h, 1.0, Vec2::ZERO);
    let mut s = seed.max(1);
    for y in 0..h {
        for x in 0..w {
            if xorshift(&mut s) % 100 < density {
                g.set(x, y, BLOCKED);
            }
        }
    }
    g.set(0, 0, 1);
    g.set(w - 1, h - 1, 1);
    g
}

fn world_with(navs: Arc<Mutex<Navs>>, plane: Plane) -> World {
    let mut w = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 3,
    })
    .unwrap();
    install(
        &mut w,
        navs,
        NavDesc {
            plane,
            raycast: None,
            cells: None,
            plans_per_tick: og_ai::nav::PLANS_PER_TICK,
        },
    )
    .unwrap();
    w
}

#[test]
fn agents_turn_before_running_backwards_on_either_plane() {
    use og_ai::nav::system::Transform;
    for (plane, forward) in [(Plane::Xy, Vec3::X), (Plane::Xz, Vec3::Z)] {
        let mut navs = Navs::default();
        let nav = navs.insert(Nav::Grid(Grid::new(10, 10, 1.0, Vec2::ZERO)));
        let mut w = world_with(Arc::new(Mutex::new(navs)), plane);
        let position = plane.to_world(Vec2::splat(6.5), 0.0);
        let e = w
            .spawn((
                Transform {
                    position,
                    ..Default::default()
                },
                NavAgent {
                    nav,
                    target: position - forward * 5.0,
                    seeking: true,
                    face_movement: true,
                    turn_before_moving: true,
                    turn_speed: 6.0,
                    ..Default::default()
                },
            ))
            .unwrap();
        for _ in 0..12 {
            w.step().unwrap();
        }
        let t = w.get::<Transform>(e).unwrap();
        assert_eq!(t.position, position);
        assert!((t.quaternion * forward).dot(forward) < 0.5);
        for _ in 0..30 {
            w.step().unwrap();
        }
        let t = w.get::<Transform>(e).unwrap();
        assert!((t.position - position).dot(forward) < -0.5);
    }
}

/// One agent on an open 20 × 10 grid, walking 14 cells along a row to `target`.
fn walker(plane: Plane, stop_distance: f32, standoff: f32) -> (World, og_ecs::Entity, Vec3) {
    let mut navs = Navs::default();
    let nav = navs.insert(Nav::Grid(Grid::new(20, 10, 1.0, Vec2::ZERO)));
    let mut w = world_with(Arc::new(Mutex::new(navs)), plane);
    let target = plane.to_world(Vec2::new(16.5, 5.5), 0.0);
    let e = w
        .spawn((
            og_ai::nav::system::Transform {
                position: plane.to_world(Vec2::new(2.5, 5.5), 0.0),
                ..Default::default()
            },
            NavAgent {
                nav,
                target,
                seeking: true,
                speed: 3.0,
                stop_distance,
                standoff,
                ..Default::default()
            },
        ))
        .unwrap();
    (w, e, target)
}

/// Where the walker stands once it has arrived, as a distance from its target.
fn rest(w: &mut World, e: og_ecs::Entity, target: Vec3) -> f32 {
    for _ in 0..600 {
        w.step().unwrap();
    }
    assert_eq!(w.get::<NavAgent>(e).unwrap().status, STATUS_ARRIVED);
    let p = w.get::<og_ai::nav::system::Transform>(e).unwrap().position;
    p.distance(target)
}

#[test]
fn a_grid_agent_arrives_at_its_target_not_at_the_target_cell() {
    // The cell is 1 m wide; a re-plan from inside it must still walk the rest.
    let (mut w, e, target) = walker(Plane::Xy, 0.2, 0.0);
    let agent = w.get::<NavAgent>(e).unwrap();
    w.insert(
        e,
        NavAgent {
            repath_ticks: 1,
            ..agent
        },
    )
    .unwrap();
    let d = rest(&mut w, e, target);
    assert!(
        d <= 0.2,
        "it stopped {d} from a target it reaches within 0.2"
    );
}

#[test]
fn an_agent_comes_to_rest_its_standoff_short_of_the_target() {
    for plane in [Plane::Xy, Plane::Xz] {
        let (mut w, e, target) = walker(plane, 0.2, 3.0);
        // It stops inside stopDistance of the standoff, never past it.
        let d = rest(&mut w, e, target);
        assert!(d > 3.0 && d <= 3.2, "a 3 m standoff rests at {d}");
    }
}

#[test]
fn a_pushed_agent_slides_past_its_speed_and_a_held_one_does_not_steer() {
    use og_ai::nav::system::Transform;
    let mut w = world_with(Arc::new(Mutex::new(Navs::default())), Plane::Xz);
    let e = w
        .spawn((
            Transform::default(),
            NavAgent {
                target: Vec3::new(40.0, 0.0, 0.0),
                seeking: true,
                speed: 3.0,
                acceleration: 20.0,
                face_movement: true,
                ..Default::default()
            },
        ))
        .unwrap();
    for _ in 0..40 {
        w.step().unwrap();
    }
    let before = w.get::<Transform>(e).unwrap();
    let agent = w.get::<NavAgent>(e).unwrap();
    assert!((agent.velocity.x - 3.0).abs() < 1e-3, "at its speed");
    // Knocked back at three times its speed and held for 40 ticks.
    let tick = w.time().tick as u32;
    w.insert(
        e,
        NavAgent {
            push_velocity: Vec3::new(-9.0, 0.0, 0.0),
            held_until: tick + 40,
            ..agent
        },
    )
    .unwrap();
    for _ in 0..39 {
        w.step().unwrap();
    }
    let slid = w.get::<Transform>(e).unwrap();
    let agent = w.get::<NavAgent>(e).unwrap();
    // The push brakes over 9² / (2 · 20) ≈ 2.0 m while its own 3 m/s brakes
    // over 0.2 m forwards: capped at its speed it would not slide 0.3 m, and
    // steering on it would be 2 m ahead by now.
    let dx = slid.position.x - before.position.x;
    assert!(dx < -1.5 && dx > -2.1, "it slid {dx}");
    assert_eq!(agent.push_velocity, Vec3::ZERO);
    assert_eq!(agent.velocity, Vec3::ZERO);
    assert_eq!(
        slid.quaternion, before.quaternion,
        "it does not turn to its slide"
    );
    // The hold over, it walks on.
    for _ in 0..30 {
        w.step().unwrap();
    }
    assert!(w.get::<Transform>(e).unwrap().position.x > slid.position.x + 0.5);
    // A game that drives it itself is not pushed.
    let agent = w.get::<NavAgent>(e).unwrap();
    w.insert(
        e,
        NavAgent {
            push_velocity: Vec3::new(-9.0, 0.0, 0.0),
            drive: false,
            ..agent
        },
    )
    .unwrap();
    let at = w.get::<Transform>(e).unwrap().position;
    w.step().unwrap();
    assert_eq!(w.get::<Transform>(e).unwrap().position, at);
    assert_eq!(w.get::<NavAgent>(e).unwrap().push_velocity, Vec3::ZERO);
}

#[test]
fn a_push_keeps_its_agent_on_the_navmesh() {
    use og_ai::nav::system::Transform;
    let mut navs = Navs::default();
    let nav = navs.insert(Nav::Mesh(Box::new(flat_navmesh_with_doorway(1.0, 0.4))));
    let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
    let e = w
        .spawn((
            Transform {
                position: Vec3::new(-4.0, 0.0, 3.0),
                ..Default::default()
            },
            NavAgent {
                nav,
                radius: 0.4,
                acceleration: 20.0,
                // Free, 12 m/s would carry it 3.6 m: 1.6 m past the surface's edge at x = -6.
                push_velocity: Vec3::new(-12.0, 0.0, 0.0),
                ..Default::default()
            },
        ))
        .unwrap();
    for _ in 0..60 {
        w.step().unwrap();
    }
    let x = w.get::<Transform>(e).unwrap().position.x;
    assert!((-6.0..-5.0).contains(&x), "it stopped at the edge, at {x}");
    assert_eq!(w.get::<NavAgent>(e).unwrap().push_velocity, Vec3::ZERO);
}

/// 200 agents on a 256 × 256 grid with scattered walls, to opposite corners.
fn crowd(seed_agents: u32) -> (World, Vec<og_ecs::Entity>) {
    let mut navs = Navs::default();
    let grid = maze(256, 256, 99, 12);
    let h = navs.insert(Nav::Grid(grid.clone()));
    let navs = Arc::new(Mutex::new(navs));
    let mut w = world_with(navs, Plane::Xy);
    let mut s = seed_agents;
    let mut agents = Vec::new();
    while agents.len() < 200 {
        let (x, y) = (xorshift(&mut s) % 60, xorshift(&mut s) % 60);
        if !grid.walkable(x as i32, y as i32) {
            continue;
        }
        let (tx, ty) = (196 + xorshift(&mut s) % 58, 196 + xorshift(&mut s) % 58);
        if !grid.walkable(tx as i32, ty as i32) {
            continue;
        }
        let e = w
            .spawn((
                og_ai::nav::system::Transform {
                    position: Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0),
                    ..Default::default()
                },
                NavAgent {
                    nav: h,
                    target: Vec3::new(tx as f32 + 0.5, ty as f32 + 0.5, 0.0),
                    seeking: true,
                    speed: 12.0,
                    acceleration: 80.0,
                    repath_ticks: 0,
                    stop_distance: 0.3,
                    ..Default::default()
                },
            ))
            .unwrap();
        agents.push(e);
    }
    (w, agents)
}

#[test]
fn two_hundred_agents_cross_a_256_grid_and_replay_identically_after_a_snapshot() {
    let (mut a, agents) = crowd(5);
    let (mut b, _) = crowd(5);
    let mut snap = None;
    for t in 0..2400 {
        a.step().unwrap();
        b.step().unwrap();
        if t == 300 {
            snap = Some(a.snapshot());
            assert_eq!(
                a.world_hash(),
                b.world_hash(),
                "two runs differ at tick 300"
            );
        }
    }
    assert_eq!(a.world_hash(), b.world_hash(), "two runs differ at the end");
    let arrived = agents
        .iter()
        .filter(|&&e| a.get::<NavAgent>(e).unwrap().status == STATUS_ARRIVED)
        .count();
    assert!(
        arrived >= 190,
        "only {arrived} of 200 agents arrived in 40 s"
    );
    for &e in &agents {
        let p = a.get::<og_ai::nav::system::Transform>(e).unwrap().position;
        assert!(
            p.x >= 0.0 && p.y >= 0.0 && p.x < 256.0 && p.y < 256.0,
            "an agent left the grid: {p}"
        );
    }
    // A fresh world restored at tick 301 ends where the first one did.
    let (mut c, _) = crowd(5);
    c.restore(&snap.unwrap()).unwrap();
    for _ in 301..2400 {
        c.step().unwrap();
    }
    assert_eq!(
        c.world_hash(),
        a.world_hash(),
        "the restored world diverged"
    );
}

fn flat_navmesh_with_doorway(door_half_width: f32, agent_radius: f32) -> og_ai::nav::NavMesh {
    let params = og_ai::nav::NavParams {
        cell_size: 0.2,
        agent_radius,
        agent_height: 1.8,
        tile_size: 32,
        ..Default::default()
    };
    let origin = Vec3::new(-6.0, 0.0, -6.0);
    let cs = params.cell_size;
    let (w, d) = (60u32, 60u32);
    // Wall along x = 0 with a doorway spanning [-door_half_width, +door_half_width] in z,
    // already eroded by agent_radius as Recast does.
    let rc = params.radius_cells();
    og_ai::nav::NavMesh::build_flat(params, origin, w, d, |x, z| {
        if x < rc || z < rc || x + rc >= w || z + rc >= d {
            return true;
        }
        let wx = origin.x + (x as f32 + 0.5) * cs;
        let wz = origin.z + (z as f32 + 0.5) * cs;
        let in_wall = wx.abs() <= 0.3 + agent_radius;
        let in_door = wz.abs() <= (door_half_width - agent_radius).max(0.0);
        in_wall && !in_door
    })
}

#[test]
fn restore_before_the_first_path_rewinds_navigation_edits() {
    let mut mesh = flat_navmesh_with_doorway(1.5, 0.3);
    mesh.set_obstacle(
        1,
        Some(og_ai::nav::Obstacle {
            min: Vec3::new(-4.0, -1.0, -4.0),
            max: Vec3::new(-3.0, 1.0, -3.0),
        }),
    );
    let grid = Grid::new(4, 4, 1.0, Vec2::ZERO);
    let expected = (mesh.version(), grid.version());
    let mut navs = Navs::default();
    let m = navs.insert(Nav::Mesh(Box::new(mesh)));
    let g = navs.insert(Nav::Grid(grid));
    let navs = Arc::new(Mutex::new(navs));
    let mut world = world_with(navs.clone(), Plane::Xz);
    let start = world.snapshot();
    {
        let mut registry = navs.lock().unwrap();
        let Some(Nav::Mesh(mesh)) = registry.get_mut(m) else {
            unreachable!()
        };
        mesh.set_obstacle(1, None);
        let Some(Nav::Grid(grid)) = registry.get_mut(g) else {
            unreachable!()
        };
        grid.set(1, 2, BLOCKED);
    }
    world.restore(&start).unwrap();
    let registry = navs.lock().unwrap();
    let Some(Nav::Mesh(mesh)) = registry.get(m) else {
        unreachable!()
    };
    let Some(Nav::Grid(grid)) = registry.get(g) else {
        unreachable!()
    };
    assert_eq!((mesh.version(), grid.version()), expected);
}

#[test]
fn orca_keeps_clear_of_nonreciprocal_neighbours() {
    use og_ai::nav::system::{Transform, Velocity};
    use og_ai::nav::{Crowd, enable_crowds};

    // A stationary agent and a player moving faster than its NavAgent speed,
    // once via Velocity and once by changing Transform alone.
    for (drive, body, distance, vx) in [
        (true, false, 1.5, 0.0),
        (false, true, 6.0, -6.0),
        (false, false, 6.0, -6.0),
    ] {
        let mut w = world_with(Arc::new(Mutex::new(Navs::default())), Plane::Xz);
        enable_crowds(&mut w).unwrap();
        let other = w
            .spawn((
                Transform {
                    position: Vec3::X * if body { distance } else { distance - vx / 60.0 },
                    ..Default::default()
                },
                NavAgent {
                    drive,
                    speed: if drive { 0.0 } else { 1.0 },
                    ..Default::default()
                },
                Crowd::default(),
            ))
            .unwrap();
        w.step().unwrap();
        let position = Vec3::X * distance;
        w.insert(
            other,
            Transform {
                position,
                ..Default::default()
            },
        )
        .unwrap();
        let velocity = Vec3::X * vx;
        if body {
            w.insert(
                other,
                Velocity {
                    linear: velocity,
                    ..Default::default()
                },
            )
            .unwrap();
        }
        // At 6 m the player lies outside even the broad phase's nominal
        // 0.8 + (2 + 2) * 1 m radius. Neither neighbour can take half the turn.
        let mover = w
            .spawn((
                Transform::default(),
                NavAgent {
                    seeking: true,
                    target: Vec3::X * 10.0,
                    velocity: Vec3::X * 2.0,
                    speed: 2.0,
                    acceleration: 120.0,
                    ..Default::default()
                },
                Crowd {
                    horizon: 1.0,
                    ..Default::default()
                },
            ))
            .unwrap();
        w.step().unwrap();
        assert_eq!(w.get::<Transform>(other).unwrap().position, position);
        // Closest approach over the horizon at the newly chosen velocity.
        let relative = w.get::<NavAgent>(mover).unwrap().velocity - velocity;
        let t = (position.dot(relative) / relative.length_squared()).clamp(0.0, 1.0);
        assert!(
            (position - relative * t).length() >= 0.8,
            "drive={drive}, body={body}, relative={relative:?}"
        );
    }
}

#[test]
fn orca_narrow_doorway_and_head_on_corridor_avoid_deadlock() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, NavSystem, enable_crowds};

    // 1. Narrow doorway (~2.4 * r total width -> ~0.4*r remaining on eroded navmesh).
    let r = 0.4f32;
    let mesh = flat_navmesh_with_doorway(r * 1.6, r);
    let mut navs = Navs::default();
    let h = navs.insert(Nav::Mesh(Box::new(mesh)));
    let navs = Arc::new(Mutex::new(navs));
    let mut w = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 11,
    })
    .unwrap();
    let _sys: NavSystem = install(
        &mut w,
        navs,
        NavDesc {
            plane: Plane::Xz,
            raycast: None,
            cells: None,
            plans_per_tick: 32,
        },
    )
    .unwrap();
    enable_crowds(&mut w).unwrap();

    let e = w
        .spawn((
            Transform {
                position: Vec3::new(-3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: h,
                target: Vec3::new(3.0, 0.0, 0.0),
                seeking: true,
                radius: r,
                speed: 3.5,
                stop_distance: 0.25,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    for _ in 0..300 {
        w.step().unwrap();
    }
    assert_eq!(
        w.get::<NavAgent>(e).unwrap().status,
        STATUS_ARRIVED,
        "agent should pass through narrow doorway without wall-pinning deadlock (pos={:?})",
        w.get::<Transform>(e).unwrap().position
    );

    // 2. Two agents swapping places head-on inside a narrow corridor (~3.2 * r wide).
    let corr_params = og_ai::nav::NavParams {
        cell_size: 0.2,
        agent_radius: r,
        agent_height: 1.8,
        tile_size: 32,
        ..Default::default()
    };
    let origin = Vec3::new(-5.0, 0.0, -3.0);
    let cs = corr_params.cell_size;
    let corr_mesh = og_ai::nav::NavMesh::build_flat(corr_params, origin, 50, 30, |x, z| {
        let wx = origin.x + (x as f32 + 0.5) * cs;
        let wz = origin.z + (z as f32 + 0.5) * cs;
        wx < -4.2 || wx > 4.2 || wz.abs() > 0.75
    });
    let mut navs2 = Navs::default();
    let h2 = navs2.insert(Nav::Mesh(Box::new(corr_mesh)));
    let mut w2 = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 12,
    })
    .unwrap();
    install(
        &mut w2,
        Arc::new(Mutex::new(navs2)),
        NavDesc {
            plane: Plane::Xz,
            raycast: None,
            cells: None,
            plans_per_tick: 32,
        },
    )
    .unwrap();
    enable_crowds(&mut w2).unwrap();

    let a = w2
        .spawn((
            Transform {
                position: Vec3::new(-3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: h2,
                target: Vec3::new(3.0, 0.0, 0.0),
                seeking: true,
                radius: r,
                speed: 3.0,
                stop_distance: 0.3,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    let b = w2
        .spawn((
            Transform {
                position: Vec3::new(3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: h2,
                target: Vec3::new(-3.0, 0.0, 0.0),
                seeking: true,
                radius: r,
                speed: 3.0,
                stop_distance: 0.3,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    for _ in 0..480 {
        w2.step().unwrap();
    }
    assert_eq!(
        w2.get::<NavAgent>(a).unwrap().status,
        STATUS_ARRIVED,
        "head-on corridor agent A should pass and arrive (pos={:?})",
        w2.get::<Transform>(a).unwrap().position
    );
    assert_eq!(
        w2.get::<NavAgent>(b).unwrap().status,
        STATUS_ARRIVED,
        "head-on corridor agent B should pass and arrive (pos={:?})",
        w2.get::<Transform>(b).unwrap().position
    );
}

/// On the border an agent's place says nothing of the side it is on, and
/// where one edge ends the next goes on: neither may hold it.
#[test]
fn a_crowd_agent_leaves_every_place_on_a_navmesh_border() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, NavMesh, NavParams, enable_crowds};

    // A room over four tiles: a round pillar, whose edges slant, and a wall
    // with a doorway.
    let params = NavParams {
        cell_size: 0.2,
        agent_radius: 0.3,
        ..Default::default()
    };
    let origin = Vec3::new(-6.0, 0.0, -6.0);
    let mesh = NavMesh::build_flat(params, origin, 60, 60, |x, z| {
        let (wx, wz) = (
            origin.x + x as f32 * 0.2 + 0.1,
            origin.z + z as f32 * 0.2 + 0.1,
        );
        wx.abs().max(wz.abs()) > 5.6
            || Vec2::new(wx + 2.6, wz + 1.7).length() < 1.7
            || (wx - 1.7).abs() < 0.5 && (wz - 0.7).abs() > 0.8
    });
    let extent = Vec3::new(0.5, 1.0, 0.5);
    let mut starts: Vec<Vec3> = Vec::new();
    for i in 0..24 * 24 {
        let p = origin
            + Vec3::new(
                (i % 24) as f32 * 0.5 + 0.25,
                0.0,
                (i / 24) as f32 * 0.5 + 0.25,
            );
        let Some((poly, p)) = mesh.nearest(p, extent) else {
            continue;
        };
        for (a, b) in mesh.walls_near(poly, p, 0.6) {
            for t in [0.0, 0.01, 0.37, 0.5, 0.99, 1.0] {
                let at = a.lerp(b, t);
                if !starts.contains(&at) {
                    starts.push(at);
                }
            }
        }
    }
    assert!(starts.len() > 100, "{} places", starts.len());

    let targets = [
        Vec3::new(-5.0, 0.0, -5.0),
        Vec3::new(5.0, 0.0, -5.0),
        Vec3::new(5.0, 0.0, 5.0),
        Vec3::new(-5.0, 0.0, 5.0),
    ];
    let mut navs = Navs::default();
    let nav = navs.insert(Nav::Mesh(Box::new(mesh)));
    let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
    enable_crowds(&mut w).unwrap();
    let mut agents = Vec::new();
    for &position in &starts {
        for target in targets {
            let agent = NavAgent {
                nav,
                target,
                seeking: true,
                radius: 0.3,
                speed: 1.5,
                stop_distance: 0.25,
                ..Default::default()
            };
            // It sees the walls and none of the others.
            let crowd = Crowd {
                neighbours: 0,
                ..Default::default()
            };
            let at = Transform {
                position,
                ..Default::default()
            };
            agents.push((position, target, w.spawn((at, agent, crowd)).unwrap()));
        }
    }
    // The longest way round is 20 m.
    for _ in 0..60 * 20 {
        w.step().unwrap();
    }
    let held: Vec<_> = agents
        .iter()
        .filter(|(.., e)| w.get::<NavAgent>(*e).unwrap().status != STATUS_ARRIVED)
        .map(|(from, to, e)| (*from, *to, w.get::<Transform>(*e).unwrap().position))
        .collect();
    assert!(
        held.is_empty(),
        "{} of {} never arrive: {:?}",
        held.len(),
        agents.len(),
        &held[..held.len().min(6)]
    );
}

#[test]
fn orca_idle_blocker_yields_and_vertical_floors_are_isolated() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, enable_crowds};

    // Open flat mesh.
    let params = og_ai::nav::NavParams {
        cell_size: 0.25,
        agent_radius: 0.4,
        agent_height: 1.8,
        tile_size: 32,
        ..Default::default()
    };
    let mesh =
        og_ai::nav::NavMesh::build_flat(params, Vec3::new(-6.0, 0.0, -6.0), 48, 48, |x, z| {
            x < 2 || z < 2 || x >= 46 || z >= 46
        });
    let mut navs = Navs::default();
    let h = navs.insert(Nav::Mesh(Box::new(mesh)));
    let mut w = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 13,
    })
    .unwrap();
    install(
        &mut w,
        Arc::new(Mutex::new(navs)),
        NavDesc {
            plane: Plane::Xz,
            raycast: None,
            cells: None,
            plans_per_tick: 32,
        },
    )
    .unwrap();
    enable_crowds(&mut w).unwrap();

    // Idle crowd blocker standing at (0, 0, 0) yields as mover walks from (-3,0,0) -> (3,0,0).
    let blocker = w
        .spawn((
            Transform {
                position: Vec3::new(0.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: h,
                seeking: false,
                radius: 0.4,
                speed: 3.0,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    let mover = w
        .spawn((
            Transform {
                position: Vec3::new(-3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: h,
                target: Vec3::new(3.0, 0.0, 0.0),
                seeking: true,
                radius: 0.4,
                speed: 3.0,
                stop_distance: 0.25,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    let mut blocker_moved = false;
    for _ in 0..240 {
        w.step().unwrap();
        if w.get::<Transform>(blocker).unwrap().position.length() > 0.05 {
            blocker_moved = true;
        }
    }
    assert!(
        blocker_moved,
        "idle crowd blocker should yield to oncoming mover"
    );
    assert_eq!(w.get::<NavAgent>(mover).unwrap().status, STATUS_ARRIVED);

    // 3D vertical floor isolation: two free-space agents 3.5 m apart vertically do NOT deflect.
    let mut w_vert = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 14,
    })
    .unwrap();
    install(
        &mut w_vert,
        Arc::new(Mutex::new(Navs::default())),
        NavDesc {
            plane: Plane::Xz,
            raycast: None,
            cells: None,
            plans_per_tick: 32,
        },
    )
    .unwrap();
    enable_crowds(&mut w_vert).unwrap();

    let low = w_vert
        .spawn((
            Transform {
                position: Vec3::new(-2.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: 0,
                target: Vec3::new(2.0, 0.0, 0.0),
                seeking: true,
                radius: 0.5,
                speed: 3.0,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    let high = w_vert
        .spawn((
            Transform {
                position: Vec3::new(2.0, 3.5, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: 0,
                target: Vec3::new(-2.0, 3.5, 0.0),
                seeking: true,
                radius: 0.5,
                speed: 3.0,
                ..Default::default()
            },
            Crowd::default(),
        ))
        .unwrap();
    for _ in 0..120 {
        w_vert.step().unwrap();
        assert!(
            w_vert.get::<Transform>(low).unwrap().position.z.abs() < 1e-4,
            "lower-floor agent must not be deflected by upper-floor agent"
        );
        assert!(
            w_vert.get::<Transform>(high).unwrap().position.z.abs() < 1e-4,
            "upper-floor agent must not be deflected by lower-floor agent"
        );
    }
}

#[test]
fn off_mesh_link_lifecycle_filter_cancel_and_snapshot_parity() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{
        Link, LinkKind, NavFilter, NavLinkAborted, NavLinkCompleted, NavLinkReached,
        STATUS_ON_LINK, enable_filters, enable_links,
    };

    let build_scene = |area: u8| {
        let params = og_ai::nav::NavParams {
            cell_size: 0.25,
            agent_radius: 0.3,
            agent_height: 1.8,
            tile_size: 32,
            ..Default::default()
        };
        // Two islands separated by an unwalkable chasm along x in [-1, 1].
        let mut mesh =
            og_ai::nav::NavMesh::build_flat(params, Vec3::new(-5.0, 0.0, -3.0), 40, 24, |x, z| {
                let wx = -5.0 + (x as f32 + 0.5) * 0.25;
                let wz = -3.0 + (z as f32 + 0.5) * 0.25;
                wx < -4.2 || wx > 4.2 || wz.abs() > 2.2 || wx.abs() < 1.0
            });
        let linked = mesh.set_link(
            7,
            Some(Link {
                start: Vec3::new(-1.5, 0.0, 0.0),
                end: Vec3::new(1.5, 0.0, 0.0),
                kind: LinkKind::Jump,
                bidirectional: true,
                cost: 0.0,
                open: true,
                duration: 0.5,
                game: false,
                area,
            }),
        );
        assert!(linked, "both ends of jump link should snap to islands");
        let mut navs = Navs::default();
        let h = navs.insert(Nav::Mesh(Box::new(mesh)));
        let mut w = World::new(&WorldDesc {
            tick_rate: 60,
            seed: 21,
        })
        .unwrap();
        let sys = install(
            &mut w,
            Arc::new(Mutex::new(navs)),
            NavDesc {
                plane: Plane::Xz,
                raycast: None,
                cells: None,
                plans_per_tick: 32,
            },
        )
        .unwrap();
        enable_links(&mut w).unwrap();
        enable_filters(&mut w).unwrap();
        (w, sys, h)
    };

    // 1. Complete crossing in reverse (end -> start): verifies Reached(reverse=true),
    //    link_progress advancement, face_movement rotation, Completed, and snapshot parity!
    let (mut w, _sys, h) = build_scene(3);
    let e = w
        .spawn((
            Transform {
                position: Vec3::new(3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: h,
                target: Vec3::new(-3.0, 0.0, 0.0),
                seeking: true,
                speed: 4.0,
                face_movement: true,
                stop_distance: 0.25,
                ..Default::default()
            },
        ))
        .unwrap();

    let mut saw_reached = false;
    let mut saw_progress = false;
    let mut saw_completed = false;
    let mut mid_snap = None;
    for t in 0..240 {
        w.step().unwrap();
        for ev in w.pending_events::<NavLinkReached>().unwrap() {
            assert_eq!(ev.link, 7);
            assert!(
                ev.reverse,
                "crossing from end to start must set reverse=true"
            );
            assert!((ev.duration - 0.5).abs() < 1e-4);
            saw_reached = true;
        }
        for ev in w.pending_events::<NavLinkCompleted>().unwrap() {
            assert_eq!(ev.link, 7);
            assert!(ev.reverse);
            saw_completed = true;
        }
        let ag = w.get::<NavAgent>(e).unwrap();
        if ag.status == STATUS_ON_LINK && ag.link_progress > 0.2 && ag.link_progress < 0.8 {
            assert_eq!(ag.active_link, 7);
            assert_eq!(ag.active_link_kind, LinkKind::Jump as u32);
            saw_progress = true;
            if mid_snap.is_none() {
                mid_snap = Some((t, w.snapshot()));
            }
        }
    }
    assert!(saw_reached && saw_progress && saw_completed);
    assert_eq!(w.get::<NavAgent>(e).unwrap().status, STATUS_ARRIVED);

    // Snapshot taken mid-crossing restores bit-identically (incl. reverse flag in CROSSING).
    let (snap_tick, bytes) = mid_snap.expect("mid-crossing snapshot");
    let end_hash = w.world_hash();
    let (mut w_r, _, _) = build_scene(3);
    w_r.restore(&bytes).unwrap();
    for _ in (snap_tick + 1)..240 {
        w_r.step().unwrap();
    }
    assert_eq!(w_r.world_hash(), end_hash);

    // 2. cancelLink aborts mid-crossing and emits NavLinkAborted.
    let (mut wc, sysc, hc) = build_scene(0);
    let ec = wc
        .spawn((
            Transform {
                position: Vec3::new(-3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: hc,
                target: Vec3::new(3.0, 0.0, 0.0),
                seeking: true,
                speed: 4.0,
                ..Default::default()
            },
        ))
        .unwrap();
    let mut cancelled = false;
    let mut saw_aborted = false;
    for _ in 0..120 {
        wc.step().unwrap();
        if !cancelled && wc.get::<NavAgent>(ec).unwrap().status == STATUS_ON_LINK {
            assert!(sysc.cancel_link(ec));
            cancelled = true;
        }
        if wc
            .pending_events::<NavLinkAborted>()
            .unwrap()
            .iter()
            .any(|ev| ev.link == 7)
        {
            saw_aborted = true;
            break;
        }
    }
    assert!(
        cancelled && saw_aborted,
        "cancel_link must emit NavLinkAborted"
    );

    // 3. NavFilter excluding link area 3 refuses to cross link 7.
    let (mut wf, _, hf) = build_scene(3);
    let mut excluded = og_core::List::new();
    let _ = excluded.push(3);
    let ef = wf
        .spawn((
            Transform {
                position: Vec3::new(-3.0, 0.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: hf,
                target: Vec3::new(3.0, 0.0, 0.0),
                seeking: true,
                speed: 4.0,
                ..Default::default()
            },
            NavFilter {
                excluded,
                ..Default::default()
            },
        ))
        .unwrap();
    for _ in 0..120 {
        wf.step().unwrap();
        assert_ne!(
            wf.get::<NavAgent>(ef).unwrap().status,
            STATUS_ON_LINK,
            "excluded link area must not be crossed"
        );
    }
    assert!(
        wf.get::<Transform>(ef).unwrap().position.x < -0.5,
        "agent must remain on west island when jump link area is excluded"
    );
}

/// Two rooms with a shut door between, and another door off the way. One who
/// opens doors walks up to it, waits, says so and goes through once it is
/// open; one who does not stays in the room. Ways it could fail: the waiting
/// one drifts or counts as stuck, every door that moves makes everyone plan
/// again, an edit of the floor does not once a door has moved after it, or a
/// world restored while one waits goes another way.
#[test]
fn who_opens_doors_waits_at_a_shut_one_and_the_others_stay() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{
        Link, LinkKind, NavFilter, NavMesh, STATUS_AT_DOOR, STATUS_PARTIAL, Shape, enable_filters,
        enable_links,
    };
    const WAY: u32 = 7;
    const OTHER: u32 = 8;
    let scene = || {
        let params = og_ai::nav::NavParams {
            cell_size: 0.25,
            agent_radius: 0.3,
            agent_height: 1.8,
            tile_size: 32,
            ..Default::default()
        };
        let door = |z: f32| Link {
            start: Vec3::new(-0.75, 0.0, z),
            end: Vec3::new(0.75, 0.0, z),
            kind: LinkKind::Door,
            bidirectional: true,
            cost: 0.0,
            open: false,
            duration: 0.0,
            game: false,
            area: 0,
        };
        let mesh = NavMesh::build_flat(params, Vec3::new(-5.0, 0.0, -5.0), 40, 40, |x, _| {
            (18..22).contains(&x)
        })
        .with_links(vec![(WAY, door(0.0)), (OTHER, door(4.5))]);
        assert!(mesh.link_ends(WAY).is_some() && mesh.link_ends(OTHER).is_some());
        let navs = Arc::new(Mutex::new(Navs::default()));
        let nav = navs.lock().unwrap().insert(Nav::Mesh(Box::new(mesh)));
        let mut w = world_with(navs.clone(), Plane::Xz);
        enable_links(&mut w).unwrap();
        enable_filters(&mut w).unwrap();
        let mut walker = |z: f32, opens_doors: bool| {
            let at = Transform {
                position: Vec3::new(-3.0, 0.0, z),
                ..Default::default()
            };
            let agent = NavAgent {
                nav,
                target: Vec3::new(3.0, 0.0, z),
                seeking: true,
                speed: 2.0,
                repath_ticks: 0,
                ..Default::default()
            };
            let filter = NavFilter {
                opens_doors,
                ..Default::default()
            };
            w.spawn((at, agent, filter)).unwrap()
        };
        let (opener, other) = (walker(0.0, true), walker(1.0, false));
        (w, navs, nav, opener, other)
    };
    let edit = |navs: &Arc<Mutex<Navs>>, nav: u64, f: &dyn Fn(&mut NavMesh)| {
        let mut navs = navs.lock().unwrap();
        let Some(Nav::Mesh(m)) = navs.get_mut(nav) else {
            panic!("a navmesh");
        };
        f(m);
    };

    let (mut w, navs, nav, opener, other) = scene();
    let agent = |w: &World, e| w.get::<NavAgent>(e).unwrap();
    let x = |w: &World, e| w.get::<Transform>(e).unwrap().position.x;
    for tick in 0..240 {
        edit(&navs, nav, &|m| {
            m.set_link_open(OTHER, tick % 40 >= 20);
        });
        w.step().unwrap();
    }
    let (a, b) = (agent(&w, opener), agent(&w, other));
    assert_eq!((a.status, a.active_link), (STATUS_AT_DOOR, WAY));
    assert!(a.seeking && a.drive, "it still means to go");
    assert!((x(&w, opener) + 0.75).abs() < 0.35, "{}", x(&w, opener));
    assert_eq!(a.velocity, Vec3::ZERO);
    assert_eq!(a.plans, 1);
    assert!(b.plans > 5, "{}", b.plans);
    assert!(x(&w, other) < -0.5);

    // The floor changes, then a door moves: that is a new plan, and one.
    edit(&navs, nav, &|m| {
        let (min, max) = (Vec3::new(3.5, 0.0, 3.5), Vec3::new(4.0, 1.0, 4.0));
        m.carve(1, Some(Shape::Box { min, max }));
        m.set_link_open(OTHER, true);
    });
    w.step().unwrap();
    assert_eq!(agent(&w, opener).plans, 2);

    // Restored in a world that never saw the edits, it waits on and goes through.
    let snap = w.snapshot();
    let (mut again, navs_again, nav_again, ..) = scene();
    again.restore(&snap).unwrap();
    for tick in 0..240 {
        for (w, navs, nav) in [(&mut w, &navs, nav), (&mut again, &navs_again, nav_again)] {
            edit(navs, nav, &|m| {
                m.set_link_open(OTHER, tick % 40 >= 20);
                m.set_link_open(WAY, (60..120).contains(&tick));
            });
            w.step().unwrap();
        }
        assert_eq!(w.world_hash(), again.world_hash(), "tick {tick}");
    }
    assert_eq!(agent(&w, opener).status, STATUS_ARRIVED);
    assert_eq!(agent(&w, opener).plans, 2);
    assert!(x(&w, opener) > 2.5);
    let b = agent(&w, other);
    assert!(b.status == STATUS_PARTIAL || x(&w, other) > 0.5, "{b:?}");
}

/// Set down a step beside the navmesh among others who stand there, as at a
/// shop's front, an agent walks onto it at its own pace and goes on.
#[test]
fn an_agent_beside_the_navmesh_walks_onto_it_past_who_stands_there() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, enable_crowds};

    // The ground to walk on ends at x = 5.6. How far beyond it one starts,
    // and where the others stand from there.
    let few: &[[f32; 2]] = &[[0.04, 0.78], [0.0, -0.7]];
    let many: &[[f32; 2]] = &[[-1.17, 1.22], [0.58, 0.71], [-0.51, 1.52], [-0.74, -0.48]];
    for (off, others) in [(0.02, few), (0.45, many)] {
        let mut navs = Navs::default();
        let nav = navs.insert(Nav::Mesh(Box::new(flat_navmesh_with_doorway(0.8, 0.3))));
        let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
        enable_crowds(&mut w).unwrap();
        let from = Vec3::new(5.6 + off, 0.0, 1.0);
        let mut body = |position: Vec3, seeking: bool| {
            let agent = NavAgent {
                nav,
                target: Vec3::new(5.0, 0.0, -4.0),
                seeking,
                radius: 0.3,
                speed: 1.35,
                acceleration: 6.0,
                stop_distance: 0.25,
                ..Default::default()
            };
            let at = Transform {
                position,
                ..Default::default()
            };
            w.spawn((at, agent, Crowd::default())).unwrap()
        };
        let e = body(from, true);
        for [x, z] in others {
            body(from + Vec3::new(*x, 0.0, *z), false);
        }
        let mut was = from;
        // 5 m and a way round.
        for _ in 0..60 * 9 {
            w.step().unwrap();
            let now = w.get::<Transform>(e).unwrap().position;
            assert!(now.distance(was) < 1.36 / 60.0, "{off}: {was} to {now}");
            was = now;
        }
        let status = w.get::<NavAgent>(e).unwrap().status;
        assert_eq!(status, STATUS_ARRIVED, "{off} m off, still at {was}");
    }
}

/// Knocked while it walks onto the navmesh from beside it, an agent slides as
/// far as on it: along the edge, or in. Out, the edge takes the push.
#[test]
fn a_push_carries_an_agent_beside_the_navmesh() {
    use og_ai::nav::system::Transform;

    for push in [[0.0, 9.0], [-9.0, 0.0], [9.0, 0.0]] {
        let mut navs = Navs::default();
        // The ground to walk on ends at x = 5.6.
        let nav = navs.insert(Nav::Mesh(Box::new(flat_navmesh_with_doorway(0.8, 0.3))));
        let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
        let from = Vec3::new(5.9, 0.0, 1.0);
        let agent = NavAgent {
            nav,
            target: Vec3::new(5.0, 0.0, -4.0),
            seeking: true,
            radius: 0.3,
            speed: 1.35,
            acceleration: 20.0,
            push_velocity: Vec3::new(push[0], 0.0, push[1]),
            ..Default::default()
        };
        let at = Transform {
            position: from,
            ..Default::default()
        };
        let e = w.spawn((at, agent)).unwrap();
        for _ in 0..10 {
            w.step().unwrap();
        }
        // The push alone goes 1.2 m in this time, their own walk 0.23 m.
        let slid = w.get::<Transform>(e).unwrap().position - from;
        let far = slid.x * push[0] / 9.0 + slid.z * push[1] / 9.0;
        let right = if push[0] > 0.0 { -0.3..0.0 } else { 0.95..1.45 };
        assert!(right.contains(&far), "{push:?}: slid {slid}");
        for _ in 0..60 * 9 {
            w.step().unwrap();
        }
        assert_eq!(w.get::<NavAgent>(e).unwrap().status, STATUS_ARRIVED);
    }
}

/// Who rests is not stepped until something round them changes. A world
/// restored before every tick has nothing to go by and steps everyone: the
/// two must stay one and the same, whoever walks by, is pushed, carried off
/// or gone, and whatever is edited.
///
/// Ways it could fail: someone does not make way for a walker, stays pushed
/// against one who has left, misses an edit of the navmesh or that time
/// passes again, or is saved where they stood before they were moved.
#[test]
fn a_crowd_at_rest_lives_as_one_that_is_stepped_whole() {
    use og_ai::nav::system::{Transform, Velocity};
    use og_ai::nav::{Crowd, enable_crowds};

    let make = |plane: Plane| {
        let mut navs = Navs::default();
        let nav = match plane {
            Plane::Xz => navs.insert(Nav::Mesh(Box::new(flat_navmesh_with_doorway(0.8, 0.3)))),
            Plane::Xy => 0,
        };
        let navs = Arc::new(Mutex::new(navs));
        let mut w = world_with(navs.clone(), plane);
        enable_crowds(&mut w).unwrap();
        (w, navs, nav)
    };
    for (plane, seed) in [(Plane::Xz, 5), (Plane::Xz, 77), (Plane::Xy, 9)] {
        let flat = |x: f32, y: f32| match plane {
            Plane::Xz => Vec3::new(x, 0.0, y),
            // Far apart: most have only the runner near.
            Plane::Xy => Vec3::new(x, y, 0.0) * 4.0,
        };
        let mut s = seed;
        let somewhere = move |s: &mut u32| {
            let mut one = || (xorshift(s) % 1000) as f32 / 100.0 - 5.0;
            flat(one(), one())
        };
        let (mut kept, kept_navs, nav) = make(plane);
        let (mut whole, whole_navs, _) = make(plane);
        let mut agents = Vec::new();
        for i in 0..40u32 {
            let t = Transform {
                position: somewhere(&mut s),
                ..Default::default()
            };
            let agent = NavAgent {
                nav,
                target: somewhere(&mut s),
                seeking: i % 8 == 0,
                radius: 0.3,
                speed: 1.5,
                face_movement: true,
                drive: i != 1,
                ..Default::default()
            };
            let e = [&mut kept, &mut whole].map(|w| {
                let e = w.spawn((t, agent)).unwrap();
                if i % 5 != 4 {
                    w.insert(e, Crowd::default()).unwrap();
                }
                if i == 2 {
                    w.insert(e, Velocity::default()).unwrap();
                }
                e
            });
            assert_eq!(e[0], e[1]);
            agents.push(e[0]);
        }
        for tick in 0..900u32 {
            let what = xorshift(&mut s) % 40;
            let k = xorshift(&mut s) as usize % agents.len();
            let (e, to) = (agents[k], somewhere(&mut s));
            // Long still, then busy again.
            let what = if tick % 300 > 200 { 99 } else { what };
            for (w, navs) in [(&mut kept, &kept_navs), (&mut whole, &whole_navs)] {
                // Who is pushed while time stands goes once it passes again.
                w.set_time_scale(if tick % 70 < 8 { 0.0 } else { 1.0 })
                    .unwrap();
                let mut agent = w.get::<NavAgent>(e).unwrap();
                let mut t = w.get::<Transform>(e).unwrap();
                match what {
                    0 | 1 => (agent.seeking, agent.target) = (true, to),
                    2 | 3 => agent.seeking = false,
                    4 => agent.push_velocity = to,
                    5 => t.position = to,
                    // The other zero is another save.
                    6 => t.position = -t.position,
                    7 => match plane {
                        Plane::Xz => t.position.y = -t.position.y,
                        Plane::Xy => t.position.z = -t.position.z,
                    },
                    8 => agent.radius = 0.2 + to.x.abs() * 0.05,
                    9 => {
                        let weight = to.x.abs() / 5.0;
                        let crowd = Crowd {
                            weight,
                            ..Default::default()
                        };
                        w.insert(e, crowd).unwrap();
                    }
                    10 => {
                        let _ = w.remove::<Crowd>(e);
                    }
                    11 => {
                        if let Some(Nav::Mesh(m)) = navs.lock().unwrap().get_mut(nav) {
                            let (min, max) = (to - Vec3::splat(0.4), to + Vec3::splat(0.4));
                            m.carve(tick % 3, Some(og_ai::nav::Shape::Box { min, max }));
                        }
                    }
                    _ => {}
                }
                // The one the game moves runs at one after the other.
                let mut led = w.get::<Transform>(agents[1]).unwrap();
                led.position += flat(0.075, 0.0);
                if tick % 100 == 0 {
                    let at = agents[3 + tick as usize / 100];
                    led.position = w.get::<Transform>(at).unwrap().position - flat(5.0, 0.0);
                }
                w.insert(e, agent).unwrap();
                w.insert(e, t).unwrap();
                if tick % 300 < 200 {
                    w.insert(agents[1], led).unwrap();
                }
            }
            if what == 12 && agents.len() > 20 && k > 2 {
                kept.despawn(e).unwrap();
                whole.despawn(e).unwrap();
                agents.swap_remove(k);
            }
            let save = whole.snapshot();
            whole.restore(&save).unwrap();
            kept.step().unwrap();
            whole.step().unwrap();
            assert!(
                kept.snapshot() == whole.snapshot(),
                "{plane:?} {seed}: they part at tick {tick}, after {what} to {e}"
            );
        }
    }
}

/// Two at a door that stands open, one just come through it as the other is
/// about to go in: who goes in lets them out first. The floor there narrows to
/// a notch with the door at its tip, as beside a wall it often does, so there
/// is no way past each other in it. One held there (og.NavAgent.heldUntil)
/// makes way no more than one held on another errand: both only as a body.
#[test]
fn who_goes_in_at_a_door_lets_out_who_comes_through_it() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, Link, LinkKind, enable_crowds, enable_links};

    let scene = |held_until: u32, to: [f32; 2]| {
        let params = og_ai::nav::NavParams {
            cell_size: 0.05,
            agent_radius: 0.3,
            ..Default::default()
        };
        let origin = Vec3::new(-6.0, 0.0, -6.0);
        let mesh = og_ai::nav::NavMesh::build_flat(params, origin, 240, 240, |x, z| {
            let (x, z) = (x as f32 * 0.05 - 5.975, z as f32 * 0.05 - 5.975);
            let room = z > 0.0 && x < if z < 0.45 { 0.05 } else { 0.65 };
            let notch = z > -0.3 && z <= 0.0 && x < 0.05 && x > -0.25 - z;
            !(room || notch || z < -1.25)
        })
        .with_links(vec![(
            7,
            Link {
                start: Vec3::new(0.0, 0.0, 0.02),
                end: Vec3::new(0.0, 0.0, -1.3),
                kind: LinkKind::Door,
                bidirectional: true,
                cost: 0.0,
                open: true,
                duration: 0.0,
                game: false,
                area: 0,
            },
        )]);
        assert!(mesh.link_ends(7).is_some());
        let mut navs = Navs::default();
        let nav = navs.insert(Nav::Mesh(Box::new(mesh)));
        let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
        enable_crowds(&mut w).unwrap();
        enable_links(&mut w).unwrap();
        let mut body = |from: [f32; 2], to: [f32; 2], held_until: u32| {
            let agent = NavAgent {
                nav,
                target: Vec3::new(to[0], 0.0, to[1]),
                seeking: true,
                radius: 0.3,
                speed: 1.35,
                acceleration: 6.0,
                held_until,
                ..Default::default()
            };
            let at = Transform {
                position: Vec3::new(from[0], 0.0, from[1]),
                ..Default::default()
            };
            w.spawn((at, agent, Crowd::default())).unwrap()
        };
        let comes = body([0.04, -0.15], [-0.04, 0.95], 0);
        let goes = body([-0.1, 0.42], to, held_until);
        (w, comes, goes)
    };
    const IN: [f32; 2] = [3.0, -4.0];
    const ELSEWHERE: [f32; 2] = [-3.0, 3.0];
    let place = |w: &World, e| w.get::<Transform>(e).unwrap().position;
    let (mut w, comes, goes) = scene(0, IN);
    // 6 m, and the wait.
    for _ in 0..60 * 9 {
        w.step().unwrap();
    }
    for (who, e) in [("comes", comes), ("goes", goes)] {
        let status = w.get::<NavAgent>(e).unwrap().status;
        assert_eq!(status, STATUS_ARRIVED, "who {who}: at {}", place(&w, e));
    }

    let (mut w, _, goes) = scene(90, IN);
    let (mut other, _, stands) = scene(90, ELSEWHERE);
    for tick in 0..90 {
        w.step().unwrap();
        other.step().unwrap();
        assert_eq!(place(&w, goes), place(&other, stands), "tick {tick}");
    }
    for _ in 0..60 * 9 {
        w.step().unwrap();
    }
    assert_eq!(w.get::<NavAgent>(goes).unwrap().status, STATUS_ARRIVED);
}

/// A way that turns off round a corner of a wall, the way a shop is left by
/// its door: from a hand's breadth short of the corner, alone and with someone
/// who stands on the side the way does not lead to, an agent gets round it. So
/// it does where the way turns back along the wall's other side, and it is
/// nearer to that way's end than the corner is.
#[test]
fn an_agent_gets_round_a_corner_it_stands_just_short_of() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, enable_crowds};

    // Open below z = 0, a passage up from there between x = 0 and 0.8, and
    // beyond the wall beside it, which reaches lower on the passage's side.
    let params = og_ai::nav::NavParams {
        cell_size: 0.1,
        agent_radius: 0.3,
        ..Default::default()
    };
    let origin = Vec3::new(-6.0, 0.0, -6.0);
    let (up, beside) = ([0.02, 4.0], [2.0, 2.0]);
    let back = (0..8).map(|n| ([0.45, -0.7 + 0.05 * n as f32], None, beside));
    for (from, other, to) in [
        ([-0.01, -0.02], None, up),
        ([-0.05, -0.02], None, up),
        ([-0.11, -0.01], None, up),
        ([-0.11, -0.01], Some([0.33, -0.45]), up),
    ]
    .into_iter()
    .chain(back)
    {
        let mesh = og_ai::nav::NavMesh::build_flat(params, origin, 120, 120, |x, z| {
            let (x, z) = (x as f32 * 0.1 - 5.95, z as f32 * 0.1 - 5.95);
            let wall = z > if x < 0.9 { -0.3 } else { 0.0 };
            !((0.0..0.8).contains(&x) || x > 1.0) && (x > 0.0 || z > 0.0) && wall
        });
        let mut navs = Navs::default();
        let nav = navs.insert(Nav::Mesh(Box::new(mesh)));
        let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
        enable_crowds(&mut w).unwrap();
        let mut body = |[x, z]: [f32; 2], seeking: bool| {
            let agent = NavAgent {
                nav,
                target: Vec3::new(to[0], 0.0, to[1]),
                seeking,
                radius: 0.3,
                speed: 1.35,
                acceleration: 6.0,
                ..Default::default()
            };
            let at = Transform {
                position: Vec3::new(x, 0.0, z),
                ..Default::default()
            };
            w.spawn((at, agent, Crowd::default())).unwrap()
        };
        let e = body(from, true);
        if let Some(at) = other {
            body(at, false);
        }
        // 4 m, slowing down for the last.
        for _ in 0..60 * 6 {
            w.step().unwrap();
        }
        let status = w.get::<NavAgent>(e).unwrap().status;
        let at = w.get::<Transform>(e).unwrap().position;
        assert_eq!(status, STATUS_ARRIVED, "from {from:?}, {other:?}: at {at}");
    }
}

/// The same round the tip of a wedge, where the way turns back: beside the
/// tip an agent is already past it as the next leg goes, with the wedge still
/// between, and straight on would slide it away from the tip.
#[test]
fn an_agent_gets_round_the_tip_of_a_wedge() {
    use og_ai::nav::system::Transform;
    use og_ai::nav::{Crowd, enable_crowds};

    let params = og_ai::nav::NavParams {
        cell_size: 0.05,
        agent_radius: 0.3,
        ..Default::default()
    };
    let origin = Vec3::new(-6.0, 0.0, -6.0);
    for up in [0.16f32, 0.2, 0.25, 0.3] {
        let mesh = og_ai::nav::NavMesh::build_flat(params, origin, 240, 240, |x, z| {
            let (x, z) = (x as f32 * 0.05 - 5.975, z as f32 * 0.05 - 5.975);
            z > if x > 0.0 { x / 3.0 } else { -7.0 * x }
        });
        let mut navs = Navs::default();
        let nav = navs.insert(Nav::Mesh(Box::new(mesh)));
        let mut w = world_with(Arc::new(Mutex::new(navs)), Plane::Xz);
        enable_crowds(&mut w).unwrap();
        let agent = NavAgent {
            nav,
            target: Vec3::new(2.4, 0.0, 0.7),
            seeking: true,
            radius: 0.3,
            speed: 1.35,
            acceleration: 6.0,
            ..Default::default()
        };
        let at = Transform {
            position: Vec3::new(-up / 7.0 - 0.02, 0.0, up),
            ..Default::default()
        };
        let e = w.spawn((at, agent, Crowd::default())).unwrap();
        for _ in 0..60 * 5 {
            w.step().unwrap();
        }
        let status = w.get::<NavAgent>(e).unwrap().status;
        let at = w.get::<Transform>(e).unwrap().position;
        assert_eq!(status, STATUS_ARRIVED, "from {up} up: at {at}");
    }
}
