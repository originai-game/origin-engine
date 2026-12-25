//! og-ai through its public API: a guard's behaviour compiled from fields and
//! ticked in a world with og.nav, the way the runtime mounts them.
//!
//! Ways it could fail: two runs or a restored snapshot decide differently
//! (state kept outside the world, an iteration order that is not fixed).

use og_ai::nav::system::Transform;
use og_ai::nav::{Grid, Nav, NavAgent, NavDesc, Navs, Plane};
use og_ai::{AiAgent, AiDesc, Behaviour, Perceivable, Perception, SightRay, install};
use og_core::Reflect;
use og_core::glam::{Vec2, Vec3};
use og_ecs::{Entity, World, WorldDesc};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "Health")]
struct Health {
    hp: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "Game")]
struct Game {
    alarm: bool,
    level: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "Tuning")]
struct Tuning {
    flee: f32,
}

const GUARD: &str = r#"
{"name":"guard","keys":{"bites":0},"routes":{"beat":[[2,2,0],[8,2,0]]},
 "root":{"kind":"tree","node":{"kind":"selector","children":[
   {"kind":"sequence","name":"flee","children":[
     {"kind":"check","check":{"operand":"Health.hp","op":"below","value":20}},
     {"kind":"action","action":{"kind":"flee","key":"target","distance":6}}]},
   {"kind":"sequence","name":"attack","children":[
     {"kind":"check","check":{"operand":"sees","op":"truthy"}},
     {"kind":"check","check":{"operand":"targetDistance","op":"below","value":1.2}},
     {"kind":"action","action":{"kind":"command","name":"bite","args":[],"cooldown":0.5}}]},
   {"kind":"sequence","name":"chase","children":[
     {"kind":"check","check":{"operand":"sees","op":"truthy"}},
     {"kind":"action","action":{"kind":"chase","key":"target","speed":3,"reach":0.5}}]},
   {"kind":"sequence","name":"alarm","children":[
     {"kind":"check","check":{"operand":"Game.alarm","op":"truthy"}},
     {"kind":"action","action":{"kind":"move-to","point":[5,9,0]}}]},
   {"kind":"action","action":{"kind":"patrol","route":"beat","wait":0.5,"speed":2,"loops":true}}
 ]}}}
"#;

struct Scene {
    world: World,
    ai: og_ai::AiSystem,
    guard: Entity,
    hero: Entity,
}

/// A 2D room 20 × 12 with a guard and a hero; `wall_at_x` hides anything across x = 10 from the guard's rays.
fn scene(behaviour: &str, wall: bool) -> Scene {
    let mut world = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 9,
    })
    .unwrap();
    world.register::<Health>().unwrap();
    world.register::<Game>().unwrap();
    world.insert_resource(Game::default()).unwrap();
    world.register::<Tuning>().unwrap();
    world.insert_resource(Tuning { flee: 20.0 }).unwrap();
    let ray: SightRay = Arc::new(move |o: Vec3, d: Vec3, max: f32, _mask: u32, _ex: Entity| {
        if !wall || d.x.abs() < 1e-6 {
            return None;
        }
        let t = (10.0 - o.x) / d.x;
        (t > 0.0 && t < max).then_some((t, [Entity::from_bits(0xdead); 2]))
    });
    let mut records = vec![
        "Health".to_string(),
        "Game".to_string(),
        "Tuning".to_string(),
    ];
    records.sort();
    let ai = install(
        &mut world,
        &records,
        AiDesc {
            plane: Plane::Xy,
            ray: Some(ray),
            sink: None,
            behaviours: None,
            hearing: None,
        },
    )
    .unwrap();
    let mut navs = Navs::default();
    let grid = navs.insert(Nav::Grid(Grid::new(20, 12, 1.0, Vec2::ZERO)));
    og_ai::nav::install(
        &mut world,
        Arc::new(Mutex::new(navs)),
        NavDesc {
            plane: Plane::Xy,
            raycast: None,
            cells: None,
            plans_per_tick: 0,
        },
    )
    .unwrap();
    let input: og_ai::definition::Behaviour = serde_json::from_str(behaviour).unwrap();
    let parsed =
        Behaviour::from_definition(input, &mut |id| Err(format!("unknown subtree {id}"))).unwrap();
    let data = parsed.to_bytes().unwrap();
    let native = Behaviour::from_bytes(&data).unwrap();
    assert_eq!(native, parsed);
    let b = ai.behaviours.lock().unwrap().insert(native);
    let guard = world
        .spawn((
            Transform {
                position: Vec3::new(2.0, 2.0, 0.0),
                ..Default::default()
            },
            NavAgent {
                nav: grid,
                speed: 2.0,
                acceleration: 60.0,
                stop_distance: 0.1,
                ..Default::default()
            },
            AiAgent {
                behaviour: b,
                ..Default::default()
            },
            Perception {
                sight: 6.0,
                fov: 120.0,
                team: 2,
                ..Default::default()
            },
            Health { hp: 50.0 },
        ))
        .unwrap();
    let hero = world
        .spawn((
            Transform {
                position: Vec3::new(18.0, 10.0, 0.0),
                ..Default::default()
            },
            Perceivable {
                team: 1,
                eye_height: 0.0,
            },
        ))
        .unwrap();
    Scene {
        world,
        ai,
        guard,
        hero,
    }
}

const HOUND: &str = r#"
{"name":"hound","keys":{},"routes":{},
 "root":{"kind":"tree","node":{"kind":"action","action":{"kind":"chase","key":"target","speed":3,"reach":2}}}}
"#;

#[test]
fn a_chase_comes_to_rest_at_its_reach() {
    let mut s = scene(HOUND, false);
    let hero = Vec3::new(7.0, 2.0, 0.0);
    s.world
        .insert(
            s.hero,
            Transform {
                position: hero,
                ..Default::default()
            },
        )
        .unwrap();
    // Slow to brake: stopping only once in reach would slide 0.75 m past it.
    let agent = s.world.get::<NavAgent>(s.guard).unwrap();
    s.world
        .insert(
            s.guard,
            NavAgent {
                acceleration: 6.0,
                ..agent
            },
        )
        .unwrap();
    for _ in 0..600 {
        s.world.step().unwrap();
    }
    let d = s
        .world
        .get::<Transform>(s.guard)
        .unwrap()
        .position
        .distance(hero);
    assert!(d > 1.9 && d <= 2.0, "a chase of reach 2 rests at {d}");
    assert_eq!(
        s.world.get::<NavAgent>(s.guard).unwrap().velocity,
        Vec3::ZERO
    );
}

#[test]
fn two_runs_and_a_restored_snapshot_decide_the_same() {
    let run = |snap_at: Option<u32>| {
        let mut s = scene(GUARD, true);
        let mut snap = None;
        let mut cmds = Vec::new();
        for t in 0..600u32 {
            if t == 200 {
                s.world
                    .insert(
                        s.hero,
                        Transform {
                            position: Vec3::new(9.0, 3.0, 0.0),
                            ..Default::default()
                        },
                    )
                    .unwrap();
            }
            if t == 400 {
                s.world.insert(s.guard, Health { hp: 5.0 }).unwrap();
            }
            if Some(t) == snap_at {
                snap = Some(s.world.snapshot());
            }
            s.world.step().unwrap();
            cmds.extend(s.ai.take_commands().into_iter().map(|c| (t, c.0)));
        }
        (s.world.world_hash(), cmds, snap)
    };
    let (h1, c1, snap) = run(Some(300));
    let (h2, c2, _) = run(None);
    assert_eq!(h1, h2, "two runs end in different worlds");
    assert_eq!(c1, c2, "two runs queued different commands");
    assert!(!c1.is_empty(), "the guard bit at least once");
    // A fresh scene restored at tick 300 ends where the first did.
    let mut s = scene(GUARD, true);
    s.world.restore(&snap.unwrap()).unwrap();
    for t in 300..600u32 {
        if t == 400 {
            s.world.insert(s.guard, Health { hp: 5.0 }).unwrap();
        }
        s.world.step().unwrap();
    }
    assert_eq!(
        s.world.world_hash(),
        h1,
        "the restored world decided differently"
    );
}

#[test]
fn what_a_wall_hides_or_muffles_gives_way_to_what_is_farther_off_and_in_the_open() {
    // A wall across x > 0 at z = 1, in front of the nearer one only.
    let ray: SightRay = Arc::new(|o: Vec3, d: Vec3, max: f32, _: u32, _: Entity| {
        let t = (1.0 - o.z) / d.z;
        let hit = t > 0.0 && t < max && (o + d * t).x > 0.0;
        hit.then_some((t, [Entity::from_bits(0xdead); 2]))
    });
    // Either may come first: in the grid, in the archetype, in the noises.
    for nearer_first in [true, false] {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let desc = AiDesc {
            plane: Plane::Xz,
            ray: Some(ray.clone()),
            sink: None,
            behaviours: None,
            hearing: None,
        };
        let ai = install(&mut world, &[], desc).unwrap();
        let watch = Perception {
            fov: 360.0,
            sight: 20.0,
            hearing: 20.0,
            eye_height: 0.0,
            wall_attenuation: 0.25,
            ..Default::default()
        };
        let guard = (Transform::default(), AiAgent::default(), watch);
        let guard = world.spawn(guard).unwrap();
        let mut places = [Vec3::new(1.0, 0.0, 3.0), Vec3::new(-1.0, 0.0, 5.0)];
        if !nearer_first {
            places.reverse();
        }
        for position in places {
            let at = Transform {
                position,
                ..Default::default()
            };
            world.spawn((at, Perceivable::default())).unwrap();
            ai.noise(og_ai::Noise {
                position,
                loudness: 1.0,
                source: 0,
                tag: 0,
            });
        }
        world.step().unwrap();
        let p = world.get::<Perception>(guard).unwrap();
        let open = Vec3::new(-1.0, 0.0, 5.0);
        assert!(p.sees && p.heard);
        assert_eq!((p.last_seen, p.heard_at), (open, open));
    }
}
