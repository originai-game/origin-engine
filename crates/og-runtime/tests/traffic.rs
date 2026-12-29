//! og.Driver on a world: the same traffic after a restore, and one car
//! that glides along its lane, is a solid og.Vehicle near a player, stops
//! for them and glides on once they are gone.

use og_runtime::wire::WireValue;
use og_runtime::*;
use serde_json::{Value, json};
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

struct Quiet;

impl Hooks for Quiet {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(path.into())
    }
}

fn world() -> u32 {
    set_hooks(Rc::new(Quiet));
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    og_engine_create(game, &wire(json!({}))).unwrap()
}

fn at(p: [f32; 3]) -> Value {
    json!({ "x": p[0], "y": p[1], "z": p[2] })
}

/// Two streets each way, 100 m apart.
fn roads(engine: u32) -> u64 {
    let street = |a: [f32; 3], b: [f32; 3]| json!({ "points": [at(a), at(b)] });
    let streets = json!([
        street([-100.0, 0.0, 0.0], [100.0, 0.0, 0.0]),
        street([-100.0, 0.0, 100.0], [100.0, 0.0, 100.0]),
        street([-50.0, 0.0, -50.0], [-50.0, 0.0, 150.0]),
        street([50.0, 0.0, -50.0], [50.0, 0.0, 150.0]),
    ]);
    og_traffic_roads(engine, Some(&wire(json!({ "streets": streets })))).unwrap()
}

fn spawn(engine: u32, p: [f32; 3], q: [f32; 4], parts: &[(&str, Value)]) -> f64 {
    let desc =
        json!({ "position": at(p), "quaternion": { "x": q[0], "y": q[1], "z": q[2], "w": q[3] } });
    let e = og_world_spawn(engine, Some(&wire(desc))).unwrap() as f64;
    for (part, value) in parts {
        og_world_insert(engine, e, (*part).into(), Some(&wire(value.clone()))).unwrap();
    }
    e
}

const AHEAD: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

fn field(engine: u32, e: f64, part: &str, name: &str) -> WireValue {
    let WireValue::Object(v) = og_world_get(engine, e, part.into()).unwrap() else {
        panic!("{part} is a record");
    };
    v[name].clone()
}

fn number(engine: u32, e: f64, part: &str, name: &str) -> f64 {
    match field(engine, e, part, name) {
        WireValue::Number(n) => n,
        other => panic!("{part}.{name} is {other:?}"),
    }
}

fn text(engine: u32, e: f64, part: &str, name: &str) -> String {
    match field(engine, e, part, name) {
        WireValue::String(s) => s,
        other => panic!("{part}.{name} is {other:?}"),
    }
}

fn place(engine: u32, e: f64) -> [f64; 3] {
    let WireValue::Object(p) = field(engine, e, "og.Transform", "position") else {
        panic!("a place");
    };
    ["x", "y", "z"].map(|k| match p[k] {
        WireValue::Number(n) => n,
        _ => panic!("a number"),
    })
}

fn run(engine: u32, ticks: u32) {
    for _ in 0..ticks {
        let answer = og_engine_advance(engine, 1);
        assert!(answer.ok, "{answer:?}");
    }
}

fn hash(engine: u32) -> String {
    let ask = json!({ "jsonrpc": "2.0", "id": 1, "method": "snapshot", "params": {} });
    let reply: Value = serde_json::from_str(&call_rpc(engine, &ask.to_string())).unwrap();
    reply["result"]["hash"].as_str().unwrap().to_owned()
}

#[test]
fn traffic_goes_on_the_same_after_a_restore() {
    let engine = world();
    let roads = roads(engine);
    let starts =
        og_traffic_starts(engine, roads as f64, Some(&wire(json!({ "count": 24 })))).unwrap();
    assert_eq!(starts.len(), 24);
    let cars: Vec<f64> = (starts.iter())
        .map(|s| {
            let (p, q) = (s.position.to_array(), s.quaternion.to_array());
            spawn(engine, p, q, &[("og.Driver", json!({ "roads": roads }))])
        })
        .collect();
    run(engine, 600);
    let save = og_world_snapshot(engine, None).unwrap();
    let before: Vec<_> = cars.iter().map(|c| place(engine, *c)).collect();
    run(engine, 900);
    let (after, first) = (hash(engine), place(engine, cars[0]));
    let moved = (cars.iter().zip(&before))
        .filter(|(c, b)| place(engine, **c) != **b)
        .count();
    assert_eq!(moved, 24, "every car goes on");
    og_world_restore(engine, save, None).unwrap();
    run(engine, 900);
    assert_eq!((hash(engine), place(engine, cars[0])), (after, first));
}

#[test]
fn a_car_is_solid_near_a_player_and_stops_for_them() {
    let engine = world();
    let roads = roads(engine);
    let floor = json!({ "shape": "box", "size": at([400.0, 1.0, 400.0]) });
    spawn(engine, [0.0, -0.5, 50.0], AHEAD, &[("og.Collider", floor)]);
    // On the lane that goes +z along x = -50, which keeps to the right: -x.
    let car = spawn(
        engine,
        [-51.7, 0.9, 15.0],
        AHEAD,
        &[
            ("og.RigidBody", json!({ "mass": 1400, "kind": "kinematic" })),
            (
                "og.Collider",
                json!({ "shape": "box", "size": at([1.7, 0.7, 4.2]), "offset": at([0.0, 0.2, 0.0]) }),
            ),
            ("og.Vehicle", json!({ "engineForce": 1200, "maxSpeed": 45 })),
            // To the far side of town and back in: round two corners.
            (
                "og.Driver",
                json!({ "roads": roads, "travelling": true, "destination": at([80.0, 0.0, 100.0]) }),
            ),
        ],
    );
    let kind = || text(engine, car, "og.RigidBody", "kind");
    run(engine, 120);
    assert_eq!(kind(), "kinematic");
    let glided = place(engine, car);
    assert!(
        glided[2] > 16.0 && (glided[0] + 51.75).abs() < 0.05,
        "{glided:?}"
    );
    assert!(
        (0.7..1.1).contains(&glided[1]),
        "it stands on its wheels: {glided:?}"
    );

    let wheels = og_physics_vehicle_wheels(engine, car).unwrap();
    let front = wheels[0].position;
    assert!(
        (front.y - 0.4).abs() < 0.03 && f64::from(front.z) > glided[2] + 1.2,
        "{front:?}"
    );
    assert!(wheels.iter().all(|w| w.contact && w.angular_velocity > 1.0));
    let drawn = |e| {
        let w = og_physics_vehicle_wheels(engine, e).unwrap();
        (w.iter().map(|w| (w.position, w.quaternion))).collect::<Vec<_>>()
    };
    let (save, then) = (og_world_snapshot(engine, None).unwrap(), drawn(car));
    run(engine, 30);
    assert_ne!(drawn(car), then);
    og_world_restore(engine, save, None).unwrap();
    assert_eq!(drawn(car), then, "the wheels are the save's");

    // Someone in the middle of its lane.
    let person = spawn(
        engine,
        [-51.75, 0.95, 70.0],
        AHEAD,
        &[
            ("og.CharacterController", json!({})),
            (
                "og.Collider",
                json!({ "shape": "capsule", "radius": 0.35, "height": 1.8 }),
            ),
        ],
    );
    let mut turned = None;
    let mut most = 0.0f64;
    for t in 0..900 {
        let was = place(engine, car);
        run(engine, 1);
        let now = place(engine, car);
        most = most.max(number(engine, car, "og.Driver", "speed"));
        if turned.is_none() && kind() == "dynamic" {
            turned = Some(t);
        }
        let step = glam::DVec3::from(now).distance(was.into());
        assert!(step < 0.25, "it jumped {step} m at {t}: {was:?} {now:?}");
    }
    assert!(turned.is_some() && most > 6.0, "{turned:?} {most}");
    let stopped = place(engine, car);
    let gap = 70.0 - stopped[2] - 2.25 - 0.35;
    assert_eq!(
        text(engine, car, "og.Driver", "state"),
        "blocked",
        "{gap} m short, {} m/s",
        number(engine, car, "og.Vehicle", "speed")
    );
    assert!(
        (0.5..4.5).contains(&gap),
        "it stopped {gap} m short: {stopped:?}"
    );
    assert!(
        (stopped[0] + 51.75).abs() < 0.4,
        "it kept its lane: {stopped:?}"
    );

    // They go along with it, off the road: it drives the corners by itself.
    let mut off = 0.0f64;
    for _ in 0..3000 {
        let p = place(engine, car);
        let beside = json!({ "position": at([p[0] as f32 + 9.0, 0.95, p[2] as f32 + 9.0]) });
        og_world_set(engine, person, "og.Transform".into(), &wire(beside)).unwrap();
        run(engine, 1);
        if text(engine, car, "og.Driver", "state") == "arrived" {
            break;
        }
        let WireValue::Object(o) = field(engine, car, "og.Driver", "offset") else {
            panic!("an offset");
        };
        if let (WireValue::Number(x), WireValue::Number(z)) = (&o["x"], &o["z"]) {
            off = off.max(glam::DVec2::new(*x, *z).length());
        }
    }
    let there = place(engine, car);
    let doing = text(engine, car, "og.Driver", "state");
    assert_eq!(
        (kind(), doing),
        ("dynamic".into(), "arrived".into()),
        "at {there:?}"
    );
    assert!(
        (there[0] - 80.0).abs() < 2.0 && (there[2] - 101.75).abs() < 0.5,
        "{there:?}"
    );
    assert!(off < 0.9, "it strayed {off} m off its lane");
    og_world_despawn(engine, person).unwrap();
    run(engine, 5);
    assert_eq!(kind(), "kinematic");
}

/// A car at (75, 0) that goes +x along the first of `streets`, 4.8 m wide,
/// and a player near where that ends.
fn beside_a_player(streets: &[[[f32; 3]; 2]]) -> (u32, f64) {
    let engine = world();
    let streets = (streets.iter())
        .map(|[a, b]| json!({ "points": [at(*a), at(*b)], "width": 4.8 }))
        .collect::<Vec<_>>();
    let roads = og_traffic_roads(engine, Some(&wire(json!({ "streets": streets })))).unwrap();
    let floor = json!({ "shape": "box", "size": at([400.0, 1.0, 400.0]) });
    spawn(engine, [0.0, -0.5, 50.0], AHEAD, &[("og.Collider", floor)]);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let car = spawn(
        engine,
        [75.0, 0.9, 1.2],
        [0.0, half, 0.0, half],
        &[
            ("og.RigidBody", json!({ "mass": 1400, "kind": "kinematic" })),
            (
                "og.Collider",
                json!({ "shape": "box", "size": at([1.7, 0.7, 4.2]), "offset": at([0.0, 0.2, 0.0]) }),
            ),
            ("og.Vehicle", json!({ "engineForce": 1200, "maxSpeed": 45 })),
            ("og.Driver", json!({ "roads": roads })),
        ],
    );
    let player = json!({ "shape": "capsule", "radius": 0.35, "height": 1.8 });
    let parts = [
        ("og.CharacterController", json!({})),
        ("og.Collider", player),
    ];
    spawn(engine, [85.0, 0.95, 12.0], AHEAD, &parts);
    (engine, car)
}

/// Round a corner tighter than its wheels steer, a car keeps to its lane.
#[test]
fn a_car_beside_a_player_keeps_its_lane_round_a_tight_corner() {
    let (engine, car) = beside_a_player(&[
        [[0.0; 3], [100.0, 0.0, 0.0]],
        [[100.0, 0.0, 0.0], [100.0, 0.0, 100.0]],
    ]);
    let mut most = 0.0f64;
    for _ in 0..900 {
        run(engine, 1);
        let WireValue::Object(off) = field(engine, car, "og.Driver", "offset") else {
            panic!("an offset");
        };
        let off = ["x", "z"].map(|k| match off[k] {
            WireValue::Number(n) => n,
            _ => panic!("a number"),
        });
        most = most.max((off[0] * off[0] + off[1] * off[1]).sqrt());
        if place(engine, car)[2] > 30.0 {
            assert_eq!(text(engine, car, "og.RigidBody", "kind"), "dynamic");
            assert!(most < 0.3, "it got {most} m off its lane");
            return;
        }
    }
    panic!("it is stuck at {:?}", place(engine, car));
}

/// No car steers round the end of a lane this narrow by its wheels.
#[test]
fn a_car_turns_back_at_a_lanes_end_beside_a_player() {
    let (engine, car) = beside_a_player(&[[[0.0; 3], [100.0, 0.0, 0.0]]]);
    let (mut far, mut back) = (75.0f64, None);
    for t in 0..1800 {
        let was = place(engine, car);
        run(engine, 1);
        let now = place(engine, car);
        let step = glam::DVec3::from(now).distance(was.into());
        assert!(step < 0.25, "it jumped {step} m at {t}: {was:?} {now:?}");
        far = far.max(now[0]);
        if far > 90.0 && now[0] < 80.0 {
            back = Some((t, now, text(engine, car, "og.RigidBody", "kind")));
            break;
        }
    }
    let Some((_, now, kind)) = back else {
        panic!(
            "it is stuck at {:?}, having got to {far}",
            place(engine, car)
        );
    };
    assert!((now[2] + 1.2).abs() < 0.4, "on the other side: {now:?}");
    assert_eq!(kind, "dynamic");
}

/// Wheels that hang from the car and are moved to where they are drawn
/// keep the mount they started with.
#[test]
fn a_gliding_cars_own_wheels_stay_on_the_road() {
    let engine = world();
    let roads = roads(engine);
    let car = spawn(
        engine,
        [-51.7, 0.9, 15.0],
        AHEAD,
        &[
            ("og.RigidBody", json!({ "mass": 1400, "kind": "kinematic" })),
            ("og.Vehicle", json!({})),
            ("og.Driver", json!({ "roads": roads })),
        ],
    );
    let wheels: Vec<f64> = [(0.8, 1.3), (-0.8, 1.3), (0.0, -1.3)]
        .map(|(x, z)| {
            let parts = [
                ("og.VehicleWheel", json!({})),
                ("og.Parent", json!({ "entity": car })),
            ];
            spawn(engine, [x, -0.1, z], AHEAD, &parts)
        })
        .into();
    let mut first = None;
    for _ in 0..60 {
        run(engine, 1);
        let on = place(engine, car);
        let poses = og_physics_vehicle_wheels(engine, car).unwrap();
        assert_eq!(
            poses.iter().map(|w| w.entity as f64).collect::<Vec<_>>(),
            wheels
        );
        let low: Vec<f32> = (poses.iter())
            .map(|w| w.position.y - on[1] as f32)
            .collect();
        for (w, pose) in wheels.iter().zip(&poses) {
            let p = pose.position.to_array();
            let local = [0, 1, 2].map(|i| p[i] - on[i] as f32);
            let moved = json!({ "position": at(local) });
            og_world_set(engine, *w, "og.Transform".into(), &wire(moved)).unwrap();
        }
        let first = first.get_or_insert_with(|| low.clone());
        assert!((low[0] - first[0]).abs() < 1e-4, "{low:?} from {first:?}");
    }
}
