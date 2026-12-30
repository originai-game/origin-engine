//! og.Resident and og.ResidentLook on a world: a day by the clock and the
//! weather, the same after a restore, and one who is a whole person near a
//! player and one of the crowd again beyond, in the same step.

use super::fetched::Fetched;
use og_core::glam::{Mat4, Vec3};
use og_render::{RenderScene, RgbaImage};
use og_runtime::wire::{ToJson, WireValue};
use og_runtime::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

/// Four houses along a street, a smithy for five, a square under the sky
/// and an inn.
const SPOTS: &str = "import {file} from '@origingame/engine/author';
const spot=(id,kind,x,z,capacity,more={})=>({id,values:{kind,position:[x,0,z],capacity,...more}});
export default file.table({record:'og.Spot',rows:[
 ...[0,1,2,3].map((i)=>spot('house-'+i,'home',i*8,0,2,{sheltered:true,building:'house-'+i})),
 spot('smithy','work',10,14,5,{role:'smith',sheltered:true}),
 spot('square','meet',20,14,8),
 spot('inn','eat',30,10,8,{sheltered:true}),
 spot('gate','start',99,99,1),
]});";

struct Town {
    engine: u32,
    town: u64,
}

fn town(root: &std::path::Path, clock: Value) -> Town {
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 4 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    og_engine_write_resource(engine, "og.DayNight".into(), &wire(clock)).unwrap();
    let desc = json!({ "spots": ["base/spots"] });
    let town = og_town_open(engine, Some(&wire(desc))).unwrap();
    Town { engine, town }
}

impl Town {
    fn insert(&self, e: f64, part: &str, value: Value) {
        og_world_insert(self.engine, e, part.into(), Some(&wire(value))).unwrap();
    }

    fn set(&self, e: f64, part: &str, value: Value) {
        og_world_set(self.engine, e, part.into(), &wire(value)).unwrap();
    }

    fn get(&self, e: f64, part: &str) -> Value {
        og_world_get(self.engine, e, part.into()).unwrap().to_json()
    }

    fn has(&self, e: f64, part: &str) -> bool {
        og_world_get(self.engine, e, part.into()).is_ok()
    }

    fn run(&self, ticks: u32) {
        let mut left = ticks;
        while left > 0 {
            let answer = og_engine_advance(self.engine, left.min(60));
            assert!(answer.ok, "{answer:?}");
            left -= left.min(60);
        }
    }

    fn settle(&self, count: u32) -> Vec<f64> {
        let who = json!({ "count": count, "seed": 2 });
        let starts = og_town_residents(self.engine, self.town as f64, Some(&wire(who))).unwrap();
        (starts.iter())
            .map(|s| {
                let at = json!({ "position": place(s.position) });
                let e = og_world_spawn(self.engine, Some(&wire(at))).unwrap() as f64;
                self.insert(e, "og.NavAgent", json!({ "faceMovement": true }));
                let own = json!({ "town": self.town, "home": s.home, "work": s.work,
                    "seed": s.seed, "pace": s.pace });
                self.insert(e, "og.Resident", own);
                e
            })
            .collect()
    }

    fn player(&self, at: Vec3) -> f64 {
        let at = json!({ "position": place(at) });
        let e = og_world_spawn(self.engine, Some(&wire(at))).unwrap() as f64;
        self.insert(e, "og.CharacterController", json!({}));
        e
    }

    fn hash(&self) -> String {
        let og_runtime::wire::DumpResult::World(w) =
            og_engine_probe_dump(self.engine, None).unwrap()
        else {
            panic!("a world dump");
        };
        w.hash
    }
}

fn place(p: Vec3) -> Value {
    json!({ "x": p.x, "y": p.y, "z": p.z })
}

fn position(v: &Value) -> Vec3 {
    let p = &v["position"];
    Vec3::new(num(&p["x"]), num(&p["y"]), num(&p["z"]))
}

fn num(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}

/// Ways a town's day could fail at this boundary: the clock, the weather or
/// a danger is not read, a spot's row is taken for another's, one spoken to
/// walks on, or a restored town lives another day.
#[test]
fn a_town_lives_by_its_clock_and_the_same_after_a_restore() {
    let root = super::temp::TempDir::new("town-day");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/spots.ts"), SPOTS).unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    // An hour in 20 s.
    let t = town(&root, json!({ "enabled": true, "start": 5, "speed": 0.05 }));
    let row = |id: &str| og_table_row(t.engine, "base/spots".into(), id.into()).unwrap() as f64;
    let people = t.settle(0);
    assert_eq!(people.len(), 8, "two to a house");
    let at = |spot: &str, state: &str| {
        let spot = row(spot);
        (people.iter().map(|e| t.get(*e, "og.Resident")))
            .filter(|r| r["spot"].as_f64() == Some(spot))
            .filter(|r| state.is_empty() || r["state"] == state)
            .count()
    };
    t.run(60);
    let homes = || {
        (0..4)
            .map(|i| at(&format!("house-{i}"), "there"))
            .sum::<usize>()
    };
    assert_eq!(homes(), 8);

    // A quarter to ten: the smiths at work, the others on the square.
    t.run(5700);
    let about = || at("square", "there") + at("square", "talking");
    let smiths = || at("smithy", "there") + at("smithy", "talking");
    assert_eq!((smiths(), about()), (5, 3));
    let save = og_world_snapshot(t.engine, None).unwrap();

    // It rains: the square empties into the inn.
    let rain = json!({ "kind": "rain", "change": 0 });
    og_engine_write_resource(t.engine, "og.Weather".into(), &wire(rain)).unwrap();
    t.run(900);
    assert_eq!((smiths(), about(), at("square", "")), (5, 0, 0));

    let lived = || {
        og_world_restore(t.engine, save.clone(), None).unwrap();
        t.run(300);
        // A smith is spoken to, and the forge catches fire after.
        let smith = people[(people.iter())
            .position(|e| t.get(*e, "og.Resident")["work"] != json!(0))
            .unwrap()];
        let far = t.player(Vec3::new(40.0, 0.0, 40.0));
        t.set(smith, "og.Resident", json!({ "attending": far }));
        t.run(120);
        assert_eq!(t.get(smith, "og.Resident")["state"], "attending");
        let body = t.get(smith, "og.Transform");
        let q = &body["quaternion"];
        let turned =
            og_core::glam::Quat::from_xyzw(num(&q["x"]), num(&q["y"]), num(&q["z"]), num(&q["w"]));
        let to = (Vec3::new(40.0, 0.0, 40.0) - position(&body)).normalize();
        assert!((turned * Vec3::Z).dot(to) > 0.99, "it faces them");
        let desc = json!({ "position": place(Vec3::new(10.0, 0.0, 14.0)) });
        let fire = og_world_spawn(t.engine, Some(&wire(desc))).unwrap() as f64;
        t.insert(fire, "og.Danger", json!({ "radius": 6 }));
        t.run(600);
        assert_eq!(at("smithy", ""), 0);
        let gone = t.get(smith, "og.Resident");
        assert_eq!(gone["reason"], "danger");
        t.hash()
    };
    assert_eq!(lived(), lived());
    let named = og_town_close(t.engine, t.town as f64).unwrap_err();
    assert!(named.contains("og.Resident"), "{named}");
    assert!(og_engine_destroy(t.engine));
}

/// One who moves to another town lives by its places, not by those worked out
/// for them in the first.
#[test]
fn one_who_moves_to_another_town_goes_to_its_places() {
    let root = super::temp::TempDir::new("town-move");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/spots.ts"), SPOTS).unwrap();
    // The same rows, their houses along another street.
    let other = SPOTS.replace("i*8,0,2", "i*8,60,2");
    assert_ne!(other, SPOTS);
    std::fs::write(root.join("content/other.ts"), other).unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let t = town(
        &root,
        json!({ "enabled": true, "start": 2, "speed": 0.0001 }),
    );
    let desc = json!({ "spots": ["base/other"] });
    let second = og_town_open(t.engine, Some(&wire(desc))).unwrap();
    let one = t.settle(1)[0];
    t.run(10);
    let goal = || num(&t.get(one, "og.NavAgent")["target"]["z"]);
    assert!(goal().abs() < 5.0, "home in the first: {}", goal());

    let was = t.get(one, "og.Resident");
    let house = (0..4)
        .map(|i| format!("house-{i}"))
        .find(|id| {
            let row = og_table_row(t.engine, "base/spots".into(), id.clone()).unwrap();
            was["home"].as_f64() == Some(row as f64)
        })
        .unwrap();
    let home = og_table_row(t.engine, "base/other".into(), house).unwrap();
    let moved = json!({ "town": second, "home": home, "spot": home, "work": 0 });
    t.set(one, "og.Resident", moved);
    t.run(10);
    assert!(
        (goal() - 60.0).abs() < 5.0,
        "home in the second: {}",
        goal()
    );
    assert!(og_engine_destroy(t.engine));
}

/// Each skinned body a frame draws: its joint in the world and its tint.
type Bodies = Vec<(Mat4, Vec3)>;
struct Drawn(Rc<RefCell<(Bodies, Bodies)>>);
impl RenderBackend for Drawn {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let o = &scene.objects;
        let crowd = (o.crowds.iter().flat_map(|c| &c.members)).map(|m| {
            let clip = &o.baked_clips[m.pose.clip as usize];
            (m.transform * clip.palette(m.pose.frame)[0], m.fx.tint)
        });
        let whole = (o.skinned_instances.iter()).map(|i| {
            let palette = &o.joint_palettes[i.palette as usize].matrices;
            (i.transform * palette[0], i.fx.tint)
        });
        *self.0.borrow_mut() = (crowd.collect(), whole.collect());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// Ways the change from the crowd to a whole person and back could show or
/// matter: both or neither is drawn, another size or shade, a jump in the
/// step, what they do starts over, or a restore between leaves them half.
#[test]
fn one_near_a_player_is_the_same_person_as_far_away() {
    let root = super::temp::TempDir::new("town-look");
    super::model_animation::turning_triangle(&root);
    std::fs::write(root.join("content/spots.ts"), SPOTS).unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let t = town(&root, json!({ "enabled": true, "start": 2, "speed": 0 }));
    let drawn = Rc::new(RefCell::new(Default::default()));
    set_render_backend(t.engine, Some(Box::new(Drawn(drawn.clone())))).unwrap();
    let body = og_load_gltf(t.engine, "base/body".into(), None).unwrap();
    let rig = og_load_animation(t.engine, "base/body".into()).unwrap();
    let one = t.settle(1)[0];
    let clip = rig.clips[0].clip;
    t.insert(one, "og.Model", json!({ "asset": body }));
    let crowd = json!({ "skeleton": rig.skeleton, "seed": 9 });
    t.insert(one, "og.CrowdAnimation", crowd);
    t.insert(
        one,
        "og.ResidentLook",
        json!({ "idle": clip, "walk": clip }),
    );
    let home = position(&t.get(one, "og.Transform"));

    // How far through the clip's quarter turn a body is drawn, of 1 s.
    let turn = |m: &Mat4| {
        let x = m.x_axis.truncate();
        og_core::math::atan2(-x.z, x.x) / std::f32::consts::FRAC_PI_2
    };
    // A tick and its frame: whether whole, how far through, its size, tint.
    let tick = || {
        t.run(1);
        assert!(og_engine_frame(t.engine, 0.0).ok);
        let (crowd, whole): (Bodies, Bodies) = drawn.borrow().clone();
        assert_eq!(crowd.len() + whole.len(), 1, "one body is drawn");
        let (m, tint) = *crowd.first().or(whole.first()).unwrap();
        let size = Vec3::new(m.x_axis.length(), m.y_axis.length(), m.z_axis.length());
        (!whole.is_empty(), turn(&m), size, tint)
    };
    t.run(400);
    let (whole, mut was, size, tint) = tick();
    assert!(!whole && (size.y - 1.0).abs() > 1e-4 && tint != Vec3::ONE);
    // (A blend of two baked frames is a hair smaller than either.)
    let mut on = |ticks: u32, whole: bool| {
        for k in 0..ticks {
            let (is, now, big, shade) = tick();
            assert!(is == whole || k < 2, "tick {k}");
            assert!((big - size).abs().max_element() < 1e-3, "{big} not {size}");
            assert!((shade - tint).abs().max_element() < 1e-4);
            // A tick is a 60th of the clip; the crowd's own stride swings
            // each end of it 3 % wider or less.
            let step = (now - was + 0.5).rem_euclid(1.0) - 0.5;
            assert!((-0.05..0.08).contains(&step), "tick {k}: {was} to {now}");
            was = now;
        }
    };
    on(30, false);
    let near = t.player(home + Vec3::X * 4.0);
    let save = og_world_snapshot(t.engine, None).unwrap();
    on(100, true);
    assert!(t.has(one, "og.Skeleton") && t.has(one, "og.AnimationPlayer"));
    let hash = t.hash();
    t.set(
        near,
        "og.Transform",
        json!({ "position": place(home + Vec3::X * 60.0) }),
    );
    on(100, false);
    assert!(!t.has(one, "og.Skeleton") && !t.has(one, "og.AnimationPlayer"));
    assert_eq!(t.get(one, "og.Resident")["state"], "there");
    og_world_restore(t.engine, save, None).unwrap();
    t.run(100);
    assert_eq!(t.hash(), hash);
    assert!(og_engine_destroy(t.engine));
}

/// The lit rooms of each instance a frame draws, by where it stands, and
/// what a pane gives off.
type Lights = (Vec<(i32, u32)>, Vec3);
struct Panes(Rc<RefCell<Lights>>);
impl RenderBackend for Panes {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let lit = scene.objects.instances.iter();
        let lit = lit.map(|i| (i.transform.w_axis.x.round() as i32, i.fx.lit));
        *self.0.borrow_mut() = (lit.collect(), scene.atmosphere.window_light);
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// Ways the windows could be lit wrong: by day, in a house whose people are
/// out or asleep, dark over someone awake, on a wall, lit in an abandoned
/// house or against og.WindowLight, brighter with the look's exposure, or the
/// world is another for it.
#[test]
fn windows_are_lit_where_someone_is_home_and_awake() {
    let root = super::temp::TempDir::new("town-windows");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("content/spots.ts"), SPOTS).unwrap();
    let corners = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let bytes: Vec<u8> = corners.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(root.join("assets/pane.bin"), &bytes).unwrap();
    let pane = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"pane.bin","byteLength":36}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "materials":[{"name":"wall"},{"name":"glass","alphaMode":"BLEND",
            "pbrMetallicRoughness":{"baseColorFactor":[1,1,1,0.5]},"extras":{"ogMaterial":{"windowRooms":6}}}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0},{"attributes":{"POSITION":0},"material":1}]}],
        "nodes":[{"mesh":0}], "scenes":[{"nodes":[0]}], "scene":0
    });
    std::fs::write(root.join("assets/pane.gltf"), pane.to_string()).unwrap();
    std::fs::write(
        root.join("content/pane.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/pane.gltf'});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());

    // The four houses of the street and one nobody has to do with, 99 m on.
    let night = |hour: f32, people: u32| {
        let t = town(&root, json!({ "enabled": true, "start": hour, "speed": 0 }));
        let drawn = Rc::new(RefCell::new(Default::default()));
        set_render_backend(t.engine, Some(Box::new(Panes(drawn.clone())))).unwrap();
        let pane = og_load_gltf(t.engine, "base/pane".into(), None).unwrap();
        let storeys: Vec<f64> = (0..5)
            .map(|i| {
                let (name, x) = match i {
                    4 => ("ruin".to_string(), 99.0),
                    i => (format!("house-{i}"), i as f32 * 8.0),
                };
                let at = json!({ "name": name, "position": place(Vec3::X * x) });
                let house = og_world_spawn(t.engine, Some(&wire(at))).unwrap() as f64;
                let own = json!({ "name": format!("{name}/storey-0"), "parent": house });
                let storey = og_world_spawn(t.engine, Some(&wire(own))).unwrap() as f64;
                t.insert(storey, "og.Model", json!({ "asset": pane }));
                storey
            })
            .collect();
        let people = if people > 0 {
            t.settle(people)
        } else {
            Vec::new()
        };
        t.run(60);
        (t, drawn, storeys, people)
    };
    // The house at each `x` that has a light on, and how many walls do.
    let look = |t: &Town, drawn: &Rc<RefCell<Lights>>| {
        assert!(og_engine_frame(t.engine, 0.0).ok);
        let (all, light) = drawn.borrow().clone();
        assert_eq!(all.len(), 10, "a wall and a pane each");
        let mut lit: Vec<i32> = all
            .iter()
            .filter(|(_, l)| *l != 0)
            .map(|(x, _)| *x)
            .collect();
        lit.sort_unstable();
        assert!(
            lit.windows(2).all(|w| w[0] != w[1]),
            "a wall is lit: {all:?}"
        );
        assert!(lit.is_empty() || light.min_element() > 0.0);
        lit
    };
    let share = |t: &Town, value: Value| {
        og_engine_write_resource(t.engine, "og.WindowLight".into(), &wire(value)).unwrap();
    };

    let (t, drawn, storeys, people) = night(21.8, 3);
    let homes: std::collections::BTreeSet<i32> = (people.iter())
        .map(|e| t.get(*e, "og.Resident"))
        .filter(|r| r["state"] == "there")
        .map(|r| {
            let row = |i: &i32| {
                let row = og_table_row(t.engine, "base/spots".into(), format!("house-{}", i / 8));
                row.unwrap() as f64
            };
            let at = r["spot"].as_f64().unwrap();
            [0, 8, 16, 24]
                .into_iter()
                .find(|i| row(i) == at)
                .expect("they are home")
        })
        .collect();
    assert!(!homes.is_empty() && homes.len() < 4, "{homes:?}");
    let hash = t.hash();
    let at_home = |lit: &[i32]| lit.iter().copied().filter(|x| *x < 99).collect::<Vec<_>>();
    // Nobody lives in the fourth house, so it has its share of lights too.
    share(&t, json!({ "share": 0 }));
    assert_eq!(look(&t, &drawn), homes.iter().copied().collect::<Vec<_>>());
    share(&t, json!({ "share": 1 }));
    assert_eq!(look(&t, &drawn), [0, 8, 16, 24, 99]);
    // One flashes: its light is gone, and back after.
    let x = *homes.first().unwrap();
    t.set(storeys[x as usize / 8], "og.Model", json!({ "flash": 1 }));
    assert_eq!(at_home(&look(&t, &drawn)).len(), 4, "the bits stay its own");
    t.set(storeys[x as usize / 8], "og.Model", json!({ "flash": 0 }));
    // They walk out at once.
    let square = og_table_row(t.engine, "base/spots".into(), "square".into()).unwrap();
    for e in &people {
        t.set(*e, "og.Resident", json!({ "sent": square }));
    }
    t.run(5);
    let mut others = vec![0, 8, 16, 24, 99];
    others.retain(|x| !homes.contains(x));
    assert_eq!(look(&t, &drawn), others, "everyone is out");
    share(&t, json!({ "share": 1, "enabled": false }));
    assert_eq!(look(&t, &drawn), [0; 0]);
    assert_ne!(t.hash(), hash, "(named, it is a resource as any)");
    assert!(og_engine_destroy(t.engine));

    // Never named, it lights them, and the world is no other for a frame.
    let (t, drawn, ..) = night(21.8, 0);
    let hash = t.hash();
    assert!(!look(&t, &drawn).is_empty());
    assert_eq!(t.hash(), hash);
    // A look's exposure brightens the frame, not them.
    let own = drawn.borrow().1;
    let brighter = wire(json!({ "exposure": 1.9 }));
    og_engine_write_resource(t.engine, "og.RenderSettings".into(), &brighter).unwrap();
    look(&t, &drawn);
    assert!((drawn.borrow().1 * 1.9).abs_diff_eq(own, 1e-4));
    assert!(og_engine_destroy(t.engine));
    // Without a clock it is evening once the light drawn, the sun, has set.
    let (t, drawn, ..) = night(12.0, 0);
    og_engine_write_resource(
        t.engine,
        "og.DayNight".into(),
        &wire(json!({ "enabled": false })),
    )
    .unwrap();
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let light = |x: f32| json!({ "quaternion": { "x": x, "y": 0, "z": 0, "w": half } });
    let sun = og_world_spawn(t.engine, Some(&wire(light(-half)))).unwrap() as f64;
    t.insert(sun, "og.DirectionalLight", json!({}));
    assert_eq!(look(&t, &drawn), [0; 0], "it stands overhead");
    t.set(sun, "og.Transform", light(half));
    assert!(!look(&t, &drawn).is_empty(), "it has set");
    assert!(og_engine_destroy(t.engine));
    for (hour, people) in [(3.0, 8), (12.0, 8)] {
        let (t, drawn, ..) = night(hour, people);
        assert_eq!(look(&t, &drawn), [0; 0], "at {hour}");
        assert!(og_engine_destroy(t.engine));
    }
}

/// A house of two rooms, one behind the other, a vault behind them without a
/// door, and the street before it, with a bench beside its end.
const HOUSE: &str = "import {file} from '@origingame/engine/author';
const spot=(id,kind,x,capacity,more={})=>({id,values:{kind,position:[x,0,0],capacity,...more}});
const indoors={sheltered:true,building:'house',yaw:Math.PI/2};
export default file.table({record:'og.Spot',rows:[
 spot('bed','home',1.3,2,indoors),
 spot('cellar','work',4.4,2,indoors),
 spot('square','meet',-6,4),
 spot('vault','meet',7.3,2),
 spot('bench','meet',-10.5,2),
]});";

/// Ways going in at a door could fail: they walk through the shut leaf, the
/// first shuts it on the second or on a player, it stays open behind them or
/// one that stood open is shut, they vanish while it still stands ajar, two
/// from either side block each other, one held open by a player keeps its
/// opener from the next, one whose entity is unloaded holds them up, they
/// wait for ever at one they cannot open or before a room without one, never
/// get to a spot beside the floor, or a world restored with someone in
/// the doorway goes on another way.
#[test]
fn people_open_doors_go_in_and_shut_them() {
    let root = super::temp::TempDir::new("town-door");
    super::model_animation::turning_triangle(&root);
    std::fs::write(root.join("content/spots.ts"), HOUSE).unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let t = town(&root, json!({ "enabled": true, "start": 10, "speed": 0 }));
    let body = og_load_gltf(t.engine, "base/body".into(), None).unwrap();
    let rig = og_load_animation(t.engine, "base/body".into()).unwrap();
    const WALLS: [f32; 2] = [0.0, 2.6];
    const BLIND: f32 = 6.2;
    let wall = |x: f32| json!({ "min": place(Vec3::new(x - 0.1, 0.0, -4.0)), "max": place(Vec3::new(x + 0.1, 2.0, 4.0)) });
    let walls = [WALLS[0], WALLS[1], BLIND].map(wall);
    let floor = json!({ "min": place(Vec3::new(-10.0, 0.0, -4.0)),
        "max": place(Vec3::new(8.0, 2.0, 4.0)), "agentRadius": 0.3, "blocked": walls });
    let mesh = og_nav_build(t.engine, Some(&wire(floor))).unwrap().mesh as f64;
    let doors = [0, 1].map(|i| {
        let (x, id) = (WALLS[i], 3 + i as u32);
        let link = json!({ "start": place(Vec3::X * (x - 0.65)),
            "end": place(Vec3::X * (x + 0.65)), "kind": "door", "open": false });
        assert!(og_nav_set_link(t.engine, mesh, id, Some(&wire(link))).unwrap());
        let at = json!({ "position": place(Vec3::new(x, 0.0, -0.45)) });
        let e = og_world_spawn(t.engine, Some(&wire(at))).unwrap() as f64;
        t.insert(
            e,
            "og.Door",
            json!({ "mesh": mesh, "link": id, "swing": 1.5 }),
        );
        e
    });
    let [front, inner] = doors;
    let reaches = |opens: bool| {
        let desc = json!({ "nav": mesh, "from": place(Vec3::X * -6.0), "to": place(Vec3::X * 4.4),
            "opensDoors": opens });
        og_nav_find_path(t.engine, Some(&wire(desc)))
            .unwrap()
            .complete
    };
    assert_eq!((reaches(false), reaches(true)), (false, true));

    let row = |id: &str| og_table_row(t.engine, "base/spots".into(), id.into()).unwrap() as f64;
    let [bed, cellar, square] = ["bed", "cellar", "square"].map(row);
    let [vault, bench] = ["vault", "bench"].map(row);
    let clip = rig.clips[0].clip;
    let people = t.settle(0);
    assert_eq!(people.len(), 2);
    for (i, e) in people.iter().enumerate() {
        t.insert(*e, "og.NavFilter", json!({ "opensDoors": true }));
        t.insert(*e, "og.Model", json!({ "asset": body }));
        let crowd = json!({ "skeleton": rig.skeleton, "seed": i + 1 });
        t.insert(*e, "og.CrowdAnimation", crowd);
        let look = json!({ "idle": clip, "walk": clip, "hiddenIndoors": true });
        t.insert(*e, "og.ResidentLook", look);
        t.set(*e, "og.NavAgent", json!({ "nav": mesh, "radius": 0.3 }));
    }
    let x = |e: f64| position(&t.get(e, "og.Transform")).x;
    let leaf = |door: f64| {
        let d = t.get(door, "og.Door");
        (d["open"] == true, num(&d["ajar"]))
    };
    let shut = || doors.iter().all(|d| leaf(*d) == (false, 0.0));
    // A tick, and what og.interact does for doors.
    let tick = || {
        let was: Vec<f32> = people.iter().map(|e| x(*e)).collect();
        for (i, door) in doors.iter().enumerate() {
            if t.has(*door, "og.Door") {
                let (open, ajar) = leaf(*door);
                og_nav_set_link_open(t.engine, mesh, 3 + i as u32, open).unwrap();
                let to = if open { 1.0 } else { 0.0 };
                let ajar = ajar + (to - ajar).clamp(-1.0 / 24.0, 1.0 / 24.0);
                let ajar = if (ajar - to).abs() < 1e-3 { to } else { ajar };
                t.set(*door, "og.Door", json!({ "ajar": ajar, "linkOpen": open }));
            }
        }
        t.run(1);
        for (e, was) in people.iter().zip(was) {
            for (wall, door) in WALLS.iter().zip(doors) {
                if (was > *wall) != (x(*e) > *wall) && t.has(door, "og.Door") {
                    assert!(leaf(door).1 > 0.8, "through a leaf {} open", leaf(door).1);
                }
            }
            if t.get(*e, "og.Model")["visible"] == false {
                assert!(x(*e) > 0.8, "gone at {}", x(*e));
                let own = t.get(*e, "og.Resident")["doors"].clone();
                for door in own.as_array().unwrap() {
                    let ajar = leaf(door.as_f64().unwrap()).1;
                    assert!(ajar == 0.0, "gone with the door {ajar} open");
                }
            }
        }
    };
    let until = |what: &str, most: u32, done: &dyn Fn() -> bool| {
        let n = (0..most).find(|_| {
            tick();
            done()
        });
        assert!(n.is_some(), "never {what}");
    };
    let is_at = |e: f64, spot: f64| {
        let r = t.get(e, "og.Resident");
        (r["state"] == "there" || r["state"] == "talking") && r["spot"].as_f64() == Some(spot)
    };
    let all_at = |spot: f64| people.iter().all(|e| is_at(*e, spot));
    let send = |e: f64, to: f64| t.set(e, "og.Resident", json!({ "sent": to }));
    let send_all = |to: f64| people.iter().for_each(|e| send(*e, to));
    let in_doorway = || people.iter().any(|e| x(*e).abs() < 0.3);

    // Out of the house by both doors.
    send_all(square);
    until("on the square", 1200, &|| all_at(square));
    assert!(shut(), "shut behind them");

    // In again a step apart, a save taken with one in the doorway.
    let nearer = usize::from(x(people[1]) > x(people[0]));
    send(people[nearer], bed);
    (0..30).for_each(|_| tick());
    send(people[1 - nearer], bed);
    until("in the doorway", 900, &in_doorway);
    let save = og_world_snapshot(t.engine, None).unwrap();
    let home = || {
        let mut shuts = 0;
        for _ in 0..400 {
            let was = leaf(front).0;
            tick();
            shuts += u32::from(was && !leaf(front).0);
        }
        assert!(all_at(bed) && shut());
        assert_eq!(shuts, 1, "held for the second");
        let hidden = |e: &f64| t.get(*e, "og.Model")["visible"] == false;
        assert!(people.iter().all(hidden));
        t.hash()
    };
    let first = home();
    og_world_restore(t.engine, save, None).unwrap();
    assert_eq!(home(), first);

    // One goes out as the other comes in.
    send(people[0], square);
    until("out", 900, &|| is_at(people[0], square));
    (0..60).for_each(|_| tick());
    // (Both before the door at once: the one inside sets out later.)
    send(people[0], bed);
    until("at the door", 900, &|| x(people[0]) > -1.4);
    send(people[1], square);
    until("past each other", 900, &|| {
        is_at(people[0], bed) && is_at(people[1], square)
    });
    until("shut", 90, &shut);

    // A player in the doorway keeps it open until they go, and its opener
    // goes on through the next.
    let player = t.player(Vec3::new(-6.0, 0.0, 3.0));
    send_all(cellar);
    until("in the doorway", 900, &in_doorway);
    t.set(
        player,
        "og.Transform",
        json!({ "position": place(Vec3::ZERO) }),
    );
    until("in the cellar", 1200, &|| all_at(cellar));
    until("the inner one shut", 90, &|| leaf(inner) == (false, 0.0));
    assert!(leaf(front).0, "not on the player");
    t.set(
        player,
        "og.Transform",
        json!({ "position": place(Vec3::Z * 3.0) }),
    );
    until("shut", 60, &shut);

    // One that stood open stays so.
    t.set(front, "og.Door", json!({ "open": true }));
    send_all(square);
    until("on the square", 1200, &|| all_at(square));
    (0..60).for_each(|_| tick());
    assert_eq!((leaf(front).0, leaf(inner).0), (true, false));

    // One on a lever they wait at, and give up.
    let lever = og_world_spawn(t.engine, None).unwrap() as f64;
    t.insert(lever, "og.Toggle", json!({}));
    t.set(front, "og.Door", json!({ "open": false, "toggle": lever }));
    send_all(bed);
    let refuses = |e: &f64| {
        let r = t.get(*e, "og.Resident");
        r["state"] == "idle" && r["refused"].as_f64() == Some(bed)
    };
    until("given up", 1500, &|| people.iter().all(refuses));
    assert!(people.iter().all(|e| x(*e) < 0.0) && !leaf(front).0);

    // One that is unloaded lets them through.
    og_world_despawn(t.engine, front).unwrap();
    send_all(cellar);
    until("in the cellar", 1200, &|| all_at(cellar));

    // No door leads into the vault: they go as far as they can, and give up.
    send_all(vault);
    let turns_back = |e: &f64| t.get(*e, "og.Resident")["refused"].as_f64() == Some(vault);
    until("given up", 1200, &|| people.iter().all(turns_back));
    until("in bed", 1200, &|| all_at(bed));

    // The floor ends short of the bench: from there they are at it, and stay.
    send_all(bench);
    until("at the bench", 1200, &|| all_at(bench));
    for _ in 0..120 {
        tick();
        assert!(all_at(bench) && people.iter().all(|e| x(*e) > -10.0));
    }
    assert!(og_engine_destroy(t.engine));
}

/// Ways crossing a street could fail at this boundary: a car drives through
/// someone, people stand at the kerb for as long as traffic goes by, both
/// wait for each other for ever, or a restored town crosses otherwise.
#[test]
fn people_and_cars_let_each_other_by_at_a_street() {
    let root = super::temp::TempDir::new("town-street");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/spots.ts"), SPOTS).unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    // To work and the square, all over one street, in the first half minute.
    let t = town(
        &root,
        json!({ "enabled": true, "start": 7.1, "speed": 0.03 }),
    );
    let end = |x: f32| place(Vec3::new(x, 0.0, 7.0));
    let streets = json!({ "streets": [{ "points": [end(-40.0), end(70.0)] }] });
    let roads = og_traffic_roads(t.engine, Some(&wire(streets))).unwrap() as f64;
    let many = json!({ "count": 12, "apart": 9 });
    let cars: Vec<f64> = (og_traffic_starts(t.engine, roads, Some(&wire(many)))
        .unwrap()
        .iter())
    .map(|s| {
        let q = s.quaternion;
        let at = json!({ "position": place(s.position),
                "quaternion": { "x": q.x, "y": q.y, "z": q.z, "w": q.w } });
        let e = og_world_spawn(t.engine, Some(&wire(at))).unwrap() as f64;
        t.insert(e, "og.Driver", json!({ "roads": roads }));
        e
    })
    .collect();
    let people = t.settle(0);
    let save = og_world_snapshot(t.engine, None).unwrap();
    let mut stood = vec![0u32; people.len()];
    let (mut longest, mut waited) = (0, 0);
    for tick in 0..2400 {
        t.run(1);
        let drives: Vec<(Vec3, Vec3, f32)> = (cars.iter())
            .map(|c| {
                let at = t.get(*c, "og.Transform");
                let q = &at["quaternion"];
                let q = og_core::glam::Quat::from_xyzw(
                    num(&q["x"]),
                    num(&q["y"]),
                    num(&q["z"]),
                    num(&q["w"]),
                );
                let speed = num(&t.get(*c, "og.Driver")["speed"]);
                (position(&at), q * Vec3::Z, speed)
            })
            .collect();
        for (i, e) in people.iter().enumerate() {
            let agent = t.get(*e, "og.NavAgent");
            let p = position(&t.get(*e, "og.Transform"));
            for (at, way, speed) in &drives {
                let d = p - *at;
                let hit = d.dot(*way).abs() < 2.25 && d.cross(*way).length() < 0.9;
                assert!(
                    !hit || *speed < 0.1,
                    "{tick}: {speed} m/s through one at {p}"
                );
            }
            let holds = num(&agent["heldUntil"]) > tick as f32;
            waited += u32::from(holds);
            stood[i] = if holds { stood[i] + 1 } else { 0 };
            longest = longest.max(stood[i]);
        }
    }
    assert!(waited > 0, "nobody ever met a car");
    assert!(longest <= 240, "one stood {longest} ticks at the kerb");
    for e in &people {
        let who = t.get(*e, "og.Resident");
        assert!(who["state"] != "going", "still on the way: {who}");
    }
    let hash = t.hash();
    og_world_restore(t.engine, save, None).unwrap();
    t.run(2400);
    assert_eq!(t.hash(), hash);
    assert!(og_engine_destroy(t.engine));
}
