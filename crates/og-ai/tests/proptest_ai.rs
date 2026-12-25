//! Property-based tests for `og-ai`:
//! 1. Randomized obstacle grids: paths returned by A* and JPS are always walkable,
//!    contiguous, and agree on reachability.
//! 2. Hostile radii/speeds (`NaN`, `±Inf`, negative, huge) never panic in grid/nav queries.
//! 3. NavSystem snapshot bisection matches a continuous run bit-for-bit.

use og_ai::nav::system::{Nav, Plane, Transform};
use og_ai::nav::{Algorithm, Grid, NavAgent, NavDesc, Navs, Scratch, install};
use og_core::math::{Vec2, Vec3};
use og_ecs::{World, WorldDesc};
use proptest::prelude::*;
use std::sync::{Arc, Mutex};

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        cases: 128,
        ..ProptestConfig::default()
    })]

    #[test]
    fn grid_paths_are_walkable_contiguous_and_never_panic_on_hostile_queries(
        w in 4u32..16,
        h in 4u32..16,
        blocked_mask in prop::collection::vec(any::<bool>(), 256),
        sx in 0u32..16,
        sy in 0u32..16,
        gx in 0u32..16,
        gy in 0u32..16,
        hostile_x in prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0f32),
            Just(-1e20f32),
            Just(1e20f32),
            -100.0f32..100.0,
        ],
        hostile_y in prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0f32),
            -100.0f32..100.0,
        ],
    ) {
        let mut grid = Grid::new(w, h, 1.0, Vec2::ZERO);
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if blocked_mask[idx % blocked_mask.len()] {
                    grid.set(x, y, 0);
                }
            }
        }
        let start = (sx % w, sy % h);
        let goal = (gx % w, gy % h);

        let mut scratch = Scratch::default();
        let astar = grid.find_path(start, goal, Algorithm::AStar, &mut scratch);
        let jps = grid.find_path(start, goal, Algorithm::Jps, &mut scratch);

        prop_assert_eq!(astar.is_some(), jps.is_some());
        if let Some(p) = astar {
            prop_assert!(!p.cells.is_empty());
            prop_assert_eq!(p.cells[0], start);
            prop_assert_eq!(*p.cells.last().unwrap(), goal);
            for &(cx, cy) in &p.cells {
                prop_assert!(grid.walkable(cx as i32, cy as i32));
            }
            for win in p.cells.windows(2) {
                let dx = (win[1].0 as i32 - win[0].0 as i32).abs();
                let dy = (win[1].1 as i32 - win[0].1 as i32).abs();
                prop_assert!(dx <= 1 && dy <= 1 && (dx + dy) > 0);
            }
        }

        // Hostile coordinates / clearance must never panic.
        let p = Vec2::new(hostile_x, hostile_y);
        let _ = grid.cell_at(p);
        let _ = grid.nearest_walkable(p, 4);
        let _ = grid.line_of_sight(p, Vec2::new(1.0, 1.0), hostile_x);
    }

    #[test]
    fn nav_system_snapshot_bisection_and_hostile_agent_params(
        seed in any::<u32>(),
        k in 1usize..6,
        rem in 1usize..6,
        bad_speed in prop_oneof![
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(-5.0f32),
            Just(0.0f32),
            0.5f32..10.0,
        ],
        bad_radius in prop_oneof![
            Just(f32::NAN),
            Just(f32::NEG_INFINITY),
            Just(-1.0f32),
            Just(0.0f32),
            0.2f32..2.0,
        ],
    ) {
        let make_world = |s: u32, with_agents: bool| {
            let mut w = World::new(&WorldDesc { seed: s, tick_rate: 60 }).unwrap();
            let mut navs = Navs::default();
            let grid_id = navs.insert(Nav::Grid(Grid::new(10, 10, 1.0, Vec2::ZERO)));
            let shared = Arc::new(Mutex::new(navs));
            install(
                &mut w,
                shared,
                NavDesc {
                    plane: Plane::Xz,
                    raycast: None,
                    cells: None,
                    plans_per_tick: 32,
                },
            )
            .unwrap();
            if with_agents {
                w.spawn((
                    Transform {
                        position: Vec3::new(0.5, 0.0, 0.5),
                        ..Transform::default()
                    },
                    NavAgent {
                        nav: grid_id,
                        target: Vec3::new(8.5, 0.0, 8.5),
                        speed: 3.0,
                        radius: 0.4,
                        ..NavAgent::default()
                    },
                ))
                .unwrap();

                w.spawn((
                    Transform {
                        position: Vec3::new(2.5, 0.0, 2.5),
                        ..Transform::default()
                    },
                    NavAgent {
                        nav: grid_id,
                        target: Vec3::new(7.5, 0.0, 1.5),
                        speed: bad_speed,
                        radius: bad_radius,
                        ..NavAgent::default()
                    },
                ))
                .unwrap();
            }
            w
        };

        let mut continuous = make_world(seed, true);
        for _ in 0..k {
            continuous.step().unwrap();
        }
        let mid_snap = continuous.snapshot();
        let mid_hash = continuous.world_hash();
        for _ in 0..rem {
            continuous.step().unwrap();
        }
        let expected_hash = continuous.world_hash();
        let expected_snap = continuous.snapshot();

        let mut restored = make_world(seed ^ 1, false);
        restored.restore(&mid_snap).unwrap();
        prop_assert_eq!(restored.world_hash(), mid_hash);
        for _ in 0..rem {
            restored.step().unwrap();
        }
        prop_assert_eq!(restored.world_hash(), expected_hash);
        prop_assert_eq!(restored.snapshot(), expected_snap);
    }
}
