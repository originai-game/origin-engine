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
