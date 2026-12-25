//! Navigation over voxels, dug and built on in a running world.
//!
//! Ways it could fail: a path asked for in the tick of an edit is over the
//! ground as it was; an agent keeps walking its old path; a world restored
//! after more edits, or in a fresh launch, goes another way than the one
//! saved; the voxels go while navigation still reads them.
use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::rc::Rc;

struct NoHooks;
impl Hooks for NoHooks {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct Game {
    engine: u32,
    flat: bool,
    voxels: f64,
    ground: f64,
    nav: f64,
    agent: f64,
}

impl Game {
    /// A room 20 by 9 with a wall across its middle, three voxels high in 3D,
    /// standing at x = -10; an agent on its left that seeks the right.
    fn launch(flat: bool) -> Game {
        set_hooks(Rc::new(NoHooks));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let project = json!({ "project": { "profile": if flat { "2d" } else { "3d" } } });
        let engine = og_engine_create(game, &wire(project)).unwrap();
        let size = if flat {
            json!({ "x": 20, "y": 9, "z": 1 })
        } else {
            json!({ "x": 20, "y": 6, "z": 9 })
        };
        let voxels = og_voxels_create(engine, Some(&wire(json!({ "size": size })))).unwrap() as f64;
        let spawn = |components: Value| {
            let e = og_world_spawn(engine, None).unwrap() as f64;
            for (ty, v) in components.as_object().unwrap() {
                og_world_insert(engine, e, ty.clone(), Some(&wire(v.clone()))).unwrap();
            }
            e
        };
        let mut g = Game {
            engine,
            flat,
            voxels,
            ground: spawn(json!({
                "og.Transform": { "position": { "x": -10, "y": 0, "z": 0 } },
                "og.Collider": { "shape": "voxels", "mesh": voxels },
            })),
            nav: 0.0,
            agent: 0.0,
        };
        if !flat {
            g.fill([0, 0, 0], [19, 0, 8], 1);
        }
        g.wall(0, 8, 1);
        g.nav =
            og_nav_from_voxels(engine, Some(&wire(json!({ "entity": g.ground })))).unwrap() as f64;
        g.agent = spawn(json!({
            "og.Transform": { "position": g.at(-7.5, 4.5) },
            "og.NavAgent": { "nav": g.nav, "seeking": true, "target": g.at(7.5, 4.5) },
        }));
        g
    }

    /// A point of the floor.
    fn at(&self, x: f64, across: f64) -> Value {
        if self.flat {
            json!({ "x": x, "y": across, "z": 0 })
        } else {
            json!({ "x": x, "y": 1, "z": across })
        }
    }

    fn fill(&self, lo: [i32; 3], hi: [i32; 3], value: u32) {
        let v = |c: [i32; 3]| json!({ "x": c[0], "y": c[1], "z": c[2] });
        let desc = json!({ "min": v(lo), "max": v(hi), "value": value });
        og_voxels_fill(self.engine, self.voxels, Some(&wire(desc))).unwrap();
    }

    /// Fills or digs the wall from `from` to `to` across the room.
    fn wall(&self, from: i32, to: i32, value: u32) {
        if self.flat {
            self.fill([10, from, 0], [10, to, 0], value);
        } else {
            self.fill([10, 1, from], [10, 3, to], value);
        }
    }

    /// The way from the agent's side to the other, where there is one.
    fn way(&self) -> Option<Vec<[u32; 3]>> {
        let desc = json!({ "nav": self.nav, "from": self.at(-7.5, 4.5), "to": self.at(7.5, 4.5) });
        let path = og_nav_find_path(self.engine, Some(&wire(desc))).unwrap();
        let bits = |p: &og_core::glam::Vec3| p.to_array().map(f32::to_bits);
        path.complete
            .then(|| path.points.iter().map(bits).collect())
    }

    fn run(&self, ticks: u32) {
        let answer = og_engine_advance(self.engine, ticks);
        assert!(answer.ok, "{answer:?}");
    }

    fn agent_x(&self) -> f64 {
        let t = og_world_get(self.engine, self.agent, "og.Transform".into()).unwrap();
        og_runtime::wire::ToJson::to_json(&t)["position"]["x"]
            .as_f64()
            .unwrap()
    }

    fn hash(&self) -> String {
        og_net_hash(self.engine)
    }
}

#[test]
fn a_way_dug_and_walled_up_is_followed_at_once_and_after_a_restore() {
    for flat in [true, false] {
        let case = if flat { "2d" } else { "3d" };
        let g = Game::launch(flat);
        assert_eq!(g.way(), None, "{case}: the wall stands");
        g.run(120);
        assert!(g.agent_x() < 0.5, "{case}: {}", g.agent_x());

        // Dug and asked in one tick, with no step between.
        g.wall(1, 2, 0);
        let low = g.way().unwrap_or_else(|| panic!("{case}: the gap is dug"));
        g.run(20);
        let save = og_world_snapshot(g.engine, None).unwrap();
        assert_eq!(g.way().as_ref(), Some(&low), "{case}");
        g.run(400);
        let (there, hash) = (g.agent_x(), g.hash());
        assert!((there - 7.5).abs() < 0.3, "{case}: arrived at {there}");

        // Other ground, then back to the save, here and in a fresh launch.
        g.wall(1, 2, 1);
        assert_eq!(g.way(), None, "{case}: walled up");
        g.wall(6, 7, 0);
        let high = g.way().unwrap_or_else(|| panic!("{case}: the other gap"));
        assert_ne!(high, low, "{case}");
        g.run(3);
        og_world_restore(g.engine, save.clone(), None).unwrap();
        assert_eq!(g.way().as_ref(), Some(&low), "{case}: restored");
        g.run(400);
        assert_eq!((g.agent_x(), g.hash()), (there, hash.clone()), "{case}");
        let _ = og_engine_destroy(g.engine);

        let g = Game::launch(flat);
        og_world_restore(g.engine, save, None).unwrap();
        g.run(400);
        assert_eq!((g.agent_x(), g.hash()), (there, hash), "{case}: relaunched");
        assert_eq!(g.way(), Some(low), "{case}: relaunched");

        // The voxels outlive the navigation over them.
        let gone = |e: f64| og_world_despawn(g.engine, e).unwrap();
        gone(g.agent);
        gone(g.ground);
        let refused = og_voxels_destroy(g.engine, g.voxels).unwrap_err();
        assert!(refused.contains("og.nav.destroy"), "{refused}");
        og_nav_destroy(g.engine, g.nav).unwrap();
        og_voxels_destroy(g.engine, g.voxels).unwrap();
        let _ = og_engine_destroy(g.engine);
    }
}

#[test]
fn digging_a_box_of_flat_ground_keeps_what_the_game_blocked_in_it() {
    let g = Game::launch(true);
    // The wall's only gap, blocked by the game, between two voxels.
    g.wall(1, 1, 0);
    og_nav_set_cost(g.engine, g.nav, 10, 1, 0).unwrap();
    g.fill([9, 1, 0], [9, 1, 0], 1);
    g.fill([11, 1, 0], [11, 1, 0], 1);
    g.fill([9, 1, 0], [11, 1, 0], 0);
    assert_eq!(g.way(), None);
    og_nav_set_cost(g.engine, g.nav, 10, 1, 1).unwrap();
    assert!(g.way().is_some());
    let _ = og_engine_destroy(g.engine);
}

#[test]
fn ground_navigation_cannot_follow_is_refused() {
    let g = Game::launch(false);
    let ask = |entity: f64| og_nav_from_voxels(g.engine, Some(&wire(json!({ "entity": entity }))));
    let refused = |e: f64, why: &str| {
        let said = ask(e).unwrap_err();
        assert!(said.contains(why), "{said}");
    };
    refused(g.agent, "og.Collider");
    let ball = json!({ "shape": "sphere", "radius": 0.5 });
    og_world_insert(g.engine, g.agent, "og.Collider".into(), Some(&wire(ball))).unwrap();
    refused(g.agent, "another shape");
    let place = |t: Value| {
        og_world_insert(g.engine, g.ground, "og.Transform".into(), Some(&wire(t))).unwrap();
    };
    place(json!({ "scale": { "x": 1, "y": 2, "z": 1 } }));
    refused(g.ground, "scaled");
    place(json!({ "quaternion": { "x": 0, "y": 0.6, "z": 0, "w": 0.8 } }));
    refused(g.ground, "turned");
    place(json!({ "scale": { "x": 2, "y": 2, "z": 2 } }));
    ask(g.ground).unwrap();
    let _ = og_engine_destroy(g.engine);
}

#[test]
fn a_tower_past_the_floors_navigation_holds_is_the_same_after_a_restore() {
    let launch = || {
        let g = Game::launch(false);
        let size = json!({ "x": 6, "y": 200, "z": 6 });
        let voxels = og_voxels_create(g.engine, Some(&wire(json!({ "size": size })))).unwrap();
        let e = og_world_spawn(g.engine, None).unwrap() as f64;
        let c = json!({ "shape": "voxels", "mesh": voxels });
        og_world_insert(g.engine, e, "og.Transform".into(), Some(&wire(json!({})))).unwrap();
        og_world_insert(g.engine, e, "og.Collider".into(), Some(&wire(c))).unwrap();
        let g = Game {
            voxels: voxels as f64,
            ground: e,
            ..g
        };
        (0..60).for_each(|k| g.fill([0, 2 * k, 0], [5, 2 * k, 5], 1));
        g
    };
    let desc = |g: &Game| wire(json!({ "entity": g.ground, "agentHeight": 0.9 }));
    let start = || {
        let g = launch();
        let nav = og_nav_from_voxels(g.engine, Some(&desc(&g))).unwrap() as f64;
        Game { nav, ..g }
    };
    let walked = |g: &Game, k: i32| {
        let at = wire(json!({ "x": 3, "y": 2 * k + 1, "z": 3 }));
        let near = wire(json!({ "x": 0.5, "y": 0.5, "z": 0.5 }));
        og_nav_nearest(g.engine, g.nav, &at, Some(&near)).is_some()
    };
    let floors = |g: &Game| [0, 61, 62, 69].map(|k| walked(g, k));
    let g = start();
    (60..70).for_each(|k| g.fill([0, 2 * k, 0], [5, 2 * k, 5], 1));
    assert_eq!(floors(&g), [true, true, false, false]);
    g.run(2);
    let save = og_world_snapshot(g.engine, None).unwrap();
    g.run(5);
    let hash = g.hash();
    let refused = og_nav_from_voxels(g.engine, Some(&desc(&g))).unwrap_err();
    assert!(refused.contains("62 floors"), "{refused}");
    // Ten floors fewer below, so every floor above is within reach.
    (20..30).for_each(|k| g.fill([0, 2 * k, 0], [5, 2 * k, 5], 0));
    assert_eq!(floors(&g), [true; 4]);
    let fresh = start();
    for g in [g, fresh] {
        og_world_restore(g.engine, save.clone(), None).unwrap();
        assert_eq!(floors(&g), [true, true, false, false]);
        g.run(5);
        assert_eq!(g.hash(), hash);
        let _ = og_engine_destroy(g.engine);
    }
}
