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
    instance_at(Vec3::new(x, 0.0, z), glam::Quat::IDENTITY, Vec3::ONE, kind)
}

fn instance_at(at: Vec3, turn: glam::Quat, scale: Vec3, kind: u16) -> Vec<u8> {
    let mut b = Vec::with_capacity(32);
    for p in at.to_array() {
        b.extend_from_slice(&p.to_le_bytes());
    }
    for q in turn.to_array() {
        b.extend_from_slice(&((q * 32767.0).round() as i16).to_le_bytes());
    }
    for s in scale.to_array() {
        b.extend_from_slice(&og_core::half::f32_to_f16(s).to_le_bytes());
    }
    b.extend_from_slice(&kind.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b
}

/// What falls from a tree lies on what is solid, though nothing else of the
/// renderer's meets a collider: one that sheds nothing asks for none.
#[test]
fn what_trees_shed_meets_the_colliders() {
    let world = make_engine();
    let eng = engine(world).unwrap();
    let insert = |e: u64, name: &str, value: Value| {
        og_world_insert(world, e as f64, name.into(), Some(&wire(value))).unwrap();
    };
    let spawn = || og_world_spawn(world, None).unwrap();
    let roof = spawn();
    let size = json!({ "x": 4, "y": 0.2, "z": 4 });
    insert(roof, "og.Collider", json!({ "shape": "box", "size": size }));
    let crown = crate::og_render_box_geometry(
        world,
        Some(&wire(json!({ "width": 2, "height": 6, "depth": 2 }))),
    )
    .unwrap();
    let vertices = crate::og_render_geometry_info(world, crown as f64)
        .unwrap()
        .vertices as usize;
    let stood = instance_at(Vec3::ZERO, glam::Quat::IDENTITY, Vec3::ONE, 0);
    let set = og_terrain_create_instances(world, &wire(json!(stood))).unwrap();
    let tree = spawn();
    insert(tree, "og.GroundCover", json!({ "instances": set }));
    let paint = crate::og_render_standard_material(world, Some(&wire(json!({})))).unwrap();
    let drawn = json!({ "geometry": crown, "material": paint });
    insert(tree, "og.CoverMesh", drawn);
    let met = |bloom: f32| {
        let foliage = json!({
            "pivots": vec![0.0; 4 * vertices], "anchors": vec![0.0; 4 * vertices],
            "leaves": true, "top": 6, "season": { "season": 1, "bloom": bloom },
        });
        crate::og_render_set_geometry_foliage(world, crown as f64, &wire(foliage)).unwrap();
        tick(world);
        crate::engine::extract_frame(&eng, &eng.world_ref().unwrap(), None, false).unwrap();
        eng.render.borrow().scene.world.colliders.len()
    };
    // With no calendar a cherry stands in flower, and a green tree sheds none.
    assert_eq!([met(0.0), met(14.0)], [0, 1]);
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
    // The box the renderer finds its ground by, asked for before and after.
    let extent = || {
        let rs = eng.render.borrow();
        let set = rs.terrain.instance_sets[crate::world::assets::index_of(set).unwrap()].clone();
        set.unwrap().extent().unwrap()
    };
    let stands = placed(set).unwrap();
    assert_eq!(stands.len(), 2);
    assert_eq!(
        extent(),
        (Vec3::new(-4.0, 0.0, 0.5), Vec3::new(1.0, 0.0, 2.0))
    );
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
    assert_eq!(
        extent(),
        (Vec3::new(7.0, 0.0, 7.0), Vec3::new(7.0, 0.0, 7.0))
    );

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

/// What the renderer's particles, debris, bodies and fluids meet of
/// instanced colliders is what physics stands there: under an entity moved,
/// turned and scaled, of one kind of two, and nothing at the entity itself.
/// A still frame makes no stand again. A collider without instances is as
/// physics has it too, turned in an entity scaled unevenly.
#[test]
fn instanced_colliders_are_as_solid_to_the_renderer_as_to_physics() {
    use og_render::SceneCollider;
    let world = make_engine();
    let turn = |axis: Vec3, by: f32| og_core::math::quat_from_axis_angle(axis.normalize(), by);
    let json_quat = |q: glam::Quat| json!({ "x": q.x, "y": q.y, "z": q.z, "w": q.w });
    // Kind 1 where the checks are, kind 4 elsewhere.
    let places: Vec<(Vec3, u16)> = (0..24)
        .map(|k| {
            let at = Vec3::new(
                (k % 6) as f32 * 3.0 + 4.0,
                (k % 5) as f32,
                (k / 6) as f32 * 3.0,
            );
            (at, if k % 3 == 0 { 4 } else { 1 })
        })
        .collect();
    let bytes: Vec<u8> = places
        .iter()
        .enumerate()
        .flat_map(|(k, &(at, kind))| {
            let k = k as f32;
            let scale = Vec3::new(0.6 + 0.05 * k, 1.4 - 0.03 * k, 0.8);
            let q = turn(Vec3::new(1.0, 2.0, k), 0.3 * k);
            instance_at(at, q, scale, kind)
        })
        .collect();
    let set = og_terrain_create_instances(world, &wire(json!(bytes))).unwrap();
    let hull = crate::og_render_box_geometry(
        world,
        Some(&wire(json!({ "width": 1, "height": 1.5, "depth": 0.5 }))),
    )
    .unwrap();
    let (at, facing) = (
        Vec3::new(-7.0, 2.0, 3.0),
        turn(Vec3::new(1.0, 3.0, -1.0), 0.8),
    );
    let offset = json!({ "x": 0.2, "y": 0.4, "z": -0.1 });
    let tilt = json_quat(turn(Vec3::X, 0.5));
    let insert = |e: u64, name: &str, value: Value| {
        og_world_insert(world, e as f64, name.into(), Some(&wire(value))).unwrap();
    };
    let spawn = || og_world_spawn(world, Some(&wire(json!({ "bare": true })))).unwrap();
    let stood = spawn();
    insert(
        stood,
        "og.Transform",
        json!({
            "position": { "x": at.x, "y": at.y, "z": at.z },
            "quaternion": json_quat(facing),
            "scale": { "x": 1.3, "y": 0.8, "z": 1.1 },
        }),
    );
    // Something of the renderer's own that meets colliders.
    let pool = spawn();
    insert(pool, "og.Transform", json!({}));
    insert(
        pool,
        "og.Fluid3D",
        json!({ "simulation": "visual", "count": 64 }),
    );

    let eng = engine(world).unwrap();
    let extracted = || -> Vec<SceneCollider> {
        crate::engine::extract_frame(&eng, &eng.world_ref().unwrap(), None, false).unwrap();
        eng.render.borrow().scene.world.colliders.clone()
    };
    let mut state = 11u32;
    let mut unit = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1u32 << 24) as f32 - 0.5
    };
    let sized = Vec3::new(1.3, 0.8, 1.1);
    let mut points: Vec<Vec3> = vec![at];
    for centre in std::iter::once(Vec3::ZERO).chain(places.iter().map(|p| p.0)) {
        for _ in 0..400 {
            let near = Vec3::new(unit(), unit(), unit()) * 3.0;
            points.push(at + facing * (centre * sized + near));
        }
    }
    let shapes = ["box", "sphere", "capsule", "cylinder", "convex"];
    for (shape, set) in shapes.iter().flat_map(|s| [(*s, 0.0), (*s, set)]) {
        insert(
            stood,
            "og.Collider",
            json!({
                "shape": shape, "mesh": if shape == "convex" { hull } else { 0 },
                "size": { "x": 1, "y": 1.5, "z": 0.5 }, "radius": 0.6, "height": 1.2,
                "offset": offset, "quaternion": tilt, "instances": set, "instanceKind": 1,
            }),
        );
        tick(world);
        let met = extracted();
        assert_eq!(met.len(), 1, "{shape}: {met:?}");
        let physics = eng.state.borrow().physics.clone().unwrap();
        let ecs = eng.world_ref().unwrap();
        let query = physics.query(&ecs).unwrap();
        let mut inside = 0;
        for &point in &points {
            let desc = og_physics::PointOverlapDesc {
                point,
                ..Default::default()
            };
            let solid = !query.overlap_point(&desc).unwrap().is_empty();
            assert_eq!(met[0].inside(point), solid, "{shape} at {point}");
            inside += u32::from(solid);
        }
        drop(query);
        drop(ecs);
        if set == 0.0 {
            assert!(inside > 3, "{inside} points in a {shape}");
            continue;
        }
        assert!(inside > 100, "{inside} points in a {shape}");
        assert!(!met[0].inside(at), "a {shape} at the entity itself");
        let [SceneCollider::Stand { stand, .. }] = &met[..] else {
            panic!("one stand of {shape}, got {met:?}");
        };
        let [SceneCollider::Stand { stand: again, .. }] = &extracted()[..] else {
            panic!("the stand is gone");
        };
        assert!(Arc::ptr_eq(stand, again), "a still stand is made again");
    }
    // Other instances, another stand.
    let lone = instance_at(Vec3::X * 50.0, glam::Quat::IDENTITY, Vec3::ONE, 1);
    og_terrain_update_instances(world, set, &wire(json!(lone))).unwrap();
    tick(world);
    let met = extracted();
    assert_eq!(met.len(), 1);
    assert!(points.iter().all(|&p| !met[0].inside(p)));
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
struct Watch(Shown, Option<og_render::RenderInfo>);
impl crate::RenderBackend for Watch {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn info(&self) -> Option<og_render::RenderInfo> {
        self.1.clone()
    }
    fn render(&mut self, scene: &og_render::RenderScene) -> Result<(), String> {
        let t = &scene.world.terrains;
        let shown = t.iter().filter(|t| t.visible).map(|t| t.terrain).collect();
        let grown = scene.world.grass.iter().map(|g| &t[g.terrain]);
        let mut grown: Vec<_> = grown.filter(|t| t.visible).map(|t| t.terrain).collect();
        // A meadow is several fields.
        grown.dedup();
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

/// A stylised look draws an even sward with a few plants in patches where a
/// life-like one has a meadow of many species.
#[test]
fn a_cover_without_a_form_is_a_meadow_and_an_even_sward_under_a_stylised_look() {
    let world = make_engine();
    crate::set_render_backend(world, Some(Box::new(Watch(Shown::default(), None)))).unwrap();
    let data = flat(world).data;
    for component in ["og.Terrain", "og.GroundCover"] {
        let bare = wire(json!({ "name": component, "bare": true }));
        let e = og_world_spawn(world, Some(&bare)).unwrap() as f64;
        og_world_insert(
            world,
            e,
            component.into(),
            Some(&wire(json!({ "data": data }))),
        )
        .unwrap();
    }
    let fields = || {
        tick(world);
        assert!(crate::og_engine_frame(world, 0.0).ok);
        let eng = engine(world).unwrap();
        let grass = eng.render.borrow().scene.world.grass.clone();
        grass.into_iter().map(|g| g.grass).collect::<Vec<_>>()
    };
    let natural = fields().len();
    let toon = wire(json!({ "toon": true }));
    crate::og_engine_write_resource(world, "og.MaterialStyle".into(), &toon).unwrap();
    let drawn = fields();
    assert!(drawn.len() < natural);
    let even: Vec<_> = drawn.iter().filter(|g| g.noise_threshold <= 0.0).collect();
    assert_eq!(even.len(), 1, "only the sward grows everywhere");
    assert!(even[0].texture.is_none());
}

#[test]
fn an_entity_that_takes_other_ground_shows_ground_in_every_frame() {
    let world = make_engine();
    let shown = Shown::default();
    crate::set_render_backend(world, Some(Box::new(Watch(shown.clone(), None)))).unwrap();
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

/// A device that og.GlobalIllumination runs on.
fn lit_device() -> og_render::RenderInfo {
    use og_render::{TextureFormat::Rgba8, wgpu};
    og_render::RenderInfo {
        adapter: "none".into(),
        backend: wgpu::Backend::Noop,
        device_type: wgpu::DeviceType::Other,
        hdr_supported: false,
        hdr: false,
        wide_gamut: false,
        antialias: og_render::Antialias::Fxaa,
        msaa_samples: 1,
        shadow_map_size: 1024,
        shadow_cascades: 1,
        shadowed_lights: 1,
        texture_formats: og_render::TextureFormats {
            color: Rgba8,
            color_opaque: Rgba8,
            normal: Rgba8,
            data: Rgba8,
            single: Rgba8,
            supported: vec![Rgba8],
        },
        pipeline_cache: false,
        max_texture_size: 8192,
        volumetric: og_render::VolumetricMethod::Raymarch,
        volumetric_lights: 1,
        sprite_anisotropy: 1,
        planar_reflections: 1,
        without: og_render::LitFeatures::default(),
        transparency: og_render::Transparency::Weighted,
        gpu_crowds: false,
        visual_simulation: true,
        indirect_per_draw: false,
        caps: og_render::Caps::COMPUTE,
        adapter_features: wgpu::Features::empty(),
        tier: og_render::Tier::Full,
        reflection_probes: 1,
    }
}

#[test]
fn loading_ends_when_every_terrain_goes_while_the_light_waits_for_them() {
    // Its entity alone goes, or its data with it.
    for freed in [false, true] {
        let world = make_engine();
        let watch = Watch(Shown::default(), Some(lit_device()));
        crate::set_render_backend(world, Some(Box::new(watch))).unwrap();
        let light = |enabled: bool| {
            let gi = json!({ "enabled": enabled, "intensity": 1, "spacing": 1, "allowed": true });
            crate::og_engine_write_resource(world, "og.GlobalIllumination".into(), &wire(gi))
                .unwrap();
        };
        let idle = || {
            tick(world);
            assert!(crate::og_engine_frame(world, 0.0).ok);
            !crate::present::barrier::busy(&crate::engine::engine(world).unwrap())
        };
        light(false);
        let t = flat(world);
        let bare = wire(json!({ "bare": true }));
        let ground = og_world_spawn(world, Some(&bare)).unwrap() as f64;
        let of = wire(json!({ "data": t.data }));
        og_world_insert(world, ground, "og.Terrain".into(), Some(&of)).unwrap();
        assert!(idle(), "the ground is drawn");
        light(true);
        assert!(!idle(), "the light waits for the ground");
        og_world_despawn(world, ground).unwrap();
        if freed {
            og_terrain_destroy(world, t.data as f64).unwrap();
        }
        assert!(idle(), "nothing is left to wait for");
    }
}

/// Tile `x` of the ground "valley": 17 × 17 samples a metre apart and a halo
/// of 4, its first sample the ground's (16 x - 40, 8), its material the same
/// one everywhere.
fn tile(world: u32, x: i32) -> TerrainInfo {
    let start = [16 * x - 40, 8];
    let heights: Vec<f32> = (0..25 * 25)
        .map(|k| {
            let (c, r) = (start[0] + k % 25 - 4, start[1] + k / 25 - 4);
            ((c * 7 + r * 13).rem_euclid(11) as f32) * 0.3 + c as f32 * 0.1
        })
        .collect();
    let control = [200u8, 55, 0, 0].repeat(25 * 25);
    og_terrain_create(
        world,
        Some(&wire(json!({
            "size": { "x": 16, "y": 16 }, "columns": 17, "rows": 17, "halo": 4,
            "startX": start[0], "startZ": start[1], "ground": "valley",
            "heights": heights, "control": control, "layers": [{}, {}],
        }))),
    )
    .unwrap()
}

/// Every sample, texel and cell a terrain holds, its halo's too, by its bits.
fn bits(world: u32, t: &TerrainInfo) -> Vec<u32> {
    let i = crate::world::assets::index_of(t.data as f64).unwrap();
    let eng = engine(world).unwrap();
    replay_if_restored(&eng).unwrap();
    let rs = eng.render.borrow();
    let d = rs.terrain.loaded[i].field.as_ref().unwrap();
    let own = |c: u32, r: u32| d.at(i64::from(c) - 4, i64::from(r) - 4).to_bits();
    let mut out: Vec<u32> = (0..625).map(|k| own(k % 25, k / 25)).collect();
    let bytes = |b: &Option<Arc<[u8]>>| b.iter().flat_map(|b| b.to_vec()).collect::<Vec<_>>();
    out.extend(
        d.control
            .iter()
            .flat_map(|c| c.rgba.iter().map(|&b| u32::from(b))),
    );
    out.extend(bytes(&d.holes).iter().map(|&b| u32::from(b)));
    out.extend(
        bytes(&d.halo.as_ref().unwrap().holes)
            .iter()
            .map(|&b| u32::from(b)),
    );
    out
}

/// Edits given through tile 0 alone, all reaching over its edge with tile 1,
/// with the world's zero moved `zero` metres along x. Answers the stamps.
fn dig(world: u32, west: &TerrainInfo, zero: f32, edits: std::ops::Range<usize>) -> Vec<u32> {
    // Tile 0 stands with its samples where the ground's are.
    let origin = json!({ "x": -32.0 - zero, "y": 0, "z": 16 });
    let geometry = |w: f32, h: f32| {
        let desc = wire(json!({ "width": w, "height": h, "depth": 6 }));
        crate::og_render_box_geometry(world, Some(&desc)).unwrap()
    };
    let mut stamps = Vec::new();
    for k in edits {
        let brush = |mode: &str, x: f32, z: f32, radius: f32, strength: f32| {
            let brush = wire(json!({
                "mode": mode, "origin": origin, "radius": radius, "strength": strength,
                "center": { "x": x - zero, "y": 1.7, "z": z }, "layer": 1,
            }));
            og_terrain_edit(world, west.data as f64, Some(&brush)).unwrap();
        };
        let mut stamp = |mode: &str, x: f32, y: f32| {
            let stamp = wire(json!({
                "data": west.data, "origin": origin, "geometry": geometry(7.0, 2.0), "mode": mode,
                "meshPosition": { "x": x - zero, "y": y, "z": 14.25 },
            }));
            stamps.push(og_terrain_stamp(world, Some(&stamp)).unwrap().stamp);
        };
        match k {
            0 => brush("raise", -23.5, 12.25, 5.3, 1.9),
            1 => stamp("carve", -24.25, -0.5),
            2 => brush("smooth", -24.75, 15.0, 6.1, 0.8),
            3 => brush("paint", -22.0, 18.5, 4.7, 0.6),
            4 => brush("hole", -24.0, 20.5, 2.6, 1.0),
            5 => stamp("hole", -23.0, 4.0),
            // Over 10⁹ of the squares edits are found by, between small ones.
            6 => brush("flatten", -30.0, 9.0, 1e6, 0.4),
            7 => brush("flatten", -25.5, 11.0, 4.0, 0.7),
            _ => brush("smooth", -23.25, 12.0, 5.0, 1.0),
        }
    }
    stamps
}

#[test]
fn tiles_of_one_ground_take_its_edits_in_whatever_order_they_come() {
    // Every tile there before the first edit.
    let world = make_engine();
    let (west, east) = (tile(world, 0), tile(world, 1));
    let bare = [bits(world, &west), bits(world, &east)];
    let stamps = dig(world, &west, 0.0, 0..9);
    let want = [bits(world, &west), bits(world, &east)];
    assert!(bare[0] != want[0] && bare[1] != want[1]);
    // They share the samples of their edge and all their halos hold.
    for (c, r) in (0..9).flat_map(|c| (0..25).map(move |r| (c, r))) {
        // The outermost take a smoothing's neighbours the tile never knew.
        if (2..7).contains(&c) && (2..23).contains(&r) {
            assert_eq!(want[0][r * 25 + c + 16], want[1][r * 25 + c], "{c}, {r}");
        }
    }

    // The second created after the last edit; the world's zero elsewhere.
    let world = make_engine();
    let west = tile(world, 0);
    assert_eq!(dig(world, &west, 512.0, 0..9), stamps);
    let east = tile(world, 1);
    assert_eq!([bits(world, &west), bits(world, &east)], want);

    // Freed among them and created again; so is the first, last.
    let world = make_engine();
    let (west, east) = (tile(world, 0), tile(world, 1));
    dig(world, &west, 0.0, 0..3);
    og_terrain_destroy(world, east.data as f64).unwrap();
    dig(world, &west, 0.0, 3..9);
    og_terrain_destroy(world, west.data as f64).unwrap();
    let save = og_world_snapshot(world, None).unwrap();
    let (east, west) = (tile(world, 1), tile(world, 0));
    assert_eq!([bits(world, &west), bits(world, &east)], want);

    // A stamp taken back is taken back on both, loaded or not.
    og_terrain_destroy(world, east.data as f64).unwrap();
    og_terrain_unstamp(world, west.data as f64, stamps[0]).unwrap();
    let east = tile(world, 1);
    let without = [bits(world, &west), bits(world, &east)];
    assert!(without[0] != want[0] && without[1] != want[1]);

    // Another session restores the save into tiles it created its own way.
    let world = make_engine();
    flat(world);
    let east = tile(world, 1);
    og_world_restore(world, save, None).unwrap();
    let west = tile(world, 0);
    assert_eq!([bits(world, &west), bits(world, &east)], want);

    // Forgotten, both stand as created, and so does one created after.
    og_terrain_clear_edits(world, "valley".into()).unwrap();
    assert_eq!([bits(world, &west), bits(world, &east)], bare);
    og_terrain_destroy(world, east.data as f64).unwrap();
    assert_eq!(bits(world, &tile(world, 1)), bare[1]);
}

#[test]
fn a_ground_refuses_a_terrain_off_its_grid() {
    let world = make_engine();
    tile(world, 0);
    let create = |start: f64, size: f32, layers: usize| {
        og_terrain_create(
            world,
            Some(&wire(json!({
                "size": { "x": size, "y": 16 }, "columns": 17, "rows": 17, "startX": start,
                "ground": "valley", "heights": vec![0.0; 289], "layers": vec![json!({}); layers],
            }))),
        )
    };
    assert!(create(-24.0, 16.0, 2).is_ok());
    let refused = create(-24.0, 32.0, 2).unwrap_err();
    assert!(
        refused.contains("ground") && refused.contains('2'),
        "{refused}"
    );
    assert!(create(-24.5, 16.0, 2).unwrap_err().contains("startX"));
    let refused = create(-24.0, 16.0, 5).unwrap_err();
    assert!(refused.contains("2 layer(s) and this one 5"), "{refused}");
}

/// Physics answers for a terrain's ground what og.terrain.sample's layer
/// names there, on a field moved, turned and stretched, as it is painted,
/// its layers change and a save is restored; a cliff answers its own layer.
#[test]
fn physics_names_the_layer_the_ground_has_at_the_point() {
    let world = make_engine();
    // Layer 0 on the first two columns of texels, layer 1 on the rest.
    let control: Vec<u8> = (0..25)
        .flat_map(|k| {
            if k % 5 < 2 {
                [180, 75, 0, 0]
            } else {
                [100, 155, 0, 0]
            }
        })
        .collect();
    let ledge = json!({
        "positions": [1, 1, 1, 1, 1, 3, 3, 1, 3, 3, 1, 1],
        "normals": [0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0],
        "uvs": [0, 0, 0, 1, 1, 1, 1, 0],
        "indices": [0, 1, 2, 0, 2, 3],
    });
    let layers = [11, 12, 13].map(|tag| json!({ "surfaceTag": tag }));
    let t = og_terrain_create(
        world,
        Some(&wire(json!({
            "size": { "x": 8, "y": 8 }, "columns": 5, "rows": 5, "heights": vec![0.0; 25],
            "control": control, "layers": layers,
            "cliffs": [{ "layer": 2, "bed": 1, "mesh": ledge }],
        }))),
    )
    .unwrap();
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let origin = json!({ "x": 10, "y": 2, "z": -4 });
    let turn = json!({ "x": 0, "y": half, "z": 0, "w": half });
    let scale = json!({ "x": 2, "y": 1.5, "z": 3 });
    let bare = wire(json!({ "bare": true }));
    let ground = og_world_spawn(world, Some(&bare)).unwrap();
    let stands = json!({ "position": origin, "quaternion": turn, "scale": scale });
    let shape = json!({ "shape": "heightfield", "mesh": t.geometry, "surfaceTag": 9 });
    for (name, value) in [("og.Transform", stands), ("og.Collider", shape)] {
        og_world_insert(world, ground as f64, name.into(), Some(&wire(value))).unwrap();
    }
    tick(world);
    let place = placed(
        Vec3::new(10.0, 2.0, -4.0),
        Quat::from_xyzw(0.0, half, 0.0, half),
        Vec3::new(2.0, 1.5, 3.0),
    );
    let tag = |x: f32, z: f32| {
        let p = place.transform_point3(Vec3::new(x, 0.0, z));
        let ray = json!({
            "origin": { "x": p.x, "y": p.y + 5.0, "z": p.z },
            "direction": { "x": 0, "y": -1, "z": 0 },
        });
        let hit = crate::og_physics_raycast(world, Some(&wire(ray))).unwrap();
        hit.expect("the ground").surface_tag
    };
    // What og.terrain.sample's layers say over the half without the ledge;
    // answers how many layers it met.
    let agrees = |tags: [u32; 3]| {
        let mut seen = BTreeSet::new();
        for k in 0..64 {
            let (x, z) = ((k % 8) as f32 * 0.9 - 3.1, (k / 8) as f32 * 0.45 + 0.2);
            let p = place.transform_point3(Vec3::new(x, 0.0, z));
            let at = wire(json!({
                "data": t.data, "origin": origin, "quaternion": turn, "scale": scale,
                "x": p.x, "z": p.z,
            }));
            let layer = og_terrain_sample(world, Some(&at)).unwrap().layer;
            assert_eq!(tag(x, z), tags[layer as usize], "at {x}, {z}");
            seen.insert(layer);
        }
        seen.len()
    };
    assert_eq!(agrees([11, 12, 13]), 2);
    assert_eq!((tag(-2.0, -2.0), tag(-3.5, -2.0)), (13, 11), "the ledge");
    // A blow into the ground names what it struck there.
    let struck = [-3.0, 3.0].map(|x| {
        let p = place.transform_point3(Vec3::new(x, 0.1, 2.0));
        let blade = og_world_spawn(world, Some(&bare)).unwrap() as f64;
        let stands = json!({ "position": { "x": p.x, "y": p.y, "z": p.z } });
        let volume =
            json!({ "shape": "sphere", "radius": 0.5, "colliders": 65535, "active": true });
        for (name, value) in [("og.Transform", stands), ("og.HitVolume", volume)] {
            og_world_insert(world, blade, name.into(), Some(&wire(value))).unwrap();
        }
        tick(world);
        let hits = crate::og_world_events(world, "og.HitEvent".into());
        og_world_despawn(world, blade).unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
        hits[0].to_json()["surfaceTag"].clone()
    });
    assert_eq!(struck, [json!(11), json!(12)]);
    let save = og_world_snapshot(world, None).unwrap();

    let brush = json!({
        "mode": "paint", "layer": 2, "radius": 40, "strength": 1,
        "origin": origin, "quaternion": turn, "scale": scale, "center": origin,
    });
    og_terrain_edit(world, t.data as f64, Some(&wire(brush))).unwrap();
    assert_eq!((agrees([11, 12, 13]), tag(3.0, 3.0)), (1, 13), "painted");
    og_world_restore(world, save, None).unwrap();
    tick(world);
    assert_eq!(agrees([11, 12, 13]), 2, "restored");

    // A layer that names none leaves its ground to the collider.
    og_terrain_set_layer(world, t.data as f64, 0, Some(&wire(json!({})))).unwrap();
    assert_eq!(agrees([9, 12, 13]), 2, "a layer set");
}
