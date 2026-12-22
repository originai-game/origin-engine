//! og.terrain's run-time writes: a created terrain's hole map is world state
//! a restore replays, a terrain or an instance set made at run time is freed
//! only once nothing names it, and a freed handle names nothing again.

use super::*;
use crate::host::wire::{WireValue, encode_value};
use crate::{
    Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_game_game,
    og_host_begin_bundle, og_world_despawn, og_world_insert, og_world_restore, og_world_snapshot,
    og_world_spawn, set_hooks,
};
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
    encode_value(&WireValue::from(v))
}

fn make_engine() -> u32 {
    set_hooks(Rc::new(NoHooks));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    og_engine_create(game, &wire(json!({}))).unwrap()
}

fn tick(world: u32) {
    let answer = og_engine_advance(world, 1);
    assert!(answer.ok, "{answer:?}");
}

/// A flat 5 × 5 terrain over 8 m × 8 m: sixteen cells of 2 m.
fn flat(world: u32) -> TerrainInfo {
    og_terrain_create(
        world,
        Some(&wire(json!({
            "size": { "x": 8, "y": 8 },
            "columns": 5,
            "rows": 5,
            "heights": vec![0.0; 25],
        }))),
    )
    .unwrap()
}

/// Whether the cell under world (`x`, `z`) is a hole.
fn hole(world: u32, data: u64, x: f32, z: f32) -> bool {
    og_terrain_sample(world, Some(&wire(json!({ "data": data, "x": x, "z": z }))))
        .unwrap()
        .hole
}

fn holes(cut: &[usize]) -> Vec<u8> {
    let mut map = vec![0u8; 16];
    for &c in cut {
        map[c] = 1;
    }
    wire(json!(map))
}

#[test]
fn a_hole_map_is_world_state_a_restore_replays() {
    let world = make_engine();
    let t = flat(world);
    assert!(!t.holes);
    // The first cell is the one at -x, -z.
    let cut = og_terrain_set_holes(world, t.data as f64, &holes(&[0])).unwrap();
    assert_eq!(cut.samples, 1);
    assert!(hole(world, t.data, -3.0, -3.0));
    assert!(!hole(world, t.data, 3.0, 3.0));
    let refused =
        og_terrain_set_holes(world, t.data as f64, &wire(json!(vec![1u8; 15]))).unwrap_err();
    assert!(refused.contains("16"), "{refused}");
    tick(world);
    let save = og_world_snapshot(world, None).unwrap();

    // Another map after the save: one cell filled, another cut.
    let moved = og_terrain_set_holes(world, t.data as f64, &holes(&[15])).unwrap();
    assert_eq!(moved.samples, 2);
    assert!(!hole(world, t.data, -3.0, -3.0));
    assert!(hole(world, t.data, 3.0, 3.0));

    og_world_restore(world, save, None).unwrap();
    // The batch query itself must replay the save before the next tick.
    let grid = og_terrain_sample_grid(
        world,
        Some(&wire(json!({
            "first": { "data": t.data, "x": 7, "z": -3, "origin": { "x": 10, "y": 2, "z": 0 } },
            "columns": 3, "rows": 2, "spacing": { "x": 4, "y": 6 }
        }))),
    )
    .unwrap();
    assert_eq!(grid.solid, [0, 1, 0, 1, 1, 0]);
    assert_eq!(grid.heights, [2.0; 6]);
    let points = |xz: &[f32]| {
        og_terrain_sample_points(
            world,
            Some(&wire(json!({
                "data": t.data, "origin": { "x": 10, "y": 2, "z": 0 }, "xz": xz
            }))),
        )
    };
    let hits = points(&[11., 3., 7., -3., 15., 3., 11., 3.]).unwrap();
    assert_eq!(hits.solid, [1, 0, 0, 1]);
    assert_eq!(hits.heights, [2.; 4]);
    assert!(points(&[7., 3., 1.]).is_err());
    tick(world);
    assert!(hole(world, t.data, -3.0, -3.0));
    assert!(!hole(world, t.data, 3.0, 3.0));

    // A map that cuts nothing leaves a terrain without holes.
    let filled = og_terrain_set_holes(world, t.data as f64, &holes(&[])).unwrap();
    assert_eq!(filled.samples, 1);
    assert!(!hole(world, t.data, -3.0, -3.0));

    // Any byte but 0 cuts its cell, and a brush elsewhere leaves it cut.
    let mut map = vec![0u8; 16];
    map[0] = 255;
    og_terrain_set_holes(world, t.data as f64, &wire(json!(map))).unwrap();
    assert!(hole(world, t.data, -3.0, -3.0));
    let brush = json!({
        "mode": "fill",
        "center": { "x": 3, "y": 0, "z": 3 },
        "radius": 1,
        "strength": 1,
    });
    og_terrain_edit(world, t.data as f64, Some(&wire(brush))).unwrap();
    assert!(hole(world, t.data, -3.0, -3.0));
}

#[test]
fn removing_overlapping_stamps_keeps_later_edits_and_other_terrains() {
    let world = make_engine();
    let a = flat(world).data;
    let b = flat(world).data;
    let geometry = crate::og_render_box_geometry(
        world,
        Some(&wire(json!({
            "width": 5, "height": 2, "depth": 5
        }))),
    )
    .unwrap();
    let carve = |data: u64, y: i32| {
        og_terrain_stamp(
            world,
            Some(&wire(json!({
                "data": data, "geometry": geometry, "mode": "carve", "depth": 0,
                "meshPosition": { "x": 0, "y": y, "z": 0 }
            }))),
        )
        .unwrap()
        .stamp
    };
    let height = |data: u64| {
        og_terrain_sample(
            world,
            Some(&wire(json!({
                "data": data, "x": 0, "z": 0
            }))),
        )
        .unwrap()
        .height
    };
    let deep = carve(a, -2);
    let shallow = carve(a, -1);
    let other = carve(b, 0);
    assert_eq!(height(a), -3.0);
    assert!(og_terrain_unstamp(world, a as f64, other).is_err());
    og_terrain_unstamp(world, a as f64, deep).unwrap();
    assert_eq!(height(a), -2.0);
    og_terrain_unstamp(world, a as f64, shallow).unwrap();
    assert_eq!(height(a), 0.0);
    assert_eq!(height(b), -1.0);
    assert!(og_terrain_unstamp(world, a as f64, shallow).is_err());
}

#[test]
fn a_created_terrain_is_freed_once_nothing_names_it() {
    let world = make_engine();
    let t = flat(world);
    let ground = og_world_spawn(
        world,
        Some(&wire(json!({ "name": "ground", "bare": true }))),
    )
    .unwrap();
    og_world_insert(
        world,
        ground as f64,
        "og.Terrain".into(),
        Some(&wire(json!({ "data": t.data }))),
    )
    .unwrap();
    let refused = og_terrain_destroy(world, t.data as f64).unwrap_err();
    assert!(refused.contains("og.Terrain"), "{refused}");

    og_world_despawn(world, ground as f64).unwrap();
    og_terrain_destroy(world, t.data as f64).unwrap();
    // The handle names nothing, and the next terrain does not take it.
    assert!(og_terrain_destroy(world, t.data as f64).is_err());
    assert!(og_terrain_set_holes(world, t.data as f64, &holes(&[0])).is_err());
    let eng = engine(world).unwrap();
    assert!(
        !eng.state
            .borrow()
            .physics_heightfields
            .contains_key(&t.geometry)
    );
    let next = flat(world);
    assert_ne!(next.data, t.data);
    assert_ne!(next.geometry, t.geometry);
}

/// An instance in og.procgen.place's layout: upright, unscaled, of `kind`.
fn instance(x: f32, z: f32, kind: u16) -> Vec<u8> {
    let mut b = Vec::with_capacity(32);
    for p in [x, 0.0, z] {
        b.extend_from_slice(&p.to_le_bytes());
    }
    for q in [0i16, 0, 0, 32767] {
        b.extend_from_slice(&q.to_le_bytes());
    }
    for _ in 0..3 {
        b.extend_from_slice(&og_core::half::f32_to_f16(1.0).to_le_bytes());
    }
    b.extend_from_slice(&kind.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b
}

#[test]
fn instances_made_at_run_time_are_replaced_and_freed() {
    let world = make_engine();
    let eng = engine(world).unwrap();
    let two = [instance(1.0, 2.0, 0), instance(-4.0, 0.5, 3)].concat();
    let set = og_terrain_create_instances(world, &wire(json!(two))).unwrap();
    let placed = |set: f64| {
        eng.state
            .borrow()
            .physics_instances
            .get(&(set as u64))
            .cloned()
    };
    let stands = placed(set).unwrap();
    assert_eq!(stands.len(), 2);
    assert_eq!(stands[1].0, 3);
    assert_eq!(stands[1].1, Vec3::new(-4.0, 0.0, 0.5));

    // Not whole instances, and an instance no shape can stand at.
    let cut = og_terrain_create_instances(world, &wire(json!(two[..40].to_vec()))).unwrap_err();
    assert!(cut.contains("32"), "{cut}");
    let mut turned = instance(0.0, 0.0, 0);
    turned[12..20].fill(0);
    assert!(og_terrain_update_instances(world, set, &wire(json!(turned))).is_err());
    assert_eq!(placed(set).unwrap().len(), 2);

    og_terrain_update_instances(world, set, &wire(json!(instance(7.0, 7.0, 1)))).unwrap();
    assert_eq!(placed(set).unwrap().len(), 1);

    // A collider standing shapes at its instances keeps the set.
    let trees =
        og_world_spawn(world, Some(&wire(json!({ "name": "trees", "bare": true })))).unwrap();
    og_world_insert(
        world,
        trees as f64,
        "og.GroundCover".into(),
        Some(&wire(json!({ "instances": set }))),
    )
    .unwrap();
    let refused = og_terrain_destroy_instances(world, set).unwrap_err();
    assert!(refused.contains("og.GroundCover"), "{refused}");
    og_world_despawn(world, trees as f64).unwrap();

    og_terrain_destroy_instances(world, set).unwrap();
    assert!(placed(set).is_none());
    assert!(og_terrain_update_instances(world, set, &wire(json!(two.clone()))).is_err());
    let next = og_terrain_create_instances(world, &wire(json!(two))).unwrap();
    assert_ne!(next, set);
}

/// A terrain with a halo stands on its own samples alone, takes its edges'
/// normals from its neighbours', and keeps an edit of them in a save.
#[test]
fn a_halo_shades_the_edge_and_is_edited_and_saved_with_the_terrain() {
    let world = make_engine();
    // Samples 1 m apart, h = c² + 3r, one more than the 3 × 3 on each side.
    let around = |f: &dyn Fn(i32, i32) -> f32| -> Vec<f32> {
        let at = |i: i32| (i % 5 - 1, i / 5 - 1);
        (0..25).map(|i| f(at(i).0, at(i).1)).collect()
    };
    let heights = around(&|c, r| (c * c + 3 * r) as f32);
    // The second layer on the first column alone.
    let control: Vec<u8> = around(&|c, _| f32::from(u8::from(c == 0)))
        .iter()
        .flat_map(|&v| [255 - v as u8 * 255, v as u8 * 255, 0, 0])
        .collect();
    let desc = |heights: &[f32]| {
        wire(json!({
            "size": { "x": 2, "y": 2 }, "columns": 3, "rows": 3, "halo": 1,
            "heights": heights, "control": control, "layers": [{}, {}],
        }))
    };
    let t = og_terrain_create(world, Some(&desc(&heights))).unwrap();
    assert!(og_terrain_create(world, Some(&desc(&heights[..9]))).is_err());
    let at = |x: f32, z: f32| {
        let at = wire(json!({ "data": t.data, "x": x, "z": z }));
        let s = og_terrain_sample(world, Some(&at)).unwrap();
        (s.height, -s.normal.x / s.normal.y, s.layer, s.inside)
    };
    let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
    for (x, z, height, slope, layer) in [(-1.0, -1.0, 0.0, 0.0, 1), (1.0, 0.0, 7.0, 4.0, 0)] {
        let s = at(x, z);
        assert!(s.0 == height && near(s.1, slope) && s.2 == layer, "{s:?}");
    }
    assert!(!at(2.0, 0.0).3);

    // A brush over the halo alone: no sample of the terrain's own moves.
    let raise = wire(json!({
        "mode": "raise", "center": { "x": 2, "y": 0, "z": 0 },
        "radius": 0.5, "strength": 1, "falloff": 0,
    }));
    let edit = og_terrain_edit(world, t.data as f64, Some(&raise)).unwrap();
    assert_eq!((edit.samples, edit.max_height), (0, 10.0));
    assert!(near(at(1.0, 0.0).1, 4.5));
    let save = og_world_snapshot(world, None).unwrap();
    og_terrain_edit(world, t.data as f64, Some(&raise)).unwrap();
    assert!(near(at(1.0, 0.0).1, 5.0));
    og_world_restore(world, save, None).unwrap();
    assert!(near(at(1.0, 0.0).1, 4.5));
}

/// The terrains each frame shows, and those its cover grows on.
type Shown = Rc<std::cell::RefCell<(Vec<og_render::TerrainHandle>, Vec<og_render::TerrainHandle>)>>;
struct Watch(Shown);
impl crate::RenderBackend for Watch {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &og_render::RenderScene) -> Result<(), String> {
        let t = &scene.world.terrains;
        let shown = t.iter().filter(|t| t.visible).map(|t| t.terrain).collect();
        let grown = scene.world.grass.iter().map(|g| &t[g.terrain]);
        let grown = grown.filter(|t| t.visible).map(|t| t.terrain).collect();
        *self.0.borrow_mut() = (shown, grown);
        Ok(())
    }
    fn texture_uploaded(&self, _: &og_render::RenderScene, _: og_render::TextureHandle) -> bool {
        true
    }
    fn capture(
        &mut self,
        _: &og_render::RenderScene,
        _: u32,
        _: u32,
    ) -> Option<og_render::RgbaImage> {
        None
    }
}

#[test]
fn an_entity_that_takes_other_ground_shows_ground_in_every_frame() {
    let world = make_engine();
    let shown = Shown::default();
    crate::set_render_backend(world, Some(Box::new(Watch(shown.clone())))).unwrap();
    let mut grounds: Vec<TerrainInfo> = (0..4).map(|_| flat(world)).collect();
    // Large enough that no thread has it made by the next frame.
    let large = json!({
        "size": { "x": 1024, "y": 1024 },
        "columns": 1025,
        "rows": 1025,
        "heights": vec![0.0; 1025 * 1025],
    });
    grounds.push(og_terrain_create(world, Some(&wire(large))).unwrap());
    let handles: Vec<_> = grounds
        .iter()
        .map(|t| {
            let i = crate::world::assets::index_of(t.data as f64).unwrap();
            engine(world).unwrap().render.borrow().terrain.loaded[i].render
        })
        .collect();
    let spawn = |name: &str, component: &str, fields: Value| {
        let bare = wire(json!({ "name": name, "bare": true }));
        let e = og_world_spawn(world, Some(&bare)).unwrap() as f64;
        og_world_insert(world, e, component.into(), Some(&wire(fields))).unwrap();
        e
    };
    let data = |i: usize| json!({ "data": grounds[i].data });
    let ground = spawn("ground", "og.Terrain", data(0));
    let grass = spawn("grass", "og.GroundCover", data(0));
    let take = |i: usize| {
        for (e, component) in [(ground, "og.Terrain"), (grass, "og.GroundCover")] {
            crate::og_world_set(world, e, component.into(), &wire(data(i))).unwrap();
        }
    };
    let frame = || {
        tick(world);
        assert!(crate::og_engine_frame(world, 0.0).ok);
        let (shown, grown) = shown.borrow().clone();
        assert_eq!(shown.len(), 1, "one ground: {shown:?}");
        assert_eq!(shown, grown, "its cover on it");
        shown[0]
    };
    // The first is made for the first frame.
    assert_eq!(frame(), handles[0]);
    // The second is made beside the frames: the first stays until then.
    take(1);
    assert_eq!(frame(), handles[0]);
    let came = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame() == handles[1]
    });
    assert!(came, "the second never came");
    assert_eq!(frame(), handles[1]);
    // What it showed is freed: the third is made for that frame.
    take(2);
    og_terrain_destroy(world, grounds[1].data as f64).unwrap();
    assert_eq!(frame(), handles[2]);
    // So is one that waited already, with other ground in view.
    spawn("other", "og.Terrain", data(3));
    let seen = |i: usize| {
        tick(world);
        assert!(crate::og_engine_frame(world, 0.0).ok);
        shown.borrow().0.contains(&handles[i])
    };
    let came = (0..2000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(1));
        seen(3)
    });
    assert!(came, "the other ground never came");
    take(4);
    assert!(seen(2) && !shown.borrow().0.contains(&handles[4]));
    og_terrain_destroy(world, grounds[2].data as f64).unwrap();
    assert!(seen(4), "the ground is gone while its tiles are made");
}
